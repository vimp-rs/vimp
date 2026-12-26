pub const VK_UP: i32 = 0x26;
pub const PRESS_MS: u64 = 150;
pub const ESC_HIDE_MS: u64 = 150;
pub const NUI_INGAME: bool = true;
pub const NUI_CURSOR: i32 = 0;
pub const NUI_FRAME: bool = true;

pub trait Host {
    fn log(&mut self, line: String);
    fn terminate_process(&mut self);
    fn clock_have(&mut self) -> bool;
    fn shown_have(&mut self) -> bool;
    fn shown_offset(&mut self) -> f64;
    fn clock_offset(&mut self) -> i64;
    fn now_ms(&mut self) -> u64;
    fn press(&mut self, vk: i32, ms: u64) -> bool;
    fn local_phone(&mut self, state: i32) -> Option<&'static str>;
    fn menu_up(&mut self) -> bool;
    fn tick_count(&mut self) -> u64;
    fn set_esc_hide_until(&mut self, until: u64);
    fn open_frontend(&mut self, settings: bool);
    fn unit_scale(&mut self) -> f32;
    fn plain_measure(&mut self, text: &str, size: f32) -> f32;
    fn server_convar(&mut self, name: &str) -> String;
    fn ini_string(&mut self, key: &str, def: &str) -> String;
}

pub fn quit<H: Host>(host: &mut H) {
    host.log("scripts: quit (ExecuteCommand): the game closes".to_string());
    host.terminate_process();
}

pub fn server_time<H: Host>(host: &mut H) -> Option<i64> {
    if !host.clock_have() {
        return None;
    }
    let off = if host.shown_have() {
        host.shown_offset()
    } else {
        host.clock_offset() as f64
    };
    Some(host.now_ms() as i64 + off.round() as i64)
}

pub fn press_phone<H: Host>(host: &mut H) -> bool {
    host.press(VK_UP, PRESS_MS)
}

pub fn press_key<H: Host>(host: &mut H, vk: i32) -> bool {
    host.press(vk, PRESS_MS)
}

pub fn phone_pose<H: Host>(host: &mut H, state: i32) -> Option<&'static str> {
    host.local_phone(state)
}

pub fn block_pause<H: Host>(host: &mut H) {
    if host.menu_up() {
        return;
    }
    let until = host.tick_count().wrapping_add(ESC_HIDE_MS);
    host.set_esc_hide_until(until);
}

pub fn open_frontend<H: Host>(host: &mut H, settings: bool) {
    host.open_frontend(settings);
}

pub fn measure_resource_text<H: Host>(host: &mut H, text: &str, size: f32) -> f32 {
    let unit = host.unit_scale();
    let px = (size * unit).round();
    host.plain_measure(text, px) / unit
}

pub fn keys_taken(
    typing: bool,
    chat_closing_key: bool,
    menu_open: bool,
    console_open: bool,
) -> bool {
    typing || chat_closing_key || menu_open || console_open
}

pub fn client_convar(_name: &str) -> String {
    String::new()
}

pub fn nui_host<H: Host>(host: &mut H) -> String {
    host.ini_string("nui_host", "")
}

pub fn devtools_off<H: Host>(host: &mut H) -> bool {
    let word = host.server_convar("vimp_nui_devtools");
    crate::serverui::says(&word) == 0
}

pub fn cs_enabled(cs: &str, server: &str) -> bool {
    !cs.is_empty() && cs != "0" && crate::boot::csharp_for(cs, server)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        calls: Vec<String>,
        clock_have: bool,
        shown_have: bool,
        shown_offset: f64,
        clock_offset: i64,
        now: u64,
        press_result: bool,
        local_phone: Option<&'static str>,
        menu_up: bool,
        tick: u64,
        unit: f32,
        measure: f32,
        convar: String,
        ini: String,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                calls: Vec::new(),
                clock_have: true,
                shown_have: false,
                shown_offset: 0.0,
                clock_offset: 0,
                now: 1000,
                press_result: true,
                local_phone: None,
                menu_up: false,
                tick: 5000,
                unit: 2.0,
                measure: 50.0,
                convar: "0".into(),
                ini: String::new(),
            }
        }
    }

    impl Host for Mock {
        fn log(&mut self, line: String) {
            self.calls.push(format!("log {}", line));
        }
        fn terminate_process(&mut self) {
            self.calls.push("terminate".into());
        }
        fn clock_have(&mut self) -> bool {
            self.clock_have
        }
        fn shown_have(&mut self) -> bool {
            self.shown_have
        }
        fn shown_offset(&mut self) -> f64 {
            self.shown_offset
        }
        fn clock_offset(&mut self) -> i64 {
            self.clock_offset
        }
        fn now_ms(&mut self) -> u64 {
            self.calls.push(format!("now {}", self.now));
            self.now
        }
        fn press(&mut self, vk: i32, ms: u64) -> bool {
            self.calls.push(format!("press {} {}", vk, ms));
            self.press_result
        }
        fn local_phone(&mut self, state: i32) -> Option<&'static str> {
            self.calls.push(format!("phone {}", state));
            self.local_phone
        }
        fn menu_up(&mut self) -> bool {
            self.menu_up
        }
        fn tick_count(&mut self) -> u64 {
            self.calls.push("tick".into());
            self.tick
        }
        fn set_esc_hide_until(&mut self, until: u64) {
            self.calls.push(format!("esc_until {}", until));
        }
        fn open_frontend(&mut self, settings: bool) {
            self.calls.push(format!("frontend {}", settings));
        }
        fn unit_scale(&mut self) -> f32 {
            self.unit
        }
        fn plain_measure(&mut self, text: &str, size: f32) -> f32 {
            self.calls.push(format!("measure {} {}", text, size));
            self.measure
        }
        fn server_convar(&mut self, name: &str) -> String {
            self.calls.push(format!("convar {}", name));
            self.convar.clone()
        }
        fn ini_string(&mut self, key: &str, def: &str) -> String {
            self.calls.push(format!("ini {} {}", key, def));
            self.ini.clone()
        }
    }

    #[test]
    fn quit_logs_then_terminates() {
        let mut h = Mock::new();
        quit(&mut h);
        assert_eq!(
            h.calls,
            vec![
                "log scripts: quit (ExecuteCommand): the game closes".to_string(),
                "terminate".to_string(),
            ]
        );
    }

    #[test]
    fn server_time_requires_clock_and_prefers_shown_offset() {
        let mut h = Mock::new();
        h.clock_have = false;
        assert_eq!(server_time(&mut h), None);
        assert!(h.calls.is_empty());

        let mut h = Mock::new();
        h.clock_offset = 1250;
        assert_eq!(server_time(&mut h), Some(2250));

        let mut h = Mock::new();
        h.clock_offset = 1250;
        h.shown_have = true;
        h.shown_offset = -250.5;
        assert_eq!(server_time(&mut h), Some(749));
    }

    #[test]
    fn press_phone_and_key_use_press_ms() {
        let mut h = Mock::new();
        assert!(press_phone(&mut h));
        assert!(press_key(&mut h, 0x41));
        assert_eq!(h.calls, vec!["press 38 150".to_string(), "press 65 150".to_string()]);
    }

    #[test]
    fn phone_pose_passes_state_and_result() {
        let mut h = Mock::new();
        h.local_phone = Some("no phone");
        assert_eq!(phone_pose(&mut h, 1), Some("no phone"));
        assert_eq!(h.calls, vec!["phone 1".to_string()]);
    }

    #[test]
    fn block_pause_skips_when_menu_up_else_stamps_150ms() {
        let mut h = Mock::new();
        h.menu_up = true;
        block_pause(&mut h);
        assert!(h.calls.is_empty());

        let mut h = Mock::new();
        block_pause(&mut h);
        assert_eq!(h.calls, vec!["tick".to_string(), "esc_until 5150".to_string()]);
    }

    #[test]
    fn open_frontend_forwards_and_measure_uses_rounded_design_units() {
        let mut h = Mock::new();
        open_frontend(&mut h, true);
        let v = measure_resource_text(&mut h, "text", 12.3);
        assert_eq!(h.calls, vec!["frontend true".to_string(), "measure text 25".to_string()]);
        assert_eq!(v, 25.0);
    }

    #[test]
    fn keys_taken_is_any_flag() {
        assert!(!keys_taken(false, false, false, false));
        assert!(keys_taken(true, false, false, false));
        assert!(keys_taken(false, true, false, false));
        assert!(keys_taken(false, false, true, false));
        assert!(keys_taken(false, false, false, true));
    }

    #[test]
    fn client_convar_is_empty_and_nui_host_reads_ini() {
        assert_eq!(client_convar("anything"), "");
        let mut h = Mock::new();
        h.ini = "http://127.0.0.1:9222".into();
        assert_eq!(nui_host(&mut h), "http://127.0.0.1:9222");
        assert_eq!(h.calls, vec!["ini nui_host ".to_string()]);
    }

    #[test]
    fn devtools_off_reads_server_convar_words() {
        let mut h = Mock::new();
        h.convar = "0".into();
        assert!(devtools_off(&mut h));
        h.convar = "Off".into();
        assert!(devtools_off(&mut h));
        h.convar = "1".into();
        assert!(!devtools_off(&mut h));
        h.convar = "maybe".into();
        assert!(!devtools_off(&mut h));
    }

    #[test]
    fn cs_enabled_applies_non_empty_zero_and_allow_list() {
        assert!(!cs_enabled("", "play.example.com:7788"));
        assert!(!cs_enabled("0", "play.example.com:7788"));
        assert!(cs_enabled("1", "play.example.com:7788"));
        assert!(cs_enabled("play.example.com:7788", "play.example.com:7788"));
        assert!(cs_enabled("a:1,PLAY.example.com:7788", "play.example.com:7788"));
        assert!(!cs_enabled("play.example.com", "play.example.com:7788"));
        assert!(!cs_enabled("other:1", "play.example.com:7788"));
    }

    #[test]
    fn nui_wiring_constants_match_legacy() {
        assert!(NUI_INGAME);
        assert_eq!(NUI_CURSOR, 0);
        assert!(NUI_FRAME);
        assert_eq!(PRESS_MS, ESC_HIDE_MS);
        assert_eq!(VK_UP, 0x26);
    }
}
