use std::sync::{Mutex, MutexGuard};

pub const PER_RESOURCE: usize = 16;
pub const TOTAL: usize = 128;
pub const PENDING: usize = 128;
pub const KVP_PREFIX: &str = "__vimp_setting:";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Row {
    pub resource: String,
    pub name: String,
    pub label: String,
    pub value: bool,
    pub id: u64,
}

struct State {
    rows: Vec<Row>,
    pending: Vec<u64>,
    next_id: u64,
}

pub struct Registry {
    state: Mutex<State>,
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

impl Registry {
    pub fn new() -> Self {
        Registry {
            state: Mutex::new(State {
                rows: Vec::new(),
                pending: Vec::new(),
                next_id: 0,
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        match self.state.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    pub fn add(&self, resource: &str, name: &str, label: &str, value: bool) -> Result<(), &'static str> {
        let mut state = self.lock();
        let mut count = 0usize;
        for row in &state.rows {
            if row.resource != resource {
                continue;
            }
            if row.name == name {
                return Err("setting already registered");
            }
            count += 1;
        }
        if count >= PER_RESOURCE || state.rows.len() >= TOTAL {
            return Err("setting limit reached");
        }
        state.next_id += 1;
        let id = state.next_id;
        state.rows.push(Row {
            resource: resource.to_string(),
            name: name.to_string(),
            label: label.to_string(),
            value,
            id,
        });
        Ok(())
    }

    pub fn rows(&self) -> Vec<Row> {
        self.lock().rows.clone()
    }

    pub fn value(&self, resource: &str, name: &str) -> Option<bool> {
        let state = self.lock();
        state
            .rows
            .iter()
            .find(|row| row.resource == resource && row.name == name)
            .map(|row| row.value)
    }

    pub fn toggle(&self, id: u64) -> bool {
        let mut state = self.lock();
        if state.pending.len() >= PENDING || !state.rows.iter().any(|row| row.id == id) {
            return false;
        }
        state.pending.push(id);
        true
    }

    pub fn next(&self) -> Option<Row> {
        let mut state = self.lock();
        while !state.pending.is_empty() {
            let id = state.pending.remove(0);
            if let Some(row) = state.rows.iter_mut().find(|row| row.id == id) {
                row.value = !row.value;
                return Some(row.clone());
            }
        }
        None
    }

    pub fn remove(&self, resource: &str) {
        let mut state = self.lock();
        let State { rows, pending, .. } = &mut *state;
        pending.retain(|&id| !rows.iter().any(|row| row.resource == resource && row.id == id));
        rows.retain(|row| row.resource != resource);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_rejects_duplicates_per_resource_and_limits() {
        let reg = Registry::new();
        assert_eq!(reg.add("res", "show", "Show HUD", true), Ok(()));
        assert_eq!(reg.add("res", "show", "Other label", false), Err("setting already registered"));
        assert_eq!(reg.add("other", "show", "Show HUD", false), Ok(()));
        let rows = reg.rows();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].resource, "res");
        assert_eq!(rows[0].name, "show");
        assert_eq!(rows[0].label, "Show HUD");
        assert!(rows[0].value);
        assert_eq!(rows[0].id, 1);
        assert_eq!(rows[1].id, 2);
        for i in 1..PER_RESOURCE {
            assert_eq!(reg.add("res", &format!("k{i}"), "", false), Ok(()));
        }
        assert_eq!(reg.add("res", "overflow", "", false), Err("setting limit reached"));
        assert_eq!(reg.rows().len(), PER_RESOURCE + 1);
    }

    #[test]
    fn total_limit_counts_all_resources() {
        let reg = Registry::new();
        let mut added = 0usize;
        for r in 0..(TOTAL / PER_RESOURCE) {
            for i in 0..PER_RESOURCE {
                assert_eq!(reg.add(&format!("r{r}"), &format!("k{i}"), "", false), Ok(()));
                added += 1;
            }
        }
        assert_eq!(added, TOTAL);
        assert_eq!(reg.add("extra", "k", "", false), Err("setting limit reached"));
        assert_eq!(reg.rows().len(), TOTAL);
    }

    #[test]
    fn value_looks_up_resource_and_name() {
        let reg = Registry::new();
        assert_eq!(reg.value("res", "show"), None);
        assert_eq!(reg.add("res", "show", "Show", false), Ok(()));
        assert_eq!(reg.value("res", "show"), Some(false));
        assert_eq!(reg.value("res", "other"), None);
        assert_eq!(reg.value("other", "show"), None);
        assert_eq!(reg.add("res", "on", "On", true), Ok(()));
        assert_eq!(reg.value("res", "on"), Some(true));
    }

    #[test]
    fn toggle_queues_existing_ids_with_capacity_and_next_flips() {
        let reg = Registry::new();
        assert!(!reg.toggle(1));
        assert_eq!(reg.add("res", "show", "Show", false), Ok(()));
        assert_eq!(reg.next(), None);
        assert!(reg.toggle(1));
        assert!(!reg.toggle(99));
        let changed = reg.next().expect("changed row");
        assert_eq!(changed.name, "show");
        assert!(changed.value);
        assert_eq!(reg.value("res", "show"), Some(true));
        assert_eq!(reg.next(), None);
        assert!(reg.toggle(1));
        assert!(reg.toggle(1));
        assert!(!reg.next().expect("first flip").value);
        assert!(reg.next().expect("second flip").value);
        for _ in 0..PENDING {
            assert!(reg.toggle(1));
        }
        assert!(!reg.toggle(1));
        let mut drained = 0usize;
        while reg.next().is_some() {
            drained += 1;
        }
        assert_eq!(drained, PENDING);
    }

    #[test]
    fn remove_drops_rows_and_queued_toggles_for_that_resource_only() {
        let reg = Registry::new();
        assert_eq!(reg.add("res", "a", "", false), Ok(()));
        assert_eq!(reg.add("res", "b", "", true), Ok(()));
        assert_eq!(reg.add("keep", "a", "", false), Ok(()));
        assert!(reg.toggle(1));
        assert!(reg.toggle(2));
        assert!(reg.toggle(3));
        reg.remove("res");
        let rows = reg.rows();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].resource, "keep");
        let changed = reg.next().expect("keep row still toggles");
        assert_eq!(changed.id, 3);
        assert!(changed.value);
        assert_eq!(reg.next(), None);
        reg.remove("keep");
        assert!(reg.rows().is_empty());
        reg.remove("missing");
    }

    #[test]
    fn ids_stay_monotonic_across_removals_and_prefix_is_fixed() {
        let reg = Registry::new();
        assert_eq!(KVP_PREFIX, "__vimp_setting:");
        assert_eq!(reg.add("a", "x", "", false), Ok(()));
        reg.remove("a");
        assert_eq!(reg.add("a", "x", "", false), Ok(()));
        assert_eq!(reg.rows()[0].id, 2);
    }
}
