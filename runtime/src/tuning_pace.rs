#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Change {
    pub slot: u32,
    pub item: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Queue<V> {
    vehicle: V,
    changes: Vec<Change>,
    last: u64,
    failing: u64,
}

impl<V: Copy + Eq> Queue<V> {
    fn new(vehicle: V) -> Self {
        Queue {
            vehicle,
            changes: Vec::new(),
            last: 0,
            failing: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pace<V: Copy + Eq> {
    queues: Vec<Queue<V>>,
}

impl<V: Copy + Eq> Default for Pace<V> {
    fn default() -> Self {
        Pace { queues: Vec::new() }
    }
}

impl<V: Copy + Eq> Pace<V> {
    pub const K_GAP_MS: u64 = 350;
    pub const K_GIVE_UP_MS: u64 = 3000;

    pub fn new() -> Self {
        Pace::default()
    }

    fn of(&mut self, vehicle: V) -> &mut Queue<V> {
        if let Some(i) = self.queues.iter().position(|q| q.vehicle == vehicle) {
            return &mut self.queues[i];
        }
        self.queues.push(Queue::new(vehicle));
        self.queues.last_mut().unwrap()
    }

    pub fn put(&mut self, vehicle: V, change: Change) {
        let q = self.of(vehicle);
        q.changes.retain(|c| c.slot != change.slot);
        q.changes.push(change);
        q.failing = 0;
    }

    pub fn waiting(&self, vehicle: V) -> bool {
        for q in &self.queues {
            if q.vehicle == vehicle {
                return !q.changes.is_empty();
            }
        }
        false
    }

    pub fn recent(&self, vehicle: V, now: u64) -> bool {
        for q in &self.queues {
            if q.vehicle == vehicle {
                return q.last != 0 && now < q.last + Self::K_GAP_MS;
            }
        }
        false
    }

    pub fn replaced(&mut self, vehicle: V, now: u64) {
        let q = self.of(vehicle);
        q.changes.clear();
        q.last = now;
    }

    pub fn clear(&mut self) {
        self.queues.clear();
    }

    pub fn step<Ready, Fit, Dropped>(
        &mut self,
        now: u64,
        mut ready: Ready,
        mut fit: Fit,
        mut dropped: Dropped,
    ) where
        Ready: FnMut(V) -> bool,
        Fit: FnMut(V, &Change) -> Option<&'static str>,
        Dropped: FnMut(V, &Change, &'static str),
    {
        for q in &mut self.queues {
            if q.changes.is_empty() || (q.last != 0 && now < q.last + Self::K_GAP_MS) || !ready(q.vehicle) {
                continue;
            }
            q.last = now;
            let late = q.failing != 0 && now >= q.failing + Self::K_GIVE_UP_MS;
            let mut left = Vec::new();
            for change in q.changes.iter() {
                let why = fit(q.vehicle, change);
                if why.is_none() {
                    continue;
                }
                if late {
                    dropped(q.vehicle, change, why.unwrap());
                } else {
                    left.push(*change);
                }
            }
            q.changes = left;
            if q.changes.is_empty() {
                q.failing = 0;
            } else if q.failing == 0 {
                q.failing = now;
            }
        }
        self.queues
            .retain(|q| !(q.changes.is_empty() && now >= q.last + Self::K_GAP_MS));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coalesces_spaces_and_gives_up() {
        let mut p: Pace<u64> = Pace::new();
        assert!(!p.waiting(7));
        p.put(7, Change { slot: 10, item: 1 });
        p.put(7, Change { slot: 10, item: 3 });
        p.put(7, Change { slot: 11, item: 9 });
        assert!(p.waiting(7));
        assert_eq!(p.queues[0].changes.len(), 2);
        assert_eq!(p.queues[0].changes[0], Change { slot: 10, item: 3 });
        assert_eq!(p.queues[0].changes[1], Change { slot: 11, item: 9 });

        let mut fitted: Vec<(u64, Change)> = Vec::new();
        let mut dropped: Vec<(Change, &'static str)> = Vec::new();
        p.step(
            1000,
            |_| true,
            |v, c| {
                fitted.push((v, *c));
                None
            },
            |_, c, why| dropped.push((*c, why)),
        );
        assert_eq!(fitted.len(), 2);
        assert!(fitted[0].1 == Change { slot: 10, item: 3 });
        assert!(fitted[1].1 == Change { slot: 11, item: 9 });
        assert!(!p.waiting(7));

        p.put(7, Change { slot: 10, item: 77 });
        let mut calls = 0;
        p.step(
            1000,
            |_| true,
            |_, _| {
                calls += 1;
                Some("invalid")
            },
            |_, c, why| dropped.push((*c, why)),
        );
        assert_eq!(calls, 0);
        p.step(
            1350,
            |_| true,
            |_, _| {
                calls += 1;
                Some("invalid")
            },
            |_, c, why| dropped.push((*c, why)),
        );
        assert!(calls == 1 && p.waiting(7));
        p.step(
            4349,
            |_| true,
            |_, _| {
                calls += 1;
                Some("invalid")
            },
            |_, c, why| dropped.push((*c, why)),
        );
        assert!(p.waiting(7) && dropped.is_empty());
        p.step(
            4700,
            |_| true,
            |_, _| {
                calls += 1;
                Some("invalid")
            },
            |_, c, why| dropped.push((*c, why)),
        );
        assert!(!p.waiting(7));
        assert_eq!(dropped.len(), 1);
        assert_eq!(dropped[0].0.item, 77);
        assert_eq!(dropped[0].1, "invalid");

        p.replaced(7, 5000);
        assert!(p.recent(7, 5349));
        assert!(!p.recent(7, 5350));
        assert!(!p.recent(8, 5000));
        p.put(7, Change { slot: 10, item: 1 });
        let mut ran = 0;
        p.step(5349, |_| true, |_, _| { ran += 1; None }, |_, _, _| {});
        assert_eq!(ran, 0);
        p.step(5350, |_| true, |_, _| { ran += 1; None }, |_, _, _| {});
        assert_eq!(ran, 1);
        p.clear();
        assert!(p.queues.is_empty());
    }
}
