use crate::player_model::{self, PlayerModel};
use crate::props::{self, ScriptProps};
use crate::script_jobs::{self, ScriptJobs};
use crate::spawn_flow::{self, SpawnFlow};

#[derive(Default)]
pub struct WorkerState {
    pub jobs: ScriptJobs,
    pub props: ScriptProps,
    pub flow: SpawnFlow,
    pub model: PlayerModel,
    pub car_me: u64,
}

pub trait Host: script_jobs::Host + props::Host + player_model::Host {}

impl<T: script_jobs::Host + props::Host + player_model::Host> Host for T {}

pub fn spawn_worker_frame<H: Host>(host: &mut H, state: &mut WorkerState) {
    if state.jobs.car_ask != 0 && state.car_me != 0 {
        script_jobs::car_step(host, &mut state.jobs, state.car_me);
    }
    script_jobs::script_car_step(host, &mut state.jobs);
    props::script_prop_step(host, &mut state.props);
    spawn_flow::spawn_job_step(host, &mut state.flow);
    player_model::player_model_step(host, &mut state.model);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote_cleanup;
    use crate::remote_timing;
    use crate::spawn_flow::SpawnRemote;

    struct Mock {
        calls: Vec<String>,
        now: u64,
        frames: i32,
        room: bool,
        is_vehicle: bool,
        has: Option<bool>,
        ped: u64,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                calls: Vec::new(),
                now: 1000,
                frames: 0,
                room: false,
                is_vehicle: false,
                has: Some(true),
                ped: 0,
            }
        }
    }

    impl remote_timing::Host for Mock {
        fn shared_now(&mut self, now: u64) -> u32 {
            self.calls.push(format!("shared_now {}", now));
            now as u32
        }
        fn entity_speed(&mut self, net: u16) -> f32 {
            self.calls.push(format!("net_speed {}", net));
            0.0
        }
    }
    impl spawn_flow::Host for Mock {
        fn now_ms(&mut self) -> u64 {
            self.calls.push("now_ms".into());
            self.now
        }
        fn wait_frame(&mut self) {
            self.calls.push("wait_frame".into());
            self.frames += 1;
        }
        fn remote(&mut self, id: u16) -> Option<SpawnRemote> {
            self.calls.push(format!("remote {}", id));
            None
        }
        fn has_model(&mut self, model: u64) -> Option<bool> {
            self.calls.push(format!("sf_has_model {}", model));
            self.has
        }
        fn request_model(&mut self, model: u64) -> bool {
            self.calls.push(format!("sf_request_model {}", model));
            true
        }
        fn spawn_vehicle(&mut self, model: u64, pos: [f32; 3], heading: f32) -> (bool, u64) {
            self.calls.push(format!("spawn_vehicle {} {:?} {}", model, pos, heading));
            (false, 0)
        }
        fn spawn_ped(&mut self, model: u64, pos: [f32; 3], heading: f32) -> (bool, u64) {
            self.calls.push(format!("sf_spawn_ped {} {:?} {}", model, pos, heading));
            (false, 0)
        }
        fn spot_taken(&mut self, id: u16, at: [f32; 3]) -> Option<String> {
            self.calls.push(format!("spot_taken {} {:?}", id, at));
            None
        }
        fn clear_for_copy(&mut self, id: u16, at: [f32; 3]) {
            self.calls.push(format!("clear_for_copy {} {:?}", id, at));
        }
        fn newcars_room(&mut self, what: &str) -> bool {
            self.calls.push(format!("newcars_room {}", what));
            self.room
        }
        fn newcars_made(&mut self, v: u64) {
            self.calls.push(format!("newcars_made {}", v));
        }
        fn open_doors(&mut self, v: u64, what: &str) {
            self.calls.push(format!("open_doors {} {}", v, what));
        }
        fn does_entity_exist(&mut self, e: u64) -> bool {
            self.calls.push(format!("sf_exists {}", e));
            false
        }
        fn set_mission_entity(&mut self, v: u64) {
            self.calls.push(format!("sf_mission {}", v));
        }
        fn set_invincible(&mut self, v: u64) {
            self.calls.push(format!("sf_invincible {}", v));
        }
        fn set_engine_on(&mut self, v: u64) {
            self.calls.push(format!("sf_engine {}", v));
        }
        fn delete_copy(&mut self, _gone: &mut remote_cleanup::CleanupRemote) {
            self.calls.push("delete_copy".into());
        }
        fn log(&mut self, line: String) {
            self.calls.push(format!("sf_log {}", line));
        }
    }

    impl script_jobs::Host for Mock {
        fn is_model_a_vehicle(&mut self, model: u64) -> bool {
            self.calls.push(format!("is_model_a_vehicle {}", model));
            self.is_vehicle
        }
        fn is_ped_in_any_vehicle(&mut self, ped: u64) -> bool {
            self.calls.push(format!("sj_in_vehicle {}", ped));
            false
        }
        fn entity_coords(&mut self, ped: u64) -> [f32; 3] {
            self.calls.push(format!("sj_coords {}", ped));
            [0.0; 3]
        }
        fn entity_heading(&mut self, ped: u64) -> f32 {
            self.calls.push(format!("sj_heading {}", ped));
            0.0
        }
        fn set_ped_into_vehicle(&mut self, me: u64, v: u64, seat: i32) {
            self.calls.push(format!("sj_into {} {} {}", me, v, seat));
        }
        fn notice(&mut self, strong: &str, rest: &str, colour: u32) {
            self.calls.push(format!("notice {} {} {:#X}", strong, rest, colour));
        }
        fn ped_model_ok(&mut self, model: u64) -> Option<bool> {
            self.calls.push(format!("ped_model_ok {}", model));
            self.has
        }
        fn spawn_ped_guarded(&mut self, model: u64, pos: [f32; 3], heading: f32) -> Option<u64> {
            self.calls.push(format!("sj_spawn_ped {} {:?} {}", model, pos, heading));
            None
        }
        fn delete_body(&mut self, ped: u64) {
            self.calls.push(format!("delete_body {}", ped));
        }
        fn ped_orders_ok(&mut self, ped: u64) -> Result<(), &'static str> {
            self.calls.push(format!("ped_orders_ok {}", ped));
            Ok(())
        }
        fn my_vehicle(&mut self, v: u64) -> bool {
            self.calls.push(format!("my_vehicle {}", v));
            false
        }
        fn vehicle_max_passengers(&mut self, v: u64) -> Option<i32> {
            self.calls.push(format!("max_passengers {}", v));
            Some(4)
        }
        fn ped_in_seat(&mut self, v: u64, seat: i32) -> u64 {
            self.calls.push(format!("ped_in_seat {} {}", v, seat));
            0
        }
        fn newcars_before_delete(&mut self, v: u64) {
            self.calls.push(format!("newcars_before_delete {}", v));
        }
        fn invoke_delete_vehicle(&mut self, v: u64) {
            self.calls.push(format!("invoke_delete_vehicle {}", v));
        }
        fn delete_entity(&mut self, v: u64) {
            self.calls.push(format!("sj_delete_entity {}", v));
        }
    }

    impl props::Host for Mock {
        fn now_ms(&mut self) -> u64 {
            self.calls.push("p_now_ms".into());
            self.now
        }
        fn wait_frame(&mut self) {
            self.calls.push("p_wait_frame".into());
        }
        fn model_valid(&mut self, model: u64) -> Option<bool> {
            self.calls.push(format!("p_model_valid {}", model));
            Some(false)
        }
        fn has_model(&mut self, model: u64) -> Option<bool> {
            self.calls.push(format!("p_has_model {}", model));
            self.has
        }
        fn request_model(&mut self, model: u64) -> bool {
            self.calls.push(format!("p_request_model {}", model));
            true
        }
        fn guarded_spawn_object(&mut self, model: u64, pos: [f32; 3]) -> Option<u64> {
            self.calls.push(format!("p_spawn_object {} {:?}", model, pos));
            None
        }
        fn invoke_model_hide(
            &mut self,
            native: u64,
            pos: [f32; 3],
            radius: f32,
            model: u64,
            include_scripts: bool,
        ) -> bool {
            self.calls.push(format!(
                "invoke_model_hide {} {:?} {} {} {}",
                native, pos, radius, model, include_scripts
            ));
            true
        }
        fn set_mission_entity(&mut self, e: u64) {
            self.calls.push(format!("p_mission {}", e));
        }
        fn set_entity_rotation(&mut self, e: u64, rot: [f32; 3], order: i32, dynamic: bool) {
            self.calls.push(format!("p_rot {} {:?} {} {}", e, rot, order, dynamic));
        }
        fn freeze_entity_position(&mut self, e: u64, frozen: bool) {
            self.calls.push(format!("p_freeze {} {}", e, frozen));
        }
        fn set_entity_collision(&mut self, e: u64, on: bool, keep: bool, p4: bool) {
            self.calls.push(format!("p_collision {} {} {} {}", e, on, keep, p4));
        }
        fn set_entity_load_collision_flag(&mut self, e: u64, on: bool) {
            self.calls.push(format!("p_collision_flag {} {}", e, on));
        }
        fn set_entity_invincible(&mut self, e: u64, on: bool) {
            self.calls.push(format!("p_invincible {} {}", e, on));
        }
        fn set_entity_can_be_damaged(&mut self, e: u64, on: bool) {
            self.calls.push(format!("p_damaged {} {}", e, on));
        }
        fn set_entity_visible(&mut self, e: u64, visible: bool) {
            self.calls.push(format!("p_visible {} {}", e, visible));
        }
        fn set_entity_lod_dist(&mut self, e: u64, dist: i32) {
            self.calls.push(format!("p_lod {} {}", e, dist));
        }
        fn does_entity_exist(&mut self, e: u64) -> bool {
            self.calls.push(format!("p_exists {}", e));
            false
        }
        fn delete_object(&mut self, o: u64) {
            self.calls.push(format!("delete_object {}", o));
        }
        fn delete_entity(&mut self, e: u64) {
            self.calls.push(format!("p_delete_entity {}", e));
        }
        fn propsync_made(&mut self, object: u64, model: u64, ticket: i32) {
            self.calls.push(format!("propsync_made {} {} {}", object, model, ticket));
        }
        fn player_ped(&mut self) -> u64 {
            self.calls.push("p_player_ped".into());
            self.ped
        }
        fn entity_coords(&mut self, e: u64) -> [f32; 3] {
            self.calls.push(format!("p_coords {}", e));
            [0.0; 3]
        }
        fn log(&mut self, line: String) {
            self.calls.push(format!("p_log {}", line));
        }
    }

    impl player_model::Host for Mock {
        fn now_ms(&mut self) -> u64 {
            self.calls.push("m_now_ms".into());
            self.now
        }
        fn wait_frame(&mut self) {
            self.calls.push("m_wait_frame".into());
            self.frames += 1;
        }
        fn wait_ms(&mut self, ms: u64) {
            self.calls.push(format!("wait_ms {}", ms));
            self.now += ms;
        }
        fn has_model(&mut self, model: u64) -> Option<bool> {
            self.calls.push(format!("m_has_model {}", model));
            self.has
        }
        fn request_model(&mut self, model: u64) -> bool {
            self.calls.push(format!("m_request_model {}", model));
            true
        }
        fn model_of(&mut self, e: u64) -> u64 {
            self.calls.push(format!("model_of {}", e));
            0
        }
        fn does_entity_exist(&mut self, e: u64) -> bool {
            self.calls.push(format!("m_exists {}", e));
            true
        }
        fn player_ped(&mut self) -> u64 {
            self.calls.push("m_player_ped".into());
            self.ped
        }
        fn player_index(&mut self) -> i32 {
            self.calls.push("m_player_index".into());
            0
        }
        fn is_ped_in_any_vehicle(&mut self, ped: u64) -> bool {
            self.calls.push(format!("m_in_vehicle {}", ped));
            false
        }
        fn is_entity_dead(&mut self, e: u64) -> bool {
            self.calls.push(format!("m_dead {}", e));
            false
        }
        fn entity_coords(&mut self, e: u64) -> [f32; 3] {
            self.calls.push(format!("m_coords {}", e));
            [0.0; 3]
        }
        fn entity_heading(&mut self, e: u64) -> f32 {
            self.calls.push(format!("m_heading {}", e));
            0.0
        }
        fn get_entity_health(&mut self, e: u64) -> i32 {
            self.calls.push(format!("m_health {}", e));
            100
        }
        fn get_entity_max_health(&mut self, e: u64) -> i32 {
            self.calls.push(format!("m_max_health {}", e));
            100
        }
        fn spawn_ped(&mut self, model: u64, pos: [f32; 3], heading: f32) -> (bool, u64) {
            self.calls.push(format!("m_spawn_ped {} {:?} {}", model, pos, heading));
            (false, 0)
        }
        fn change_player_ped(&mut self, player: i32, ped: u64) -> bool {
            self.calls.push(format!("change_player_ped {} {}", player, ped));
            false
        }
        fn set_mission_entity(&mut self, e: u64) {
            self.calls.push(format!("m_mission {}", e));
        }
        fn set_entity_visible(&mut self, e: u64, visible: bool) {
            self.calls.push(format!("m_visible {} {}", e, visible));
        }
        fn set_entity_collision(&mut self, e: u64, on: bool, keep: bool, p4: bool) {
            self.calls.push(format!("m_collision {} {} {} {}", e, on, keep, p4));
        }
        fn freeze_entity_position(&mut self, e: u64, frozen: bool) {
            self.calls.push(format!("m_freeze {} {}", e, frozen));
        }
        fn set_entity_invincible(&mut self, e: u64, on: bool) {
            self.calls.push(format!("m_invincible {} {}", e, on));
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
            self.calls.push(format!(
                "m_coords_no_offset {} {:?} {} {} {} {}",
                e, pos, a, b, c, heading
            ));
        }
        fn set_entity_heading(&mut self, e: u64, heading: f32) {
            self.calls.push(format!("m_heading_set {} {}", e, heading));
        }
        fn is_entity_visible(&mut self, e: u64) -> bool {
            self.calls.push(format!("m_is_visible {}", e));
            true
        }
        fn set_entity_health(&mut self, e: u64, health: i32, source: u64, p4: bool, p5: bool) {
            self.calls.push(format!("m_set_health {} {} {} {} {}", e, health, source, p4, p5));
        }
        fn delete_ped(&mut self, ped: u64) {
            self.calls.push(format!("delete_ped {}", ped));
        }
        fn delete_entity(&mut self, e: u64) {
            self.calls.push(format!("m_delete_entity {}", e));
        }
        fn log(&mut self, line: String) {
            self.calls.push(format!("m_log {}", line));
        }
    }

    #[test]
    fn empty_frame_calls_no_steps_and_no_host_methods() {
        let mut h = Mock::new();
        let mut w = WorkerState::default();
        spawn_worker_frame(&mut h, &mut w);
        assert_eq!(h.calls, vec!["now_ms".to_string()], "script_car_step queries the clock every frame");
        assert_eq!(w.jobs.car_ask, 0);
        assert_eq!(w.model.ask.state, 0);
    }

    #[test]
    fn car_step_gated_on_ask_and_valid_me() {
        let mut h = Mock::new();
        let mut w = WorkerState::default();
        w.jobs.car_ask = 42;
        w.car_me = 0;
        spawn_worker_frame(&mut h, &mut w);
        assert_eq!(h.calls, vec!["now_ms".to_string()], "script_car_step queries the clock every frame");
        assert_eq!(w.jobs.car_ask, 42);

        let mut h = Mock::new();
        let mut w = WorkerState::default();
        w.jobs.car_ask = 42;
        w.car_me = 99;
        h.room = true;
        spawn_worker_frame(&mut h, &mut w);
        assert_eq!(w.jobs.car_ask, 0);
        assert_eq!(
            h.calls,
            vec![
                "newcars_room test car".to_string(),
                "is_model_a_vehicle 42".to_string(),
                "notice test car that is no vehicle model 0xFF5A3C".to_string(),
                "now_ms".to_string(),
            ]
        );
    }

    #[test]
    fn car_room_refusal_keeps_ask_and_stops_step() {
        let mut h = Mock::new();
        let mut w = WorkerState::default();
        w.jobs.car_ask = 42;
        w.car_me = 99;
        h.room = false;
        spawn_worker_frame(&mut h, &mut w);
        assert_eq!(w.jobs.car_ask, 42);
        assert_eq!(h.calls, vec!["newcars_room test car".to_string(), "now_ms".to_string()]);
    }

    #[test]
    fn steps_run_in_worker_order_car_props_spawn_model() {
        let mut h = Mock::new();
        let mut w = WorkerState::default();
        w.jobs.car_ask = 42;
        w.car_me = 99;
        h.room = true;
        let mut item = crate::mapper::Item::default_item();
        item.model = 7;
        w.props.props.push_back(props::ScriptProp {
            ticket: 3,
            item,
            shared: false,
            state: 0,
            out: 0,
            since: 0,
        });
        w.model.ask.state = 1;
        w.model.ask.model = 5;
        h.has = Some(true);
        spawn_worker_frame(&mut h, &mut w);

        let pos = |needle: &str| {
            h.calls
                .iter()
                .position(|c| c.starts_with(needle))
                .unwrap_or_else(|| panic!("missing {} in {:?}", needle, h.calls))
        };
        let car = pos("newcars_room");
        let prop = pos("p_");
        let model = pos("m_");
        assert!(car < prop && prop < model, "{:?}", h.calls);
        assert_eq!(w.props.done.len(), 1);
        assert_eq!(w.props.prop_making, 0);
    }

    #[test]
    fn player_model_ask_walks_state_and_uses_model_host() {
        let mut h = Mock::new();
        let mut w = WorkerState::default();
        w.model.ask.state = 1;
        w.model.ask.model = 123;
        h.has = Some(true);
        h.ped = 55;
        spawn_worker_frame(&mut h, &mut w);
        assert_eq!(w.model.ask.state, 0);
        assert_eq!(w.model.last, -1);
        assert_eq!(h.calls[0], "now_ms");
        assert_eq!(h.calls[1], "m_player_ped");
        assert!(h.calls.iter().any(|c| c == "model_of 55"));
        assert!(h.calls.iter().any(|c| c == "m_has_model 123"));
        assert!(h.calls.iter().any(|c| c == "m_spawn_ped 123 [0.0, 0.0, 0.5] 0"));
        assert!(h.calls.last().unwrap().starts_with("m_log player model"));
    }
}
