use crate::script_jobs;

pub fn ask_vehicle(
    state: &mut script_jobs::ScriptJobs,
    res: &str,
    model: u64,
    x: f32,
    y: f32,
    z: f32,
    heading: f32,
) -> i32 {
    script_jobs::ask_script_car(state, res, model, x, y, z, heading)
}

pub fn vehicle_result(
    state: &mut script_jobs::ScriptJobs,
    res: &str,
    ticket: i32,
    out: &mut u64,
    consume: bool,
) -> i32 {
    script_jobs::script_car_result(state, res, ticket, out, consume)
}

pub fn vehicle_jobs_resource_stopped<H: script_jobs::Host>(
    host: &mut H,
    state: &mut script_jobs::ScriptJobs,
    res: &str,
) {
    script_jobs::script_vehicle_jobs_stopped(host, state, res);
}

pub fn ask_ped<H: script_jobs::Host>(
    host: &mut H,
    state: &mut script_jobs::ScriptJobs,
    res: &str,
    model: u64,
    x: f32,
    y: f32,
    z: f32,
    heading: f32,
) -> i32 {
    script_jobs::ask_script_ped(host, state, res, model, x, y, z, heading)
}

pub fn peds_resource_stopped<H: script_jobs::Host>(
    host: &mut H,
    state: &mut script_jobs::ScriptJobs,
    res: &str,
) {
    script_jobs::script_peds_stopped(host, state, res);
}

pub fn delete_ped<H: script_jobs::Host>(
    host: &mut H,
    state: &mut script_jobs::ScriptJobs,
    ped: u64,
) -> bool {
    script_jobs::delete_script_ped(host, state, ped)
}

pub fn ped_takes_orders<H: script_jobs::Host>(
    host: &mut H,
    state: &mut script_jobs::ScriptJobs,
    ped: u64,
) -> bool {
    script_jobs::script_ped_takes_orders(host, state, ped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    struct Mock {
        now: u64,
        shared: u32,
        speed: f32,
        model_default: Option<bool>,
        ped_model_ok: Option<bool>,
        spawn_ped_guarded: Option<u64>,
        deleted_bodies: Vec<u64>,
        orders: Result<(), &'static str>,
        orders_calls: Vec<u64>,
        exists: BTreeSet<u64>,
        my_vehicles: Vec<u64>,
        max_passengers: Option<i32>,
        seats: BTreeMap<i32, u64>,
        mission_calls: Vec<u64>,
        before_delete: Vec<u64>,
        delete_vehicle_calls: Vec<u64>,
        delete_entity_calls: Vec<u64>,
        delete_on_invoke: bool,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                now: 0,
                shared: 0,
                speed: 0.0,
                model_default: Some(true),
                ped_model_ok: Some(true),
                spawn_ped_guarded: Some(700),
                deleted_bodies: Vec::new(),
                orders: Ok(()),
                orders_calls: Vec::new(),
                exists: BTreeSet::new(),
                my_vehicles: Vec::new(),
                max_passengers: Some(0),
                seats: BTreeMap::new(),
                mission_calls: Vec::new(),
                before_delete: Vec::new(),
                delete_vehicle_calls: Vec::new(),
                delete_entity_calls: Vec::new(),
                delete_on_invoke: false,
                logs: Vec::new(),
            }
        }
    }

    impl crate::remote_timing::Host for Mock {
        fn shared_now(&mut self, _now: u64) -> u32 {
            self.shared
        }
        fn entity_speed(&mut self, _net: u16) -> f32 {
            self.speed
        }
    }

    impl crate::spawn_flow::Host for Mock {
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn wait_frame(&mut self) {}
        fn remote(&mut self, _id: u16) -> Option<crate::spawn_flow::SpawnRemote> {
            None
        }
        fn has_model(&mut self, _model: u64) -> Option<bool> {
            self.model_default
        }
        fn request_model(&mut self, _model: u64) -> bool {
            true
        }
        fn spawn_vehicle(&mut self, _model: u64, _pos: [f32; 3], _heading: f32) -> (bool, u64) {
            (true, 0)
        }
        fn spawn_ped(&mut self, _model: u64, _pos: [f32; 3], _heading: f32) -> (bool, u64) {
            (true, 0)
        }
        fn spot_taken(&mut self, _id: u16, _at: [f32; 3]) -> Option<String> {
            None
        }
        fn clear_for_copy(&mut self, _id: u16, _at: [f32; 3]) {}
        fn newcars_room(&mut self, _what: &str) -> bool {
            true
        }
        fn newcars_made(&mut self, _v: u64) {}
        fn open_doors(&mut self, _v: u64, _what: &str) {}
        fn does_entity_exist(&mut self, e: u64) -> bool {
            self.exists.contains(&e)
        }
        fn set_mission_entity(&mut self, v: u64) {
            self.mission_calls.push(v);
        }
        fn set_invincible(&mut self, _v: u64) {}
        fn set_engine_on(&mut self, _v: u64) {}
        fn delete_copy(&mut self, _gone: &mut crate::remote_cleanup::CleanupRemote) {}
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    impl script_jobs::Host for Mock {
        fn is_model_a_vehicle(&mut self, _model: u64) -> bool {
            true
        }
        fn is_ped_in_any_vehicle(&mut self, _ped: u64) -> bool {
            false
        }
        fn entity_coords(&mut self, _ped: u64) -> [f32; 3] {
            [0.0; 3]
        }
        fn entity_heading(&mut self, _ped: u64) -> f32 {
            0.0
        }
        fn set_ped_into_vehicle(&mut self, _me: u64, _v: u64, _seat: i32) {}
        fn notice(&mut self, _strong: &str, _rest: &str, _colour: u32) {}
        fn ped_model_ok(&mut self, _model: u64) -> Option<bool> {
            self.ped_model_ok
        }
        fn spawn_ped_guarded(&mut self, _model: u64, _pos: [f32; 3], _heading: f32) -> Option<u64> {
            self.spawn_ped_guarded
        }
        fn delete_body(&mut self, ped: u64) {
            self.deleted_bodies.push(ped);
        }
        fn ped_orders_ok(&mut self, ped: u64) -> Result<(), &'static str> {
            self.orders_calls.push(ped);
            self.orders
        }
        fn my_vehicle(&mut self, v: u64) -> bool {
            self.my_vehicles.contains(&v)
        }
        fn vehicle_max_passengers(&mut self, _v: u64) -> Option<i32> {
            self.max_passengers
        }
        fn ped_in_seat(&mut self, _v: u64, seat: i32) -> u64 {
            self.seats.get(&seat).copied().unwrap_or(0)
        }
        fn newcars_before_delete(&mut self, v: u64) {
            self.before_delete.push(v);
        }
        fn invoke_delete_vehicle(&mut self, v: u64) {
            self.delete_vehicle_calls.push(v);
            if self.delete_on_invoke {
                self.exists.remove(&v);
            }
        }
        fn delete_entity(&mut self, v: u64) {
            self.delete_entity_calls.push(v);
            self.exists.remove(&v);
        }
    }

    #[test]
    fn ask_vehicle_queues_a_ticket_and_vehicle_result_polls_it() {
        let mut state = script_jobs::ScriptJobs::new();
        let t = ask_vehicle(&mut state, "res", 0x10, 1.0, 2.0, 3.0, 0.5);
        assert_eq!(t, 1);
        assert!(state.vehicle_jobs.wanted(t));
        let mut out = 0u64;
        assert_eq!(vehicle_result(&mut state, "res", t, &mut out, false), 0);
        assert_eq!(vehicle_result(&mut state, "other", t, &mut out, false), -1);
        assert!(state.vehicle_jobs.complete(t, 555, 10));
        assert_eq!(vehicle_result(&mut state, "res", t, &mut out, false), 1);
        assert_eq!(out, 555);
        out = 0;
        assert_eq!(vehicle_result(&mut state, "res", t, &mut out, true), 1);
        assert_eq!(out, 555);
        assert!(!state.vehicle_jobs.wanted(t));
        assert_eq!(vehicle_result(&mut state, "res", t, &mut out, true), -1);
    }

    #[test]
    fn ask_ped_normalizes_heading_and_reports_resource_refusal() {
        let mut h = Mock::new();
        let mut state = script_jobs::ScriptJobs::new();
        let t = ask_ped(&mut h, &mut state, "res", 0x222, 1.0, 2.0, 3.0, 7.0);
        assert_eq!(t, 1);
        assert!(state.peds.wanted(t));
        assert_eq!(state.cars[0].heading, crate::scriptpeds::heading(7.0));
        assert!(!state.vehicle_jobs.wanted(t));

        let mut full = script_jobs::ScriptJobs::new();
        for i in 0..32 {
            full.peds.ask(1000 + i, "rr");
        }
        assert_eq!(ask_ped(&mut h, &mut full, "rr", 1, 0.0, 0.0, 0.0, 0.0), 0);
        assert_eq!(
            h.logs.last().unwrap(),
            "script ped: rr gets no more: it has as many as a resource may have"
        );
    }

    #[test]
    fn delete_ped_and_peds_stopped_remove_bodies_of_registered_peds() {
        let mut h = Mock::new();
        let mut state = script_jobs::ScriptJobs::new();
        assert!(!delete_ped(&mut h, &mut state, 500));
        assert!(h.deleted_bodies.is_empty());

        let t = ask_ped(&mut h, &mut state, "res", 0x222, 0.0, 0.0, 0.0, 0.0);
        assert!(state.peds.made(t, 500));
        assert!(delete_ped(&mut h, &mut state, 500));
        assert_eq!(h.deleted_bodies, vec![500]);

        let t2 = ask_ped(&mut h, &mut state, "res", 0x222, 0.0, 0.0, 0.0, 0.0);
        assert!(state.peds.made(t2, 501));
        peds_resource_stopped(&mut h, &mut state, "res");
        assert_eq!(h.deleted_bodies, vec![500, 501]);
        assert_eq!(
            h.logs.last().unwrap(),
            "script peds: 1 of res deleted with it"
        );
        assert!(!state.peds.wanted(t2));
    }

    #[test]
    fn vehicle_jobs_stopped_deletes_ready_cars_and_drops_queue_entries() {
        let mut h = Mock::new();
        let mut state = script_jobs::ScriptJobs::new();
        let t1 = ask_vehicle(&mut state, "res", 0x10, 0.0, 0.0, 0.0, 0.0);
        let t2 = ask_vehicle(&mut state, "other", 0x11, 0.0, 0.0, 0.0, 0.0);
        assert!(state.vehicle_jobs.complete(t1, 900, 0));
        h.exists.insert(900);
        h.max_passengers = Some(0);
        h.delete_on_invoke = true;
        vehicle_jobs_resource_stopped(&mut h, &mut state, "res");
        assert_eq!(h.mission_calls, vec![900]);
        assert_eq!(h.before_delete, vec![900]);
        assert_eq!(h.delete_vehicle_calls, vec![900]);
        assert_eq!(state.cars.len(), 1);
        assert_eq!(state.cars[0].ticket, t2);
        assert!(state.vehicle_jobs.wanted(t2));
        assert!(!state.vehicle_jobs.wanted(t1));
    }

    #[test]
    fn ped_takes_orders_checks_registry_and_logs_eight_refusals() {
        let mut h = Mock::new();
        let mut state = script_jobs::ScriptJobs::new();
        assert!(ped_takes_orders(&mut h, &mut state, 1));
        assert!(h.orders_calls.is_empty());
        let t = ask_ped(&mut h, &mut state, "res", 0x222, 0.0, 0.0, 0.0, 0.0);
        assert!(state.peds.made(t, 500));
        assert!(ped_takes_orders(&mut h, &mut state, 500));
        assert_eq!(h.orders_calls, vec![500]);
        h.orders = Err("head");
        for _ in 0..10 {
            assert!(!ped_takes_orders(&mut h, &mut state, 500));
        }
        assert_eq!(h.orders_calls.len(), 11);
        assert_eq!(h.logs.len(), 8);
        assert_eq!(state.said_ped_part, 10);
    }
}
