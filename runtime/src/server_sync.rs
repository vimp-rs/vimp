use crate::gamehud;
use crate::jitter;
use crate::serverui;
use crate::wire;

pub trait Host {
    fn server_convar(&mut self, name: &str) -> String;
    fn log(&mut self, line: String);
}

pub fn parse_convar_bool(raw: &str) -> i32 {
    let b = raw.as_bytes();
    let mut a = 0usize;
    let mut z = b.len();
    while a < z && matches!(b[a], b' ' | b'\t' | b'\r' | b'\n') {
        a += 1;
    }
    while z > a && matches!(b[z - 1], b' ' | b'\t' | b'\r' | b'\n') {
        z -= 1;
    }
    if a == z {
        return -1;
    }
    let s: String = raw[a..z]
        .chars()
        .map(|c| {
            if c.is_ascii_uppercase() {
                ((c as u8) - b'A' + b'a') as char
            } else {
                c
            }
        })
        .collect();
    match s.as_str() {
        "on" | "1" | "true" | "yes" => 1,
        "off" | "0" | "false" | "no" => 0,
        _ => -1,
    }
}

pub fn strtol_prefix(raw: &str) -> Option<i64> {
    let b = raw.as_bytes();
    let mut i = 0usize;
    while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\r' | b'\n' | 0x0b | 0x0c) {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        neg = b[i] == b'-';
        i += 1;
    }
    let start = i;
    let mut v: i64 = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        v = v.saturating_mul(10).saturating_add(i64::from(b[i] - b'0'));
        i += 1;
    }
    if i == start {
        return None;
    }
    let signed = if neg { -v } else { v };
    Some(signed.clamp(i64::from(i32::MIN), i64::from(i32::MAX)))
}

pub fn convar_int<H: Host>(host: &mut H, name: &str, lo: i32, hi: i32) -> i32 {
    let raw = host.server_convar(name);
    if raw.is_empty() {
        return -1;
    }
    match strtol_prefix(&raw) {
        Some(n) => (n as i32).clamp(lo, hi),
        None => -1,
    }
}

fn strtof_finite_prefix(raw: &str) -> Option<f32> {
    let b = raw.as_bytes();
    let mut i = 0usize;
    while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\r' | b'\n' | 0x0b | 0x0c) {
        i += 1;
    }
    let start = i;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let digits_start = i;
    let mut any_digit = false;
    while i < b.len() && b[i].is_ascii_digit() {
        any_digit = true;
        i += 1;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            any_digit = true;
            i += 1;
        }
    }
    if !any_digit || i == digits_start {
        return None;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mark = i;
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let exp = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp {
            i = mark;
        }
    }
    let s = std::str::from_utf8(&b[start..i]).ok()?;
    let v = s.parse::<f32>().ok()?;
    if v.is_finite() {
        Some(v)
    } else {
        None
    }
}

pub fn server_switch<H: Host>(
    host: &mut H,
    name: &str,
    on: &str,
    off: &str,
    value: &mut bool,
    ini: &mut i32,
) {
    let v = host.server_convar(name);
    if v == on || v == off {
        if *ini < 0 {
            *ini = if *value { 1 } else { 0 };
        }
        let want = v == on;
        if *value != want {
            let ini_word = if *ini != 0 { on } else { off };
            host.log(format!(
                "sync: {} {} (server's; vimp.ini says {})",
                name, v, ini_word
            ));
            *value = want;
        }
    } else if *ini >= 0 {
        let ini_word = if *ini != 0 { on } else { off };
        host.log(format!("sync: {} back to vimp.ini's {}", name, ini_word));
        *value = *ini != 0;
        *ini = -1;
    }
}

pub fn server_bool<H: Host>(host: &mut H, name: &str, value: &mut bool, ini: &mut i32) -> bool {
    let raw = host.server_convar(name);
    let parsed = parse_convar_bool(&raw);
    if parsed >= 0 {
        if *ini < 0 {
            *ini = if *value { 1 } else { 0 };
        }
        let want = parsed != 0;
        if *value != want {
            let want_word = if want { "on" } else { "off" };
            let ini_word = if *ini != 0 { "on" } else { "off" };
            host.log(format!(
                "sync: {} {} (server's; vimp.ini says {})",
                name, want_word, ini_word
            ));
            *value = want;
            return true;
        }
    } else if *ini >= 0 {
        let prev = *ini != 0;
        *ini = -1;
        if *value != prev {
            let word = if prev { "on" } else { "off" };
            host.log(format!("sync: {} back to vimp.ini's {}", name, word));
            *value = prev;
            return true;
        }
    }
    false
}

pub fn server_int<H: Host>(
    host: &mut H,
    name: &str,
    lo: i32,
    hi: i32,
    value: &mut i32,
    ini: &mut i32,
) {
    let parsed = convar_int(host, name, lo, hi);
    if parsed >= lo {
        if *ini < 0 {
            *ini = *value;
        }
        if *value != parsed {
            host.log(format!(
                "sync: {} {} (server's; vimp.ini says {})",
                name, parsed, *ini
            ));
            *value = parsed;
        }
    } else if *ini >= 0 {
        if *value != *ini {
            host.log(format!("sync: {} back to vimp.ini's {}", name, *ini));
            *value = *ini;
        }
        *ini = -1;
    }
}

pub fn server_float<H: Host>(
    host: &mut H,
    name: &str,
    lo: f32,
    hi: f32,
    value: &mut f32,
    ini: &mut f32,
) {
    let raw = host.server_convar(name);
    if !raw.is_empty() {
        if let Some(parsed) = strtof_finite_prefix(&raw) {
            let parsed = parsed.clamp(lo, hi);
            if *ini < 0.0 {
                *ini = *value;
            }
            if (*value - parsed).abs() > 0.01 {
                host.log(format!(
                    "sync: {} {:.1} (server's; vimp.ini says {:.1})",
                    name, parsed, *ini
                ));
                *value = parsed;
            }
            return;
        }
    }
    if *ini >= 0.0 {
        if (*value - *ini).abs() > 0.01 {
            host.log(format!("sync: {} back to vimp.ini's {:.1}", name, *ini));
            *value = *ini;
        }
        *ini = -1.0;
    }
}

pub fn jitter_params(
    delay_ms: i32,
    delay_max_ms: i32,
    delay_stall_ms: i32,
    pose_ms: i32,
) -> jitter::Params {
    let mut k = jitter::Params::default();
    k.min_ms = delay_ms;
    k.max_ms = delay_ms.max(delay_max_ms);
    k.stall_ms = delay_stall_ms;
    k.interval_ms = pose_ms;
    k
}

pub fn shared_now(shown: &jitter::ClockSlew, clock: &wire::ClockSync, now: u64) -> u32 {
    if shown.have {
        shown.server_now(now)
    } else {
        clock.server_now(now)
    }
}

pub fn apply_server_ui<H: Host>(host: &mut H, srv_ui: &mut serverui::Off) -> u8 {
    let mut packs = 0u8;
    for p in 0..gamehud::K_PACK_COUNT {
        if serverui::says(&host.server_convar(gamehud::K_PACK_CONVAR[p])) == 0 {
            packs |= 1u8 << p;
        }
    }
    let mut values = std::collections::BTreeMap::new();
    let names = [
        serverui::ALL_CONVAR,
        serverui::FEATURES_CONVAR,
        serverui::convar_of(serverui::Part::Tags),
        serverui::convar_of(serverui::Part::Players),
        serverui::convar_of(serverui::Part::Notices),
        serverui::convar_of(serverui::Part::Chat),
        serverui::convar_of(serverui::Part::Badge),
        serverui::convar_of(serverui::Part::Drops),
        serverui::convar_of(serverui::Part::Blips),
    ];
    for name in names {
        let v = host.server_convar(name);
        values.insert(name, v);
    }
    let o = serverui::read(|name| values.get(name).cloned().unwrap_or_default());
    if o == *srv_ui {
        return packs;
    }
    if o.any() {
        host.log(format!(
            "ui: off on this server: {} (resources it does not run, or its vimp_builtin_ui / vimp_ui_* convars)",
            o.list()
        ));
    } else {
        host.log("ui: every part of the interface is back (no server turns one off)".to_string());
    }
    *srv_ui = o;
    packs
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    struct Mock {
        convars: BTreeMap<String, String>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                convars: BTreeMap::new(),
                logs: Vec::new(),
            }
        }
        fn set(&mut self, name: &str, value: &str) {
            self.convars.insert(name.to_string(), value.to_string());
        }
    }

    impl Host for Mock {
        fn server_convar(&mut self, name: &str) -> String {
            self.convars.get(name).cloned().unwrap_or_default()
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    #[test]
    fn parse_bool_trims_and_folds() {
        for word in ["on", "1", "true", "yes", " ON ", "\tYeS\n"] {
            assert_eq!(parse_convar_bool(word), 1, "{word}");
        }
        for word in ["off", "0", "false", "no", " OFF ", "\tNo\n"] {
            assert_eq!(parse_convar_bool(word), 0, "{word}");
        }
        assert_eq!(parse_convar_bool(""), -1);
        assert_eq!(parse_convar_bool("   "), -1);
        assert_eq!(parse_convar_bool("maybe"), -1);
        assert_eq!(parse_convar_bool("\x0bon"), -1);
    }

    #[test]
    fn convar_int_parses_prefix_and_clamps() {
        let mut m = Mock::new();
        assert_eq!(convar_int(&mut m, "k", 0, 100), -1);
        m.set("k", "  42xyz");
        assert_eq!(convar_int(&mut m, "k", 0, 100), 42);
        m.set("k", "-5");
        assert_eq!(convar_int(&mut m, "k", 0, 100), 0);
        m.set("k", "999");
        assert_eq!(convar_int(&mut m, "k", 0, 100), 100);
        m.set("k", "abc");
        assert_eq!(convar_int(&mut m, "k", 0, 100), -1);
        m.set("k", "+7");
        assert_eq!(convar_int(&mut m, "k", 1, 60), 7);
        m.set("k", "999999999999999999999999");
        assert_eq!(convar_int(&mut m, "k", 0, 100), 100);
        m.set("k", "  -999999999999999999999999");
        assert_eq!(convar_int(&mut m, "k", -10, 100), -10);
        m.set("k", "-1");
        assert_eq!(convar_int(&mut m, "k", -1, 100), -1);
    }

    #[test]
    fn server_switch_saves_applies_and_restores() {
        let mut m = Mock::new();
        let mut v = true;
        let mut ini = -1;
        server_switch(&mut m, "vimp_ahead_cap", "1", "0", &mut v, &mut ini);
        assert_eq!((v, ini), (true, -1));
        assert!(m.logs.is_empty());

        m.set("vimp_ahead_cap", "0");
        server_switch(&mut m, "vimp_ahead_cap", "1", "0", &mut v, &mut ini);
        assert_eq!((v, ini), (false, 1));
        assert_eq!(
            m.logs[0],
            "sync: vimp_ahead_cap 0 (server's; vimp.ini says 1)"
        );

        server_switch(&mut m, "vimp_ahead_cap", "1", "0", &mut v, &mut ini);
        assert_eq!((v, ini), (false, 1));
        assert_eq!(m.logs.len(), 1);

        m.set("vimp_ahead_cap", "maybe");
        server_switch(&mut m, "vimp_ahead_cap", "1", "0", &mut v, &mut ini);
        assert_eq!((v, ini), (true, -1));
        assert_eq!(
            m.logs[1],
            "sync: vimp_ahead_cap back to vimp.ini's 1"
        );

        server_switch(&mut m, "vimp_ahead_cap", "1", "0", &mut v, &mut ini);
        assert_eq!(m.logs.len(), 2);

        let mut v = false;
        let mut ini = -1;
        m.set("vimp_ahead_cap", "1");
        server_switch(&mut m, "vimp_ahead_cap", "1", "0", &mut v, &mut ini);
        assert_eq!((v, ini), (true, 0));
        assert_eq!(
            m.logs[2],
            "sync: vimp_ahead_cap 1 (server's; vimp.ini says 0)"
        );
    }

    #[test]
    fn server_bool_reports_value_changes_only() {
        let mut m = Mock::new();
        let mut v = false;
        let mut ini = -1;
        assert!(!server_bool(&mut m, "b", &mut v, &mut ini));
        assert_eq!(ini, -1);

        m.set("b", "yes");
        assert!(server_bool(&mut m, "b", &mut v, &mut ini));
        assert_eq!((v, ini), (true, 0));
        assert_eq!(m.logs[0], "sync: b on (server's; vimp.ini says off)");
        assert!(!server_bool(&mut m, "b", &mut v, &mut ini));
        assert_eq!(m.logs.len(), 1);

        m.set("b", "garbage");
        assert!(server_bool(&mut m, "b", &mut v, &mut ini));
        assert_eq!((v, ini), (false, -1));
        assert_eq!(m.logs[1], "sync: b back to vimp.ini's off");

        server_bool(&mut m, "b", &mut v, &mut ini);
        assert_eq!(m.logs.len(), 2);

        let mut v = true;
        let mut ini = -1;
        m.set("b", "off");
        assert!(server_bool(&mut m, "b", &mut v, &mut ini));
        assert_eq!((v, ini), (false, 1));
        assert_eq!(m.logs[2], "sync: b off (server's; vimp.ini says on)");

        let mut v = true;
        let mut ini = 1;
        assert!(server_bool(&mut m, "b", &mut v, &mut ini));
        assert_eq!((v, ini), (false, 1));
        assert_eq!(m.logs[3], "sync: b off (server's; vimp.ini says on)");

        let mut v = false;
        let mut ini = -1;
        m.set("b", "off");
        assert!(!server_bool(&mut m, "b", &mut v, &mut ini));
        assert_eq!((v, ini), (false, 0));
        assert_eq!(m.logs.len(), 4);
    }

    #[test]
    fn server_int_applies_restores_and_logs() {
        let mut m = Mock::new();
        let mut v = 50;
        let mut ini = -1;
        server_int(&mut m, "n", 0, 100, &mut v, &mut ini);
        assert_eq!((v, ini), (50, -1));
        assert!(m.logs.is_empty());

        m.set("n", "999");
        server_int(&mut m, "n", 0, 100, &mut v, &mut ini);
        assert_eq!((v, ini), (100, 50));
        assert_eq!(m.logs[0], "sync: n 100 (server's; vimp.ini says 50)");

        server_int(&mut m, "n", 0, 100, &mut v, &mut ini);
        assert_eq!(m.logs.len(), 1);

        m.set("n", "oops");
        server_int(&mut m, "n", 0, 100, &mut v, &mut ini);
        assert_eq!((v, ini), (50, -1));
        assert_eq!(m.logs[1], "sync: n back to vimp.ini's 50");

        let mut v = 50;
        let mut ini = 50;
        m.set("n", "oops");
        server_int(&mut m, "n", 0, 100, &mut v, &mut ini);
        assert_eq!((v, ini), (50, -1));
        assert_eq!(m.logs.len(), 2);

        m.set("n", "75");
        let mut v = 50;
        let mut ini = -1;
        server_int(&mut m, "n", 0, 100, &mut v, &mut ini);
        assert_eq!((v, ini), (75, 50));
        assert_eq!(m.logs[2], "sync: n 75 (server's; vimp.ini says 50)");
    }

    #[test]
    fn server_float_handles_finite_clamp_and_hysteresis() {
        let mut m = Mock::new();
        let mut v = 2.0f32;
        let mut ini = -1.0f32;
        server_float(&mut m, "f", 1.0, 3.0, &mut v, &mut ini);
        assert_eq!((v, ini), (2.0, -1.0));
        assert!(m.logs.is_empty());

        m.set("f", "1.0");
        server_float(&mut m, "f", 1.0, 3.0, &mut v, &mut ini);
        assert_eq!((v, ini), (1.0, 2.0));
        assert_eq!(m.logs[0], "sync: f 1.0 (server's; vimp.ini says 2.0)");

        m.set("f", "1.01");
        server_float(&mut m, "f", 1.0, 3.0, &mut v, &mut ini);
        assert_eq!(v, 1.0);
        assert_eq!(m.logs.len(), 1);

        m.set("f", "9");
        server_float(&mut m, "f", 1.0, 3.0, &mut v, &mut ini);
        assert_eq!(v, 3.0);
        assert_eq!(m.logs[1], "sync: f 3.0 (server's; vimp.ini says 2.0)");

        m.set("f", "3.004");
        server_float(&mut m, "f", 1.0, 3.0, &mut v, &mut ini);
        assert_eq!(m.logs.len(), 2);

        m.set("f", "nan");
        server_float(&mut m, "f", 1.0, 3.0, &mut v, &mut ini);
        assert_eq!((v, ini), (2.0, -1.0));
        assert_eq!(m.logs[2], "sync: f back to vimp.ini's 2.0");

        m.set("f", "inf");
        let mut v = 1.0f32;
        let mut ini = 1.0f32;
        server_float(&mut m, "f", 1.0, 3.0, &mut v, &mut ini);
        assert_eq!((v, ini), (1.0, -1.0));
        assert_eq!(m.logs.len(), 3);

        m.set("f", "2.5xyz");
        let mut v = 2.0f32;
        let mut ini = -1.0f32;
        server_float(&mut m, "f", 1.0, 3.0, &mut v, &mut ini);
        assert_eq!((v, ini), (2.5, 2.0));
        assert_eq!(m.logs[3], "sync: f 2.5 (server's; vimp.ini says 2.0)");
    }

    #[test]
    fn jitter_params_and_shared_clock_selection() {
        let k = jitter_params(70, 400, 150, 33);
        assert_eq!(k.min_ms, 70);
        assert_eq!(k.max_ms, 400);
        assert_eq!(k.stall_ms, 150);
        assert_eq!(k.interval_ms, 33);
        let k2 = jitter_params(120, 80, 0, 33);
        assert_eq!(k2.max_ms, 120);

        let shown = jitter::ClockSlew {
            offset: 50.0,
            have: true,
            at: 0,
            rate: 0.05,
            snap_ms: 250.0,
        };
        let mut clock = wire::ClockSync::default();
        assert_eq!(shared_now(&jitter::ClockSlew::default(), &clock, 1000), 1000);
        assert_eq!(clock.server_now(1000), 1000);
        let mut c = wire::ClockSync::default();
        c.have = true;
        c.offset = -100;
        assert_eq!(shared_now(&shown, &c, 1000), 1050);
        assert_eq!(shared_now(&jitter::ClockSlew::default(), &c, 1000), 900);
        let _ = &mut clock;
    }

    #[test]
    fn apply_server_ui_computes_packs_and_logs_changes() {
        let mut m = Mock::new();
        let mut off = serverui::Off::default();
        assert_eq!(apply_server_ui(&mut m, &mut off), 0);
        assert!(m.logs.is_empty());

        m.set("vimp_game_hud", "off");
        m.set("vimp_game_controls", "0");
        m.set("vimp_game_notifications", "on");
        let packs = apply_server_ui(&mut m, &mut off);
        assert_eq!(packs, 1 | 16);
        assert!(m.logs.is_empty());

        m.set("vimp_ui_chat", "off");
        let packs = apply_server_ui(&mut m, &mut off);
        assert_eq!(packs, 1 | 16);
        assert!(off.is_off(serverui::Part::Chat));
        assert_eq!(
            m.logs[0],
            "ui: off on this server: chat (resources it does not run, or its vimp_builtin_ui / vimp_ui_* convars)"
        );

        let packs = apply_server_ui(&mut m, &mut off);
        assert_eq!(packs, 1 | 16);
        assert_eq!(m.logs.len(), 1);

        m.set("vimp_ui_chat", "on");
        apply_server_ui(&mut m, &mut off);
        assert!(!off.any());
        assert_eq!(
            m.logs[1],
            "ui: every part of the interface is back (no server turns one off)"
        );
        assert_eq!(m.logs.len(), 2);
    }
}
