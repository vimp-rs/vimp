pub const K_TASKS: usize = 600;
pub const K_PER_FRAME: usize = 150;
pub const K_EVERY_MS: u64 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flag {
    pub name: &'static str,
    pub native: &'static str,
    pub hash: u64,
    pub args: u8,
}

pub const K_FLAGS: [Flag; 12] = [
    Flag { name: "melee", native: "IS_PED_IN_MELEE_COMBAT", hash: 0xE152_AEA6_B1DF_64D3, args: 1 },
    Flag { name: "behaviour", native: "_IS_PED_RUNNING_BEHAVIOUR", hash: 0x72CA_8A3B_6BEC_D283, args: 1 },
    Flag { name: "ragdoll", native: "IS_PED_RAGDOLL", hash: 0xA7E3_A4AA_B81B_1688, args: 1 },
    Flag { name: "stunned", native: "IS_PED_BEING_STUNNED", hash: 0x4BEC_7117_B045_331C, args: 2 },
    Flag { name: "jumping", native: "IS_PED_JUMPING", hash: 0xFF5F_4068_3125_43A6, args: 1 },
    Flag { name: "climbing", native: "IS_PED_CLIMBING", hash: 0xB740_19DC_AC17_34B0, args: 1 },
    Flag { name: "diving", native: "IS_PED_DIVING", hash: 0x9010_64EE_AAD8_47DB, args: 1 },
    Flag { name: "shooting", native: "IS_PED_SHOOTING", hash: 0x32F8_0E5E_CB9E_97D7, args: 1 },
    Flag { name: "reloading", native: "IS_PED_RELOADING", hash: 0x739B_A6AE_DB4E_FF39, args: 1 },
    Flag { name: "getting_in", native: "IS_PED_GETTING_INTO_A_VEHICLE", hash: 0xA8DD_B871_44F9_D4D4, args: 1 },
    Flag { name: "ped_effect", native: "_IS_PED_EFFECT_ACTIVE", hash: 0x4A3A_1814_99B7_9EF6, args: 1 },
    Flag { name: "action_mode", native: "IS_PED_USING_ACTION_MODE", hash: 0x2F7A_08BA_FF18_CB97, args: 1 },
];
pub const K_FLAG_COUNT: usize = K_FLAGS.len();
pub const K_OFF_WEAPON: usize = K_FLAG_COUNT;
pub const K_OFF_TARGET: usize = K_FLAG_COUNT + 1;
pub const K_OFF_IN_CAR: usize = K_FLAG_COUNT + 2;
pub const K_OFF_COUNT: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Who {
    pub label: String,
    pub id: u16,
    pub on: Vec<bool>,
    pub now: Vec<bool>,
    pub have: bool,
    pub broken: bool,
    pub task_changes: i32,
    pub state_changes: i32,
    pub fields: Vec<(String, String)>,
}

impl Who {
    pub fn new(label: &str, id: u16) -> Self {
        Who {
            label: label.to_string(),
            id,
            on: vec![false; K_TASKS],
            now: vec![false; K_TASKS],
            have: false,
            broken: false,
            task_changes: 0,
            state_changes: 0,
            fields: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StartOut {
    pub logs: Vec<String>,
    pub chat_note: Option<String>,
}

pub trait Probe {
    fn me_valid(&mut self) -> bool;
    fn remote_exists(&mut self, id: u16) -> bool;
    fn flag(&mut self, who: Option<u16>, k: usize) -> Option<i32>;
    fn in_car(&mut self, who: Option<u16>) -> Option<bool>;
    fn weapon(&mut self, who: Option<u16>) -> Option<u32>;
    fn melee_target(&mut self, who: Option<u16>) -> Option<bool>;
    fn task_active(&mut self, who: Option<u16>, index: usize) -> Option<bool>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    pub until: u64,
    pub began: u64,
    pub sweep_at: u64,
    pub state_at: u64,
    pub next: usize,
    pub sweeps: i32,
    pub seconds: i32,
    pub chat: bool,
    pub me: Who,
    pub rem: Who,
    pub has_rem: bool,
    pub off: [bool; K_OFF_COUNT],
}

impl Default for State {
    fn default() -> Self {
        State {
            until: 0,
            began: 0,
            sweep_at: 0,
            state_at: 0,
            next: K_TASKS,
            sweeps: 0,
            seconds: 30,
            chat: true,
            me: Who::new("me", 0),
            rem: Who::new("", 0),
            has_rem: false,
            off: [false; K_OFF_COUNT],
        }
    }
}

pub fn since(now: u64, began: u64) -> f64 {
    now.wrapping_sub(began) as f64 / 1000.0
}

fn failed(off: &mut [bool; K_OFF_COUNT], k: usize, native: &str, logs: &mut Vec<String>) {
    if off[k] {
        return;
    }
    off[k] = true;
    logs.push(format!("tasks: {} failed; not read again", native));
}

pub fn read_state<H: Probe>(
    w: &mut Who,
    off: &mut [bool; K_OFF_COUNT],
    host: &mut H,
    now: u64,
    began: u64,
    who: Option<u16>,
    logs: &mut Vec<String>,
) {
    let mut f: Vec<(String, String)> = Vec::new();
    for (k, flag) in K_FLAGS.iter().enumerate() {
        if off[k] {
            continue;
        }
        match host.flag(who, k) {
            None => failed(off, k, flag.native, logs),
            Some(v) => f.push((
                flag.name.to_string(),
                if v != 0 { "1".to_string() } else { "0".to_string() },
            )),
        }
    }
    if !off[K_OFF_IN_CAR] {
        match host.in_car(who) {
            Some(v) => f.push((
                "in_car".to_string(),
                if v { "1".to_string() } else { "0".to_string() },
            )),
            None => failed(off, K_OFF_IN_CAR, "IS_PED_IN_ANY_VEHICLE", logs),
        }
    }
    if !off[K_OFF_WEAPON] {
        match host.weapon(who) {
            Some(h) => f.push(("weapon".to_string(), format!("0x{:08X}", h))),
            None => f.push(("weapon".to_string(), "unreadable".to_string())),
        }
    }
    if !off[K_OFF_TARGET] {
        match host.melee_target(who) {
            Some(t) => f.push((
                "melee_target".to_string(),
                if t { "1".to_string() } else { "0".to_string() },
            )),
            None => failed(off, K_OFF_TARGET, "GET_MELEE_TARGET_FOR_PED", logs),
        }
    }
    if w.fields.is_empty() {
        let all = f
            .iter()
            .map(|(n, v)| format!("{} {}", n, v))
            .collect::<Vec<_>>()
            .join(", ");
        logs.push(format!(
            "tasks: +{:.3} s {} state at start: {}",
            since(now, began),
            w.label,
            all
        ));
    } else {
        let mut diff = String::new();
        for (n, v) in &f {
            for (n0, v0) in &w.fields {
                if n0 == n && v0 != v {
                    if !diff.is_empty() {
                        diff.push_str(", ");
                    }
                    diff.push_str(&format!("{} {}->{}", n, v0, v));
                }
            }
        }
        if !diff.is_empty() {
            w.state_changes += 1;
            logs.push(format!(
                "tasks: +{:.3} s {} state: {}",
                since(now, began),
                w.label,
                diff
            ));
        }
    }
    w.fields = f;
}

pub fn sweep_part<H: Probe>(
    w: &mut Who,
    host: &mut H,
    who: Option<u16>,
    from: usize,
    to: usize,
    logs: &mut Vec<String>,
) {
    if w.broken {
        return;
    }
    for i in from..to {
        match host.task_active(who, i) {
            None => {
                w.broken = true;
                logs.push(format!(
                    "tasks: GET_IS_TASK_ACTIVE({}, {}) failed; {}'s tasks no longer read",
                    w.label, i, w.label
                ));
                return;
            }
            Some(v) => w.now[i] = v,
        }
    }
}

pub fn sweep_done(w: &mut Who, now: u64, began: u64, logs: &mut Vec<String>) {
    if w.broken {
        return;
    }
    let mut s = String::new();
    if !w.have {
        for i in 0..K_TASKS {
            if w.now[i] {
                s.push_str(&format!(" {}", i));
            }
        }
        logs.push(format!(
            "tasks: +{:.3} s {} at start:{}",
            since(now, began),
            w.label,
            if s.is_empty() {
                " (none)".to_string()
            } else {
                s
            }
        ));
    } else {
        for i in 0..K_TASKS {
            if w.now[i] && !w.on[i] {
                s.push_str(&format!(" +{}", i));
            }
        }
        for i in 0..K_TASKS {
            if !w.now[i] && w.on[i] {
                s.push_str(&format!(" -{}", i));
            }
        }
        if !s.is_empty() {
            w.task_changes += 1;
            logs.push(format!(
                "tasks: +{:.3} s {}{}",
                since(now, began),
                w.label,
                s
            ));
        }
    }
    w.on.copy_from_slice(&w.now);
    w.have = true;
}

pub fn parse_command(line: &str) -> Option<i32> {
    let l = line.strip_prefix('/').unwrap_or(line);
    if l != "tasks" && !l.starts_with("tasks ") {
        return None;
    }
    let mut s = if l.len() > 6 {
        atoi_prefix(&l[6..])
    } else {
        30
    };
    if !(5..=300).contains(&s) {
        s = 30;
    }
    Some(s)
}

fn atoi_prefix(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    let mut sign = 1i64;
    if i < b.len() {
        if b[i] == b'-' {
            sign = -1;
            i += 1;
        } else if b[i] == b'+' {
            i += 1;
        }
    }
    let mut n = 0i64;
    while i < b.len() && b[i].is_ascii_digit() {
        n = (n * 10 + i64::from(b[i] - b'0')).min(i64::from(i32::MAX) + 1);
        i += 1;
    }
    let v = sign * n;
    v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

impl State {
    pub fn start_with(
        &mut self,
        now: u64,
        s: i32,
        why: &str,
        chat: bool,
        me_valid: bool,
        nearest: Option<(u16, String, f32)>,
    ) -> StartOut {
        let mut out = StartOut::default();
        if !me_valid {
            out.logs
                .push("tasks: PLAYER_PED_ID invalid: nothing done".to_string());
            if chat {
                out.chat_note = Some("no ped of ours yet: nothing done".to_string());
            }
            return out;
        }
        if !chat {
            out.logs.push(format!("tasks: started by {}", why));
        }
        self.me = Who::new("me", 0);
        self.rem = Who::new("", 0);
        self.off = [false; K_OFF_COUNT];
        self.seconds = s;
        self.chat = chat;
        self.began = now;
        self.until = now.wrapping_add((s as u64).wrapping_mul(1000));
        self.sweep_at = now;
        self.state_at = now;
        self.next = K_TASKS;
        self.sweeps = 0;
        self.has_rem = false;
        match nearest {
            Some((id, name, dist)) => {
                self.rem = Who::new(&format!("remote #{}", id), id);
                self.has_rem = true;
                out.logs.push(format!(
                    "tasks: start, {} s; remote #{} ({}) at {:.1} m",
                    s, id, name, dist
                ));
            }
            None => {
                out.logs
                    .push(format!("tasks: start, {} s; no remote player near, only ours", s));
            }
        }
        if chat {
            out.chat_note = Some(format!(
                "{} s: punch, kick, get in and out of a car (log: tasks)",
                s
            ));
        }
        out
    }

    pub fn finish(&mut self, now: u64) -> (String, Option<String>) {
        let rem = if self.has_rem {
            format!(
                "{} {} and {}",
                self.rem.label, self.rem.task_changes, self.rem.state_changes
            )
        } else {
            "no remote".to_string()
        };
        let line = format!(
            "tasks: end after {:.0} s: {} sweeps; me {} task changes, {} state changes; {}",
            since(now, self.began),
            self.sweeps,
            self.me.task_changes,
            self.me.state_changes,
            rem
        );
        let note = if self.chat {
            Some("done (log: tasks)".to_string())
        } else {
            None
        };
        self.until = 0;
        (line, note)
    }

    pub fn step<H: Probe>(&mut self, now: u64, host: &mut H) -> (Vec<String>, Option<String>) {
        let mut logs = Vec::new();
        if self.until == 0 {
            return (logs, None);
        }
        if now >= self.until || !host.me_valid() {
            let (line, note) = self.finish(now);
            logs.push(line);
            return (logs, note);
        }
        if self.has_rem && !host.remote_exists(self.rem.id) {
            logs.push(format!(
                "tasks: +{:.3} s {} is gone; only ours from here",
                since(now, self.began),
                self.rem.label
            ));
            self.has_rem = false;
        }
        if now >= self.state_at {
            self.state_at = now.wrapping_add(K_EVERY_MS);
            read_state(
                &mut self.me,
                &mut self.off,
                host,
                now,
                self.began,
                None,
                &mut logs,
            );
            if self.has_rem {
                let id = self.rem.id;
                read_state(
                    &mut self.rem,
                    &mut self.off,
                    host,
                    now,
                    self.began,
                    Some(id),
                    &mut logs,
                );
            }
        }
        if self.next >= K_TASKS && now >= self.sweep_at {
            self.next = 0;
            self.sweep_at = now.wrapping_add(K_EVERY_MS);
        }
        if self.next < K_TASKS {
            let to = (self.next + K_PER_FRAME).min(K_TASKS);
            let from = self.next;
            sweep_part(&mut self.me, host, None, from, to, &mut logs);
            if self.has_rem {
                let id = self.rem.id;
                sweep_part(&mut self.rem, host, Some(id), from, to, &mut logs);
            }
            self.next = to;
            if self.next >= K_TASKS {
                self.sweeps += 1;
                sweep_done(&mut self.me, now, self.began, &mut logs);
                if self.has_rem {
                    sweep_done(&mut self.rem, now, self.began, &mut logs);
                }
            }
        }
        (logs, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    struct Mock {
        me_valid: bool,
        remotes: BTreeSet<u16>,
        flags: BTreeMap<usize, i32>,
        flag_fail: BTreeSet<usize>,
        in_car: Option<bool>,
        weapon: Option<u32>,
        target: Option<bool>,
        active: BTreeSet<usize>,
        task_fail: BTreeSet<usize>,
        flag_calls: Vec<(Option<u16>, usize)>,
        task_calls: Vec<(Option<u16>, usize)>,
    }

    impl Default for Mock {
        fn default() -> Self {
            Mock {
                me_valid: true,
                remotes: BTreeSet::new(),
                flags: BTreeMap::new(),
                flag_fail: BTreeSet::new(),
                in_car: Some(false),
                weapon: Some(0),
                target: Some(false),
                active: BTreeSet::new(),
                task_fail: BTreeSet::new(),
                flag_calls: Vec::new(),
                task_calls: Vec::new(),
            }
        }
    }

    impl Probe for Mock {
        fn me_valid(&mut self) -> bool {
            self.me_valid
        }
        fn remote_exists(&mut self, id: u16) -> bool {
            self.remotes.contains(&id)
        }
        fn flag(&mut self, who: Option<u16>, k: usize) -> Option<i32> {
            self.flag_calls.push((who, k));
            if self.flag_fail.contains(&k) {
                None
            } else {
                Some(self.flags.get(&k).copied().unwrap_or(0))
            }
        }
        fn in_car(&mut self, _who: Option<u16>) -> Option<bool> {
            self.in_car
        }
        fn weapon(&mut self, _who: Option<u16>) -> Option<u32> {
            self.weapon
        }
        fn melee_target(&mut self, _who: Option<u16>) -> Option<bool> {
            self.target
        }
        fn task_active(&mut self, who: Option<u16>, index: usize) -> Option<bool> {
            self.task_calls.push((who, index));
            if self.task_fail.contains(&index) {
                None
            } else {
                Some(self.active.contains(&index))
            }
        }
    }

    #[test]
    fn table_and_command_parsing() {
        assert_eq!(K_FLAG_COUNT, 12);
        assert_eq!(K_OFF_WEAPON, 12);
        assert_eq!(K_OFF_TARGET, 13);
        assert_eq!(K_OFF_IN_CAR, 14);
        assert_eq!(K_FLAGS[0].hash, 0xE152_AEA6_B1DF_64D3);
        assert_eq!(K_FLAGS[3].args, 2);
        assert_eq!(K_FLAGS[0].native, "IS_PED_IN_MELEE_COMBAT");
        assert_eq!(parse_command("tasks"), Some(30));
        assert_eq!(parse_command("/tasks"), Some(30));
        assert_eq!(parse_command("/tasks 15"), Some(15));
        assert_eq!(parse_command("tasks 60"), Some(60));
        assert_eq!(parse_command("tasks 5"), Some(5));
        assert_eq!(parse_command("tasks 300"), Some(300));
        assert_eq!(parse_command("tasks 4"), Some(30));
        assert_eq!(parse_command("tasks 301"), Some(30));
        assert_eq!(parse_command("tasks foo"), Some(30));
        assert_eq!(parse_command("tasks 60 extra"), Some(60));
        assert_eq!(parse_command("tasks "), Some(30));
        assert_eq!(parse_command("tasks +25"), Some(25));
        assert_eq!(parse_command("tasks -7"), Some(30));
        assert_eq!(parse_command("tasks0"), None);
        assert_eq!(parse_command("task"), None);
        assert_eq!(parse_command(" tasks"), None);
        assert_eq!(parse_command("//tasks"), None);
    }

    #[test]
    fn read_state_start_diff_and_failure_latch() {
        let mut w = Who::new("me", 0);
        let mut off = [false; K_OFF_COUNT];
        let mut host = Mock::default();
        host.flags.insert(2, 1);
        host.in_car = Some(true);
        host.weapon = Some(0xA271_9263);
        host.target = Some(true);
        let mut logs = Vec::new();
        read_state(&mut w, &mut off, &mut host, 1250, 1000, None, &mut logs);
        assert_eq!(logs.len(), 1);
        assert!(logs[0].starts_with("tasks: +0.250 s me state at start: melee 0, behaviour 0, ragdoll 1, "));
        assert!(logs[0].ends_with("in_car 1, weapon 0xA2719263, melee_target 1"));
        assert_eq!(w.fields.len(), 15);
        assert_eq!(w.state_changes, 0);
        assert!(host.flag_calls.iter().all(|&(who, _)| who.is_none()));
        assert_eq!(host.flag_calls.len(), 12);

        host.flags.insert(0, 1);
        host.weapon = Some(0);
        host.target = Some(false);
        logs.clear();
        read_state(&mut w, &mut off, &mut host, 2250, 1000, None, &mut logs);
        assert_eq!(
            logs,
            vec!["tasks: +1.250 s me state: melee 0->1, weapon 0xA2719263->0x00000000, melee_target 1->0"]
        );
        assert_eq!(w.state_changes, 1);

        host.flag_fail.insert(4);
        host.in_car = None;
        host.weapon = None;
        host.target = None;
        logs.clear();
        read_state(&mut w, &mut off, &mut host, 3250, 1000, None, &mut logs);
        assert_eq!(
            logs,
            vec![
                "tasks: IS_PED_JUMPING failed; not read again",
                "tasks: IS_PED_IN_ANY_VEHICLE failed; not read again",
                "tasks: GET_MELEE_TARGET_FOR_PED failed; not read again",
                "tasks: +2.250 s me state: weapon 0x00000000->unreadable",
            ]
        );
        assert!(off[4] && off[K_OFF_IN_CAR] && off[K_OFF_TARGET]);
        assert!(!off[K_OFF_WEAPON]);
        assert_eq!(off.iter().filter(|&&v| v).count(), 3);
        assert!(w
            .fields
            .iter()
            .any(|(n, v)| n == "weapon" && v == "unreadable"));
        assert!(!w.fields.iter().any(|(n, _)| n == "jumping"));
        assert!(!w.fields.iter().any(|(n, _)| n == "in_car"));
        assert!(!w.fields.iter().any(|(n, _)| n == "melee_target"));

        host.flag_calls.clear();
        logs.clear();
        read_state(&mut w, &mut off, &mut host, 4250, 1000, None, &mut logs);
        assert!(logs.iter().all(|l| !l.contains("failed")));
        assert!(!host.flag_calls.iter().any(|&(_, k)| k == 4));
        assert!(host.flag_calls.iter().all(|&(_, k)| k != 4));
    }

    #[test]
    fn sweep_part_done_diffs_and_break() {
        let mut w = Who::new("me", 0);
        let mut host = Mock::default();
        let mut logs = Vec::new();
        host.active.insert(1);
        host.active.insert(3);
        host.active.insert(599);
        for (from, to) in [(0, 150), (150, 300), (300, 450), (450, 600)] {
            sweep_part(&mut w, &mut host, None, from, to, &mut logs);
        }
        assert!(logs.is_empty());
        sweep_done(&mut w, 1400, 1000, &mut logs);
        assert_eq!(logs, vec!["tasks: +0.400 s me at start: 1 3 599"]);
        assert!(w.have);
        assert_eq!(w.now, w.on);
        assert_eq!(w.task_changes, 0);

        logs.clear();
        w.now.fill(false);
        host.active = [1usize, 2, 599].into_iter().collect();
        for (from, to) in [(0, 150), (150, 300), (300, 450), (450, 600)] {
            sweep_part(&mut w, &mut host, None, from, to, &mut logs);
        }
        sweep_done(&mut w, 2100, 1000, &mut logs);
        assert_eq!(logs, vec!["tasks: +1.100 s me +2 -3"]);
        assert_eq!(w.task_changes, 1);

        logs.clear();
        w.now.fill(false);
        host.active = [1usize, 2, 599].into_iter().collect();
        for (from, to) in [(0, 150), (150, 300), (300, 450), (450, 600)] {
            sweep_part(&mut w, &mut host, None, from, to, &mut logs);
        }
        sweep_done(&mut w, 2200, 1000, &mut logs);
        assert!(logs.is_empty());
        assert_eq!(w.task_changes, 1);

        logs.clear();
        w.now.fill(false);
        host.active = [5usize].into_iter().collect();
        for (from, to) in [(0, 150), (150, 300), (300, 450), (450, 600)] {
            sweep_part(&mut w, &mut host, None, from, to, &mut logs);
        }
        sweep_done(&mut w, 2300, 1000, &mut logs);
        assert_eq!(logs, vec!["tasks: +1.300 s me +5 -1 -2 -599"]);
        assert_eq!(w.task_changes, 2);

        logs.clear();
        let mut w2 = Who::new("remote #2", 2);
        sweep_done(&mut w2, 1500, 1000, &mut logs);
        assert_eq!(logs, vec!["tasks: +0.500 s remote #2 at start: (none)"]);

        logs.clear();
        host.task_fail.insert(37);
        host.task_calls.clear();
        sweep_part(&mut w2, &mut host, Some(2), 0, 150, &mut logs);
        assert_eq!(
            logs,
            vec!["tasks: GET_IS_TASK_ACTIVE(remote #2, 37) failed; remote #2's tasks no longer read"]
        );
        assert!(w2.broken);
        assert_eq!(host.task_calls.len(), 38);
        assert_eq!(host.task_calls[37], (Some(2), 37));
        logs.clear();
        sweep_part(&mut w2, &mut host, Some(2), 150, 300, &mut logs);
        assert!(logs.is_empty());
        assert_eq!(host.task_calls.len(), 38);
        sweep_done(&mut w2, 2000, 1000, &mut logs);
        assert!(logs.is_empty());
    }

    #[test]
    fn start_finish_and_step_schedule() {
        let mut st = State::default();
        let out = st.start_with(1000, 30, "why", true, false, None);
        assert_eq!(out.logs, vec!["tasks: PLAYER_PED_ID invalid: nothing done"]);
        assert_eq!(out.chat_note.as_deref(), Some("no ped of ours yet: nothing done"));
        assert_eq!(st.until, 0);

        let out = st.start_with(2000, 45, "console", false, true, None);
        assert_eq!(
            out.logs,
            vec![
                "tasks: started by console",
                "tasks: start, 45 s; no remote player near, only ours"
            ]
        );
        assert!(out.chat_note.is_none());
        assert_eq!(st.until, 47000);
        assert_eq!(st.seconds, 45);
        assert_eq!(st.next, K_TASKS);
        assert!(!st.has_rem);
        assert!(!st.chat);

        let mut host = Mock::default();
        host.active.insert(9);
        let (logs, note) = st.step(2000, &mut host);
        assert!(note.is_none());
        assert_eq!(logs.len(), 1);
        assert!(logs[0].starts_with("tasks: +0.000 s me state at start: "));
        assert_eq!(st.state_at, 2100);
        assert_eq!(st.next, 150);
        assert_eq!(host.task_calls.len(), 150);
        assert_eq!(host.task_calls[0], (None, 0));
        assert_eq!(host.task_calls[149], (None, 149));

        let (logs, _) = st.step(2001, &mut host);
        assert!(logs.is_empty());
        assert_eq!(st.next, 300);
        let (logs, _) = st.step(2002, &mut host);
        assert!(logs.is_empty());
        assert_eq!(st.next, 450);
        let (logs, _) = st.step(2003, &mut host);
        assert_eq!(logs, vec!["tasks: +0.003 s me at start: 9"]);
        assert_eq!(st.next, K_TASKS);
        assert_eq!(st.sweeps, 1);
        assert_eq!(host.task_calls.len(), 600);
        let (logs, _) = st.step(2099, &mut host);
        assert!(logs.is_empty());
        assert_eq!(host.task_calls.len(), 600);
        let (logs, _) = st.step(2100, &mut host);
        assert!(logs.is_empty());
        assert_eq!(st.state_at, 2200);
        assert_eq!(st.next, 150);
        assert_eq!(host.task_calls.len(), 750);

        let mut host2 = Mock::default();
        let mut st2 = State::default();
        let out = st2.start_with(5000, 30, "chat", true, true, Some((7, "Ana".to_string(), 4.14)));
        assert_eq!(
            out.logs,
            vec!["tasks: start, 30 s; remote #7 (Ana) at 4.1 m"]
        );
        assert_eq!(out.chat_note.as_deref(), Some("30 s: punch, kick, get in and out of a car (log: tasks)"));
        assert!(st2.has_rem);
        assert_eq!(st2.rem.label, "remote #7");
        host2.remotes.insert(7);
        host2.active.insert(2);
        let (logs, _) = st2.step(5000, &mut host2);
        assert_eq!(logs.len(), 2);
        assert!(logs[0].starts_with("tasks: +0.000 s me state at start: "));
        assert!(logs[1].starts_with("tasks: +0.000 s remote #7 state at start: "));
        assert_eq!(host2.task_calls.len(), 300);
        assert_eq!(host2.task_calls[0], (None, 0));
        assert_eq!(host2.task_calls[150], (Some(7), 0));
        host2.remotes.remove(&7);
        let (logs, _) = st2.step(5001, &mut host2);
        assert_eq!(logs, vec!["tasks: +0.001 s remote #7 is gone; only ours from here"]);
        assert!(!st2.has_rem);
        assert_eq!(st2.next, 300);
        host2.task_calls.clear();
        let (logs, _) = st2.step(5002, &mut host2);
        assert!(logs.is_empty());
        assert_eq!(host2.task_calls.len(), 150);
        assert!(host2.task_calls.iter().all(|&(who, _)| who.is_none()));

        let mut st3 = State::default();
        st3.start_with(1000, 30, "chat", true, true, None);
        let mut host3 = Mock::default();
        let (logs, note) = st3.step(31000, &mut host3);
        assert_eq!(
            logs,
            vec!["tasks: end after 30 s: 0 sweeps; me 0 task changes, 0 state changes; no remote"]
        );
        assert_eq!(note.as_deref(), Some("done (log: tasks)"));
        assert_eq!(st3.until, 0);
        let (logs, note) = st3.step(32000, &mut host3);
        assert!(logs.is_empty() && note.is_none());

        let mut st4 = State::default();
        st4.start_with(1000, 15, "why", false, true, Some((3, "Bo".to_string(), 2.0)));
        host3.remotes.insert(3);
        let (logs, _note) = st4.step(2000, &mut host3);
        assert!(!logs.iter().any(|l| l.starts_with("tasks: end")));
        host3.me_valid = false;
        let (logs, note) = st4.step(2001, &mut host3);
        assert_eq!(
            logs,
            vec!["tasks: end after 1 s: 0 sweeps; me 0 task changes, 0 state changes; remote #3 0 and 0"]
        );
        assert!(note.is_none());
        assert_eq!(st4.until, 0);
    }
}

