use crate::crouch;
use crate::gait;
use crate::natives;
use crate::own_state::{flag_text, F_CLIMB, F_DUCK, F_FALL, F_JUMP, F_SWIM, F_VEHICLE, GAIT_MASK};
use crate::ridesync::F_VEHICLE as RIDE_F_VEHICLE;

pub const K_HEAD_MIN: f32 = 0.4;
pub const K_HEAD_MAX: f32 = 1.0;
pub const K_HEAD_RADIUS: f32 = 0.6;
pub const K_HEAD_SCAN: i32 = 200;
pub const K_PROBE_LINES: i32 = 120;
pub const K_PROBE_START_MS: u64 = 5000;
pub const K_PROBE_CHUNK: i32 = 64;
pub const K_PROBE_FLAGS: usize = 512;
pub const K_INPUT_LINES: i32 = 120;
pub const K_CROUCH_LINES: i32 = 80;
pub const K_CROUCH_LINE_MS: u64 = 200;
pub const K_DROP_STEP: f32 = 0.15;

pub const HEAD_WAYS: [&str; 4] = [
    "GET_PED_BONE_INDEX 31086",
    "GET_PED_BONE_INDEX 21030",
    "bone name joaat SKEL_Head",
    "bone name joaat skel_head",
];

pub trait Host {
    fn bone_index(&mut self, ped: u64, how: i32, name: u32) -> Option<i32>;
    fn bone_offset(&mut self, ped: u64, bone: i32) -> Option<f32>;
    fn ped_config_flag(&mut self, ped: u64, index: i32) -> Option<bool>;
    fn getting_into_vehicle(&mut self, ped: u64) -> Option<bool>;
    fn control_pressed(&mut self, action: u32) -> Option<bool>;
    fn model_of(&mut self, entity: u64) -> u64;
    fn log(&mut self, line: String);
}

pub fn find_head_bone<H: Host>(host: &mut H, p: u64, bone: &mut i32, allow_scan: bool) -> bool {
    for how in 0..4i32 {
        let name = natives::joaat_str(if how == 2 { "SKEL_Head" } else { "skel_head" });
        if let Some(b) = host.bone_index(p, how, name) {
            if b >= 0 {
                if let Some(off) = host.bone_offset(p, b) {
                    if off > K_HEAD_MIN && off < K_HEAD_MAX {
                        *bone = b;
                        host.log(format!(
                            "crouch: head bone {} ({}), {:.2} m over the ped standing",
                            b,
                            HEAD_WAYS[how as usize],
                            off
                        ));
                        return true;
                    }
                }
            }
        }
    }
    if !allow_scan {
        *bone = -1;
        return false;
    }
    let mut best = -1i32;
    let mut found = 0i32;
    let mut best_off = 0.0f32;
    for b in 0..K_HEAD_SCAN {
        if let Some(off) = host.bone_offset(p, b) {
            found += 1;
            if off > K_HEAD_MIN && off < K_HEAD_MAX && off > best_off {
                best = b;
                best_off = off;
            }
        }
    }
    *bone = best;
    if best >= 0 {
        host.log(format!(
            "crouch: head bone {} (highest of {} bone indices read), {:.2} m over the ped standing",
            best, found, best_off
        ));
    } else {
        host.log(format!(
            "crouch: no head bone ({} bone indices read, none 0.4-1.0 m over the ped): the crouch button alone tells it",
            found
        ));
    }
    best >= 0
}

#[derive(Clone, Debug)]
pub struct ProbeState {
    pub broken: bool,
    pub seen: Vec<u8>,
    pub next: i32,
    pub lines: i32,
    pub started: u64,
}

impl Default for ProbeState {
    fn default() -> Self {
        ProbeState {
            broken: false,
            seen: vec![0u8; K_PROBE_FLAGS],
            next: 0,
            lines: 0,
            started: 0,
        }
    }
}

impl ProbeState {
    pub fn step<H: Host>(
        &mut self,
        host: &mut H,
        me: u64,
        on_foot: bool,
        drop: f32,
        now: u64,
        enabled: bool,
    ) {
        if !enabled || self.broken || self.lines >= K_PROBE_LINES {
            return;
        }
        if self.started == 0 {
            self.started = now;
        }
        for _ in 0..K_PROBE_CHUNK {
            let idx = self.next as usize;
            self.next = (self.next + 1) % K_PROBE_FLAGS as i32;
            let v = match host.ped_config_flag(me, idx as i32) {
                Some(v) => v,
                None => {
                    self.broken = true;
                    host.log(
                        "crouch probe: GET_PED_CONFIG_FLAG failed (guarded): off".to_string(),
                    );
                    return;
                }
            };
            let now2: u8 = if v { 2 } else { 1 };
            if self.seen[idx] != 0
                && self.seen[idx] != now2
                && on_foot
                && now.wrapping_sub(self.started) > K_PROBE_START_MS
                && self.lines < K_PROBE_LINES
            {
                self.lines += 1;
                host.log(format!(
                    "crouch probe: config flag {} {} -> {}, head {:.2} m below standing{}",
                    idx,
                    self.seen[idx] - 1,
                    now2 - 1,
                    drop,
                    if self.lines == K_PROBE_LINES {
                        " (last probe line)"
                    } else {
                        ""
                    }
                ));
            }
            self.seen[idx] = now2;
        }
    }
}

#[derive(Clone, Debug)]
pub struct DuckConfig {
    pub crouch_probe: bool,
    pub duck_drop_m: f32,
    pub input_gait: bool,
}

impl Default for DuckConfig {
    fn default() -> Self {
        DuckConfig {
            crouch_probe: false,
            duck_drop_m: 0.28,
            input_gait: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct DuckWatch {
    pub head: crouch::Head,
    pub toggle: crouch::Toggle,
    pub probe: ProbeState,
    pub head_bone: i32,
    pub head_ped: u64,
    pub head_model: u64,
    pub head_said: bool,
    pub enter_broken: bool,
    pub last_duck: i32,
    pub lines: i32,
    pub last_drop: f32,
    pub last_line: u64,
    pub dropped_said: i32,
    pub taps: i32,
    pub sprint_held: bool,
    pub my_speed: f32,
    pub on_by_input: bool,
}

impl Default for DuckWatch {
    fn default() -> Self {
        DuckWatch {
            head: crouch::Head::default(),
            toggle: crouch::Toggle::default(),
            probe: ProbeState::default(),
            head_bone: -2,
            head_ped: 0,
            head_model: 0,
            head_said: false,
            enter_broken: false,
            last_duck: -1,
            lines: 0,
            last_drop: -1.0,
            last_line: 0,
            dropped_said: 0,
            taps: 0,
            sprint_held: false,
            my_speed: 0.0,
            on_by_input: false,
        }
    }
}

impl DuckWatch {
    pub fn step<H: Host>(
        &mut self,
        host: &mut H,
        me: u64,
        mut f: u8,
        now: u64,
        cfg: &DuckConfig,
    ) -> u8 {
        let model = host.model_of(me);
        if me != self.head_ped || model != self.head_model {
            if self.head_ped != 0 {
                self.taps = 0;
            }
            self.head_ped = me;
            self.head_model = model;
            self.head_bone = -2;
            self.head.reset();
            self.toggle = crouch::Toggle::default();
            self.head_said = false;
            self.on_by_input = false;
        }
        let mut on_foot = f & (F_VEHICLE | F_JUMP | F_FALL | F_CLIMB | F_SWIM) == 0;
        let mut getting_in = false;
        if on_foot && !self.enter_broken {
            match host.getting_into_vehicle(me) {
                Some(v) => getting_in = v,
                None => {
                    self.enter_broken = true;
                    host.log(
                        "crouch: IS_PED_GETTING_INTO_A_VEHICLE failed (guarded): getting in counts as on foot"
                            .to_string(),
                    );
                }
            }
        }
        if getting_in {
            on_foot = false;
        }
        let mut off = 0.0f32;
        if self.head_bone == -2 && on_foot && (f & GAIT_MASK) == 0 && !self.on_by_input {
            let mut bone = self.head_bone;
            find_head_bone(host, me, &mut bone, true);
            self.head_bone = bone;
        }
        let have_head = if self.head_bone >= 0 {
            match host.bone_offset(me, self.head_bone) {
                Some(v) => {
                    off = v;
                    true
                }
                None => false,
            }
        } else {
            false
        };
        if !have_head && !self.head_said && self.head_bone != -2 {
            self.head_said = true;
            host.log("crouch: no head to read: the crouch button alone tells it".to_string());
        }
        let head_duck = have_head && self.head.step(off, on_foot, now, cfg.duck_drop_m);
        let drop = if have_head && self.head.have {
            self.head.stand - off
        } else {
            0.0
        };
        self.probe.step(host, me, on_foot, drop, now, cfg.crouch_probe);
        {
            let taps = self.taps;
            self.taps = 0;
            let mut by = false;
            let count = if taps != 0 { taps } else { 1 };
            for i in 0..count {
                by = self.toggle.step(
                    i < taps,
                    on_foot,
                    self.sprint_held,
                    self.my_speed,
                    now,
                    have_head && self.head.have && (self.head.upright || head_duck),
                    head_duck,
                );
            }
            self.on_by_input = by;
            if on_foot && by {
                f |= F_DUCK;
            }
            if self.toggle.dropped != self.dropped_said {
                self.dropped_said = self.toggle.dropped;
                host.log(format!(
                    "crouch: the crouch button said crouched but the head stayed up {} ms: taken as up ({} so far)",
                    crouch::K_HEAD_CHECK_MS,
                    self.toggle.dropped
                ));
            }
        }
        let duck = f & F_DUCK != 0;
        let changed = (duck as i32) != self.last_duck
            || (on_foot && (drop - self.last_drop).abs() > K_DROP_STEP);
        if changed && self.lines < K_CROUCH_LINES && now.wrapping_sub(self.last_line) >= K_CROUCH_LINE_MS {
            self.lines += 1;
            self.last_line = now;
            host.log(format!(
                "crouch: {}, head {:.2} m over the ped ({:.2} m below standing {:.2}), {}{}",
                if duck { "CROUCHED" } else { "up" },
                off,
                drop,
                self.head.stand,
                flag_text(f),
                if self.lines == K_CROUCH_LINES {
                    " (last crouch line)"
                } else {
                    ""
                }
            ));
            self.last_duck = duck as i32;
            self.last_drop = drop;
        }
        f
    }
}

#[derive(Clone, Debug)]
pub struct InputGait {
    pub broken: bool,
    pub lines: i32,
    pub last: i32,
}

impl Default for InputGait {
    fn default() -> Self {
        InputGait {
            broken: false,
            lines: 0,
            last: -1,
        }
    }
}

impl InputGait {
    pub fn step<H: Host>(
        &mut self,
        host: &mut H,
        f: u8,
        speed: f32,
        _now: u64,
        input_gait_enabled: bool,
    ) -> u8 {
        let k_sprint = natives::joaat_str("INPUT_SPRINT");
        let k_jump = natives::joaat_str("INPUT_JUMP");
        let k_duck = natives::joaat_str("INPUT_DUCK");
        let mut sprint = false;
        let mut jump = false;
        let mut duck = false;
        if !self.broken {
            let mut failed = false;
            match host.control_pressed(k_sprint) {
                Some(v) => sprint = v,
                None => failed = true,
            }
            if !failed {
                match host.control_pressed(k_jump) {
                    Some(v) => jump = v,
                    None => failed = true,
                }
            }
            if !failed {
                match host.control_pressed(k_duck) {
                    Some(v) => duck = v,
                    None => failed = true,
                }
            }
            if failed {
                self.broken = true;
                host.log(
                    "input: IS_CONTROL_PRESSED failed (guarded): the buttons are not read".to_string(),
                );
            }
        }
        let bits = (sprint as i32) | ((jump as i32) << 1) | ((duck as i32) << 2);
        if bits != self.last && self.lines < K_INPUT_LINES {
            self.lines += 1;
            host.log(format!(
                "input: sprint {} jump {} duck {}, at {:.1} m/s, the game says {}{}",
                sprint as i32,
                jump as i32,
                duck as i32,
                speed,
                flag_text(f),
                if self.lines == K_INPUT_LINES {
                    " (last input line)"
                } else {
                    ""
                }
            ));
        }
        self.last = bits;
        if f & (RIDE_F_VEHICLE | F_SWIM | F_CLIMB | F_FALL) != 0 {
            return f;
        }
        let g = gait::from_input(f & GAIT_MASK, speed, sprint, input_gait_enabled);
        (f & !GAIT_MASK) | g
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    struct Mock {
        bones: BTreeMap<i32, Option<i32>>,
        offsets: BTreeMap<i32, f32>,
        flags: BTreeMap<i32, bool>,
        fail_flag: Option<i32>,
        get_in: Option<bool>,
        get_fail: bool,
        controls: BTreeSet<u32>,
        fail_action: Option<u32>,
        model: u64,
        bone_calls: Vec<(i32, u32)>,
        offset_calls: i32,
        flag_calls: Vec<i32>,
        get_calls: i32,
        control_calls: Vec<u32>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                bones: BTreeMap::new(),
                offsets: BTreeMap::new(),
                flags: BTreeMap::new(),
                fail_flag: None,
                get_in: Some(false),
                get_fail: false,
                controls: BTreeSet::new(),
                fail_action: None,
                model: 0,
                bone_calls: Vec::new(),
                offset_calls: 0,
                flag_calls: Vec::new(),
                get_calls: 0,
                control_calls: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn bone_index(&mut self, _ped: u64, how: i32, name: u32) -> Option<i32> {
            self.bone_calls.push((how, name));
            self.bones.get(&how).copied().flatten()
        }
        fn bone_offset(&mut self, _ped: u64, bone: i32) -> Option<f32> {
            self.offset_calls += 1;
            self.offsets.get(&bone).copied()
        }
        fn ped_config_flag(&mut self, _ped: u64, index: i32) -> Option<bool> {
            self.flag_calls.push(index);
            if self.fail_flag == Some(index) {
                return None;
            }
            Some(self.flags.get(&index).copied().unwrap_or(false))
        }
        fn getting_into_vehicle(&mut self, _ped: u64) -> Option<bool> {
            self.get_calls += 1;
            if self.get_fail {
                return None;
            }
            self.get_in
        }
        fn control_pressed(&mut self, action: u32) -> Option<bool> {
            self.control_calls.push(action);
            if self.fail_action == Some(action) {
                return None;
            }
            Some(self.controls.contains(&action))
        }
        fn model_of(&mut self, _entity: u64) -> u64 {
            self.model
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    #[test]
    fn find_head_bone_tries_each_tag_and_name_in_order() {
        let mut h = Mock::new();
        h.bones.insert(0, Some(5));
        h.offsets.insert(5, 0.75);
        let mut bone = -2;
        assert!(find_head_bone(&mut h, 7, &mut bone, false));
        assert_eq!(bone, 5);
        assert_eq!(h.bone_calls, vec![(0, natives::joaat_str("skel_head"))]);
        assert_eq!(
            h.logs,
            vec!["crouch: head bone 5 (GET_PED_BONE_INDEX 31086), 0.75 m over the ped standing"]
        );

        let mut h2 = Mock::new();
        h2.bones.insert(0, None);
        h2.bones.insert(1, Some(9));
        h2.offsets.insert(9, 0.61);
        let mut bone2 = -2;
        assert!(find_head_bone(&mut h2, 7, &mut bone2, false));
        assert_eq!(bone2, 9);
        assert_eq!(h2.bone_calls.len(), 2);
        assert_eq!(h2.bone_calls[0].0, 0);
        assert_eq!(h2.bone_calls[1].0, 1);
        assert_eq!(
            h2.logs,
            vec!["crouch: head bone 9 (GET_PED_BONE_INDEX 21030), 0.61 m over the ped standing"]
        );

        let mut h3 = Mock::new();
        h3.bones.insert(0, Some(1));
        h3.offsets.insert(1, 0.1);
        h3.bones.insert(1, Some(2));
        h3.offsets.insert(2, 1.5);
        h3.bones.insert(2, Some(12));
        h3.offsets.insert(12, 0.8);
        let mut bone3 = -2;
        assert!(find_head_bone(&mut h3, 7, &mut bone3, false));
        assert_eq!(bone3, 12);
        assert_eq!(h3.bone_calls.len(), 3);
        assert_eq!(h3.bone_calls[1].1, natives::joaat_str("skel_head"));
        assert_eq!(h3.bone_calls[2].1, natives::joaat_str("SKEL_Head"));
        assert_eq!(
            h3.logs,
            vec!["crouch: head bone 12 (bone name joaat SKEL_Head), 0.80 m over the ped standing"]
        );

        let mut h4 = Mock::new();
        h4.bones.insert(3, Some(14));
        h4.offsets.insert(14, 0.77);
        let mut bone4 = -2;
        assert!(find_head_bone(&mut h4, 7, &mut bone4, false));
        assert_eq!(bone4, 14);
        assert_eq!(h4.bone_calls.len(), 4);
        assert_eq!(h4.bone_calls[3].0, 3);
        assert_eq!(h4.bone_calls[3].1, natives::joaat_str("skel_head"));
        assert_eq!(
            h4.logs,
            vec!["crouch: head bone 14 (bone name joaat skel_head), 0.77 m over the ped standing"]
        );
    }

    #[test]
    fn find_head_bone_scans_every_index_for_the_highest_in_range() {
        let mut h = Mock::new();
        h.bones.insert(0, Some(300));
        h.bones.insert(1, Some(301));
        h.bones.insert(2, Some(302));
        h.bones.insert(3, Some(303));
        h.offsets.insert(10, 0.5);
        h.offsets.insert(20, 0.9);
        h.offsets.insert(30, 1.2);
        h.offsets.insert(40, 0.7);
        h.offsets.insert(50, 0.4);
        let mut bone = -2;
        assert!(find_head_bone(&mut h, 7, &mut bone, true));
        assert_eq!(bone, 20);
        assert_eq!(h.offset_calls, 4 + 200);
        assert_eq!(
            h.logs,
            vec!["crouch: head bone 20 (highest of 5 bone indices read), 0.90 m over the ped standing"]
        );

        let mut h2 = Mock::new();
        h2.offsets.insert(7, 0.3);
        let mut bone2 = -2;
        assert!(!find_head_bone(&mut h2, 7, &mut bone2, true));
        assert_eq!(bone2, -1);
        assert_eq!(
            h2.logs,
            vec!["crouch: no head bone (1 bone indices read, none 0.4-1.0 m over the ped): the crouch button alone tells it"]
        );

        let mut h3 = Mock::new();
        h3.bones.insert(0, Some(2));
        h3.offsets.insert(1, 0.5);
        let mut bone3 = 44;
        assert!(!find_head_bone(&mut h3, 7, &mut bone3, false));
        assert_eq!(bone3, -1);
        assert!(h3.logs.is_empty());
    }

    #[test]
    fn probe_reads_64_flags_a_frame_and_logs_changes_after_five_seconds_on_foot() {
        let mut h = Mock::new();
        let mut p = ProbeState::default();
        p.step(&mut h, 7, true, 0.0, 1000, false);
        assert_eq!(h.flag_calls.len(), 0);
        assert_eq!(p.started, 0);

        p.step(&mut h, 7, true, 0.5, 1000, true);
        assert_eq!(h.flag_calls.len(), 64);
        assert_eq!(p.next, 64);
        assert_eq!(p.started, 1000);
        assert!(h.logs.is_empty());
        assert_eq!(p.seen[0], 1);

        for i in 0..7 {
            p.step(&mut h, 7, true, 0.5, 2000 + i, true);
        }
        assert_eq!(p.next, 0);
        assert_eq!(h.flag_calls.len(), 64 * 8);

        h.flags.insert(0, true);
        p.step(&mut h, 7, true, 0.25, 7000, true);
        assert_eq!(
            h.logs,
            vec!["crouch probe: config flag 0 0 -> 1, head 0.25 m below standing"]
        );
        assert_eq!(p.lines, 1);

        h.logs.clear();
        p.step(&mut h, 7, false, 0.25, 60000, true);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn probe_broken_flag_and_line_cap() {
        let mut h = Mock::new();
        h.fail_flag = Some(5);
        let mut p = ProbeState::default();
        p.step(&mut h, 7, true, 0.0, 1000, true);
        assert!(p.broken);
        assert_eq!(h.flag_calls.len(), 6);
        assert_eq!(
            h.logs,
            vec!["crouch probe: GET_PED_CONFIG_FLAG failed (guarded): off"]
        );
        let reads = h.flag_calls.len();
        p.step(&mut h, 7, true, 0.0, 2000, true);
        assert_eq!(h.flag_calls.len(), reads);

        let mut h2 = Mock::new();
        let mut p2 = ProbeState {
            lines: 119,
            started: 1,
            seen: vec![1u8; K_PROBE_FLAGS],
            ..ProbeState::default()
        };
        h2.flags.insert(0, true);
        p2.step(&mut h2, 7, true, 0.2, 10000, true);
        assert_eq!(p2.lines, 120);
        assert_eq!(
            h2.logs,
            vec!["crouch probe: config flag 0 0 -> 1, head 0.20 m below standing (last probe line)"]
        );
        let reads2 = h2.flag_calls.len();
        p2.next = 1;
        p2.seen[1] = 2;
        h2.flags.insert(1, false);
        p2.step(&mut h2, 7, true, 0.2, 10001, true);
        assert_eq!(h2.flag_calls.len(), reads2);
        assert_eq!(h2.logs.len(), 1);
    }

    #[test]
    fn duck_watch_no_head_path_taps_and_ped_change_reset() {
        let mut h = Mock::new();
        let mut w = DuckWatch::default();
        let cfg = DuckConfig::default();
        let f = w.step(&mut h, 7, 0, 1000, &cfg);
        assert_eq!(f, 0);
        assert_eq!(w.head_bone, -1);
        assert!(w.head_said);
        assert_eq!(
            h.logs,
            vec![
                "crouch: no head bone (0 bone indices read, none 0.4-1.0 m over the ped): the crouch button alone tells it",
                "crouch: no head to read: the crouch button alone tells it",
                "crouch: up, head 0.00 m over the ped (0.00 m below standing 0.00), still"
            ]
        );
        assert_eq!(w.last_duck, 0);

        h.logs.clear();
        let f2 = w.step(&mut h, 7, 0, 1100, &cfg);
        assert_eq!(f2, 0);
        assert!(h.logs.is_empty());

        w.taps += 1;
        let f3 = w.step(&mut h, 7, 0, 1300, &cfg);
        assert_eq!(f3, F_DUCK);
        assert!(w.on_by_input);
        assert_eq!(w.taps, 0);
        assert_eq!(w.toggle.taps, 1);
        assert_eq!(
            h.logs,
            vec!["crouch: CROUCHED, head 0.00 m over the ped (0.00 m below standing 0.00), still+crouch"]
        );
        assert_eq!(w.last_duck, 1);

        h.logs.clear();
        w.taps = 3;
        let f4 = w.step(&mut h, 8, 0, 1500, &cfg);
        assert_eq!(f4, 0);
        assert_eq!(w.taps, 0);
        assert_eq!(w.head_ped, 8);
        assert_eq!(w.head_bone, -1);
        assert!(!w.on_by_input);
        assert!(!w.toggle.on);
        assert_eq!(w.toggle.taps, 0);
        assert_eq!(
            h.logs,
            vec![
                "crouch: no head bone (0 bone indices read, none 0.4-1.0 m over the ped): the crouch button alone tells it",
                "crouch: no head to read: the crouch button alone tells it",
                "crouch: up, head 0.00 m over the ped (0.00 m below standing 0.00), still"
            ]
        );
    }

    #[test]
    fn duck_watch_vehicle_and_getting_in_gates() {
        let mut h = Mock::new();
        let cfg = DuckConfig::default();
        let mut w = DuckWatch {
            head_ped: 7,
            head_model: 0,
            head_bone: -1,
            head_said: true,
            last_duck: 0,
            last_line: 1000,
            ..DuckWatch::default()
        };
        h.get_fail = true;
        w.taps = 1;
        let f = w.step(&mut h, 7, 0, 2000, &cfg);
        assert_eq!(f, F_DUCK);
        assert!(w.enter_broken);
        assert_eq!(h.get_calls, 1);
        assert_eq!(
            h.logs,
            vec![
                "crouch: IS_PED_GETTING_INTO_A_VEHICLE failed (guarded): getting in counts as on foot",
                "crouch: CROUCHED, head 0.00 m over the ped (0.00 m below standing 0.00), still+crouch"
            ]
        );
        h.logs.clear();
        w.step(&mut h, 7, 0, 2500, &cfg);
        assert_eq!(h.get_calls, 1);

        let mut h2 = Mock::new();
        h2.get_in = Some(true);
        let mut w2 = DuckWatch {
            head_ped: 7,
            head_model: 0,
            head_bone: -1,
            head_said: true,
            last_duck: 0,
            last_line: 1000,
            ..DuckWatch::default()
        };
        w2.taps = 1;
        let f2 = w2.step(&mut h2, 7, 0, 2000, &cfg);
        assert_eq!(f2, 0);
        assert_eq!(h2.get_calls, 1);
        assert!(!w2.toggle.on);

        let mut h3 = Mock::new();
        let mut w3 = DuckWatch {
            head_ped: 7,
            head_model: 0,
            head_bone: -1,
            head_said: true,
            last_duck: 0,
            last_line: 1000,
            ..DuckWatch::default()
        };
        w3.taps = 1;
        let f3 = w3.step(&mut h3, 7, F_VEHICLE, 2000, &cfg);
        assert_eq!(f3, F_VEHICLE);
        assert_eq!(h3.get_calls, 0);
        assert!(!w3.toggle.on);
        assert!(h3.logs.is_empty());
    }

    #[test]
    fn duck_watch_head_drop_confirms_crouch() {
        let mut h = Mock::new();
        h.bones.insert(0, Some(5));
        h.offsets.insert(5, 0.95);
        let cfg = DuckConfig::default();
        let mut w = DuckWatch::default();
        let f = w.step(&mut h, 7, 0, 1000, &cfg);
        assert_eq!(f, 0);
        assert_eq!(w.head_bone, 5);
        assert!(w.head.have);
        assert!(w.head.upright);
        assert_eq!(
            h.logs,
            vec![
                "crouch: head bone 5 (GET_PED_BONE_INDEX 31086), 0.95 m over the ped standing",
                "crouch: up, head 0.95 m over the ped (0.00 m below standing 0.95), still"
            ]
        );

        h.logs.clear();
        h.offsets.insert(5, 0.55);
        let f2 = w.step(&mut h, 7, 0, 1200, &cfg);
        assert_eq!(f2, 0);
        assert!(!w.head.on);
        assert_eq!(
            h.logs,
            vec!["crouch: up, head 0.55 m over the ped (0.40 m below standing 0.95), still"]
        );

        h.logs.clear();
        let f3 = w.step(&mut h, 7, 0, 1400, &cfg);
        assert_eq!(f3, F_DUCK);
        assert!(w.head.on);
        assert!(w.on_by_input);
        assert_eq!(
            h.logs,
            vec!["crouch: CROUCHED, head 0.55 m over the ped (0.40 m below standing 0.95), still+crouch"]
        );
    }

    #[test]
    fn duck_watch_toggle_dropped_logs_and_eighty_line_cap() {
        let mut h = Mock::new();
        h.bones.insert(0, Some(5));
        h.offsets.insert(5, 0.95);
        let cfg = DuckConfig::default();
        let mut w = DuckWatch::default();
        w.step(&mut h, 7, 0, 1000, &cfg);
        h.logs.clear();
        w.taps = 1;
        let f = w.step(&mut h, 7, 0, 1200, &cfg);
        assert_eq!(f, F_DUCK);
        assert!(w.toggle.on);
        assert_eq!(
            h.logs,
            vec!["crouch: CROUCHED, head 0.95 m over the ped (0.00 m below standing 0.95), still+crouch"]
        );

        h.logs.clear();
        let f2 = w.step(&mut h, 7, 0, 2100, &cfg);
        assert_eq!(f2, 0);
        assert!(!w.toggle.on);
        assert_eq!(w.toggle.dropped, 1);
        assert_eq!(
            h.logs,
            vec![
                "crouch: the crouch button said crouched but the head stayed up 900 ms: taken as up (1 so far)",
                "crouch: up, head 0.95 m over the ped (0.00 m below standing 0.95), still"
            ]
        );

        let mut h2 = Mock::new();
        let mut w2 = DuckWatch {
            head_ped: 7,
            head_model: 0,
            head_bone: -1,
            head_said: true,
            last_duck: -1,
            last_line: 0,
            lines: 79,
            ..DuckWatch::default()
        };
        let f3 = w2.step(&mut h2, 7, 0, 1000, &cfg);
        assert_eq!(f3, 0);
        assert_eq!(w2.lines, 80);
        assert_eq!(
            h2.logs,
            vec!["crouch: up, head 0.00 m over the ped (0.00 m below standing 0.00), still (last crouch line)"]
        );
        h2.logs.clear();
        w2.taps = 1;
        let f4 = w2.step(&mut h2, 7, 0, 1500, &cfg);
        assert_eq!(f4, F_DUCK);
        assert!(h2.logs.is_empty());
    }

    #[test]
    fn input_gait_logs_changes_and_raises_gait_from_buttons() {
        let mut h = Mock::new();
        let mut g = InputGait::default();
        let f = g.step(&mut h, 0, 0.0, 1000, true);
        assert_eq!(f, 0);
        assert_eq!(
            h.logs,
            vec!["input: sprint 0 jump 0 duck 0, at 0.0 m/s, the game says still"]
        );
        assert_eq!(
            h.control_calls,
            vec![
                natives::joaat_str("INPUT_SPRINT"),
                natives::joaat_str("INPUT_JUMP"),
                natives::joaat_str("INPUT_DUCK")
            ]
        );
        h.logs.clear();
        g.step(&mut h, 0, 0.0, 1100, true);
        assert!(h.logs.is_empty());

        h.controls.insert(natives::joaat_str("INPUT_SPRINT"));
        let f2 = g.step(&mut h, 0, 3.5, 1200, true);
        assert_eq!(f2, gait::SPRINT);
        assert_eq!(
            h.logs,
            vec!["input: sprint 1 jump 0 duck 0, at 3.5 m/s, the game says still"]
        );

        h.logs.clear();
        let f3 = g.step(&mut h, F_VEHICLE | F_FALL, 3.5, 1300, true);
        assert_eq!(f3, F_VEHICLE | F_FALL);
        assert!(h.logs.is_empty());
        assert_eq!(g.last, 1);
    }

    #[test]
    fn input_gait_broken_control_and_line_cap() {
        let mut h = Mock::new();
        h.fail_action = Some(natives::joaat_str("INPUT_JUMP"));
        let mut g = InputGait::default();
        let f = g.step(&mut h, 0, 1.0, 1000, true);
        assert_eq!(f, 0);
        assert!(g.broken);
        assert_eq!(
            h.control_calls,
            vec![
                natives::joaat_str("INPUT_SPRINT"),
                natives::joaat_str("INPUT_JUMP")
            ]
        );
        assert_eq!(
            h.logs,
            vec![
                "input: IS_CONTROL_PRESSED failed (guarded): the buttons are not read",
                "input: sprint 0 jump 0 duck 0, at 1.0 m/s, the game says still"
            ]
        );
        h.logs.clear();
        let calls = h.control_calls.len();
        g.step(&mut h, 2, 3.5, 2000, true);
        assert_eq!(h.control_calls.len(), calls);
        assert!(h.logs.is_empty());
        assert_eq!(g.last, 0);

        let mut h2 = Mock::new();
        h2.controls.insert(natives::joaat_str("INPUT_SPRINT"));
        let mut g2 = InputGait {
            lines: 119,
            last: 0,
            ..InputGait::default()
        };
        let f2 = g2.step(&mut h2, 1, 0.0, 1000, true);
        assert_eq!(f2, 1);
        assert_eq!(g2.lines, 120);
        assert_eq!(
            h2.logs,
            vec!["input: sprint 1 jump 0 duck 0, at 0.0 m/s, the game says walk (last input line)"]
        );
        h2.logs.clear();
        h2.controls.insert(natives::joaat_str("INPUT_DUCK"));
        g2.step(&mut h2, 1, 0.0, 1100, true);
        assert!(h2.logs.is_empty());
        assert_eq!(g2.last, 5);
    }
}
