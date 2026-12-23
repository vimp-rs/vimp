use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    pub again_ms: u64,
    pub near_m: f32,
    pub ram_lead_s: f32,
    pub ram_min_mps: f32,
    pub ram_gap_m: f32,
    pub ram_side_m: f32,
    pub ram_up_m: f32,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            again_ms: 1000,
            near_m: 10.0,
            ram_lead_s: 0.6,
            ram_min_mps: 4.0,
            ram_gap_m: 4.5,
            ram_side_m: 2.2,
            ram_up_m: 3.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct In {
    pub server_takes: bool,
    pub ours: bool,
    pub driven: bool,
    pub we_sit: bool,
    pub dist: f32,
    pub touching: bool,
    pub server_rams: bool,
    pub we_drive: bool,
    pub to: [f32; 3],
    pub vel: [f32; 3],
}

impl In {
    pub fn far() -> Self {
        In {
            dist: 1e9,
            ..In::default()
        }
    }
}

pub fn worth_touch(k: &Params, input: &In) -> bool {
    input.server_takes
        && !input.ours
        && !input.driven
        && !input.we_sit
        && input.dist <= k.near_m
}

pub fn about_to_hit(k: &Params, input: &In) -> bool {
    if !input.server_takes
        || !input.server_rams
        || input.ours
        || input.driven
        || !input.we_drive
    {
        return false;
    }
    let speed = (input.vel[0] * input.vel[0] + input.vel[1] * input.vel[1]).sqrt();
    if !(speed >= k.ram_min_mps) || !(input.to[2].abs() <= k.ram_up_m) {
        return false;
    }
    let ahead = (input.to[0] * input.vel[0] + input.to[1] * input.vel[1]) / speed;
    let side = (input.to[0] * input.vel[1] - input.to[1] * input.vel[0]).abs() / speed;
    ahead > 0.0 && side <= k.ram_side_m && ahead <= k.ram_gap_m + speed * k.ram_lead_s
}

#[derive(Debug, Default)]
pub struct Asker {
    pub last_ask: BTreeMap<u16, u64>,
    pub last_ram: BTreeMap<u16, u64>,
    pub asks: u32,
}

impl Asker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ram(&mut self, k: &Params, net: u16, input: &In, now: u64) -> bool {
        if net == 0 || !about_to_hit(k, input) {
            return false;
        }
        if let Some(&last) = self.last_ram.get(&net) {
            if now.wrapping_sub(last) < k.again_ms {
                return false;
            }
        }
        self.last_ram.insert(net, now);
        self.asks += 1;
        true
    }

    pub fn step(&mut self, k: &Params, net: u16, input: &In, now: u64) -> bool {
        if net == 0 || !worth_touch(k, input) || !input.touching {
            return false;
        }
        if let Some(&last) = self.last_ask.get(&net) {
            if now.wrapping_sub(last) < k.again_ms {
                return false;
            }
        }
        self.last_ask.insert(net, now);
        self.asks += 1;
        true
    }

    pub fn forget(&mut self, now: u64, after_ms: u64) {
        self.last_ask
            .retain(|_, &mut at| now.wrapping_sub(at) < after_ms);
        self.last_ram
            .retain(|_, &mut at| now.wrapping_sub(at) < after_ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touching(dist: f32) -> In {
        In {
            server_takes: true,
            dist,
            touching: true,
            ..In::default()
        }
    }

    fn driving(ahead: f32, side: f32, mps: f32) -> In {
        In {
            server_takes: true,
            server_rams: true,
            we_drive: true,
            dist: ahead,
            to: [side, ahead, 0.0],
            vel: [0.0, mps, 0.0],
            ..In::default()
        }
    }

    #[test]
    fn touch_asks_once_per_vehicle_per_second() {
        let k = Params::default();
        let mut a = Asker::new();
        assert!(a.step(&k, 7, &touching(2.0), 1000));
        assert!(!a.step(&k, 7, &touching(2.0), 1500));
        assert!(a.step(&k, 7, &touching(2.0), 2000));
        assert!(a.step(&k, 8, &touching(2.0), 2000));
        assert_eq!(a.asks, 3);
    }

    #[test]
    fn conditions_that_stop_a_touch_ask() {
        let k = Params::default();
        let mut a = Asker::new();
        let mut input = touching(2.0);
        input.server_takes = false;
        assert!(!a.step(&k, 7, &input, 1000));
        let mut input = touching(2.0);
        input.ours = true;
        assert!(!a.step(&k, 7, &input, 1000));
        let mut input = touching(2.0);
        input.driven = true;
        assert!(!a.step(&k, 7, &input, 1000));
        let mut input = touching(2.0);
        input.we_sit = true;
        assert!(!a.step(&k, 7, &input, 1000));
        let far = touching(10.5);
        assert!(!a.step(&k, 7, &far, 1000));
        assert!(!worth_touch(&k, &far));
        let mut not_touching = touching(2.0);
        not_touching.touching = false;
        assert!(!a.step(&k, 7, &not_touching, 1000));
        assert!(worth_touch(&k, &not_touching));
        assert!(!a.step(&k, 0, &touching(2.0), 1000));
        assert_eq!(a.asks, 0);
        assert!(a.last_ask.is_empty());
    }

    #[test]
    fn old_entries_are_forgotten() {
        let k = Params::default();
        let mut a = Asker::new();
        assert!(a.step(&k, 7, &touching(2.0), 1000));
        assert!(a.step(&k, 8, &touching(2.0), 9000));
        a.forget(11000, 10_000);
        assert_eq!(a.last_ask.len(), 1);
        assert!(a.last_ask.contains_key(&8));
    }

    #[test]
    fn ram_asks_before_the_crash() {
        let k = Params::default();
        let mut a = Asker::new();
        assert!(!a.ram(&k, 7, &driving(20.0, 0.0, 20.0), 1000));
        assert!(a.ram(&k, 7, &driving(16.0, 0.0, 20.0), 1200));
        assert!(!a.ram(&k, 7, &driving(14.0, 0.0, 20.0), 1300));
        let mut t = driving(5.0, 0.0, 20.0);
        t.touching = true;
        assert!(a.step(&k, 7, &t, 1500));
        assert!(about_to_hit(&k, &driving(16.0, 2.0, 20.0)));
        assert!(!about_to_hit(&k, &driving(16.0, 3.0, 20.0)));
        assert!(!about_to_hit(&k, &driving(-6.0, 0.0, 20.0)));
        assert!(!about_to_hit(&k, &driving(5.0, 0.0, 3.0)));
        assert!(about_to_hit(&k, &driving(28.0, 0.0, 40.0)));
        let mut up = driving(16.0, 0.0, 20.0);
        up.to[2] = 4.0;
        assert!(!about_to_hit(&k, &up));
        let mut old = driving(16.0, 0.0, 20.0);
        old.server_rams = false;
        assert!(!about_to_hit(&k, &old));
        let mut driven = driving(16.0, 0.0, 20.0);
        driven.driven = true;
        assert!(!about_to_hit(&k, &driven));
        let mut ours = driving(16.0, 0.0, 20.0);
        ours.ours = true;
        assert!(!about_to_hit(&k, &ours));
        let mut passenger = driving(16.0, 0.0, 20.0);
        passenger.we_drive = false;
        assert!(!about_to_hit(&k, &passenger));
        a.forget(20000, 10_000);
        assert!(a.last_ram.is_empty() && a.last_ask.is_empty());
        assert!(!worth_touch(&k, &In::far()));
    }
}
