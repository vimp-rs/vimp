use crate::draw_commands;
use crate::loadscreen_close::{self, UiCloseState};
use crate::pass_tick::{set_step, PassState};

pub trait Host: loadscreen_close::Host + draw_commands::Host {
    fn pause_hud(&mut self) -> bool;
    fn ui_draw(&mut self, me: u64, me_valid: bool, now: u64);
    fn settings_frame(&mut self, now: u64);
    fn console_frame(&mut self, now: u64);
}

pub fn tick_ui<H: Host>(
    host: &mut H,
    state: &mut PassState,
    close: &mut UiCloseState,
    pause_hide_hud: bool,
    me: u64,
    me_valid: bool,
    now: u64,
) {
    set_step(state, "ui");
    loadscreen_close::ui_close_frame(host, close, pause_hide_hud, now);
    host.ui_draw(me, me_valid, now);
    let pause = host.pause_hud();
    draw_commands::draw_resource_commands(host, pause);
    set_step(state, "settings");
    host.settings_frame(now);
    set_step(state, "console");
    host.console_frame(now);
    set_step(state, "none: our pass had ended");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resource_draw::{Command, Kind};

    struct Mock {
        events: Vec<String>,
        menu: bool,
        pause: bool,
        loadscreen: bool,
        joined: bool,
        refused: bool,
        dropped: bool,
        usable: bool,
        manual: bool,
        commands: Vec<Command>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                events: Vec::new(),
                menu: false,
                pause: false,
                loadscreen: false,
                joined: false,
                refused: false,
                dropped: false,
                usable: true,
                manual: false,
                commands: Vec::new(),
            }
        }
    }

    impl loadscreen_close::Host for Mock {
        fn menu_up(&mut self) -> bool {
            self.events.push("menu_up".into());
            self.menu
        }
        fn set_pause_hud(&mut self, on: bool) {
            self.events.push(format!("set_pause_hud {}", on));
            self.pause = on;
        }
        fn loadscreen_up(&mut self) -> bool {
            self.events.push("loadscreen_up".into());
            self.loadscreen
        }
        fn join_screen_done(&mut self) -> bool {
            self.events.push("join_screen_done".into());
            self.joined
        }
        fn refused_not_empty(&mut self) -> bool {
            self.events.push("refused".into());
            self.refused
        }
        fn lost_dropped(&mut self) -> bool {
            self.events.push("dropped".into());
            self.dropped
        }
        fn nui_usable(&mut self) -> bool {
            self.events.push("usable".into());
            self.usable
        }
        fn loadscreen_manual(&mut self) -> bool {
            self.events.push("manual".into());
            self.manual
        }
        fn loadscreen_close(&mut self, why: &'static str) {
            self.events.push(format!("close {}", why));
        }
        fn set_loadscreen(&mut self, on: bool) {
            self.events.push(format!("set_loadscreen {}", on));
            self.loadscreen = on;
        }
        fn block_game_input(&mut self) {
            self.events.push("block_game_input".into());
        }
    }

    impl draw_commands::Host for Mock {
        fn draw_commands(&mut self) -> Vec<Command> {
            self.events.push("draw_commands".into());
            self.commands.clone()
        }
        fn unit(&mut self, v: f32) -> f32 {
            self.events.push(format!("unit {:.2}", v));
            v
        }
        fn plain_measure(&mut self, text: &str, size: f32) -> f32 {
            self.events.push(format!("measure {} {:.2}", text, size));
            10.0
        }
        fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, colour: u32, alpha: f32) {
            self.events.push(format!(
                "rect {:.1} {:.1} {:.1} {:.1} {:06X} {:.2}",
                x, y, w, h, colour, alpha
            ));
        }
        fn plain(&mut self, text: &str, x: f32, y: f32, size: f32, colour: u32, alpha: f32) {
            self.events.push(format!(
                "plain {} {:.1} {:.1} {:.1} {:06X} {:.2}",
                text, x, y, size, colour, alpha
            ));
        }
    }

    impl Host for Mock {
        fn pause_hud(&mut self) -> bool {
            self.events.push("pause_hud".into());
            self.pause
        }
        fn ui_draw(&mut self, me: u64, me_valid: bool, now: u64) {
            self.events.push(format!("ui_draw {} {} {}", me, me_valid, now));
        }
        fn settings_frame(&mut self, now: u64) {
            self.events.push(format!("settings_frame {}", now));
        }
        fn console_frame(&mut self, now: u64) {
            self.events.push(format!("console_frame {}", now));
        }
    }

    #[test]
    fn clean_frame_draws_resources_then_settings_console_and_ends_pass() {
        let mut h = Mock::new();
        h.commands.push(Command {
            kind: Kind::Rect,
            x: 1.0,
            y: 2.0,
            width: 3.0,
            height: 4.0,
            colour: 0x112233,
            alpha: 0.5,
            ..Default::default()
        });
        let mut s = PassState::default();
        let mut close = UiCloseState::default();
        tick_ui(&mut h, &mut s, &mut close, false, 55, true, 900);
        assert_eq!(s.step, "none: our pass had ended");
        assert_eq!(
            h.events,
            vec![
                "set_pause_hud false".to_string(),
                "loadscreen_up".to_string(),
                "loadscreen_up".to_string(),
                "set_loadscreen false".to_string(),
                "ui_draw 55 true 900".to_string(),
                "pause_hud".to_string(),
                "draw_commands".to_string(),
                "unit 1.00".to_string(),
                "unit 2.00".to_string(),
                "unit 3.00".to_string(),
                "unit 4.00".to_string(),
                "rect 1.0 2.0 3.0 4.0 112233 0.50".to_string(),
                "settings_frame 900".to_string(),
                "console_frame 900".to_string(),
            ]
        );
    }

    #[test]
    fn pause_hud_skips_resource_draws_but_still_draws_ui_and_menus() {
        let mut h = Mock::new();
        h.menu = true;
        h.commands.push(Command {
            kind: Kind::Rect,
            x: 1.0,
            y: 2.0,
            width: 3.0,
            height: 4.0,
            colour: 0x112233,
            alpha: 0.5,
            ..Default::default()
        });
        let mut s = PassState::default();
        let mut close = UiCloseState::default();
        tick_ui(&mut h, &mut s, &mut close, true, 55, true, 900);
        assert_eq!(s.step, "none: our pass had ended");
        assert!(h.events.contains(&"set_pause_hud true".to_string()));
        assert!(h.events.contains(&"ui_draw 55 true 900".to_string()));
        assert!(!h.events.contains(&"draw_commands".to_string()));
        assert_eq!(
            &h.events[h.events.len() - 2..],
            &["settings_frame 900".to_string(), "console_frame 900".to_string()]
        );
    }

    #[test]
    fn loadscreen_up_blocks_input_forces_pause_hud_and_applies_close_reason() {
        let mut h = Mock::new();
        h.loadscreen = true;
        h.refused = true;
        h.usable = false;
        let mut s = PassState::default();
        let mut close = UiCloseState::default();
        tick_ui(&mut h, &mut s, &mut close, false, 55, false, 900);
        assert_eq!(s.step, "none: our pass had ended");
        assert!(h.events.contains(&"set_pause_hud true".to_string()));
        assert!(h.events.contains(&"block_game_input".to_string()));
        assert!(h.events.iter().any(|e| e.starts_with("close ")));
        assert!(h.events.contains(&"loadscreen_up".to_string()));
        assert!(!h.events.contains(&"draw_commands".to_string()));
        assert_eq!(s.step, "none: our pass had ended");
    }
}
