pub type Hashes = Vec<u32>;

pub const K_MAX_SLOTS: usize = 2048;
pub const K_MAX_INSTALLED: usize = 2048;
pub const K_MAX_ITEMS: usize = 131072;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Equipment {
    pub model: u64,
    pub kit: u32,
    pub preset: u32,
    pub installed: Hashes,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Slot {
    pub hash: u32,
    pub item: u32,
    pub options: Hashes,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub model: u64,
    pub kit: u32,
    pub preset: u32,
    pub installed: Hashes,
    pub pending: bool,
    pub linked_only: Hashes,
    pub links_known: bool,
    pub slots: Vec<Slot>,
}

impl Snapshot {
    pub fn equipment(&self) -> Equipment {
        Equipment {
            model: self.model,
            kit: self.kit,
            preset: self.preset,
            installed: self.installed.clone(),
        }
    }
}

pub fn contains(list: &[u32], hash: u32) -> bool {
    list.contains(&hash)
}

pub fn validate(state: &Equipment) -> Option<&'static str> {
    if state.model == 0 || state.installed.is_empty() {
        return Some("tuning unavailable");
    }
    if state.installed.len() > K_MAX_INSTALLED || contains(&state.installed, 0) {
        return Some("invalid tuning equipment");
    }
    let mut sorted = state.installed.clone();
    sorted.sort_unstable();
    if sorted.windows(2).any(|w| w[0] == w[1]) {
        return Some("duplicate tuning item");
    }
    None
}

pub fn same_equipment(a: &Equipment, b: &Equipment) -> bool {
    if a.model != b.model
        || a.kit != b.kit
        || a.preset != b.preset
        || a.installed.len() != b.installed.len()
    {
        return false;
    }
    if a.installed == b.installed {
        return true;
    }
    let mut left = a.installed.clone();
    let mut right = b.installed.clone();
    left.sort_unstable();
    right.sort_unstable();
    left == right
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Replica {
    pub epoch: u16,
    pub version: u32,
    pub model: u64,
    pub confirmed: Equipment,
    pub sent: Equipment,
    pub candidate: Equipment,
    pub on_exit: Equipment,
    pub applying: bool,
    pub failed: bool,
    pub passes: u32,
}

impl Replica {
    pub fn successor(value: u32) -> u32 {
        if value == u32::MAX {
            1
        } else {
            value + 1
        }
    }

    pub fn next(&self) -> u32 {
        Self::successor(self.version)
    }

    pub fn reset_fit(&mut self) {
        self.candidate = Equipment::default();
        self.passes = 0;
        self.applying = self.version != 0;
        self.failed = false;
    }

    pub fn handover(&mut self, next_epoch: u16) {
        self.epoch = next_epoch;
        self.sent = Equipment::default();
        self.on_exit = Equipment::default();
        self.reset_fit();
    }

    pub fn receive(&mut self, incoming_epoch: u16, revision: u32, incoming: Equipment, owner: bool) -> bool {
        if self.epoch != incoming_epoch
            || revision == 0
            || (self.model != 0 && self.model != incoming.model)
            || (self.version != 0 && (revision.wrapping_sub(self.version) as i32) <= 0)
        {
            return false;
        }
        let echo = owner && self.next() == revision && same_equipment(&self.sent, &incoming);
        let last = owner
            && Self::successor(self.next()) == revision
            && same_equipment(&self.on_exit, &incoming);
        self.model = incoming.model;
        self.version = revision;
        self.confirmed = incoming;
        self.sent = if echo {
            std::mem::take(&mut self.on_exit)
        } else {
            Equipment::default()
        };
        self.on_exit = Equipment::default();
        if !echo && !last {
            self.reset_fit();
        }
        true
    }

    pub fn stable(&mut self, sample: &Equipment) -> bool {
        if same_equipment(&self.candidate, sample) {
            return true;
        }
        self.candidate = sample.clone();
        false
    }
}

pub trait Shop {
    fn list(&mut self, slot: u32, out: &mut Hashes) -> Option<&'static str>;

    fn writable(&mut self) -> bool {
        false
    }

    fn identity(&mut self, out: &mut Snapshot) -> Option<&'static str> {
        out.model = 0;
        out.kit = 0;
        out.preset = 0;
        None
    }

    fn waiting(&mut self, pending: &mut bool) -> Option<&'static str> {
        *pending = false;
        None
    }

    fn installed(&mut self, out: &mut Hashes) -> Option<&'static str> {
        out.clear();
        None
    }

    fn links(&mut self, linked: &mut Hashes) -> bool {
        linked.clear();
        false
    }

    fn apply(&mut self, _now: &Snapshot, _remove: &Hashes, _add: &Hashes) -> Option<&'static str> {
        None
    }

    fn unchanged(&mut self, _before: &Snapshot) -> Option<&'static str> {
        None
    }

    fn read(&mut self, _slot: u32, item: &mut u32) -> Option<&'static str> {
        *item = 0;
        None
    }

    fn replace(&mut self, _old: u32, _item: u32) -> Option<&'static str> {
        None
    }
}

pub fn compatible<S: Shop>(shop: &mut S, current: &Equipment, incoming: &Equipment) -> Option<&'static str> {
    if incoming.model != current.model
        || incoming.kit != current.kit
        || incoming.preset != current.preset
    {
        return Some("different vehicle configuration");
    }
    let mut slots = Vec::new();
    if let Some(error) = shop.list(0, &mut slots) {
        return Some(error);
    }
    if slots.is_empty() || slots.len() > K_MAX_SLOTS {
        return Some("invalid tuning slots");
    }
    let mut offered: Hashes = Vec::new();
    for &slot in &slots {
        if slot == 0 {
            return Some("invalid tuning slot");
        }
        let mut options = Vec::new();
        if let Some(error) = shop.list(slot, &mut options) {
            return Some(error);
        }
        if options.len() > K_MAX_ITEMS.saturating_sub(offered.len()) {
            return Some("too many tuning options");
        }
        offered.extend_from_slice(&options);
    }
    offered.sort_unstable();
    for &part in &incoming.installed {
        if !contains(&current.installed, part) && offered.binary_search(&part).is_err() {
            return Some("part outside vehicle kit");
        }
    }
    for &part in &current.installed {
        if !contains(&incoming.installed, part) && offered.binary_search(&part).is_err() {
            return Some("missing factory equipment");
        }
    }
    None
}

pub fn restore<S: Shop>(shop: &mut S, saved: &Equipment) -> Option<&'static str> {
    if !shop.writable() {
        return Some("not controlled");
    }
    if let Some(error) = validate(saved) {
        return Some(error);
    }
    let mut now = Snapshot::default();
    if let Some(error) = shop.identity(&mut now) {
        return Some(error);
    }
    if now.model != saved.model {
        return Some("different model");
    }
    if let Some(error) = shop.waiting(&mut now.pending) {
        return Some(error);
    }
    if now.pending {
        return Some("tuning pending");
    }
    if now.kit != saved.kit {
        return Some("different kit");
    }
    if now.preset != saved.preset {
        return Some("different preset");
    }
    if let Some(error) = shop.installed(&mut now.installed) {
        return Some(error);
    }
    let now_equipment = now.equipment();
    if let Some(error) = validate(&now_equipment) {
        return Some(error);
    }
    let mut remove = Vec::new();
    let mut add = Vec::new();
    for &item in &now.installed {
        if !contains(&saved.installed, item) {
            remove.push(item);
        }
    }
    for &item in &saved.installed {
        if !contains(&now.installed, item) {
            add.push(item);
        }
    }
    if remove.is_empty() && add.is_empty() {
        return None;
    }
    shop.apply(&now, &remove, &add)
}

pub fn snapshot<S: Shop>(shop: &mut S, result: &mut Snapshot) -> Option<&'static str> {
    let mut slots = Vec::new();
    if let Some(error) = shop.identity(result) {
        return Some(error);
    }
    if let Some(error) = shop.installed(&mut result.installed) {
        return Some(error);
    }
    result.links_known = shop.links(&mut result.linked_only);
    if let Some(error) = shop.list(0, &mut slots) {
        return Some(error);
    }
    if slots.len() > K_MAX_SLOTS {
        return Some("too many tuning slots");
    }
    let mut remaining = K_MAX_ITEMS;
    result.slots.reserve(slots.len());
    for hash in slots {
        if hash == 0 {
            return Some("invalid slot list");
        }
        let mut slot = Slot {
            hash,
            item: 0,
            options: Vec::new(),
        };
        if let Some(error) = shop.read(hash, &mut slot.item) {
            return Some(error);
        }
        if let Some(error) = shop.list(hash, &mut slot.options) {
            return Some(error);
        }
        if slot.options.len() > remaining {
            return Some("too many tuning options");
        }
        remaining -= slot.options.len();
        result.slots.push(slot);
    }
    if let Some(error) = shop.unchanged(result) {
        return Some(error);
    }
    shop.waiting(&mut result.pending)
}

pub fn current<S: Shop>(shop: &mut S, slot: u32, item: &mut u32) -> Option<&'static str> {
    let mut slots = Vec::new();
    if let Some(error) = shop.list(0, &mut slots) {
        return Some(error);
    }
    if slot == 0 || !contains(&slots, slot) {
        return Some("slot not on this vehicle");
    }
    shop.read(slot, item)
}

pub fn change<S: Shop>(shop: &mut S, slot: u32, item: u32, submit: bool) -> Option<&'static str> {
    if !shop.writable() {
        return Some("not vehicle owner");
    }
    let mut old = 0;
    if let Some(error) = current(shop, slot, &mut old) {
        return Some(error);
    }
    if old == item {
        return None;
    }
    if item != 0 {
        let mut options = Vec::new();
        if let Some(error) = shop.list(slot, &mut options) {
            return Some(error);
        }
        if !contains(&options, item) {
            return Some("part not offered for this slot");
        }
    }
    let mut linked = Vec::new();
    if shop.links(&mut linked) && contains(&linked, if item != 0 { item } else { old }) {
        return Some("part requires a preset");
    }
    if submit {
        shop.replace(old, item)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const K_MODEL: u64 = 0xFEDC_BA98_7654_3210;
    const BAD: u64 = 0xBAD;

    fn factory() -> Equipment {
        Equipment {
            model: K_MODEL,
            kit: 2,
            preset: 0,
            installed: vec![99, 1],
        }
    }

    fn tuned() -> Equipment {
        Equipment {
            model: K_MODEL,
            kit: 2,
            preset: 0,
            installed: vec![99, 3, 0xE000_0001],
        }
    }

    #[test]
    fn equipment_compare_and_validate() {
        assert!(same_equipment(&factory(), &factory()));
        assert!(same_equipment(&tuned(), &tuned()));
        let mut reversed = tuned();
        reversed.installed.reverse();
        assert!(same_equipment(&tuned(), &reversed));
        let mut other = tuned();
        other.installed.pop();
        assert!(!same_equipment(&tuned(), &other));
        assert_eq!(validate(&factory()), None);
        assert_eq!(validate(&Equipment::default()), Some("tuning unavailable"));
        let mut zero = factory();
        zero.installed.push(0);
        assert_eq!(validate(&zero), Some("invalid tuning equipment"));
        let mut dup = factory();
        dup.installed.push(99);
        assert_eq!(validate(&dup), Some("duplicate tuning item"));
    }

    #[test]
    fn replica_echo_last_and_stale() {
        let mut r = Replica::default();
        assert!(r.receive(0, 1, tuned(), true));
        assert_eq!(r.version, 1);
        assert_eq!(r.confirmed, tuned());
        assert!(r.applying && r.sent == Equipment::default());
        assert!(!r.receive(1, 2, factory(), true));
        assert!(!r.receive(0, 1, factory(), true));
        let mut wrong_model = factory();
        wrong_model.model = K_MODEL ^ 1;
        assert!(!r.receive(0, 3, wrong_model, false));
        r.sent = factory();
        assert!(r.receive(0, 2, factory(), true));
        assert_eq!(r.confirmed, factory());
        assert!(r.sent == Equipment::default() && r.on_exit == Equipment::default());

        r.sent = tuned();
        r.on_exit = factory();
        assert!(r.receive(0, 4, factory(), true));
        assert_eq!(r.confirmed, factory());
        assert!(r.sent == Equipment::default() && r.on_exit == Equipment::default());
        assert!(r.receive(0, 5, tuned(), false));
        assert!(r.applying && r.candidate == Equipment::default() && r.passes == 0);
        assert!(!r.stable(&tuned()));
        assert!(r.stable(&tuned()));
        assert!(r.candidate == tuned());

        let mut r = Replica::default();
        r.epoch = 3;
        r.receive(3, 1, tuned(), false);
        r.handover(4);
        assert!(r.epoch == 4 && r.sent == Equipment::default() && r.on_exit == Equipment::default());
        assert_eq!(r.next(), 2);
        assert_eq!(r.candidate, Equipment::default());
        assert_eq!(r.passes, 0);
    }

    struct FakeShop {
        slots: Vec<u32>,
        options: std::collections::BTreeMap<u32, Hashes>,
        writable: bool,
        state: Equipment,
        pending: bool,
        apply_error: Option<&'static str>,
        applied: Option<(Hashes, Hashes)>,
        queries: u32,
    }

    impl FakeShop {
        fn new() -> Self {
            let mut options = std::collections::BTreeMap::new();
            options.insert(0, vec![10, 11]);
            options.insert(10, vec![1, 3, 4]);
            options.insert(11, vec![0xE000_0001]);
            FakeShop {
                slots: vec![10, 11],
                options,
                writable: true,
                state: tuned(),
                pending: false,
                apply_error: None,
                applied: None,
                queries: 0,
            }
        }
    }

    impl Shop for FakeShop {
        fn list(&mut self, slot: u32, out: &mut Hashes) -> Option<&'static str> {
            self.queries += 1;
            if slot == 0 {
                *out = self.slots.clone();
                return None;
            }
            match self.options.get(&slot) {
                Some(o) => {
                    *out = o.clone();
                    None
                }
                None => Some("unknown slot"),
            }
        }
        fn writable(&mut self) -> bool {
            self.writable
        }
        fn identity(&mut self, out: &mut Snapshot) -> Option<&'static str> {
            out.model = self.state.model;
            out.kit = self.state.kit;
            out.preset = self.state.preset;
            None
        }
        fn waiting(&mut self, pending: &mut bool) -> Option<&'static str> {
            *pending = self.pending;
            None
        }
        fn installed(&mut self, out: &mut Hashes) -> Option<&'static str> {
            *out = self.state.installed.clone();
            None
        }
        fn apply(&mut self, _now: &Snapshot, remove: &Hashes, add: &Hashes) -> Option<&'static str> {
            if let Some(e) = self.apply_error {
                return Some(e);
            }
            self.applied = Some((remove.clone(), add.clone()));
            for r in remove {
                self.state.installed.retain(|x| x != r);
            }
            self.state.installed.extend_from_slice(add);
            None
        }
    }

    #[test]
    fn compatible_and_restore() {
        let mut shop = FakeShop::new();
        assert_eq!(compatible(&mut shop, &factory(), &tuned()), None);
        let mut foreign = tuned();
        foreign.installed.push(0xBAD);
        assert_eq!(compatible(&mut shop, &factory(), &foreign), Some("part outside vehicle kit"));
        let strip = Equipment {
            model: K_MODEL,
            kit: 2,
            preset: 0,
            installed: vec![3],
        };
        assert_eq!(compatible(&mut shop, &factory(), &strip), Some("missing factory equipment"));
        let mut wrong = factory();
        wrong.kit = 3;
        assert_eq!(
            compatible(&mut shop, &factory(), &wrong),
            Some("different vehicle configuration")
        );

        let mut shop = FakeShop::new();
        shop.state = factory();
        assert_eq!(restore(&mut shop, &factory()), None);
        assert!(shop.applied.is_none());
        let mut state = factory();
        state.installed.push(4);
        shop.state = state;
        assert_eq!(restore(&mut shop, &factory()), None);
        let applied = shop.applied.clone().unwrap();
        assert_eq!(applied.0, vec![4]);
        assert!(applied.1.is_empty());
        assert!(shop.state.installed == vec![99, 1]);

        shop.state = tuned();
        shop.pending = true;
        assert_eq!(restore(&mut shop, &factory()), Some("tuning pending"));
        shop.pending = false;
        shop.writable = false;
        assert_eq!(restore(&mut shop, &factory()), Some("not controlled"));
        shop.writable = true;
        let mut wrong_model = factory();
        wrong_model.model = BAD;
        assert_eq!(restore(&mut shop, &wrong_model), Some("different model"));
    }
}
