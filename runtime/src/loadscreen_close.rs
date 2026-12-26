use crate::loadscreen;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UiCloseState {
    pub in_at: u64,
}

pub trait Host {
    fn menu_up(&mut self) -> bool;
    fn set_pause_hud(&mut self, on: bool);
    fn loadscreen_up(&mut self) -> bool;
    fn join_screen_done(&mut self) -> bool;
    fn refused_not_empty(&mut self) -> bool;
    fn lost_dropped(&mut self) -> bool;
    fn nui_usable(&mut self) -> bool;
    fn loadscreen_manual(&mut self) -> bool;
    fn loadscreen_close(&mut self, why: &'static str);
    fn set_loadscreen(&mut self, on: bool);
    fn block_game_input(&mut self);
}

pub fn ui_close_frame<H: Host>(
    host: &mut H,
    st: &mut UiCloseState,
    pause_hide_hud: bool,
    now: u64,
) {
    let pause = pause_hide_hud && host.menu_up();
    host.set_pause_hud(pause);
    if host.loadscreen_up() {
        if host.join_screen_done() && st.in_at == 0 {
            st.in_at = now;
        }
        let out = host.refused_not_empty() || host.lost_dropped() || !host.nui_usable();
        let manual = host.loadscreen_manual();
        let c = loadscreen::decide(manual, out, st.in_at, now);
        if c != loadscreen::Close::No {
            host.loadscreen_close(loadscreen::close_why(c));
        }
    }
    let loadscreen_up = host.loadscreen_up();
    host.set_loadscreen(loadscreen_up);
    if loadscreen_up {
        host.set_pause_hud(true);
        host.block_game_input();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        calls: Vec<String>,
        menu: bool,
        load_ups: Vec<bool>,
        joined: bool,
        refused: bool,
        dropped: bool,
        usable: bool,
        manual: bool,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                calls: Vec::new(),
                menu: false,
                load_ups: vec![false, false],
                joined: false,
                refused: false,
                dropped: false,
                usable: true,
                manual: false,
            }
        }

        fn next_up(&mut self) -> bool {
            if self.load_ups.len() > 1 {
                self.load_ups.remove(0)
            } else {
                self.load_ups[0]
            }
        }
    }

    impl Host for Mock {
        fn menu_up(&mut self) -> bool {
            self.calls.push("menu_up".into());
            self.menu
        }
        fn set_pause_hud(&mut self, on: bool) {
            self.calls.push(format!("set_pause_hud {}", on));
        }
        fn loadscreen_up(&mut self) -> bool {
            self.calls.push("loadscreen_up".into());
            self.next_up()
        }
        fn join_screen_done(&mut self) -> bool {
            self.calls.push("join_screen_done".into());
            self.joined
        }
        fn refused_not_empty(&mut self) -> bool {
            self.calls.push("refused_not_empty".into());
            self.refused
        }
        fn lost_dropped(&mut self) -> bool {
            self.calls.push("lost_dropped".into());
            self.dropped
        }
        fn nui_usable(&mut self) -> bool {
            self.calls.push("nui_usable".into());
            self.usable
        }
        fn loadscreen_manual(&mut self) -> bool {
            self.calls.push("loadscreen_manual".into());
            self.manual
        }
        fn loadscreen_close(&mut self, why: &'static str) {
            self.calls.push(format!("loadscreen_close {}", why));
        }
        fn set_loadscreen(&mut self, on: bool) {
            self.calls.push(format!("set_loadscreen {}", on));
        }
        fn block_game_input(&mut self) {
            self.calls.push("block_game_input".into());
        }
    }

    #[test]
    fn paused_hud_follows_config_and_menu_and_no_loadscreen_stays_free() {
        let mut h = Mock::new();
        h.menu = true;
        let mut st = UiCloseState::default();
        ui_close_frame(&mut h, &mut st, true, 1000);
        assert_eq!(
            h.calls,
            vec![
                "menu_up",
                "set_pause_hud true",
                "loadscreen_up",
                "loadscreen_up",
                "set_loadscreen false"
            ]
        );

        let mut h = Mock::new();
        h.menu = true;
        ui_close_frame(&mut h, &mut st, false, 1000);
        assert!(h.calls.contains(&"set_pause_hud false".to_string()));
        assert_eq!(st.in_at, 0);
    }

    #[test]
    fn join_screen_done_stamps_first_frame_once_and_closes_in() {
        let mut h = Mock::new();
        h.load_ups = vec![true, false];
        h.joined = true;
        let mut st = UiCloseState::default();
        ui_close_frame(&mut h, &mut st, false, 5000);
        assert_eq!(st.in_at, 5000);
        assert_eq!(
            h.calls,
            vec![
                "set_pause_hud false",
                "loadscreen_up",
                "join_screen_done",
                "refused_not_empty",
                "lost_dropped",
                "nui_usable",
                "loadscreen_manual",
                "loadscreen_close the player is in",
                "loadscreen_up",
                "set_loadscreen false",
            ]
        );

        let mut h = Mock::new();
        h.load_ups = vec![true, true];
        h.joined = true;
        h.manual = true;
        let mut st = UiCloseState { in_at: 4000 };
        ui_close_frame(&mut h, &mut st, false, 5000);
        assert_eq!(st.in_at, 4000);
        assert!(!h.calls.iter().any(|c| c.starts_with("loadscreen_close")));
        assert!(h.calls.contains(&"set_loadscreen true".to_string()));
        assert_eq!(h.calls.last().unwrap(), "block_game_input");
        assert_eq!(
            h.calls.iter().filter(|c| *c == "set_pause_hud true").count(),
            1
        );

        let mut h = Mock::new();
        h.load_ups = vec![true, true];
        h.joined = true;
        h.manual = true;
        let mut st = UiCloseState { in_at: 4000 };
        ui_close_frame(&mut h, &mut st, false, 184000);
        assert!(h
            .calls
            .contains(&"loadscreen_close its script never closed it".to_string()));
    }

    #[test]
    fn refused_short_circuits_the_out_checks_and_closes_immediately() {
        let mut h = Mock::new();
        h.load_ups = vec![true, false];
        h.refused = true;
        let mut st = UiCloseState::default();
        ui_close_frame(&mut h, &mut st, false, 100);
        assert_eq!(
            h.calls,
            vec![
                "set_pause_hud false",
                "loadscreen_up",
                "join_screen_done",
                "refused_not_empty",
                "loadscreen_manual",
                "loadscreen_close the server refused the player, or the connection dropped",
                "loadscreen_up",
                "set_loadscreen false",
            ]
        );
        assert_eq!(st.in_at, 0);
    }

    #[test]
    fn dropped_or_unusable_nui_counts_as_out_and_pause_hud_true_when_loadscreen_shows() {
        let mut h = Mock::new();
        h.load_ups = vec![true, true];
        h.dropped = true;
        h.usable = false;
        let mut st = UiCloseState::default();
        ui_close_frame(&mut h, &mut st, true, 10);
        assert!(h.calls.contains(&"lost_dropped".to_string()));
        assert!(!h.calls.contains(&"nui_usable".to_string()));
        assert!(h.calls.contains(&"set_pause_hud true".to_string()));
        assert_eq!(h.calls.last().unwrap(), "block_game_input");
        assert!(h.calls.contains(&"loadscreen_close the server refused the player, or the connection dropped".to_string()));

        let mut h = Mock::new();
        h.load_ups = vec![true, true];
        h.usable = false;
        ui_close_frame(&mut h, &mut st, true, 20);
        assert!(h.calls.contains(&"nui_usable".to_string()));
        assert!(h.calls.contains(&"set_loadscreen true".to_string()));

        let mut h = Mock::new();
        h.load_ups = vec![true, true];
        h.joined = true;
        h.manual = true;
        ui_close_frame(&mut h, &mut st, false, 30);
        assert_eq!(h.calls.iter().filter(|c| *c == "set_pause_hud true").count(), 1);
    }
}
