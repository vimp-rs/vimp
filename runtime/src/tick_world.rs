use crate::pass_tick::{set_step, PassState};

pub trait Host {
    fn freeroam_step(&mut self, me: u64, now: u64);
    fn game_hud_step(&mut self);
    fn phone_step(&mut self, me: u64, now: u64);
    fn nui_cursor_taken(&mut self) -> bool;
    fn game_mouse_blocked_by(&mut self) -> String;
    fn mouseblock_step(&mut self, cursor_taken: bool, blocked_by: String, now: u64);
    fn syscursor_step(&mut self, now: u64);
    fn player_model_keep(&mut self, me: u64, now: u64);
    fn population_step(&mut self, me: u64, now: u64);
    fn clearworld_step(&mut self, me: u64, now: u64);
    fn mapreveal_step(&mut self, me: u64, now: u64);
    fn frontend_step(&mut self);
    fn npcsync_step(&mut self, me: u64, now: u64);
    fn carry_step(&mut self, me: u64, now: u64);
    fn held_item(&mut self) -> u64;
    fn gearsync_step(&mut self, me: u64, held: u64, now: u64);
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
    fn pedbody_step(&mut self, now: u64);
}

pub fn tick_world<H: Host>(host: &mut H, state: &mut PassState, me: u64, now: u64) {
    set_step(state, "freeroam");
    host.freeroam_step(me, now);
    host.game_hud_step();
    host.phone_step(me, now);
    set_step(state, "mouse");
    let cursor = host.nui_cursor_taken();
    let blocked_by = host.game_mouse_blocked_by();
    host.mouseblock_step(cursor, blocked_by, now);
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
    set_step(state, "scripts");
    host.pedbody_step(now);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        events: Vec<String>,
        cursor: bool,
        blocked: String,
        held: u64,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                events: Vec::new(),
                cursor: false,
                blocked: String::new(),
                held: 0,
            }
        }
    }

    impl Host for Mock {
        fn freeroam_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("freeroam {} {}", me, now));
        }
        fn game_hud_step(&mut self) {
            self.events.push("gamehud".into());
        }
        fn phone_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("phone {} {}", me, now));
        }
        fn nui_cursor_taken(&mut self) -> bool {
            self.events.push("cursor".into());
            self.cursor
        }
        fn game_mouse_blocked_by(&mut self) -> String {
            self.events.push("blocked_by".into());
            self.blocked.clone()
        }
        fn mouseblock_step(&mut self, cursor_taken: bool, blocked_by: String, now: u64) {
            self.events.push(format!(
                "mouseblock {} [{}] {}",
                cursor_taken, blocked_by, now
            ));
        }
        fn syscursor_step(&mut self, now: u64) {
            self.events.push(format!("syscursor {}", now));
        }
        fn player_model_keep(&mut self, me: u64, now: u64) {
            self.events.push(format!("model {} {}", me, now));
        }
        fn population_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("population {} {}", me, now));
        }
        fn clearworld_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("clearworld {} {}", me, now));
        }
        fn mapreveal_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("mapreveal {} {}", me, now));
        }
        fn frontend_step(&mut self) {
            self.events.push("frontend".into());
        }
        fn npcsync_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("npcsync {} {}", me, now));
        }
        fn carry_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("carry {} {}", me, now));
        }
        fn held_item(&mut self) -> u64 {
            self.events.push("held".into());
            self.held
        }
        fn gearsync_step(&mut self, me: u64, held: u64, now: u64) {
            self.events.push(format!("gear {} {} {}", me, held, now));
        }
        fn lookat_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("lookat {} {}", me, now));
        }
        fn grimesync_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("grime {} {}", me, now));
        }
        fn typingsync_step(&mut self, now: u64) {
            self.events.push(format!("typing {}", now));
        }
        fn ridesync_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("ride {} {}", me, now));
        }
        fn emotesync_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("emote {} {}", me, now));
        }
        fn indoorsync_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("indoor {} {}", me, now));
        }
        fn towsync_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("tow {} {}", me, now));
        }
        fn fuelsync_step(&mut self, now: u64) {
            self.events.push(format!("fuel {}", now));
        }
        fn slowmo_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("slowmo {} {}", me, now));
        }
        fn input_frame(&mut self, me: u64, now: u64) {
            self.events.push(format!("input {} {}", me, now));
        }
        fn actionprobe_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("actionprobe {} {}", me, now));
        }
        fn gamescripts_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("gamescripts {} {}", me, now));
        }
        fn pedbody_step(&mut self, now: u64) {
            self.events.push(format!("pedbody {}", now));
        }
    }

    #[test]
    fn world_steps_run_in_order_from_freeroam_through_pedbody() {
        let mut h = Mock::new();
        h.blocked = "page".into();
        h.held = 0xABC;
        let mut s = PassState::default();
        tick_world(&mut h, &mut s, 55, 1000);
        assert_eq!(s.step, "scripts");
        assert_eq!(
            h.events,
            vec![
                "freeroam 55 1000".to_string(),
                "gamehud".to_string(),
                "phone 55 1000".to_string(),
                "cursor".to_string(),
                "blocked_by".to_string(),
                "mouseblock false [page] 1000".to_string(),
                "syscursor 1000".to_string(),
                "model 55 1000".to_string(),
                "population 55 1000".to_string(),
                "clearworld 55 1000".to_string(),
                "mapreveal 55 1000".to_string(),
                "frontend".to_string(),
                "npcsync 55 1000".to_string(),
                "carry 55 1000".to_string(),
                "held".to_string(),
                "gear 55 2748 1000".to_string(),
                "lookat 55 1000".to_string(),
                "grime 55 1000".to_string(),
                "typing 1000".to_string(),
                "ride 55 1000".to_string(),
                "emote 55 1000".to_string(),
                "indoor 55 1000".to_string(),
                "tow 55 1000".to_string(),
                "fuel 1000".to_string(),
                "slowmo 55 1000".to_string(),
                "input 55 1000".to_string(),
                "actionprobe 55 1000".to_string(),
                "gamescripts 55 1000".to_string(),
                "pedbody 1000".to_string(),
            ]
        );
    }

    #[test]
    fn cursor_taken_and_zero_held_item_flow_into_their_steps() {
        let mut h = Mock::new();
        h.cursor = true;
        let mut s = PassState::default();
        tick_world(&mut h, &mut s, 0, 7);
        assert_eq!(h.events[5], "mouseblock true [] 7");
        assert_eq!(h.events[15], "gear 0 0 7");
        assert_eq!(s.step, "scripts");
    }

    #[test]
    fn earlier_step_label_is_replaced_with_scripts() {
        let mut h = Mock::new();
        let mut s = PassState {
            step: "stale".into(),
            ..Default::default()
        };
        tick_world(&mut h, &mut s, 55, 1000);
        assert_eq!(s.step, "scripts");
        assert_eq!(h.events.len(), 29);
    }
}
