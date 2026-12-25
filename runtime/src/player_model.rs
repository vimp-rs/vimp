use crate::spawn_flow::{K_MODEL_SAY_MS, K_MODEL_WAIT_MS};

pub const K_CHANGE_PLAYER_PED: u64 = 0x0AB768C90340657C;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModelAsk {
    pub state: i32,
    pub model: u64,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct PlayerModel {
    pub ask: ModelAsk,
    pub last: i32,
    pub story_ped: u64,
    pub model_ped: u64,
    pub stale: bool,
    pub model_broken: bool,
    pub keep_next: u64,
}

impl PlayerModel {
    pub fn new() -> PlayerModel {
        PlayerModel::default()
    }
}

pub trait Host {
    fn now_ms(&mut self) -> u64;
    fn wait_frame(&mut self);
    fn wait_ms(&mut self, ms: u64);
    fn has_model(&mut self, model: u64) -> Option<bool>;
    fn request_model(&mut self, model: u64) -> bool;
    fn model_of(&mut self, e: u64) -> u64;
    fn does_entity_exist(&mut self, e: u64) -> bool;
    fn player_ped(&mut self) -> u64;
    fn player_index(&mut self) -> i32;
    fn is_ped_in_any_vehicle(&mut self, ped: u64) -> bool;
    fn is_entity_dead(&mut self, e: u64) -> bool;
    fn entity_coords(&mut self, e: u64) -> [f32; 3];
    fn entity_heading(&mut self, e: u64) -> f32;
    fn get_entity_health(&mut self, e: u64) -> i32;
    fn get_entity_max_health(&mut self, e: u64) -> i32;
    fn spawn_ped(&mut self, model: u64, pos: [f32; 3], heading: f32) -> (bool, u64);
    fn change_player_ped(&mut self, player: i32, ped: u64) -> bool;
    fn set_mission_entity(&mut self, e: u64);
    fn set_entity_visible(&mut self, e: u64, visible: bool);
    fn set_entity_collision(&mut self, e: u64, on: bool, keep: bool, p4: bool);
    fn freeze_entity_position(&mut self, e: u64, frozen: bool);
    fn set_entity_invincible(&mut self, e: u64, on: bool);
    fn set_entity_coords_no_offset(
        &mut self,
        e: u64,
        pos: [f32; 3],
        a: bool,
        b: bool,
        c: bool,
        heading: f32,
    );
    fn set_entity_heading(&mut self, e: u64, heading: f32);
    fn is_entity_visible(&mut self, e: u64) -> bool;
    fn set_entity_health(&mut self, e: u64, health: i32, source: u64, p4: bool, p5: bool);
    fn delete_ped(&mut self, ped: u64);
    fn delete_entity(&mut self, e: u64);
    fn log(&mut self, line: String);
}

pub fn ask_player_model(state: &mut PlayerModel, model: u64) -> i32 {
    if model == 0 || state.ask.state != 0 {
        return 0;
    }
    state.ask.model = model;
    state.ask.state = 1;
    1
}

pub fn player_model_state(state: &PlayerModel) -> i32 {
    if state.ask.state != 0 {
        1
    } else {
        state.last
    }
}

fn wait_model_for<H: Host>(host: &mut H, broken: &mut bool, model: u64, what: &str) -> bool {
    if *broken {
        return true;
    }
    match host.has_model(model) {
        None => {
            *broken = true;
            host.log(format!(
                "{}: HAS_MODEL_LOADED failed; creating without waiting for the model from now on",
                what
            ));
            return true;
        }
        Some(true) => return true,
        Some(false) => {}
    }
    let t0 = host.now_ms();
    let mut said = t0;
    if !host.request_model(model) {
        *broken = true;
        host.log(format!(
            "{}: REQUEST_MODEL failed; creating without waiting for the model from now on",
            what
        ));
        return true;
    }
    host.log(format!(
        "{}: model 0x{:016X} not loaded yet: asked for it",
        what, model
    ));
    loop {
        host.wait_frame();
        let now = host.now_ms();
        match host.has_model(model) {
            None => {
                *broken = true;
                return true;
            }
            Some(true) => {
                host.log(format!(
                    "{}: model 0x{:016X} loaded after {} ms",
                    what,
                    model,
                    now.wrapping_sub(t0)
                ));
                return true;
            }
            Some(false) => {}
        }
        if now.wrapping_sub(t0) >= K_MODEL_WAIT_MS {
            host.log(format!(
                "{}: model 0x{:016X} still not loaded after {} s: given up",
                what,
                model,
                now.wrapping_sub(t0) / 1000
            ));
            return false;
        }
        if now.wrapping_sub(said) >= K_MODEL_SAY_MS {
            said = now;
            let _ = host.request_model(model);
            host.log(format!(
                "{}: model 0x{:016X} loading, {} s",
                what,
                model,
                now.wrapping_sub(t0) / 1000
            ));
        }
    }
}

pub fn hide_body<H: Host>(host: &mut H, p: u64, hide: bool) {
    host.set_entity_visible(p, !hide);
    host.set_entity_collision(p, !hide, !hide, false);
    host.freeze_entity_position(p, hide);
    host.set_entity_invincible(p, hide);
}

pub fn delete_body<H: Host>(host: &mut H, p: u64) {
    if p == 0 || !host.does_entity_exist(p) {
        return;
    }
    host.set_mission_entity(p);
    host.delete_ped(p);
    if host.does_entity_exist(p) {
        host.delete_entity(p);
    }
}

fn end<H: Host>(host: &mut H, state: &mut PlayerModel, k: u64, ok: bool, why: &str) {
    host.log(format!("player model 0x{:016X}: {}", k, why));
    state.last = if ok { 2 } else { -1 };
    state.ask = ModelAsk::default();
}

pub fn player_model_step<H: Host>(host: &mut H, state: &mut PlayerModel) {
    if state.ask.state != 1 {
        return;
    }
    state.ask.state = 2;
    let k = state.ask.model;
    let cur = host.player_ped();
    if cur == 0 || !host.does_entity_exist(cur) {
        end(host, state, k, false, "no body yet");
        return;
    }
    if host.model_of(cur) == k {
        end(host, state, k, true, "the body is that model already");
        return;
    }
    if host.is_ped_in_any_vehicle(cur) {
        end(
            host,
            state,
            k,
            false,
            "refused in a vehicle (on foot only)",
        );
        return;
    }
    if host.is_entity_dead(cur) {
        end(host, state, k, false, "refused while dead");
        return;
    }
    if state.story_ped != 0
        && host.does_entity_exist(state.story_ped)
        && cur != state.story_ped
        && host.model_of(state.story_ped) == k
    {
        let at = host.entity_coords(cur);
        let hd = host.entity_heading(cur);
        let home = state.story_ped;
        hide_body(host, home, false);
        host.set_entity_coords_no_offset(
            home,
            [at[0], at[1], at[2] + 0.5],
            false,
            false,
            false,
            -1.0,
        );
        let player = host.player_index();
        if !host.change_player_ped(player, home) {
            hide_body(host, home, true);
            end(
                host,
                state,
                k,
                false,
                "the control native failed (guarded)",
            );
            return;
        }
        let mut back = false;
        let mut i = 0;
        while i < 30 && !back {
            back = host.player_ped() == home;
            if !back {
                host.wait_ms(50);
            }
            i += 1;
        }
        if !back {
            hide_body(host, home, true);
            end(
                host,
                state,
                k,
                false,
                "control did not move back to the first body",
            );
            return;
        }
        delete_body(host, cur);
        state.model_ped = 0;
        state.story_ped = 0;
        host.set_entity_coords_no_offset(home, at, false, false, false, -1.0);
        host.set_entity_heading(home, hd);
        state.stale = true;
        end(host, state, k, true, "back in the first body");
        return;
    }
    if !wait_model_for(host, &mut state.model_broken, k, "player model") {
        end(host, state, k, false, "the model did not load");
        return;
    }
    let pos = host.entity_coords(cur);
    let heading = host.entity_heading(cur);
    let hp = host.get_entity_health(cur);
    let (made, np) = host.spawn_ped(k, [pos[0], pos[1], pos[2] + 0.5], heading);
    if !made || np == 0 || !host.does_entity_exist(np) {
        end(host, state, k, false, "the game would not make a ped of it");
        return;
    }
    host.set_entity_visible(np, true);
    host.set_mission_entity(np);
    let player = host.player_index();
    if !host.change_player_ped(player, np) {
        delete_body(host, np);
        end(
            host,
            state,
            k,
            false,
            "the control native failed (guarded): this game build may not have it at that number",
        );
        return;
    }
    let mut moved = false;
    let mut i = 0;
    while i < 30 && !moved {
        moved = host.player_ped() == np;
        if !moved {
            host.wait_ms(50);
        }
        i += 1;
    }
    if !moved {
        delete_body(host, np);
        end(
            host,
            state,
            k,
            false,
            "control did not move to the new ped",
        );
        return;
    }
    if state.model_ped != 0 && cur == state.model_ped {
        delete_body(host, cur);
    } else {
        if state.story_ped == 0 || !host.does_entity_exist(state.story_ped) {
            state.story_ped = cur;
        }
        host.set_mission_entity(cur);
        hide_body(host, cur, true);
    }
    state.model_ped = np;
    host.set_entity_coords_no_offset(np, pos, false, false, false, -1.0);
    host.set_entity_heading(np, heading);
    host.set_entity_visible(np, true);
    if hp > 0 {
        let full = host.get_entity_max_health(np);
        let set = if hp > full { hp } else { full };
        host.set_entity_health(np, set, 0, false, false);
    }
    state.stale = true;
    end(
        host,
        state,
        k,
        true,
        "done: control is in the new ped, the first body is kept hidden",
    );
}

pub fn player_model_keep<H: Host>(host: &mut H, state: &mut PlayerModel, me: u64, now: u64) {
    if state.story_ped == 0 || state.ask.state == 2 {
        return;
    }
    if me == state.story_ped {
        hide_body(host, state.story_ped, false);
        host.log(
            "player model: control is back in the first body (not by SetPlayerModel): shown again"
                .to_string(),
        );
        if state.model_ped != 0 && state.model_ped != me {
            delete_body(host, state.model_ped);
        }
        state.model_ped = 0;
        state.story_ped = 0;
        state.stale = true;
        return;
    }
    if now < state.keep_next {
        return;
    }
    state.keep_next = now.wrapping_add(2000);
    if !host.does_entity_exist(state.story_ped) {
        host.log(
            "player model: the hidden first body is gone (the game dropped it)".to_string(),
        );
        state.story_ped = 0;
        return;
    }
    let c = host.entity_coords(me);
    host.set_entity_coords_no_offset(
        state.story_ped,
        [c[0], c[1], c[2] - 25.0],
        true,
        true,
        false,
        -1.0,
    );
    if host.is_entity_visible(state.story_ped) {
        hide_body(host, state.story_ped, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet, VecDeque};

    struct Mock {
        now: u64,
        wait_frames: u64,
        wait_step: u64,
        wait_ms_calls: Vec<u64>,
        logs: Vec<String>,
        has_model: Option<bool>,
        has_model_seq: VecDeque<Option<bool>>,
        has_model_calls: Vec<u64>,
        request_model_ok: bool,
        request_model_calls: Vec<u64>,
        models: BTreeMap<u64, u64>,
        model_of_calls: Vec<u64>,
        exists: BTreeSet<u64>,
        player_ped: u64,
        player_ped_calls: u32,
        player_index_value: i32,
        in_vehicle: bool,
        in_vehicle_calls: Vec<u64>,
        dead: bool,
        dead_calls: Vec<u64>,
        coords: [f32; 3],
        coords_calls: Vec<u64>,
        heading: f32,
        heading_calls: Vec<u64>,
        health: i32,
        health_calls: Vec<u64>,
        max_health: i32,
        max_health_calls: Vec<u64>,
        spawn_result: (bool, u64),
        spawn_inserts: bool,
        spawn_calls: Vec<(u64, [f32; 3], f32)>,
        change_ok: bool,
        change_switches: bool,
        change_calls: Vec<(i32, u64)>,
        mission_calls: Vec<u64>,
        visible_calls: Vec<(u64, bool)>,
        collision_calls: Vec<(u64, bool, bool, bool)>,
        freeze_calls: Vec<(u64, bool)>,
        invincible_calls: Vec<(u64, bool)>,
        set_coords_calls: Vec<(u64, [f32; 3], bool, bool, bool, f32)>,
        set_heading_calls: Vec<(u64, f32)>,
        entity_visible: bool,
        is_visible_calls: Vec<u64>,
        set_health_calls: Vec<(u64, i32, u64, bool, bool)>,
        delete_ped_removes: bool,
        delete_ped_calls: Vec<u64>,
        delete_entity_calls: Vec<u64>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                now: 0,
                wait_frames: 0,
                wait_step: 0,
                wait_ms_calls: Vec::new(),
                logs: Vec::new(),
                has_model: Some(true),
                has_model_seq: VecDeque::new(),
                has_model_calls: Vec::new(),
                request_model_ok: true,
                request_model_calls: Vec::new(),
                models: BTreeMap::new(),
                model_of_calls: Vec::new(),
                exists: BTreeSet::new(),
                player_ped: 0,
                player_ped_calls: 0,
                player_index_value: 7,
                in_vehicle: false,
                in_vehicle_calls: Vec::new(),
                dead: false,
                dead_calls: Vec::new(),
                coords: [0.0; 3],
                coords_calls: Vec::new(),
                heading: 0.0,
                heading_calls: Vec::new(),
                health: 100,
                health_calls: Vec::new(),
                max_health: 100,
                max_health_calls: Vec::new(),
                spawn_result: (true, 800),
                spawn_inserts: true,
                spawn_calls: Vec::new(),
                change_ok: true,
                change_switches: true,
                change_calls: Vec::new(),
                mission_calls: Vec::new(),
                visible_calls: Vec::new(),
                collision_calls: Vec::new(),
                freeze_calls: Vec::new(),
                invincible_calls: Vec::new(),
                set_coords_calls: Vec::new(),
                set_heading_calls: Vec::new(),
                entity_visible: false,
                is_visible_calls: Vec::new(),
                set_health_calls: Vec::new(),
                delete_ped_removes: false,
                delete_ped_calls: Vec::new(),
                delete_entity_calls: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn wait_frame(&mut self) {
            self.wait_frames += 1;
            self.now = self.now.wrapping_add(self.wait_step);
        }
        fn wait_ms(&mut self, ms: u64) {
            self.wait_ms_calls.push(ms);
            self.now = self.now.wrapping_add(ms);
        }
        fn has_model(&mut self, model: u64) -> Option<bool> {
            self.has_model_calls.push(model);
            match self.has_model_seq.pop_front() {
                Some(v) => v,
                None => self.has_model,
            }
        }
        fn request_model(&mut self, model: u64) -> bool {
            self.request_model_calls.push(model);
            self.request_model_ok
        }
        fn model_of(&mut self, e: u64) -> u64 {
            self.model_of_calls.push(e);
            self.models.get(&e).copied().unwrap_or(0)
        }
        fn does_entity_exist(&mut self, e: u64) -> bool {
            self.exists.contains(&e)
        }
        fn player_ped(&mut self) -> u64 {
            self.player_ped_calls += 1;
            self.player_ped
        }
        fn player_index(&mut self) -> i32 {
            self.player_index_value
        }
        fn is_ped_in_any_vehicle(&mut self, ped: u64) -> bool {
            self.in_vehicle_calls.push(ped);
            self.in_vehicle
        }
        fn is_entity_dead(&mut self, e: u64) -> bool {
            self.dead_calls.push(e);
            self.dead
        }
        fn entity_coords(&mut self, e: u64) -> [f32; 3] {
            self.coords_calls.push(e);
            self.coords
        }
        fn entity_heading(&mut self, e: u64) -> f32 {
            self.heading_calls.push(e);
            self.heading
        }
        fn get_entity_health(&mut self, e: u64) -> i32 {
            self.health_calls.push(e);
            self.health
        }
        fn get_entity_max_health(&mut self, e: u64) -> i32 {
            self.max_health_calls.push(e);
            self.max_health
        }
        fn spawn_ped(&mut self, model: u64, pos: [f32; 3], heading: f32) -> (bool, u64) {
            self.spawn_calls.push((model, pos, heading));
            let (ok, out) = self.spawn_result;
            if ok && out != 0 && self.spawn_inserts {
                self.exists.insert(out);
            }
            (ok, out)
        }
        fn change_player_ped(&mut self, player: i32, ped: u64) -> bool {
            self.change_calls.push((player, ped));
            if self.change_ok && self.change_switches {
                self.player_ped = ped;
            }
            self.change_ok
        }
        fn set_mission_entity(&mut self, e: u64) {
            self.mission_calls.push(e);
        }
        fn set_entity_visible(&mut self, e: u64, visible: bool) {
            self.visible_calls.push((e, visible));
        }
        fn set_entity_collision(&mut self, e: u64, on: bool, keep: bool, p4: bool) {
            self.collision_calls.push((e, on, keep, p4));
        }
        fn freeze_entity_position(&mut self, e: u64, frozen: bool) {
            self.freeze_calls.push((e, frozen));
        }
        fn set_entity_invincible(&mut self, e: u64, on: bool) {
            self.invincible_calls.push((e, on));
        }
        fn set_entity_coords_no_offset(
            &mut self,
            e: u64,
            pos: [f32; 3],
            a: bool,
            b: bool,
            c: bool,
            heading: f32,
        ) {
            self.set_coords_calls.push((e, pos, a, b, c, heading));
        }
        fn set_entity_heading(&mut self, e: u64, heading: f32) {
            self.set_heading_calls.push((e, heading));
        }
        fn is_entity_visible(&mut self, e: u64) -> bool {
            self.is_visible_calls.push(e);
            self.entity_visible
        }
        fn set_entity_health(&mut self, e: u64, health: i32, source: u64, p4: bool, p5: bool) {
            self.set_health_calls.push((e, health, source, p4, p5));
        }
        fn delete_ped(&mut self, ped: u64) {
            self.delete_ped_calls.push(ped);
            if self.delete_ped_removes {
                self.exists.remove(&ped);
            }
        }
        fn delete_entity(&mut self, e: u64) {
            self.delete_entity_calls.push(e);
            self.exists.remove(&e);
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn body_at_cur(role_model: u64, k: u64) -> (PlayerModel, Mock) {
        let mut state = PlayerModel::new();
        assert_eq!(ask_player_model(&mut state, k), 1);
        let mut h = Mock::new();
        h.exists.insert(70);
        h.models.insert(70, role_model);
        h.player_ped = 70;
        h.coords = [1.0, 2.0, 3.0];
        h.heading = 2.0;
        (state, h)
    }

    #[test]
    fn ask_and_player_model_state_track_request_and_last() {
        let mut s = PlayerModel::new();
        assert_eq!(player_model_state(&s), 0);
        assert_eq!(ask_player_model(&mut s, 0), 0);
        assert_eq!(s.ask, ModelAsk::default());
        assert_eq!(ask_player_model(&mut s, 0x10), 1);
        assert_eq!(
            s.ask,
            ModelAsk {
                state: 1,
                model: 0x10
            }
        );
        assert_eq!(player_model_state(&s), 1);
        assert_eq!(ask_player_model(&mut s, 0x11), 0);
        assert_eq!(s.ask.model, 0x10);
        s.ask.state = 2;
        assert_eq!(ask_player_model(&mut s, 0x11), 0);
        s.ask = ModelAsk::default();
        s.last = -1;
        assert_eq!(player_model_state(&s), -1);
        s.last = 2;
        assert_eq!(player_model_state(&s), 2);
    }

    #[test]
    fn player_model_step_ignores_non_asked_states() {
        let mut h = Mock::new();
        let mut s = PlayerModel::new();
        player_model_step(&mut h, &mut s);
        s.ask = ModelAsk {
            state: 2,
            model: 0x10,
        };
        player_model_step(&mut h, &mut s);
        assert_eq!(h.player_ped_calls, 0);
        assert!(h.logs.is_empty());
        assert_eq!(s.last, 0);
    }

    #[test]
    fn player_model_step_reports_no_body_already_same_vehicle_and_dead() {
        let mut s = PlayerModel::new();
        ask_player_model(&mut s, 0x20);
        let mut h = Mock::new();
        player_model_step(&mut h, &mut s);
        assert_eq!(
            h.logs,
            vec!["player model 0x0000000000000020: no body yet"]
        );
        assert_eq!(s.last, -1);
        assert_eq!(s.ask, ModelAsk::default());
        assert_eq!(h.player_ped_calls, 1);
        assert!(h.model_of_calls.is_empty());

        let mut s = PlayerModel::new();
        ask_player_model(&mut s, 0x20);
        let mut h = Mock::new();
        h.player_ped = 5;
        player_model_step(&mut h, &mut s);
        assert_eq!(
            h.logs,
            vec!["player model 0x0000000000000020: no body yet"]
        );
        assert_eq!(s.last, -1);
        assert!(h.model_of_calls.is_empty());

        let mut s = PlayerModel::new();
        ask_player_model(&mut s, 0x20);
        let mut h = Mock::new();
        h.player_ped = 5;
        h.exists.insert(5);
        h.models.insert(5, 0x20);
        player_model_step(&mut h, &mut s);
        assert_eq!(
            h.logs,
            vec!["player model 0x0000000000000020: the body is that model already"]
        );
        assert_eq!(s.last, 2);
        assert_eq!(s.ask, ModelAsk::default());
        assert!(h.in_vehicle_calls.is_empty());

        let mut s = PlayerModel::new();
        ask_player_model(&mut s, 0x20);
        let mut h = Mock::new();
        h.player_ped = 5;
        h.exists.insert(5);
        h.models.insert(5, 0x21);
        h.in_vehicle = true;
        player_model_step(&mut h, &mut s);
        assert_eq!(
            h.logs,
            vec!["player model 0x0000000000000020: refused in a vehicle (on foot only)"]
        );
        assert_eq!(s.last, -1);
        assert!(h.dead_calls.is_empty());

        let mut s = PlayerModel::new();
        ask_player_model(&mut s, 0x20);
        let mut h = Mock::new();
        h.player_ped = 5;
        h.exists.insert(5);
        h.models.insert(5, 0x21);
        h.dead = true;
        player_model_step(&mut h, &mut s);
        assert_eq!(
            h.logs,
            vec!["player model 0x0000000000000020: refused while dead"]
        );
        assert_eq!(s.last, -1);
        assert_eq!(s.ask, ModelAsk::default());
        assert_eq!(h.in_vehicle_calls, vec![5]);
        assert_eq!(h.dead_calls, vec![5]);
    }

    #[test]
    fn player_model_step_returns_to_story_body_on_success() {
        let mut s = PlayerModel::new();
        s.story_ped = 50;
        s.model_ped = 60;
        ask_player_model(&mut s, 0x30);
        let mut h = Mock::new();
        h.exists.extend([50, 60]);
        h.models.insert(60, 0x10);
        h.models.insert(50, 0x30);
        h.player_ped = 60;
        h.coords = [1.0, 2.0, 3.0];
        h.heading = 1.5;
        h.player_index_value = 7;
        player_model_step(&mut h, &mut s);
        assert_eq!(
            h.logs,
            vec!["player model 0x0000000000000030: back in the first body"]
        );
        assert_eq!(s.last, 2);
        assert_eq!(s.ask, ModelAsk::default());
        assert_eq!(s.model_ped, 0);
        assert_eq!(s.story_ped, 0);
        assert!(s.stale);
        assert_eq!(h.visible_calls, vec![(50, true)]);
        assert_eq!(h.collision_calls, vec![(50, true, true, false)]);
        assert_eq!(h.freeze_calls, vec![(50, false)]);
        assert_eq!(h.invincible_calls, vec![(50, false)]);
        assert_eq!(
            h.set_coords_calls,
            vec![
                (50, [1.0, 2.0, 3.5], false, false, false, -1.0),
                (50, [1.0, 2.0, 3.0], false, false, false, -1.0),
            ]
        );
        assert_eq!(h.set_heading_calls, vec![(50, 1.5)]);
        assert_eq!(h.change_calls, vec![(7, 50)]);
        assert_eq!(h.mission_calls, vec![60]);
        assert_eq!(h.delete_ped_calls, vec![60]);
        assert_eq!(h.delete_entity_calls, vec![60]);
        assert!(!h.exists.contains(&60));
        assert_eq!(h.player_ped_calls, 2);
        assert_eq!(h.player_ped, 50);
        assert!(h.wait_ms_calls.is_empty());
    }

    #[test]
    fn player_model_step_back_guards_failure_and_timeout() {
        let mut s = PlayerModel::new();
        s.story_ped = 50;
        s.model_ped = 60;
        ask_player_model(&mut s, 0x30);
        let mut h = Mock::new();
        h.exists.extend([50, 60]);
        h.models.insert(60, 0x10);
        h.models.insert(50, 0x30);
        h.player_ped = 60;
        h.coords = [1.0, 2.0, 3.0];
        h.heading = 1.5;
        h.change_ok = false;
        player_model_step(&mut h, &mut s);
        assert_eq!(
            h.logs,
            vec!["player model 0x0000000000000030: the control native failed (guarded)"]
        );
        assert_eq!(s.last, -1);
        assert_eq!(s.ask, ModelAsk::default());
        assert_eq!(s.story_ped, 50);
        assert_eq!(s.model_ped, 60);
        assert_eq!(h.visible_calls, vec![(50, true), (50, false)]);
        assert_eq!(
            h.collision_calls,
            vec![(50, true, true, false), (50, false, false, false)]
        );
        assert_eq!(h.freeze_calls, vec![(50, false), (50, true)]);
        assert_eq!(h.invincible_calls, vec![(50, false), (50, true)]);
        assert!(h.delete_ped_calls.is_empty());
        assert!(h.wait_ms_calls.is_empty());

        let mut s = PlayerModel::new();
        s.story_ped = 50;
        ask_player_model(&mut s, 0x30);
        let mut h = Mock::new();
        h.exists.extend([50, 60]);
        h.models.insert(50, 0x30);
        h.models.insert(60, 0x10);
        h.player_ped = 60;
        h.coords = [1.0, 2.0, 3.0];
        h.heading = 1.5;
        h.change_ok = true;
        h.change_switches = false;
        player_model_step(&mut h, &mut s);
        assert_eq!(
            h.logs,
            vec!["player model 0x0000000000000030: control did not move back to the first body"]
        );
        assert_eq!(s.last, -1);
        assert_eq!(s.ask, ModelAsk::default());
        assert_eq!(h.wait_ms_calls, vec![50; 30]);
        assert_eq!(h.player_ped_calls, 31);
        assert_eq!(h.player_ped, 60);
        assert!(h.delete_ped_calls.is_empty());
        assert_eq!(h.visible_calls, vec![(50, true), (50, false)]);
        assert_eq!(h.freeze_calls, vec![(50, false), (50, true)]);
    }

    #[test]
    fn player_model_step_makes_new_ped_hides_first_body_and_sets_health() {
        let (mut s, mut h) = body_at_cur(0x20, 0x40);
        h.health = 80;
        h.max_health = 100;
        h.spawn_result = (true, 800);
        h.spawn_inserts = true;
        h.change_ok = true;
        h.change_switches = true;
        player_model_step(&mut h, &mut s);
        assert_eq!(
            h.logs,
            vec!["player model 0x0000000000000040: done: control is in the new ped, the first body is kept hidden"]
        );
        assert_eq!(s.last, 2);
        assert_eq!(s.ask, ModelAsk::default());
        assert_eq!(s.story_ped, 70);
        assert_eq!(s.model_ped, 800);
        assert!(s.stale);
        assert_eq!(h.spawn_calls, vec![(0x40, [1.0, 2.0, 3.5], 2.0)]);
        assert_eq!(h.visible_calls, vec![(800, true), (70, false), (800, true)]);
        assert_eq!(h.collision_calls, vec![(70, false, false, false)]);
        assert_eq!(h.freeze_calls, vec![(70, true)]);
        assert_eq!(h.invincible_calls, vec![(70, true)]);
        assert_eq!(h.mission_calls, vec![800, 70]);
        assert_eq!(h.change_calls, vec![(7, 800)]);
        assert_eq!(
            h.set_coords_calls,
            vec![(800, [1.0, 2.0, 3.0], false, false, false, -1.0)]
        );
        assert_eq!(h.set_heading_calls, vec![(800, 2.0)]);
        assert_eq!(h.health_calls, vec![70]);
        assert_eq!(h.max_health_calls, vec![800]);
        assert_eq!(h.set_health_calls, vec![(800, 100, 0, false, false)]);
        assert_eq!(h.player_ped_calls, 2);
        assert_eq!(h.player_ped, 800);
        assert!(h.wait_ms_calls.is_empty());
    }

    #[test]
    fn player_model_step_clamps_health_skips_zero_and_deletes_previous_copy() {
        let (mut s, mut h) = body_at_cur(0x20, 0x40);
        h.health = 150;
        h.max_health = 100;
        player_model_step(&mut h, &mut s);
        assert_eq!(h.set_health_calls, vec![(800, 150, 0, false, false)]);

        let (mut s, mut h) = body_at_cur(0x20, 0x40);
        h.health = 0;
        player_model_step(&mut h, &mut s);
        assert!(h.health_calls == vec![70]);
        assert!(h.max_health_calls.is_empty());
        assert!(h.set_health_calls.is_empty());
        assert_eq!(s.model_ped, 800);

        let mut s = PlayerModel::new();
        s.model_ped = 70;
        ask_player_model(&mut s, 0x40);
        let mut h = Mock::new();
        h.exists.insert(70);
        h.models.insert(70, 0x20);
        h.player_ped = 70;
        h.coords = [1.0, 2.0, 3.0];
        h.heading = 2.0;
        h.spawn_result = (true, 800);
        h.change_ok = true;
        h.change_switches = true;
        player_model_step(&mut h, &mut s);
        assert_eq!(s.story_ped, 0);
        assert_eq!(s.model_ped, 800);
        assert_eq!(h.visible_calls, vec![(800, true), (800, true)]);
        assert!(h.freeze_calls.is_empty());
        assert!(h.collision_calls.is_empty());
        assert!(h.invincible_calls.is_empty());
        assert_eq!(h.mission_calls, vec![800, 70]);
        assert_eq!(h.delete_ped_calls, vec![70]);
        assert_eq!(h.delete_entity_calls, vec![70]);
        assert!(!h.exists.contains(&70));
    }

    #[test]
    fn player_model_step_reports_spawn_and_control_failures() {
        let (mut s, mut h) = body_at_cur(0x20, 0x40);
        h.spawn_result = (true, 0);
        player_model_step(&mut h, &mut s);
        assert_eq!(
            h.logs,
            vec!["player model 0x0000000000000040: the game would not make a ped of it"]
        );
        assert_eq!(s.last, -1);
        assert_eq!(s.ask, ModelAsk::default());
        assert!(h.change_calls.is_empty());
        assert!(h.mission_calls.is_empty());

        let (mut s, mut h) = body_at_cur(0x20, 0x40);
        h.spawn_result = (false, 800);
        player_model_step(&mut h, &mut s);
        assert_eq!(
            h.logs,
            vec!["player model 0x0000000000000040: the game would not make a ped of it"]
        );
        assert_eq!(s.last, -1);
        assert!(h.change_calls.is_empty());

        let (mut s, mut h) = body_at_cur(0x20, 0x40);
        h.spawn_result = (true, 801);
        h.spawn_inserts = false;
        player_model_step(&mut h, &mut s);
        assert_eq!(
            h.logs,
            vec!["player model 0x0000000000000040: the game would not make a ped of it"]
        );
        assert!(h.change_calls.is_empty());

        let (mut s, mut h) = body_at_cur(0x20, 0x40);
        h.spawn_result = (true, 800);
        h.change_ok = false;
        player_model_step(&mut h, &mut s);
        assert_eq!(
            h.logs,
            vec!["player model 0x0000000000000040: the control native failed (guarded): this game build may not have it at that number"]
        );
        assert_eq!(s.last, -1);
        assert_eq!(s.ask, ModelAsk::default());
        assert_eq!(s.story_ped, 0);
        assert_eq!(s.model_ped, 0);
        assert!(!s.stale);
        assert_eq!(h.delete_ped_calls, vec![800]);
        assert_eq!(h.delete_entity_calls, vec![800]);
        assert!(!h.exists.contains(&800));

        let (mut s, mut h) = body_at_cur(0x20, 0x40);
        h.spawn_result = (true, 800);
        h.change_ok = true;
        h.change_switches = false;
        player_model_step(&mut h, &mut s);
        assert_eq!(
            h.logs,
            vec!["player model 0x0000000000000040: control did not move to the new ped"]
        );
        assert_eq!(s.last, -1);
        assert_eq!(s.ask, ModelAsk::default());
        assert_eq!(s.story_ped, 0);
        assert_eq!(s.model_ped, 0);
        assert_eq!(h.wait_ms_calls, vec![50; 30]);
        assert_eq!(h.player_ped_calls, 31);
        assert_eq!(h.delete_ped_calls, vec![800]);
        assert_eq!(h.delete_entity_calls, vec![800]);
    }

    #[test]
    fn player_model_step_waits_for_model_with_progress_timeout_and_broken_paths() {
        let (mut s, mut h) = body_at_cur(0x20, 0x40);
        h.has_model = Some(false);
        h.wait_step = 60_000;
        h.spawn_result = (false, 0);
        player_model_step(&mut h, &mut s);
        assert_eq!(
            h.logs,
            vec![
                "player model: model 0x0000000000000040 not loaded yet: asked for it",
                "player model: model 0x0000000000000040 still not loaded after 60 s: given up",
                "player model 0x0000000000000040: the model did not load",
            ]
        );
        assert_eq!(h.wait_frames, 1);
        assert_eq!(h.request_model_calls, vec![0x40]);
        assert!(h.spawn_calls.is_empty());
        assert_eq!(s.last, -1);
        assert_eq!(s.ask, ModelAsk::default());
        assert!(!s.model_broken);

        let (mut s, mut h) = body_at_cur(0x20, 0x40);
        h.has_model_seq.push_back(Some(false));
        h.has_model_seq.push_back(Some(false));
        h.has_model_seq.push_back(Some(true));
        h.wait_step = 1_000;
        h.spawn_result = (false, 0);
        player_model_step(&mut h, &mut s);
        assert_eq!(
            h.logs,
            vec![
                "player model: model 0x0000000000000040 not loaded yet: asked for it",
                "player model: model 0x0000000000000040 loading, 1 s",
                "player model: model 0x0000000000000040 loaded after 2000 ms",
                "player model 0x0000000000000040: the game would not make a ped of it",
            ]
        );
        assert_eq!(h.wait_frames, 2);
        assert_eq!(h.request_model_calls, vec![0x40, 0x40]);
        assert_eq!(h.has_model_calls, vec![0x40, 0x40, 0x40]);

        let (mut s, mut h) = body_at_cur(0x20, 0x40);
        s.model_broken = true;
        h.has_model = None;
        h.spawn_result = (false, 0);
        player_model_step(&mut h, &mut s);
        assert!(h.has_model_calls.is_empty());
        assert!(h.request_model_calls.is_empty());
        assert_eq!(h.spawn_calls.len(), 1);
        assert_eq!(
            h.logs,
            vec!["player model 0x0000000000000040: the game would not make a ped of it"]
        );
    }

    #[test]
    fn wait_model_for_faults_and_broken_latch() {
        let mut h = Mock::new();
        let mut broken = true;
        h.has_model = None;
        assert!(wait_model_for(&mut h, &mut broken, 0x10, "player model"));
        assert!(h.has_model_calls.is_empty());
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        let mut broken = false;
        h.has_model = None;
        assert!(wait_model_for(&mut h, &mut broken, 0x10, "player model"));
        assert!(broken);
        assert_eq!(
            h.logs,
            vec!["player model: HAS_MODEL_LOADED failed; creating without waiting for the model from now on"]
        );
        assert!(h.request_model_calls.is_empty());

        let mut h = Mock::new();
        let mut broken = false;
        h.has_model = Some(false);
        h.request_model_ok = false;
        assert!(wait_model_for(&mut h, &mut broken, 0x10, "player model"));
        assert!(broken);
        assert_eq!(h.has_model_calls, vec![0x10]);
        assert_eq!(h.request_model_calls, vec![0x10]);
        assert_eq!(
            h.logs,
            vec!["player model: REQUEST_MODEL failed; creating without waiting for the model from now on"]
        );
        assert_eq!(h.wait_frames, 0);

        let mut h = Mock::new();
        let mut broken = false;
        h.has_model_seq.push_back(Some(false));
        h.has_model_seq.push_back(None);
        h.wait_step = 250;
        assert!(wait_model_for(&mut h, &mut broken, 0x10, "player model"));
        assert!(broken);
        assert_eq!(h.wait_frames, 1);
        assert_eq!(h.has_model_calls, vec![0x10, 0x10]);
        assert_eq!(
            h.logs,
            vec!["player model: model 0x0000000000000010 not loaded yet: asked for it"]
        );

        let mut h = Mock::new();
        let mut broken = false;
        h.has_model = Some(true);
        assert!(wait_model_for(&mut h, &mut broken, 0x10, "player model"));
        assert!(!broken);
        assert_eq!(h.has_model_calls, vec![0x10]);
        assert!(h.request_model_calls.is_empty());
        assert!(h.logs.is_empty());
        assert_eq!(h.wait_frames, 0);
    }

    #[test]
    fn player_model_keep_returns_control_shows_and_deletes_masks() {
        let mut h = Mock::new();
        let mut s = PlayerModel::new();
        player_model_keep(&mut h, &mut s, 50, 0);
        s.ask.state = 2;
        s.story_ped = 50;
        player_model_keep(&mut h, &mut s, 50, 0);
        assert!(h.logs.is_empty());
        assert!(h.visible_calls.is_empty());

        let mut s = PlayerModel::new();
        s.story_ped = 50;
        s.model_ped = 60;
        let mut h = Mock::new();
        h.exists.extend([50, 60]);
        player_model_keep(&mut h, &mut s, 50, 0);
        assert_eq!(
            h.logs,
            vec!["player model: control is back in the first body (not by SetPlayerModel): shown again"]
        );
        assert_eq!(h.visible_calls, vec![(50, true)]);
        assert_eq!(h.collision_calls, vec![(50, true, true, false)]);
        assert_eq!(h.freeze_calls, vec![(50, false)]);
        assert_eq!(h.invincible_calls, vec![(50, false)]);
        assert_eq!(h.mission_calls, vec![60]);
        assert_eq!(h.delete_ped_calls, vec![60]);
        assert_eq!(h.delete_entity_calls, vec![60]);
        assert!(!h.exists.contains(&60));
        assert_eq!(s.model_ped, 0);
        assert_eq!(s.story_ped, 0);
        assert!(s.stale);
        assert!(h.coords_calls.is_empty());

        let mut s = PlayerModel::new();
        s.story_ped = 50;
        s.model_ped = 50;
        let mut h = Mock::new();
        h.exists.insert(50);
        player_model_keep(&mut h, &mut s, 50, 0);
        assert!(h.mission_calls.is_empty());
        assert_eq!(s.model_ped, 0);
        assert_eq!(s.story_ped, 0);
    }

    #[test]
    fn player_model_keep_follows_story_body_and_drops_missing_story() {
        let mut h = Mock::new();
        let mut s = PlayerModel::new();
        s.story_ped = 50;
        h.exists.insert(50);
        h.coords = [1.0, 2.0, 3.0];
        h.entity_visible = true;
        player_model_keep(&mut h, &mut s, 60, 100);
        assert_eq!(s.keep_next, 2100);
        assert_eq!(h.coords_calls, vec![60]);
        assert_eq!(
            h.set_coords_calls,
            vec![(50, [1.0, 2.0, -22.0], true, true, false, -1.0)]
        );
        assert_eq!(h.is_visible_calls, vec![50]);
        assert_eq!(h.visible_calls, vec![(50, false)]);
        assert_eq!(h.collision_calls, vec![(50, false, false, false)]);
        assert_eq!(h.freeze_calls, vec![(50, true)]);
        assert_eq!(h.invincible_calls, vec![(50, true)]);
        assert_eq!(s.story_ped, 50);

        player_model_keep(&mut h, &mut s, 60, 2099);
        assert_eq!(s.keep_next, 2100);
        assert_eq!(h.coords_calls, vec![60]);
        assert_eq!(h.is_visible_calls, vec![50]);

        h.entity_visible = false;
        player_model_keep(&mut h, &mut s, 60, 2100);
        assert_eq!(s.keep_next, 4100);
        assert_eq!(h.coords_calls, vec![60, 60]);
        assert_eq!(h.is_visible_calls, vec![50, 50]);
        assert_eq!(h.visible_calls, vec![(50, false)]);

        let mut h = Mock::new();
        let mut s = PlayerModel::new();
        s.story_ped = 50;
        s.model_ped = 60;
        player_model_keep(&mut h, &mut s, 60, 100);
        assert_eq!(
            h.logs,
            vec!["player model: the hidden first body is gone (the game dropped it)"]
        );
        assert_eq!(s.story_ped, 0);
        assert_eq!(s.model_ped, 60);
        assert_eq!(s.keep_next, 2100);
        assert!(h.coords_calls.is_empty());
        assert!(h.set_coords_calls.is_empty());
    }

    #[test]
    fn hide_body_and_delete_body_direct_contracts() {
        let mut h = Mock::new();
        hide_body(&mut h, 5, true);
        hide_body(&mut h, 5, false);
        assert_eq!(h.visible_calls, vec![(5, false), (5, true)]);
        assert_eq!(
            h.collision_calls,
            vec![(5, false, false, false), (5, true, true, false)]
        );
        assert_eq!(h.freeze_calls, vec![(5, true), (5, false)]);
        assert_eq!(h.invincible_calls, vec![(5, true), (5, false)]);

        let mut h = Mock::new();
        delete_body(&mut h, 0);
        delete_body(&mut h, 10);
        assert!(h.mission_calls.is_empty());

        let mut h = Mock::new();
        h.exists.insert(20);
        h.delete_ped_removes = true;
        delete_body(&mut h, 20);
        assert_eq!(h.mission_calls, vec![20]);
        assert_eq!(h.delete_ped_calls, vec![20]);
        assert!(h.delete_entity_calls.is_empty());
        assert!(!h.exists.contains(&20));

        let mut h = Mock::new();
        h.exists.insert(21);
        h.delete_ped_removes = false;
        delete_body(&mut h, 21);
        assert_eq!(h.mission_calls, vec![21]);
        assert_eq!(h.delete_ped_calls, vec![21]);
        assert_eq!(h.delete_entity_calls, vec![21]);
        assert!(!h.exists.contains(&21));
    }
}
