use crate::pass_tick::{set_step, PassState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadOutcome {
    Lobby,
    Continue,
}

pub trait Host {
    fn ui_prepare_frame(&mut self, now: u64);
    fn scripts_begin_draw_frame(&mut self);
    fn player_ped(&mut self) -> u64;
    fn world_ready(&mut self, me: u64, me_valid: bool) -> bool;
    fn lobby_step(&mut self, world_up: bool, now: u64) -> bool;
    fn pausekeep_menu_up(&mut self) -> bool;
    fn console_step(&mut self, now: u64);
    fn lobby_draw(&mut self, menu_up: bool);
    fn settings_frame(&mut self, now: u64);
    fn console_frame(&mut self, now: u64);
    fn pausekeep_step(&mut self, me: u64, now: u64);
    fn receive_all(&mut self, now: u64);
    fn clock_have(&mut self) -> bool;
    fn clock_offset(&mut self) -> i64;
    fn shown_clock_step(&mut self, offset: i64, now: u64);
    fn chat_queue_step(&mut self);
    fn freeroam_step(&mut self, me: u64, now: u64);
    fn game_hud_step(&mut self);
    fn phone_step(&mut self, me: u64, now: u64);
    fn nui_cursor_taken(&mut self) -> bool;
    fn scripts_mouse_blocked(&mut self) -> bool;
    fn mouseblock_step(&mut self, under_page: bool, by_scripts: bool, now: u64);
    fn syscursor_step(&mut self, now: u64);
    fn player_model_keep(&mut self, me: u64, now: u64);
    fn population_step(&mut self, me: u64, now: u64);
    fn clearworld_step(&mut self, me: u64, now: u64);
    fn mapreveal_step(&mut self, me: u64, now: u64);
    fn frontend_step(&mut self);
    fn npcsync_step(&mut self, me: u64, now: u64);
    fn carry_step(&mut self, me: u64, now: u64);
    fn gearsync_step(&mut self, me: u64, held: u64, now: u64);
    fn held_item(&mut self) -> u64;
    fn lookat_step(&mut self, me: u64, now: u64);
    fn grimesync_step(&mut self, me: u64, now: u64);
    fn typingsync_step(&mut self, now: u64);
    fn ridesync_step(&mut self, me: u64, now: u64);
    fn emotesync_step(&mut self, me: u64, now: u64);
    fn indoorsync_step(&mut self, me: u64, now: u64);
    fn towsync_step(&mut self, me: u64, now: u64);
    fn fuelsync_step(&mut self, now: u64);
    fn slowmo_step(&mut self, me: u64, now: u64);
    fn input_frame(&mut self, me: u64, now: u64);
    fn actionprobe_step(&mut self, me: u64, now: u64);
    fn gamescripts_step(&mut self, me: u64, now: u64);
    fn set_car_me(&mut self, me: u64);
    fn scripts_tick(&mut self);
    fn playerbones_tick(&mut self);
    fn pedbody_step(&mut self, now: u64);
    fn native_prompts_tick(&mut self);
    fn nui_ingame(&mut self) -> bool;
    fn game_in_front(&mut self) -> bool;
    fn nui_keyboard_taken(&mut self) -> bool;
    fn nui_focused(&mut self) -> bool;
    fn nui_keeping_input(&mut self) -> bool;
    fn nui_helper_focused(&mut self) -> bool;
    fn voice_frame(&mut self, me: u64, now: u64, focused: bool);
    fn lips_frame(&mut self, now: u64);
    fn personal_step(&mut self, me: u64, now: u64);
}

pub fn tick_head<H: Host>(
    host: &mut H,
    state: &mut PassState,
    now: u64,
) -> HeadOutcome {
    host.ui_prepare_frame(now);
    host.scripts_begin_draw_frame();
    let me = host.player_ped();
    let world_up = host.world_ready(me, me != 0);
    let lobby_on = host.lobby_step(world_up, now);
    if lobby_on {
        set_step(state, "lobby");
        host.console_step(now);
        let menu_up = host.pausekeep_menu_up();
        host.lobby_draw(menu_up);
        host.settings_frame(now);
        host.console_frame(now);
        return HeadOutcome::Lobby;
    }
    set_step(state, "pause");
    host.pausekeep_step(me, now);
    set_step(state, "receive");
    host.receive_all(now);
    if host.clock_have() {
        let offset = host.clock_offset();
        host.shown_clock_step(offset, now);
    }
    set_step(state, "chat");
    host.chat_queue_step();
    set_step(state, "console");
    host.console_step(now);
    set_step(state, "freeroam");
    host.freeroam_step(me, now);
    host.game_hud_step();
    host.phone_step(me, now);
    set_step(state, "mouse");
    let cursor = host.nui_cursor_taken();
    let blocked = host.scripts_mouse_blocked();
    host.mouseblock_step(cursor, blocked, now);
    host.syscursor_step(now);
    host.player_model_keep(me, now);
    host.population_step(me, now);
    host.clearworld_step(me, now);
    host.mapreveal_step(me, now);
    host.frontend_step();
    host.npcsync_step(me, now);
    host.carry_step(me, now);
    let held = host.held_item();
    host.gearsync_step(me, held, now);
    host.lookat_step(me, now);
    host.grimesync_step(me, now);
    host.typingsync_step(now);
    host.ridesync_step(me, now);
    host.emotesync_step(me, now);
    host.indoorsync_step(me, now);
    host.towsync_step(me, now);
    host.fuelsync_step(now);
    host.slowmo_step(me, now);
    host.input_frame(me, now);
    host.actionprobe_step(me, now);
    host.gamescripts_step(me, now);
    host.set_car_me(me);
    set_step(state, "scripts");
    host.scripts_tick();
    host.playerbones_tick();
    host.pedbody_step(now);
    host.native_prompts_tick();
    set_step(state, "voice");
    let voice_focus = if host.nui_ingame() {
        host.game_in_front() && !host.nui_keyboard_taken()
    } else if host.game_in_front() {
        true
    } else {
        host.nui_focused() && host.nui_keeping_input() && host.nui_helper_focused()
    };
    host.voice_frame(me, now, voice_focus);
    set_step(state, "lips");
    host.lips_frame(now);
    set_step(state, "personal");
    host.personal_step(me, now);
    HeadOutcome::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        calls: Vec<String>,
        lobby_on: bool,
        menu_up: bool,
        clock_have: bool,
        clock_offset: i64,
        cursor: bool,
        blocked: bool,
        held: u64,
        ingame: bool,
        front: bool,
        keyboard: bool,
        focused: bool,
        keeping: bool,
        helper: bool,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                calls: Vec::new(),
                lobby_on: false,
                menu_up: false,
                clock_have: false,
                clock_offset: -250,
                cursor: false,
                blocked: false,
                held: 0x77,
                ingame: true,
                front: true,
                keyboard: false,
                focused: false,
                keeping: false,
                helper: false,
            }
        }

        fn record(&mut self, line: String) {
            self.calls.push(line);
        }
    }

    impl Host for Mock {
        fn ui_prepare_frame(&mut self, now: u64) {
            self.record(format!("ui_prepare_frame {now}"));
        }
        fn scripts_begin_draw_frame(&mut self) {
            self.record("scripts_begin_draw_frame".into());
        }
        fn player_ped(&mut self) -> u64 {
            self.record("player_ped".into());
            55
        }
        fn world_ready(&mut self, me: u64, me_valid: bool) -> bool {
            self.record(format!("world_ready {me} {me_valid}"));
            true
        }
        fn lobby_step(&mut self, world_up: bool, now: u64) -> bool {
            self.record(format!("lobby_step {world_up} {now}"));
            self.lobby_on
        }
        fn pausekeep_menu_up(&mut self) -> bool {
            self.record("pausekeep_menu_up".into());
            self.menu_up
        }
        fn console_step(&mut self, now: u64) {
            self.record(format!("console_step {now}"));
        }
        fn lobby_draw(&mut self, menu_up: bool) {
            self.record(format!("lobby_draw {menu_up}"));
        }
        fn settings_frame(&mut self, now: u64) {
            self.record(format!("settings_frame {now}"));
        }
        fn console_frame(&mut self, now: u64) {
            self.record(format!("console_frame {now}"));
        }
        fn pausekeep_step(&mut self, me: u64, now: u64) {
            self.record(format!("pausekeep_step {me} {now}"));
        }
        fn receive_all(&mut self, now: u64) {
            self.record(format!("receive_all {now}"));
        }
        fn clock_have(&mut self) -> bool {
            self.record("clock_have".into());
            self.clock_have
        }
        fn clock_offset(&mut self) -> i64 {
            self.record("clock_offset".into());
            self.clock_offset
        }
        fn shown_clock_step(&mut self, offset: i64, now: u64) {
            self.record(format!("shown_clock_step {offset} {now}"));
        }
        fn chat_queue_step(&mut self) {
            self.record("chat_queue_step".into());
        }
        fn freeroam_step(&mut self, me: u64, now: u64) {
            self.record(format!("freeroam_step {me} {now}"));
        }
        fn game_hud_step(&mut self) {
            self.record("game_hud_step".into());
        }
        fn phone_step(&mut self, me: u64, now: u64) {
            self.record(format!("phone_step {me} {now}"));
        }
        fn nui_cursor_taken(&mut self) -> bool {
            self.record("nui_cursor_taken".into());
            self.cursor
        }
        fn scripts_mouse_blocked(&mut self) -> bool {
            self.record("scripts_mouse_blocked".into());
            self.blocked
        }
        fn mouseblock_step(&mut self, under_page: bool, by_scripts: bool, now: u64) {
            self.record(format!("mouseblock_step {under_page} {by_scripts} {now}"));
        }
        fn syscursor_step(&mut self, now: u64) {
            self.record(format!("syscursor_step {now}"));
        }
        fn player_model_keep(&mut self, me: u64, now: u64) {
            self.record(format!("player_model_keep {me} {now}"));
        }
        fn population_step(&mut self, me: u64, now: u64) {
            self.record(format!("population_step {me} {now}"));
        }
        fn clearworld_step(&mut self, me: u64, now: u64) {
            self.record(format!("clearworld_step {me} {now}"));
        }
        fn mapreveal_step(&mut self, me: u64, now: u64) {
            self.record(format!("mapreveal_step {me} {now}"));
        }
        fn frontend_step(&mut self) {
            self.record("frontend_step".into());
        }
        fn npcsync_step(&mut self, me: u64, now: u64) {
            self.record(format!("npcsync_step {me} {now}"));
        }
        fn carry_step(&mut self, me: u64, now: u64) {
            self.record(format!("carry_step {me} {now}"));
        }
        fn gearsync_step(&mut self, me: u64, held: u64, now: u64) {
            self.record(format!("gearsync_step {me} {held} {now}"));
        }
        fn held_item(&mut self) -> u64 {
            self.record("held_item".into());
            self.held
        }
        fn lookat_step(&mut self, me: u64, now: u64) {
            self.record(format!("lookat_step {me} {now}"));
        }
        fn grimesync_step(&mut self, me: u64, now: u64) {
            self.record(format!("grimesync_step {me} {now}"));
        }
        fn typingsync_step(&mut self, now: u64) {
            self.record(format!("typingsync_step {now}"));
        }
        fn ridesync_step(&mut self, me: u64, now: u64) {
            self.record(format!("ridesync_step {me} {now}"));
        }
        fn emotesync_step(&mut self, me: u64, now: u64) {
            self.record(format!("emotesync_step {me} {now}"));
        }
        fn indoorsync_step(&mut self, me: u64, now: u64) {
            self.record(format!("indoorsync_step {me} {now}"));
        }
        fn towsync_step(&mut self, me: u64, now: u64) {
            self.record(format!("towsync_step {me} {now}"));
        }
        fn fuelsync_step(&mut self, now: u64) {
            self.record(format!("fuelsync_step {now}"));
        }
        fn slowmo_step(&mut self, me: u64, now: u64) {
            self.record(format!("slowmo_step {me} {now}"));
        }
        fn input_frame(&mut self, me: u64, now: u64) {
            self.record(format!("input_frame {me} {now}"));
        }
        fn actionprobe_step(&mut self, me: u64, now: u64) {
            self.record(format!("actionprobe_step {me} {now}"));
        }
        fn gamescripts_step(&mut self, me: u64, now: u64) {
            self.record(format!("gamescripts_step {me} {now}"));
        }
        fn set_car_me(&mut self, me: u64) {
            self.record(format!("set_car_me {me}"));
        }
        fn scripts_tick(&mut self) {
            self.record("scripts_tick".into());
        }
        fn playerbones_tick(&mut self) {
            self.record("playerbones_tick".into());
        }
        fn pedbody_step(&mut self, now: u64) {
            self.record(format!("pedbody_step {now}"));
        }
        fn native_prompts_tick(&mut self) {
            self.record("native_prompts_tick".into());
        }
        fn nui_ingame(&mut self) -> bool {
            self.record("nui_ingame".into());
            self.ingame
        }
        fn game_in_front(&mut self) -> bool {
            self.record("game_in_front".into());
            self.front
        }
        fn nui_keyboard_taken(&mut self) -> bool {
            self.record("nui_keyboard_taken".into());
            self.keyboard
        }
        fn nui_focused(&mut self) -> bool {
            self.record("nui_focused".into());
            self.focused
        }
        fn nui_keeping_input(&mut self) -> bool {
            self.record("nui_keeping_input".into());
            self.keeping
        }
        fn nui_helper_focused(&mut self) -> bool {
            self.record("nui_helper_focused".into());
            self.helper
        }
        fn voice_frame(&mut self, me: u64, now: u64, focused: bool) {
            self.record(format!("voice_frame {me} {now} {focused}"));
        }
        fn lips_frame(&mut self, now: u64) {
            self.record(format!("lips_frame {now}"));
        }
        fn personal_step(&mut self, me: u64, now: u64) {
            self.record(format!("personal_step {me} {now}"));
        }
    }

    #[test]
    fn lobby_branch_returns_after_lobby_draw_console_and_settings() {
        let mut h = Mock::new();
        h.lobby_on = true;
        h.menu_up = true;
        let mut s = PassState::default();
        assert_eq!(tick_head(&mut h, &mut s, 1234), HeadOutcome::Lobby);
        assert_eq!(s.step, "lobby");
        assert_eq!(
            h.calls,
            vec![
                "ui_prepare_frame 1234".to_string(),
                "scripts_begin_draw_frame".to_string(),
                "player_ped".to_string(),
                "world_ready 55 true".to_string(),
                "lobby_step true 1234".to_string(),
                "console_step 1234".to_string(),
                "pausekeep_menu_up".to_string(),
                "lobby_draw true".to_string(),
                "settings_frame 1234".to_string(),
                "console_frame 1234".to_string(),
            ]
        );
    }

    #[test]
    fn online_path_runs_ordered_systems_and_reaches_personal() {
        let mut h = Mock::new();
        h.clock_have = true;
        h.cursor = true;
        h.blocked = true;
        let mut s = PassState::default();
        assert_eq!(tick_head(&mut h, &mut s, 2000), HeadOutcome::Continue);
        assert_eq!(s.step, "personal");
        assert_eq!(
            h.calls,
            vec![
                "ui_prepare_frame 2000".to_string(),
                "scripts_begin_draw_frame".to_string(),
                "player_ped".to_string(),
                "world_ready 55 true".to_string(),
                "lobby_step true 2000".to_string(),
                "pausekeep_step 55 2000".to_string(),
                "receive_all 2000".to_string(),
                "clock_have".to_string(),
                "clock_offset".to_string(),
                "shown_clock_step -250 2000".to_string(),
                "chat_queue_step".to_string(),
                "console_step 2000".to_string(),
                "freeroam_step 55 2000".to_string(),
                "game_hud_step".to_string(),
                "phone_step 55 2000".to_string(),
                "nui_cursor_taken".to_string(),
                "scripts_mouse_blocked".to_string(),
                "mouseblock_step true true 2000".to_string(),
                "syscursor_step 2000".to_string(),
                "player_model_keep 55 2000".to_string(),
                "population_step 55 2000".to_string(),
                "clearworld_step 55 2000".to_string(),
                "mapreveal_step 55 2000".to_string(),
                "frontend_step".to_string(),
                "npcsync_step 55 2000".to_string(),
                "carry_step 55 2000".to_string(),
                "held_item".to_string(),
                "gearsync_step 55 119 2000".to_string(),
                "lookat_step 55 2000".to_string(),
                "grimesync_step 55 2000".to_string(),
                "typingsync_step 2000".to_string(),
                "ridesync_step 55 2000".to_string(),
                "emotesync_step 55 2000".to_string(),
                "indoorsync_step 55 2000".to_string(),
                "towsync_step 55 2000".to_string(),
                "fuelsync_step 2000".to_string(),
                "slowmo_step 55 2000".to_string(),
                "input_frame 55 2000".to_string(),
                "actionprobe_step 55 2000".to_string(),
                "gamescripts_step 55 2000".to_string(),
                "set_car_me 55".to_string(),
                "scripts_tick".to_string(),
                "playerbones_tick".to_string(),
                "pedbody_step 2000".to_string(),
                "native_prompts_tick".to_string(),
                "nui_ingame".to_string(),
                "game_in_front".to_string(),
                "nui_keyboard_taken".to_string(),
                "voice_frame 55 2000 true".to_string(),
                "lips_frame 2000".to_string(),
                "personal_step 55 2000".to_string(),
            ]
        );
    }

    #[test]
    fn missing_clock_skips_offset_read_and_step() {
        let mut h = Mock::new();
        let mut s = PassState::default();
        assert_eq!(tick_head(&mut h, &mut s, 3000), HeadOutcome::Continue);
        assert!(!h.calls.iter().any(|c| c.starts_with("clock_offset")));
        assert!(!h.calls.iter().any(|c| c.starts_with("shown_clock_step")));
        let clock = h.calls.iter().position(|c| c == "clock_have").unwrap();
        assert_eq!(h.calls[clock + 1], "chat_queue_step");
    }

    #[test]
    fn voice_focus_uses_ingame_rule_and_helper_rule() {
        let mut h = Mock::new();
        let mut s = PassState::default();
        tick_head(&mut h, &mut s, 10);
        assert!(h.calls.contains(&"voice_frame 55 10 true".to_string()));

        let mut h = Mock::new();
        h.ingame = true;
        h.front = true;
        h.keyboard = true;
        let mut s = PassState::default();
        tick_head(&mut h, &mut s, 10);
        assert!(h.calls.contains(&"voice_frame 55 10 false".to_string()));
        assert!(!h.calls.iter().any(|c| c == "nui_focused"));

        let mut h = Mock::new();
        h.ingame = false;
        h.front = false;
        h.focused = true;
        h.keeping = true;
        h.helper = true;
        let mut s = PassState::default();
        tick_head(&mut h, &mut s, 10);
        assert!(h.calls.contains(&"voice_frame 55 10 true".to_string()));

        let mut h = Mock::new();
        h.ingame = false;
        h.front = true;
        h.focused = false;
        let mut s = PassState::default();
        tick_head(&mut h, &mut s, 10);
        assert!(h.calls.contains(&"voice_frame 55 10 true".to_string()));
        assert!(!h.calls.iter().any(|c| c == "nui_keeping_input"));
    }
}
