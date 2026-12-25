#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlackBox {
    pub tried: bool,
    pub open: bool,
}

#[derive(Clone, Debug, Default)]
pub struct WeaponRemote {
    pub name: String,
    pub ped: u64,
    pub weapon: u64,
    pub weapon_tried: u64,
    pub aiming: bool,
}

pub trait Host {
    fn now_ms(&mut self) -> u64;
    fn dir(&mut self) -> String;
    fn log_name(&mut self) -> String;
    fn bb_open(&mut self, path: &str) -> bool;
    fn bb_write(&mut self, line: &str);
    fn bb_flush(&mut self);
    fn wsync_apply(&mut self, id: u16, rm: &mut WeaponRemote, now: u64) -> bool;
    fn guarded_set_weapon(&mut self, ped: u64, weapon: u64) -> bool;
    fn log(&mut self, line: String);
}

pub fn cajanegra_name(log_name: &str) -> String {
    let base = match log_name.rfind('.') {
        Some(dot) => &log_name[..dot],
        None => log_name,
    };
    format!("{}-cajanegra.log", base)
}

pub fn bb<H: Host>(
    host: &mut H,
    state: &mut BlackBox,
    id: u16,
    what: &str,
    at: Option<[f32; 3]>,
    extra: f32,
) {
    if !state.tried {
        state.tried = true;
        let name = cajanegra_name(&host.log_name());
        let path = format!("{}{}", host.dir(), name);
        state.open = host.bb_open(&path);
    }
    if !state.open {
        return;
    }
    let t = host.now_ms();
    let line = match at {
        Some(a) => format!(
            "{} {} {} {:.2} {:.2} {:.2} {:.2}",
            t, id, what, a[0], a[1], a[2], extra
        ),
        None => format!("{} {} {} {:.2}", t, id, what, extra),
    };
    host.bb_write(&line);
    host.bb_flush();
}

pub fn apply_weapon<H: Host>(host: &mut H, id: u16, rm: &mut WeaponRemote) {
    let now = host.now_ms();
    if host.wsync_apply(id, rm, now) {
        return;
    }
    if rm.weapon == rm.weapon_tried {
        return;
    }
    rm.weapon_tried = rm.weapon;
    let ok = host.guarded_set_weapon(rm.ped, rm.weapon);
    let aiming = if rm.aiming { " (aiming)" } else { "" };
    let result = if ok { "asked" } else { "crashed (guarded)" };
    host.log(format!(
        "player {} ({}): weapon 0x{:016X}{}, put in hand: {}",
        id, rm.name, rm.weapon, aiming, result
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        now: u64,
        dir: String,
        log_name: String,
        open_ok: bool,
        open_calls: Vec<String>,
        lines: Vec<String>,
        flushes: u32,
        wsync_result: bool,
        wsync_calls: Vec<(u16, u64, u64)>,
        guarded_result: bool,
        guarded_calls: Vec<(u64, u64)>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                now: 0,
                dir: "C:/vimp/".to_string(),
                log_name: "vimp-bob.log".to_string(),
                open_ok: true,
                open_calls: Vec::new(),
                lines: Vec::new(),
                flushes: 0,
                wsync_result: false,
                wsync_calls: Vec::new(),
                guarded_result: true,
                guarded_calls: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn dir(&mut self) -> String {
            self.dir.clone()
        }
        fn log_name(&mut self) -> String {
            self.log_name.clone()
        }
        fn bb_open(&mut self, path: &str) -> bool {
            self.open_calls.push(path.to_string());
            self.open_ok
        }
        fn bb_write(&mut self, line: &str) {
            self.lines.push(line.to_string());
        }
        fn bb_flush(&mut self) {
            self.flushes += 1;
        }
        fn wsync_apply(&mut self, id: u16, rm: &mut WeaponRemote, now: u64) -> bool {
            self.wsync_calls.push((id, rm.weapon, now));
            self.wsync_result
        }
        fn guarded_set_weapon(&mut self, ped: u64, weapon: u64) -> bool {
            self.guarded_calls.push((ped, weapon));
            self.guarded_result
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    #[test]
    fn cajanegra_name_replaces_the_extension_or_appends() {
        assert_eq!(cajanegra_name("vimp-bob.log"), "vimp-bob-cajanegra.log");
        assert_eq!(cajanegra_name("vimp"), "vimp-cajanegra.log");
        assert_eq!(cajanegra_name("a.b.c"), "a.b-cajanegra.log");
        assert_eq!(cajanegra_name(".log"), "-cajanegra.log");
    }

    #[test]
    fn bb_opens_once_truncates_with_dir_and_writes_at_line() {
        let mut h = Mock::new();
        let mut state = BlackBox::default();
        h.now = 123;
        bb(&mut h, &mut state, 5, "teleport", Some([1.0, -2.5, 3.25]), 4.75);
        assert!(state.tried);
        assert!(state.open);
        assert_eq!(h.open_calls, vec!["C:/vimp/vimp-bob-cajanegra.log"]);
        assert_eq!(h.lines, vec!["123 5 teleport 1.00 -2.50 3.25 4.75"]);
        assert_eq!(h.flushes, 1);

        h.now = 124;
        bb(&mut h, &mut state, 6, "jump", Some([0.0, 0.5, 10.0]), 2.0);
        assert_eq!(h.open_calls.len(), 1);
        assert_eq!(h.lines.len(), 2);
        assert_eq!(h.lines[1], "124 6 jump 0.00 0.50 10.00 2.00");
        assert_eq!(h.flushes, 2);
    }

    #[test]
    fn bb_without_at_writes_four_columns_and_flushes() {
        let mut h = Mock::new();
        let mut state = BlackBox::default();
        h.now = 77;
        h.log_name = "vimp".to_string();
        bb(&mut h, &mut state, 12, "stand", None, 3.5);
        assert_eq!(h.open_calls, vec!["C:/vimp/vimp-cajanegra.log"]);
        assert_eq!(h.lines, vec!["77 12 stand 3.50"]);
        assert_eq!(h.flushes, 1);
    }

    #[test]
    fn bb_open_failure_never_retries() {
        let mut h = Mock::new();
        let mut state = BlackBox::default();
        h.open_ok = false;
        bb(&mut h, &mut state, 1, "place", Some([1.0, 2.0, 3.0]), 0.0);
        assert!(state.tried);
        assert!(!state.open);
        assert_eq!(h.open_calls.len(), 1);
        assert!(h.lines.is_empty());
        assert_eq!(h.flushes, 0);

        h.open_ok = true;
        bb(&mut h, &mut state, 1, "place", None, 0.0);
        assert_eq!(h.open_calls.len(), 1);
        assert!(h.lines.is_empty());
        assert_eq!(h.flushes, 0);
    }

    #[test]
    fn apply_weapon_returns_when_wsync_handles_it() {
        let mut h = Mock::new();
        h.now = 900;
        h.wsync_result = true;
        let mut rm = WeaponRemote {
            name: "bob".to_string(),
            ped: 42,
            weapon: 0xAB,
            weapon_tried: 0,
            aiming: true,
        };
        apply_weapon(&mut h, 5, &mut rm);
        assert_eq!(h.wsync_calls, vec![(5, 0xAB, 900)]);
        assert!(h.guarded_calls.is_empty());
        assert!(h.logs.is_empty());
        assert_eq!(rm.weapon_tried, 0);
    }

    #[test]
    fn apply_weapon_fallback_asks_once_and_logs_result() {
        let mut h = Mock::new();
        h.guarded_result = true;
        let mut rm = WeaponRemote {
            name: "bob".to_string(),
            ped: 42,
            weapon: 0xAB,
            weapon_tried: 0,
            aiming: false,
        };
        apply_weapon(&mut h, 5, &mut rm);
        assert_eq!(rm.weapon_tried, 0xAB);
        assert_eq!(h.guarded_calls, vec![(42, 0xAB)]);
        assert_eq!(
            h.logs,
            vec!["player 5 (bob): weapon 0x00000000000000AB, put in hand: asked"]
        );

        h.logs.clear();
        apply_weapon(&mut h, 5, &mut rm);
        assert_eq!(h.wsync_calls.len(), 2);
        assert_eq!(h.guarded_calls.len(), 1);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn apply_weapon_logs_aiming_and_guarded_failure_on_change() {
        let mut h = Mock::new();
        h.wsync_result = false;
        h.guarded_result = false;
        let mut rm = WeaponRemote {
            name: "ann".to_string(),
            ped: 77,
            weapon: 0x1234,
            weapon_tried: 0x1234,
            aiming: true,
        };
        apply_weapon(&mut h, 9, &mut rm);
        assert!(h.guarded_calls.is_empty());
        assert!(h.logs.is_empty());

        rm.weapon = 0xABCD;
        apply_weapon(&mut h, 9, &mut rm);
        assert_eq!(rm.weapon_tried, 0xABCD);
        assert_eq!(h.guarded_calls, vec![(77, 0xABCD)]);
        assert_eq!(
            h.logs,
            vec!["player 9 (ann): weapon 0x000000000000ABCD (aiming), put in hand: crashed (guarded)"]
        );

        h.guarded_result = true;
        rm.weapon = 0;
        apply_weapon(&mut h, 9, &mut rm);
        assert_eq!(
            h.logs[1],
            "player 9 (ann): weapon 0x0000000000000000 (aiming), put in hand: asked"
        );
    }
}
