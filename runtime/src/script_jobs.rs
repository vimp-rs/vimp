use crate::scriptpeds;
use crate::scriptvehiclejobs;
use crate::spawn_flow;
use std::collections::{BTreeMap, VecDeque};

pub const K_MAX_CARS: usize = 8;
pub const K_PEDS_DONE_MAX: usize = 32;
pub const K_SAID_PART_MAX: i32 = 8;
pub const K_MAX_PASSENGERS: i32 = 32;
pub const K_CAR_DISTANCE: f32 = 4.0;
pub const K_DANGER: u32 = 0xFF5A3C;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScriptCar {
    pub ticket: i32,
    pub model: u64,
    pub pos: [f32; 3],
    pub heading: f32,
    pub state: i32,
    pub out: u64,
    pub ped: bool,
}

pub struct ScriptJobs {
    pub cars: VecDeque<ScriptCar>,
    pub peds_done: BTreeMap<i32, ScriptCar>,
    pub vehicle_jobs: scriptvehiclejobs::Registry<u64>,
    pub peds: scriptpeds::Registry<u64>,
    pub car_ticket: i32,
    pub car_making: i32,
    pub car_ask: u64,
    pub model_broken: bool,
    pub said_ped_part: i32,
}

impl Default for ScriptJobs {
    fn default() -> ScriptJobs {
        ScriptJobs::new()
    }
}

impl ScriptJobs {
    pub fn new() -> ScriptJobs {
        ScriptJobs {
            cars: VecDeque::new(),
            peds_done: BTreeMap::new(),
            vehicle_jobs: scriptvehiclejobs::Registry::default(),
            peds: scriptpeds::Registry::default(),
            car_ticket: 0,
            car_making: 0,
            car_ask: 0,
            model_broken: false,
            said_ped_part: 0,
        }
    }
}

pub trait Host: spawn_flow::Host {
    fn is_model_a_vehicle(&mut self, model: u64) -> bool;
    fn is_ped_in_any_vehicle(&mut self, ped: u64) -> bool;
    fn entity_coords(&mut self, ped: u64) -> [f32; 3];
    fn entity_heading(&mut self, ped: u64) -> f32;
    fn set_ped_into_vehicle(&mut self, me: u64, v: u64, seat: i32);
    fn notice(&mut self, strong: &str, rest: &str, colour: u32);
    fn ped_model_ok(&mut self, model: u64) -> Option<bool>;
    fn spawn_ped_guarded(&mut self, model: u64, pos: [f32; 3], heading: f32) -> Option<u64>;
    fn delete_body(&mut self, ped: u64);
    fn ped_orders_ok(&mut self, ped: u64) -> Result<(), &'static str>;
    fn my_vehicle(&mut self, v: u64) -> bool;
    fn vehicle_max_passengers(&mut self, v: u64) -> Option<i32>;
    fn ped_in_seat(&mut self, v: u64, seat: i32) -> u64;
    fn newcars_before_delete(&mut self, v: u64);
    fn invoke_delete_vehicle(&mut self, v: u64);
    fn delete_entity(&mut self, v: u64);
}

fn wait_model_script<H: spawn_flow::Host>(
    host: &mut H,
    broken: &mut bool,
    model: u64,
    what: &str,
    cancel: &mut dyn FnMut() -> bool,
) -> bool {
    if cancel() {
        return false;
    }
    if *broken {
        return true;
    }
    let mut loaded = false;
    match host.has_model(model) {
        None => {
            *broken = true;
            host.log(format!(
                "{}: HAS_MODEL_LOADED failed; creating without waiting for the model from now on",
                what
            ));
            return true;
        }
        Some(v) => loaded = v,
    }
    if loaded {
        return true;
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
        if cancel() {
            return false;
        }
        let now = host.now_ms();
        match host.has_model(model) {
            None => {
                *broken = true;
                return true;
            }
            Some(v) => loaded = v,
        }
        if loaded {
            host.log(format!(
                "{}: model 0x{:016X} loaded after {} ms",
                what,
                model,
                now.wrapping_sub(t0)
            ));
            return true;
        }
        if now.wrapping_sub(t0) >= spawn_flow::K_MODEL_WAIT_MS {
            host.log(format!(
                "{}: model 0x{:016X} still not loaded after {} s: given up",
                what,
                model,
                now.wrapping_sub(t0) / 1000
            ));
            return false;
        }
        if now.wrapping_sub(said) >= spawn_flow::K_MODEL_SAY_MS {
            said = now;
            host.request_model(model);
            host.log(format!(
                "{}: model 0x{:016X} loading, {} s",
                what,
                model,
                now.wrapping_sub(t0) / 1000
            ));
        }
    }
}

pub fn car_step<H: Host>(host: &mut H, state: &mut ScriptJobs, me: u64) {
    if state.car_ask == 0 || !host.newcars_room("test car") {
        return;
    }
    let model = state.car_ask;
    state.car_ask = 0;
    if !host.is_model_a_vehicle(model) {
        host.notice("test car", "that is no vehicle model", K_DANGER);
        return;
    }
    if host.is_ped_in_any_vehicle(me) {
        host.notice("test car", "get out of this one first", K_DANGER);
        return;
    }
    let at = host.entity_coords(me);
    let h = host.entity_heading(me);
    let mut pos = [
        at[0] - h.sin() * K_CAR_DISTANCE,
        at[1] + h.cos() * K_CAR_DISTANCE,
        at[2],
    ];
    let t0 = host.now_ms();
    if !wait_model_script(host, &mut state.model_broken, model, "car command", &mut || false) {
        host.notice("test car", "its model did not load in 60 s", K_DANGER);
        return;
    }
    let at = host.entity_coords(me);
    let h = host.entity_heading(me);
    pos = [
        at[0] - h.sin() * K_CAR_DISTANCE,
        at[1] + h.cos() * K_CAR_DISTANCE,
        at[2],
    ];
    let (ok, v) = host.spawn_vehicle(model, pos, h);
    if !ok || v == 0 {
        host.log(format!("car command: spawnVehicle 0x{:016X} refused", model));
        host.notice("test car", "the game would not make it", K_DANGER);
        return;
    }
    host.newcars_made(v);
    host.set_mission_entity(v);
    host.open_doors(v, "car command");
    host.set_ped_into_vehicle(me, v, -1);
    let made_ms = host.now_ms().wrapping_sub(t0);
    host.log(format!(
        "car command: 0x{:016X} made in {} ms, we drive it",
        model, made_ms
    ));
}

pub fn queue_script_car(
    state: &mut ScriptJobs,
    res: &str,
    model: u64,
    x: f32,
    y: f32,
    z: f32,
    heading: f32,
    ped: bool,
) -> i32 {
    if state.cars.len() > K_MAX_CARS || state.car_ticket == i32::MAX {
        return 0;
    }
    state.car_ticket += 1;
    let c = ScriptCar {
        ticket: state.car_ticket,
        model,
        pos: [x, y, z],
        heading,
        state: 0,
        out: 0,
        ped,
    };
    if !ped && !state.vehicle_jobs.ask(c.ticket, res) {
        return 0;
    }
    let ticket = c.ticket;
    state.cars.push_back(c);
    ticket
}

pub fn ask_script_car(
    state: &mut ScriptJobs,
    res: &str,
    model: u64,
    x: f32,
    y: f32,
    z: f32,
    heading: f32,
) -> i32 {
    queue_script_car(state, res, model, x, y, z, heading, false)
}

pub fn script_car_result(
    state: &mut ScriptJobs,
    res: &str,
    ticket: i32,
    out: &mut u64,
    consume: bool,
) -> i32 {
    let mut got = *out;
    let polled = state.vehicle_jobs.poll(ticket, res, &mut got, consume);
    match polled {
        scriptvehiclejobs::Poll::Pending => return 0,
        scriptvehiclejobs::Poll::Ready => {
            *out = got;
            return 1;
        }
        scriptvehiclejobs::Poll::OtherResource => return -1,
        scriptvehiclejobs::Poll::Missing => {}
    }
    if let Some(c) = state.peds_done.remove(&ticket) {
        *out = c.out;
        return c.state;
    }
    if !state.peds.wanted(ticket) {
        return -1;
    }
    if ticket == state.car_making {
        return 0;
    }
    for c in &state.cars {
        if c.ped && c.ticket == ticket {
            return 0;
        }
    }
    -1
}

pub fn ask_script_ped<H: Host>(
    host: &mut H,
    state: &mut ScriptJobs,
    res: &str,
    model: u64,
    x: f32,
    y: f32,
    z: f32,
    heading: f32,
) -> i32 {
    state.peds.prune(|e| host.does_entity_exist(*e));
    if let Some(why) = state.peds.refused(res) {
        host.log(format!("script ped: {} gets no more: {}", res, why));
        return 0;
    }
    let t = queue_script_car(
        state,
        res,
        model,
        x,
        y,
        z,
        scriptpeds::heading(heading),
        true,
    );
    if t <= 0 {
        return 0;
    }
    state.peds.ask(t, res);
    t
}

fn script_ped_make<H: Host>(host: &mut H, state: &mut ScriptJobs, c: &mut ScriptCar) {
    c.state = -1;
    if !state.peds.wanted(c.ticket) {
        return;
    }
    let t0 = host.now_ms();
    let ped_model = host.ped_model_ok(c.model).unwrap_or(false);
    if !ped_model {
        host.log(format!(
            "script ped {}: 0x{:016X} is no ped model",
            c.ticket, c.model
        ));
    } else {
        let waited = {
            let peds = &state.peds;
            let making = state.car_making;
            wait_model_script(host, &mut state.model_broken, c.model, "script ped", &mut || {
                !peds.wanted(making)
            })
        };
        if waited {
            let spawned = host.spawn_ped_guarded(c.model, c.pos, c.heading).unwrap_or(0);
            if spawned != 0 {
                host.set_mission_entity(spawned);
                if !state.peds.made(c.ticket, spawned) {
                    host.delete_body(spawned);
                    host.log(format!(
                        "script ped {}: made after its resource stopped; deleted",
                        c.ticket
                    ));
                    return;
                }
                c.out = spawned;
                c.state = 1;
                let made_ms = host.now_ms().wrapping_sub(t0);
                host.log(format!(
                    "script ped {}: 0x{:016X} made in {} ms",
                    c.ticket, c.model, made_ms
                ));
                return;
            }
            host.log(format!(
                "script ped {}: spawnPed 0x{:016X} refused",
                c.ticket, c.model
            ));
        }
    }
    state.peds.failed(c.ticket);
}

pub fn delete_script_ped<H: Host>(host: &mut H, state: &mut ScriptJobs, ped: u64) -> bool {
    if state.peds.slot_of(&ped) < 0 {
        return false;
    }
    host.delete_body(ped);
    true
}

pub fn script_peds_stopped<H: Host>(host: &mut H, state: &mut ScriptJobs, res: &str) {
    let peds = state.peds.stop(res);
    for &p in &peds {
        host.delete_body(p);
    }
    if !peds.is_empty() {
        host.log(format!(
            "script peds: {} of {} deleted with it",
            peds.len(),
            res
        ));
    }
}

pub fn script_ped_takes_orders<H: Host>(host: &mut H, state: &mut ScriptJobs, ped: u64) -> bool {
    if state.peds.slot_of(&ped) < 0 {
        return true;
    }
    let why = match host.ped_orders_ok(ped) {
        Ok(()) => return true,
        Err(why) => why,
    };
    let said = state.said_ped_part;
    state.said_ped_part = state.said_ped_part.wrapping_add(1);
    if said < K_SAID_PART_MAX {
        host.log(format!(
            "script ped: a task for it left out (no {} part: simplified, far?)",
            why
        ));
    }
    false
}

pub fn abandoned_vehicle_empty<H: Host>(host: &mut H, v: u64) -> bool {
    let passengers = match host.vehicle_max_passengers(v) {
        Some(p) => p,
        None => return false,
    };
    if !(0..=K_MAX_PASSENGERS).contains(&passengers) {
        return false;
    }
    for seat in -1..passengers {
        if host.ped_in_seat(v, seat) != 0 {
            return false;
        }
    }
    true
}

pub fn delete_abandoned_script_vehicle<H: Host>(host: &mut H, v: u64) {
    if v == 0 || !host.does_entity_exist(v) {
        return;
    }
    if host.my_vehicle(v) {
        return;
    }
    if !abandoned_vehicle_empty(host, v) {
        return;
    }
    host.set_mission_entity(v);
    host.newcars_before_delete(v);
    host.invoke_delete_vehicle(v);
    if host.does_entity_exist(v) {
        host.delete_entity(v);
    }
}

pub fn script_vehicle_jobs_stopped<H: Host>(host: &mut H, state: &mut ScriptJobs, res: &str) {
    for v in state.vehicle_jobs.stop(res) {
        delete_abandoned_script_vehicle(host, v);
    }
    let mut keep = VecDeque::new();
    while let Some(c) = state.cars.pop_front() {
        if c.ped || state.vehicle_jobs.wanted(c.ticket) {
            keep.push_back(c);
        }
    }
    state.cars = keep;
}

pub fn script_car_step<H: Host>(host: &mut H, state: &mut ScriptJobs) {
    let expired = state.vehicle_jobs.expire_ready(host.now_ms());
    for v in expired {
        delete_abandoned_script_vehicle(host, v);
    }
    let front_ok = match state.cars.front() {
        None => return,
        Some(c) => c.ped || host.newcars_room("a resource's car"),
    };
    if !front_ok {
        return;
    }
    let mut c = match state.cars.pop_front() {
        Some(c) => c,
        None => return,
    };
    state.car_making = c.ticket;
    let t0 = host.now_ms();
    if c.ped {
        script_ped_make(host, state, &mut c);
        state.peds_done.insert(c.ticket, c);
        while state.peds_done.len() > K_PEDS_DONE_MAX {
            let first = match state.peds_done.keys().next() {
                Some(&k) => k,
                None => break,
            };
            state.peds_done.remove(&first);
        }
    } else if state.vehicle_jobs.wanted(c.ticket) {
        if !host.is_model_a_vehicle(c.model) {
            host.log(format!(
                "script car {}: 0x{:016X} is no vehicle model",
                c.ticket, c.model
            ));
            state.vehicle_jobs.failed(c.ticket);
        } else {
            let (ok, out) = host.spawn_vehicle(c.model, c.pos, c.heading);
            if ok && out != 0 {
                c.out = out;
                host.newcars_made(out);
                if state.vehicle_jobs.complete(c.ticket, out, host.now_ms()) {
                    host.set_mission_entity(out);
                    let made_ms = host.now_ms().wrapping_sub(t0);
                    host.log(format!(
                        "script car {}: 0x{:016X} made in {} ms",
                        c.ticket, c.model, made_ms
                    ));
                } else {
                    delete_abandoned_script_vehicle(host, out);
                    host.log(format!(
                        "script car {}: result discarded after its resource stopped",
                        c.ticket
                    ));
                }
            } else {
                host.log(format!(
                    "script car {}: spawnVehicle 0x{:016X} refused",
                    c.ticket, c.model
                ));
                state.vehicle_jobs.failed(c.ticket);
            }
        }
    }
    state.car_making = 0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::BTreeSet;
    use std::rc::Rc;

    struct Mock {
        now: u64,
        shared: u32,
        speed: f32,
        wait_frames: u64,
        wait_step: u64,
        on_wait: Option<[f32; 3]>,
        cancel_on_wait: Option<(u64, Rc<Cell<bool>>)>,
        model_seq: VecDeque<Option<bool>>,
        model_default: Option<bool>,
        has_model_calls: Vec<u64>,
        request_calls: Vec<u64>,
        request_ok: bool,
        room: bool,
        room_calls: Vec<String>,
        made_calls: Vec<u64>,
        open_calls: Vec<(u64, String)>,
        mission_calls: Vec<u64>,
        exists: BTreeSet<u64>,
        spawn_vehicle_result: (bool, u64),
        spawn_vehicle_calls: Vec<(u64, [f32; 3], f32)>,
        is_vehicle_model: bool,
        vehicle_model_calls: Vec<u64>,
        in_any_vehicle: bool,
        in_any_vehicle_calls: Vec<u64>,
        coords: [f32; 3],
        heading: f32,
        coords_calls: Vec<u64>,
        heading_calls: Vec<u64>,
        into_calls: Vec<(u64, u64, i32)>,
        notices: Vec<(String, String, u32)>,
        ped_model_ok: Option<bool>,
        ped_model_calls: Vec<u64>,
        spawn_ped_guarded: Option<u64>,
        spawn_ped_guarded_calls: Vec<(u64, [f32; 3], f32)>,
        deleted_bodies: Vec<u64>,
        orders: Result<(), &'static str>,
        orders_calls: Vec<u64>,
        my_vehicles: Vec<u64>,
        max_passengers: Option<i32>,
        max_passengers_calls: Vec<u64>,
        seats: BTreeMap<i32, u64>,
        seat_calls: Vec<(u64, i32)>,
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
                wait_frames: 0,
                wait_step: 0,
                on_wait: None,
                cancel_on_wait: None,
                model_seq: VecDeque::new(),
                model_default: Some(true),
                has_model_calls: Vec::new(),
                request_calls: Vec::new(),
                request_ok: true,
                room: true,
                room_calls: Vec::new(),
                made_calls: Vec::new(),
                open_calls: Vec::new(),
                mission_calls: Vec::new(),
                exists: BTreeSet::new(),
                spawn_vehicle_result: (true, 900),
                spawn_vehicle_calls: Vec::new(),
                is_vehicle_model: true,
                vehicle_model_calls: Vec::new(),
                in_any_vehicle: false,
                in_any_vehicle_calls: Vec::new(),
                coords: [0.0; 3],
                heading: 0.0,
                coords_calls: Vec::new(),
                heading_calls: Vec::new(),
                into_calls: Vec::new(),
                notices: Vec::new(),
                ped_model_ok: Some(true),
                ped_model_calls: Vec::new(),
                spawn_ped_guarded: Some(700),
                spawn_ped_guarded_calls: Vec::new(),
                deleted_bodies: Vec::new(),
                orders: Ok(()),
                orders_calls: Vec::new(),
                my_vehicles: Vec::new(),
                max_passengers: Some(0),
                max_passengers_calls: Vec::new(),
                seats: BTreeMap::new(),
                seat_calls: Vec::new(),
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

    impl spawn_flow::Host for Mock {
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn wait_frame(&mut self) {
            self.wait_frames += 1;
            self.now = self.now.wrapping_add(self.wait_step);
            if let Some((at, flag)) = &self.cancel_on_wait {
                if self.wait_frames >= *at {
                    flag.set(true);
                }
            }
            if let Some(pos) = self.on_wait.take() {
                self.coords = pos;
            }
        }
        fn remote(&mut self, _id: u16) -> Option<spawn_flow::SpawnRemote> {
            None
        }
        fn has_model(&mut self, model: u64) -> Option<bool> {
            self.has_model_calls.push(model);
            match self.model_seq.pop_front() {
                Some(v) => v,
                None => self.model_default,
            }
        }
        fn request_model(&mut self, model: u64) -> bool {
            self.request_calls.push(model);
            self.request_ok
        }
        fn spawn_vehicle(&mut self, model: u64, pos: [f32; 3], heading: f32) -> (bool, u64) {
            self.spawn_vehicle_calls.push((model, pos, heading));
            self.spawn_vehicle_result
        }
        fn spawn_ped(&mut self, _model: u64, _pos: [f32; 3], _heading: f32) -> (bool, u64) {
            (true, 0)
        }
        fn spot_taken(&mut self, _id: u16, _at: [f32; 3]) -> Option<String> {
            None
        }
        fn clear_for_copy(&mut self, _id: u16, _at: [f32; 3]) {}
        fn newcars_room(&mut self, what: &str) -> bool {
            self.room_calls.push(what.to_string());
            self.room
        }
        fn newcars_made(&mut self, v: u64) {
            self.made_calls.push(v);
        }
        fn open_doors(&mut self, v: u64, what: &str) {
            self.open_calls.push((v, what.to_string()));
        }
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

    impl Host for Mock {
        fn is_model_a_vehicle(&mut self, model: u64) -> bool {
            self.vehicle_model_calls.push(model);
            self.is_vehicle_model
        }
        fn is_ped_in_any_vehicle(&mut self, ped: u64) -> bool {
            self.in_any_vehicle_calls.push(ped);
            self.in_any_vehicle
        }
        fn entity_coords(&mut self, ped: u64) -> [f32; 3] {
            self.coords_calls.push(ped);
            self.coords
        }
        fn entity_heading(&mut self, ped: u64) -> f32 {
            self.heading_calls.push(ped);
            self.heading
        }
        fn set_ped_into_vehicle(&mut self, me: u64, v: u64, seat: i32) {
            self.into_calls.push((me, v, seat));
        }
        fn notice(&mut self, strong: &str, rest: &str, colour: u32) {
            self.notices
                .push((strong.to_string(), rest.to_string(), colour));
        }
        fn ped_model_ok(&mut self, model: u64) -> Option<bool> {
            self.ped_model_calls.push(model);
            self.ped_model_ok
        }
        fn spawn_ped_guarded(&mut self, model: u64, pos: [f32; 3], heading: f32) -> Option<u64> {
            self.spawn_ped_guarded_calls.push((model, pos, heading));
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
        fn vehicle_max_passengers(&mut self, v: u64) -> Option<i32> {
            self.max_passengers_calls.push(v);
            self.max_passengers
        }
        fn ped_in_seat(&mut self, v: u64, seat: i32) -> u64 {
            self.seat_calls.push((v, seat));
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
    fn queue_script_car_assigns_tickets_and_enforces_limits() {
        let mut state = ScriptJobs::new();
        assert_eq!(
            ask_script_car(&mut state, "res", 0x10, 1.0, 2.0, 3.0, 0.5),
            1
        );
        assert_eq!(state.cars.len(), 1);
        let c = &state.cars[0];
        assert_eq!(c.ticket, 1);
        assert_eq!(c.model, 0x10);
        assert_eq!(c.pos, [1.0, 2.0, 3.0]);
        assert_eq!(c.heading, 0.5);
        assert!(!c.ped);
        assert!(state.vehicle_jobs.wanted(1));

        assert_eq!(
            queue_script_car(&mut state, "res", 0x20, 4.0, 5.0, 6.0, 1.0, true),
            2
        );
        assert!(state.cars[1].ped);
        assert!(!state.vehicle_jobs.wanted(2));
        assert_eq!(state.car_ticket, 2);

        let mut ped_state = ScriptJobs::new();
        for i in 0..9 {
            assert_eq!(
                queue_script_car(&mut ped_state, "r", i, 0.0, 0.0, 0.0, 0.0, true),
                i as i32 + 1
            );
        }
        assert_eq!(ped_state.cars.len(), 9);
        assert_eq!(
            queue_script_car(&mut ped_state, "r", 99, 0.0, 0.0, 0.0, 0.0, true),
            0
        );
        assert_eq!(ped_state.car_ticket, 9);

        let mut full = ScriptJobs::new();
        full.car_ticket = i32::MAX;
        assert_eq!(
            queue_script_car(&mut full, "r", 1, 0.0, 0.0, 0.0, 0.0, true),
            0
        );
        assert!(full.cars.is_empty());
    }

    #[test]
    fn queue_script_car_burns_a_ticket_when_the_vehicle_job_is_refused() {
        let mut state = ScriptJobs::new();
        for i in 0..scriptvehiclejobs::K_MAX_PER_RESOURCE as i32 {
            assert!(state.vehicle_jobs.ask(1000 + i, "res"));
        }
        assert_eq!(
            ask_script_car(&mut state, "res", 0x10, 0.0, 0.0, 0.0, 0.0),
            0
        );
        assert_eq!(state.car_ticket, 1);
        assert!(state.cars.is_empty());
        assert!(!state.vehicle_jobs.wanted(1));
        assert_eq!(
            ask_script_car(&mut state, "other", 0x11, 0.0, 0.0, 0.0, 0.0),
            2
        );
        assert_eq!(state.car_ticket, 2);
        assert_eq!(state.cars.len(), 1);
        assert!(state.vehicle_jobs.wanted(2));
    }

    #[test]
    fn script_car_result_polls_vehicle_jobs_then_ped_results() {
        let mut state = ScriptJobs::new();
        let t = ask_script_car(&mut state, "res", 0x10, 0.0, 0.0, 0.0, 0.0);
        let mut out = 0u64;
        assert_eq!(script_car_result(&mut state, "res", t, &mut out, true), 0);
        assert_eq!(out, 0);
        assert_eq!(
            script_car_result(&mut state, "other", t, &mut out, true),
            -1
        );
        assert!(state.vehicle_jobs.complete(t, 555, 10));
        assert_eq!(
            script_car_result(&mut state, "other", t, &mut out, true),
            -1
        );
        assert_eq!(script_car_result(&mut state, "res", t, &mut out, false), 1);
        assert_eq!(out, 555);
        assert!(state.vehicle_jobs.wanted(t));
        out = 0;
        assert_eq!(script_car_result(&mut state, "res", t, &mut out, true), 1);
        assert_eq!(out, 555);
        assert!(!state.vehicle_jobs.wanted(t));
        out = 9;
        assert_eq!(script_car_result(&mut state, "res", t, &mut out, true), -1);
        assert_eq!(out, 9);

        let ped_t = queue_script_car(&mut state, "res", 0x20, 0.0, 0.0, 0.0, 0.0, true);
        state.peds.ask(ped_t, "res");
        state.car_making = ped_t;
        assert_eq!(
            script_car_result(&mut state, "res", ped_t, &mut out, false),
            0
        );
        state.car_making = 0;
        assert_eq!(
            script_car_result(&mut state, "res", ped_t, &mut out, false),
            0
        );
        state.peds_done.insert(
            ped_t,
            ScriptCar {
                ticket: ped_t,
                out: 700,
                state: -1,
                ped: true,
                ..ScriptCar::default()
            },
        );
        assert_eq!(
            script_car_result(&mut state, "res", ped_t, &mut out, false),
            -1
        );
        assert_eq!(out, 700);
        assert!(!state.peds_done.contains_key(&ped_t));
        assert_eq!(
            script_car_result(&mut state, "res", ped_t, &mut out, false),
            0
        );
        let unknown = 999;
        assert_eq!(
            script_car_result(&mut state, "res", unknown, &mut out, false),
            -1
        );
    }

    #[test]
    fn ask_script_ped_prunes_queues_and_reports_refusals() {
        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        let t = ask_script_ped(&mut h, &mut state, "res", 0x222, 1.0, 2.0, 3.0, 5.0);
        assert_eq!(t, 1);
        assert!(state.peds.wanted(t));
        assert!(!state.vehicle_jobs.wanted(t));
        let c = &state.cars[0];
        assert!(c.ped);
        assert_eq!(c.pos, [1.0, 2.0, 3.0]);
        assert_eq!(c.heading, 5.0);

        assert!(state.peds.made(t, 100));
        state.peds_done.insert(1, state.cars[0].clone());
        h.exists.insert(100);
        let t2 = ask_script_ped(&mut h, &mut state, "res2", 0x223, 0.0, 0.0, 0.0, 0.0);
        assert_eq!(t2, 2);
        assert_eq!(state.peds.slot_of(&100), 0);
        h.exists.remove(&100);
        let t3 = ask_script_ped(&mut h, &mut state, "res3", 0x224, 0.0, 0.0, 0.0, 0.0);
        assert_eq!(t3, 3);
        assert_eq!(state.peds.slot_of(&100), -1);

        let mut full = ScriptJobs::new();
        for i in 0..32 {
            full.peds.ask(1000 + i, "rr");
        }
        let mut h = Mock::new();
        assert_eq!(
            ask_script_ped(&mut h, &mut full, "rr", 1, 0.0, 0.0, 0.0, 0.0),
            0
        );
        assert_eq!(
            h.logs,
            vec!["script ped: rr gets no more: it has as many as a resource may have"]
        );
        let mut all = ScriptJobs::new();
        for r in 0..32 {
            assert!(all.peds.ask(2000 + r * 2, &format!("r{}", r)));
            assert!(all.peds.ask(2001 + r * 2, &format!("r{}", r)));
        }
        assert_eq!(
            ask_script_ped(&mut h, &mut all, "fresh", 1, 0.0, 0.0, 0.0, 0.0),
            0
        );
        assert_eq!(
            h.logs.last().unwrap(),
            "script ped: fresh gets no more: there are as many as all resources may have"
        );
    }

    #[test]
    fn car_step_gates_on_ask_room_model_and_vehicle_state() {
        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        car_step(&mut h, &mut state, 9);
        assert!(h.room_calls.is_empty());

        state.car_ask = 0x4D;
        h.room = false;
        car_step(&mut h, &mut state, 9);
        assert_eq!(state.car_ask, 0x4D);
        assert!(h.room_calls == vec!["test car".to_string()]);
        assert!(h.vehicle_model_calls.is_empty());

        h.room = true;
        h.is_vehicle_model = false;
        car_step(&mut h, &mut state, 9);
        assert_eq!(state.car_ask, 0);
        assert_eq!(h.vehicle_model_calls, vec![0x4D]);
        assert_eq!(
            h.notices,
            vec![(
                "test car".to_string(),
                "that is no vehicle model".to_string(),
                K_DANGER
            )]
        );
        assert!(h.spawn_vehicle_calls.is_empty());

        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        state.car_ask = 0x4D;
        h.in_any_vehicle = true;
        car_step(&mut h, &mut state, 42);
        assert_eq!(state.car_ask, 0);
        assert_eq!(h.in_any_vehicle_calls, vec![42]);
        assert_eq!(
            h.notices,
            vec![(
                "test car".to_string(),
                "get out of this one first".to_string(),
                K_DANGER
            )]
        );
        assert!(h.coords_calls.is_empty());
    }

    #[test]
    fn car_step_waits_for_model_and_spawns_in_front_of_the_player() {
        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        h.now = 1_000;
        h.coords = [10.0, 20.0, 30.0];
        h.heading = 0.0;
        h.spawn_vehicle_result = (true, 900);
        state.car_ask = 0x4D;
        car_step(&mut h, &mut state, 7);
        assert_eq!(state.car_ask, 0);
        assert!(h.model_seq.is_empty());
        assert_eq!(h.has_model_calls, vec![0x4D]);
        assert_eq!(h.coords_calls, vec![7, 7]);
        assert_eq!(h.heading_calls, vec![7, 7]);
        assert_eq!(
            h.spawn_vehicle_calls,
            vec![(0x4D, [10.0, 24.0, 30.0], 0.0)]
        );
        assert_eq!(h.made_calls, vec![900]);
        assert_eq!(h.mission_calls, vec![900]);
        assert_eq!(h.open_calls, vec![(900, "car command".to_string())]);
        assert_eq!(h.into_calls, vec![(7, 900, -1)]);
        assert_eq!(
            h.logs,
            vec!["car command: 0x000000000000004D made in 0 ms, we drive it"]
        );
        assert!(h.notices.is_empty());

        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        h.now = 1_000;
        h.wait_step = 1_000;
        h.coords = [10.0, 20.0, 30.0];
        h.on_wait = Some([50.0, 60.0, 70.0]);
        h.model_seq.push_back(Some(false));
        h.model_default = Some(true);
        state.car_ask = 0x4D;
        car_step(&mut h, &mut state, 7);
        assert_eq!(h.wait_frames, 1);
        assert_eq!(h.request_calls, vec![0x4D]);
        assert_eq!(h.has_model_calls, vec![0x4D, 0x4D]);
        assert_eq!(
            h.spawn_vehicle_calls,
            vec![(0x4D, [50.0, 64.0, 70.0], 0.0)]
        );
        assert_eq!(
            h.logs,
            vec![
                "car command: model 0x000000000000004D not loaded yet: asked for it",
                "car command: model 0x000000000000004D loaded after 1000 ms",
                "car command: 0x000000000000004D made in 1000 ms, we drive it",
            ]
        );
    }

    #[test]
    fn car_step_reports_model_timeout_and_spawn_refusal() {
        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        h.now = 2_000;
        h.wait_step = 60_000;
        h.model_default = Some(false);
        state.car_ask = 0x4D;
        car_step(&mut h, &mut state, 7);
        assert_eq!(h.wait_frames, 1);
        assert!(h.spawn_vehicle_calls.is_empty());
        assert_eq!(
            h.notices,
            vec![(
                "test car".to_string(),
                "its model did not load in 60 s".to_string(),
                K_DANGER
            )]
        );
        assert_eq!(
            h.logs,
            vec![
                "car command: model 0x000000000000004D not loaded yet: asked for it",
                "car command: model 0x000000000000004D still not loaded after 60 s: given up",
            ]
        );

        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        h.spawn_vehicle_result = (true, 0);
        state.car_ask = 0x4D;
        car_step(&mut h, &mut state, 7);
        assert_eq!(
            h.logs,
            vec!["car command: spawnVehicle 0x000000000000004D refused"]
        );
        assert_eq!(
            h.notices,
            vec![(
                "test car".to_string(),
                "the game would not make it".to_string(),
                K_DANGER
            )]
        );
        assert!(h.made_calls.is_empty());
        assert!(h.into_calls.is_empty());

        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        h.spawn_vehicle_result = (false, 900);
        state.car_ask = 0x4D;
        car_step(&mut h, &mut state, 7);
        assert!(h.made_calls.is_empty());
        assert_eq!(h.logs.len(), 1);
    }

    #[test]
    fn wait_model_script_honours_cancel_broken_and_fault_paths() {
        let mut h = Mock::new();
        let mut broken = false;
        let mut cancelled = true;
        assert!(!wait_model_script(
            &mut h,
            &mut broken,
            0x10,
            "w",
            &mut || cancelled
        ));
        assert!(h.has_model_calls.is_empty());
        cancelled = false;
        broken = true;
        assert!(wait_model_script(
            &mut h,
            &mut broken,
            0x10,
            "w",
            &mut || cancelled
        ));
        assert!(h.has_model_calls.is_empty());

        let mut h = Mock::new();
        let mut broken = false;
        h.model_seq.push_back(None);
        assert!(wait_model_script(
            &mut h,
            &mut broken,
            0x10,
            "cmd",
            &mut || false
        ));
        assert!(broken);
        assert_eq!(
            h.logs,
            vec!["cmd: HAS_MODEL_LOADED failed; creating without waiting for the model from now on"]
        );

        let mut h = Mock::new();
        let mut broken = false;
        h.spawn_vehicle_result = (true, 0);
        h.model_seq.push_back(Some(false));
        h.request_calls.clear();
        assert!(wait_model_script(
            &mut h,
            &mut broken,
            0x10,
            "cmd",
            &mut || false
        ));
        assert!(!broken);
        assert_eq!(h.wait_frames, 1);
        assert_eq!(
            h.logs,
            vec![
                "cmd: model 0x0000000000000010 not loaded yet: asked for it",
                "cmd: model 0x0000000000000010 loaded after 0 ms",
            ]
        );
    }

    #[test]
    fn wait_model_script_cancels_mid_wait_and_logs_loading_progress() {
        let mut h = Mock::new();
        let flag = Rc::new(Cell::new(false));
        h.cancel_on_wait = Some((2, flag.clone()));
        h.model_default = Some(false);
        h.wait_step = 1_000;
        let mut broken = false;
        let mut cancel = || flag.get();
        assert!(!wait_model_script(
            &mut h,
            &mut broken,
            0x10,
            "ped",
            &mut cancel
        ));
        assert_eq!(h.wait_frames, 2);
        assert_eq!(h.request_calls, vec![0x10, 0x10]);
        assert_eq!(
            h.logs,
            vec![
                "ped: model 0x0000000000000010 not loaded yet: asked for it",
                "ped: model 0x0000000000000010 loading, 1 s",
            ]
        );

        let mut h = Mock::new();
        h.model_default = Some(false);
        h.wait_step = 1_000;
        let mut broken = false;
        assert!(!wait_model_script(
            &mut h,
            &mut broken,
            0x10,
            "ped",
            &mut || false
        ));
        assert_eq!(h.wait_frames, 60);
        assert_eq!(h.request_calls.len(), 60);
        assert_eq!(
            h.logs.last().unwrap(),
            "ped: model 0x0000000000000010 still not loaded after 60 s: given up"
        );
    }

    #[test]
    fn wait_model_script_returns_false_when_request_model_fails() {
        let mut h = Mock::new();
        h.model_default = Some(false);
        h.request_ok = false;
        let mut broken = false;
        assert!(wait_model_script(
            &mut h,
            &mut broken,
            0x10,
            "cmd",
            &mut || false
        ));
        assert!(broken);
        assert_eq!(
            h.logs,
            vec!["cmd: REQUEST_MODEL failed; creating without waiting for the model from now on"]
        );
        assert_eq!(h.wait_frames, 0);
    }

    #[test]
    fn script_car_step_makes_a_ped_and_reports_pending_ready_and_failed_results() {
        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        let t = ask_script_ped(&mut h, &mut state, "res", 0x222, 1.0, 2.0, 3.0, 5.0);
        h.now = 500;
        script_car_step(&mut h, &mut state);
        assert_eq!(state.car_making, 0);
        assert_eq!(h.ped_model_calls, vec![0x222]);
        assert_eq!(h.has_model_calls, vec![0x222]);
        assert_eq!(
            h.spawn_ped_guarded_calls,
            vec![(0x222, [1.0, 2.0, 3.0], 5.0)]
        );
        assert_eq!(h.mission_calls, vec![700]);
        assert_eq!(
            h.logs,
            vec!["script ped 1: 0x0000000000000222 made in 0 ms"]
        );
        assert!(state.peds_done.contains_key(&t));
        let mut out = 0;
        assert_eq!(script_car_result(&mut state, "res", t, &mut out, false), 1);
        assert_eq!(out, 700);

        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        let t = ask_script_ped(&mut h, &mut state, "res", 0x222, 1.0, 2.0, 3.0, 5.0);
        h.ped_model_ok = Some(false);
        script_car_step(&mut h, &mut state);
        assert_eq!(
            h.logs,
            vec!["script ped 1: 0x0000000000000222 is no ped model"]
        );
        assert!(h.has_model_calls.is_empty());
        assert_eq!(state.peds_done[&t].state, -1);
        assert!(!state.peds.wanted(t));
        let mut out = 0;
        assert_eq!(script_car_result(&mut state, "res", t, &mut out, false), -1);
        assert_eq!(out, 0);

        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        let t = ask_script_ped(&mut h, &mut state, "res", 0x222, 1.0, 2.0, 3.0, 5.0);
        h.ped_model_ok = None;
        script_car_step(&mut h, &mut state);
        assert_eq!(
            h.logs,
            vec!["script ped 1: 0x0000000000000222 is no ped model"]
        );
        assert!(h.spawn_ped_guarded_calls.is_empty());
        assert!(!state.peds.wanted(t));

        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        let t = ask_script_ped(&mut h, &mut state, "res", 0x222, 1.0, 2.0, 3.0, 5.0);
        h.spawn_ped_guarded = Some(0);
        script_car_step(&mut h, &mut state);
        assert_eq!(
            h.logs,
            vec!["script ped 1: spawnPed 0x0000000000000222 refused"]
        );
        assert!(h.mission_calls.is_empty());
        assert!(!state.peds.wanted(t));
        assert_eq!(state.peds_done[&t].state, -1);

        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        let t = ask_script_ped(&mut h, &mut state, "res", 0x222, 1.0, 2.0, 3.0, 5.0);
        state.peds.failed(t);
        script_car_step(&mut h, &mut state);
        assert!(h.ped_model_calls.is_empty());
        assert!(h.spawn_ped_guarded_calls.is_empty());
        assert_eq!(state.peds_done[&t].state, -1);
        assert_eq!(state.peds_done[&t].ticket, t);
    }

    #[test]
    fn script_ped_make_waits_for_the_model_with_script_ped_logs() {
        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        let t = ask_script_ped(&mut h, &mut state, "res", 0x222, 1.0, 2.0, 3.0, 5.0);
        h.now = 1_000;
        h.wait_step = 500;
        h.model_seq.push_back(Some(false));
        h.model_default = Some(true);
        script_car_step(&mut h, &mut state);
        assert_eq!(h.wait_frames, 1);
        assert_eq!(h.request_calls, vec![0x222]);
        assert_eq!(
            h.spawn_ped_guarded_calls,
            vec![(0x222, [1.0, 2.0, 3.0], 5.0)]
        );
        assert_eq!(
            h.logs,
            vec![
                "script ped: model 0x0000000000000222 not loaded yet: asked for it",
                "script ped: model 0x0000000000000222 loaded after 500 ms",
                "script ped 1: 0x0000000000000222 made in 500 ms",
            ]
        );
        assert_eq!(state.peds_done[&t].state, 1);
        assert_eq!(state.peds_done[&t].out, 700);
        assert_eq!(state.car_making, 0);
    }

    #[test]
    fn delete_script_ped_and_stopped_peds_delete_their_bodies() {
        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        assert!(!delete_script_ped(&mut h, &mut state, 500));
        assert!(h.deleted_bodies.is_empty());

        let t = ask_script_ped(&mut h, &mut state, "res", 1, 0.0, 0.0, 0.0, 0.0);
        assert!(state.peds.made(t, 500));
        assert!(delete_script_ped(&mut h, &mut state, 500));
        assert_eq!(h.deleted_bodies, vec![500]);

        let t2 = ask_script_ped(&mut h, &mut state, "res", 1, 0.0, 0.0, 0.0, 0.0);
        assert!(state.peds.made(t2, 501));
        script_peds_stopped(&mut h, &mut state, "res");
        assert_eq!(h.deleted_bodies, vec![500, 501]);
        assert_eq!(
            h.logs.last().unwrap(),
            "script peds: 1 of res deleted with it"
        );
        assert!(!state.peds.wanted(t2));
        assert!(!state.peds.wanted(t));

        h.logs.clear();
        script_peds_stopped(&mut h, &mut state, "res");
        assert!(h.logs.is_empty());
    }

    #[test]
    fn script_ped_takes_orders_checks_the_registry_and_logs_only_eight_times() {
        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        assert!(script_ped_takes_orders(&mut h, &mut state, 1));
        assert!(h.orders_calls.is_empty());

        let t = ask_script_ped(&mut h, &mut state, "res", 1, 0.0, 0.0, 0.0, 0.0);
        assert!(state.peds.made(t, 500));
        assert!(script_ped_takes_orders(&mut h, &mut state, 500));
        assert_eq!(h.orders_calls, vec![500]);

        h.orders = Err("head");
        for _ in 0..10 {
            assert!(!script_ped_takes_orders(&mut h, &mut state, 500));
        }
        assert_eq!(h.orders_calls.len(), 11);
        assert_eq!(h.logs.len(), 8);
        assert!(h.logs.iter().all(|l| l
            == "script ped: a task for it left out (no head part: simplified, far?)"));
        assert_eq!(state.said_ped_part, 10);
    }

    #[test]
    fn abandoned_vehicle_empty_checks_passenger_bounds_and_every_seat() {
        let mut h = Mock::new();
        h.max_passengers = None;
        assert!(!abandoned_vehicle_empty(&mut h, 5));
        assert!(h.seat_calls.is_empty());

        h.max_passengers = Some(-1);
        assert!(!abandoned_vehicle_empty(&mut h, 5));
        h.max_passengers = Some(33);
        assert!(!abandoned_vehicle_empty(&mut h, 5));

        h.max_passengers = Some(0);
        assert!(abandoned_vehicle_empty(&mut h, 5));
        assert_eq!(h.seat_calls, vec![(5, -1)]);

        let mut h = Mock::new();
        h.max_passengers = Some(2);
        assert!(abandoned_vehicle_empty(&mut h, 6));
        assert_eq!(h.seat_calls, vec![(6, -1), (6, 0), (6, 1)]);

        let mut h = Mock::new();
        h.max_passengers = Some(3);
        h.seats.insert(1, 400);
        assert!(!abandoned_vehicle_empty(&mut h, 7));
        assert_eq!(h.seat_calls, vec![(7, -1), (7, 0), (7, 1)]);
    }

    #[test]
    fn delete_abandoned_script_vehicle_respects_validity_ownership_occupancy_and_fallback() {
        let mut h = Mock::new();
        delete_abandoned_script_vehicle(&mut h, 0);
        assert!(h.max_passengers_calls.is_empty());

        h.exists.insert(10);
        h.my_vehicles = vec![10];
        delete_abandoned_script_vehicle(&mut h, 10);
        assert!(h.max_passengers_calls.is_empty());

        h.my_vehicles.clear();
        h.max_passengers = Some(0);
        h.seats.insert(-1, 44);
        delete_abandoned_script_vehicle(&mut h, 10);
        assert!(h.delete_vehicle_calls.is_empty());

        let mut h = Mock::new();
        h.exists.insert(20);
        h.max_passengers = Some(0);
        h.delete_on_invoke = true;
        delete_abandoned_script_vehicle(&mut h, 20);
        assert_eq!(h.mission_calls, vec![20]);
        assert_eq!(h.before_delete, vec![20]);
        assert_eq!(h.delete_vehicle_calls, vec![20]);
        assert!(h.delete_entity_calls.is_empty());

        let mut h = Mock::new();
        h.exists.insert(30);
        h.max_passengers = Some(0);
        delete_abandoned_script_vehicle(&mut h, 30);
        assert_eq!(h.delete_vehicle_calls, vec![30]);
        assert_eq!(h.delete_entity_calls, vec![30]);
        assert!(!h.exists.contains(&30));
    }

    #[test]
    fn script_vehicle_jobs_stopped_deletes_ready_cars_and_prunes_their_queue_entries() {
        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        let t1 = ask_script_car(&mut state, "res", 0x10, 0.0, 0.0, 0.0, 0.0);
        let t2 = ask_script_car(&mut state, "other", 0x11, 0.0, 0.0, 0.0, 0.0);
        assert!(state.vehicle_jobs.complete(t1, 900, 0));
        h.exists.insert(900);
        h.max_passengers = Some(0);
        script_vehicle_jobs_stopped(&mut h, &mut state, "res");
        assert_eq!(h.delete_vehicle_calls, vec![900]);
        assert_eq!(state.cars.len(), 1);
        assert_eq!(state.cars[0].ticket, t2);
        assert!(state.vehicle_jobs.wanted(t2));
        assert!(!state.vehicle_jobs.wanted(t1));
    }

    #[test]
    fn script_car_step_expires_and_deletes_ready_jobs_first() {
        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        let t = ask_script_car(&mut state, "res", 0x10, 0.0, 0.0, 0.0, 0.0);
        state.cars.clear();
        assert!(state.vehicle_jobs.complete(t, 610, 0));
        h.exists.insert(610);
        h.max_passengers = Some(0);
        h.now = scriptvehiclejobs::K_READY_LIFETIME_MS;
        script_car_step(&mut h, &mut state);
        assert_eq!(h.delete_vehicle_calls, vec![610]);
    }

    #[test]
    fn script_car_step_makes_vehicles_and_handles_refusals_and_discards() {
        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        let t = ask_script_car(&mut state, "res", 0x10, 4.0, 5.0, 6.0, 0.25);
        h.now = 100;
        h.spawn_vehicle_result = (true, 800);
        script_car_step(&mut h, &mut state);
        assert_eq!(state.car_making, 0);
        assert_eq!(h.spawn_vehicle_calls, vec![(0x10, [4.0, 5.0, 6.0], 0.25)]);
        assert_eq!(h.made_calls, vec![800]);
        assert_eq!(h.mission_calls, vec![800]);
        assert_eq!(h.logs, vec!["script car 1: 0x0000000000000010 made in 0 ms"]);
        let mut out = 0;
        assert_eq!(script_car_result(&mut state, "res", t, &mut out, true), 1);
        assert_eq!(out, 800);

        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        let t = ask_script_car(&mut state, "res", 0x10, 0.0, 0.0, 0.0, 0.0);
        h.is_vehicle_model = false;
        script_car_step(&mut h, &mut state);
        assert_eq!(
            h.logs,
            vec!["script car 1: 0x0000000000000010 is no vehicle model"]
        );
        assert!(h.spawn_vehicle_calls.is_empty());
        assert!(!state.vehicle_jobs.wanted(t));
        let mut out = 0;
        assert_eq!(script_car_result(&mut state, "res", t, &mut out, true), -1);

        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        let t = ask_script_car(&mut state, "res", 0x10, 0.0, 0.0, 0.0, 0.0);
        h.spawn_vehicle_result = (true, 0);
        script_car_step(&mut h, &mut state);
        assert_eq!(
            h.logs,
            vec!["script car 1: spawnVehicle 0x0000000000000010 refused"]
        );
        assert!(h.made_calls.is_empty());
        assert!(!state.vehicle_jobs.wanted(t));

        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        let t = ask_script_car(&mut state, "res", 0x10, 0.0, 0.0, 0.0, 0.0);
        assert!(state.vehicle_jobs.complete(t, 777, 0));
        h.spawn_vehicle_result = (true, 800);
        h.exists.insert(800);
        h.max_passengers = Some(0);
        script_car_step(&mut h, &mut state);
        assert_eq!(h.made_calls, vec![800]);
        assert_eq!(h.delete_vehicle_calls, vec![800]);
        assert_eq!(h.mission_calls, vec![800]);
        assert_eq!(
            h.logs,
            vec!["script car 1: result discarded after its resource stopped"]
        );

        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        let t = ask_script_car(&mut state, "res", 0x10, 0.0, 0.0, 0.0, 0.0);
        state.vehicle_jobs.stop("res");
        h.room = false;
        script_car_step(&mut h, &mut state);
        assert_eq!(h.room_calls, vec!["a resource's car".to_string()]);
        assert_eq!(state.cars.len(), 1);
        h.room = true;
        script_car_step(&mut h, &mut state);
        assert!(state.cars.is_empty());
        assert!(h.logs.is_empty());
        assert!(h.vehicle_model_calls.is_empty());
        assert_eq!(state.car_making, 0);
        let _ = t;
    }

    #[test]
    fn script_car_step_ped_front_ignores_room_and_grows_the_done_map_capped() {
        let mut h = Mock::new();
        let mut state = ScriptJobs::new();
        let t = ask_script_ped(&mut h, &mut state, "res", 0x222, 1.0, 2.0, 3.0, 5.0);
        h.room = false;
        h.wait_step = 1;
        h.model_seq.push_back(Some(true));
        script_car_step(&mut h, &mut state);
        assert!(h.room_calls.is_empty());
        assert!(state.peds_done.contains_key(&t));

        for i in 0..40 {
            state.peds_done.insert(100 + i, ScriptCar::default());
        }
        let t2 = queue_script_car(&mut state, "res", 0x222, 1.0, 2.0, 3.0, 5.0, true);
        state.peds.ask(t2, "res");
        script_car_step(&mut h, &mut state);
        assert_eq!(state.peds_done.len(), K_PEDS_DONE_MAX);
        assert!(!state.peds_done.contains_key(&100));
        assert!(!state.peds_done.contains_key(&t));
        assert!(!state.peds_done.contains_key(&t2));
        assert!(state.peds_done.contains_key(&108));
        assert!(state.peds_done.contains_key(&139));
    }
}
