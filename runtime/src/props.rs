use std::collections::{BTreeMap, VecDeque};

use crate::mapper;

pub const K_CREATE_MODEL_HIDE_EXCLUDING_SCRIPT_OBJECTS: u64 = 0x65554E822EC9F6F5;
pub const K_REMOVE_MODEL_HIDE: u64 = 0x8909DEC5C0C7567A;
pub const K_RAD: f32 = 3.14159265 / 180.0;
pub const K_MAX_PROPS: usize = 32;
pub const K_MAX_PROPS_DONE: usize = 64;
pub const K_PROP_LOAD_MS: u64 = 10_000;
pub const K_MAP_SUMMARY_MS: u64 = 60_000;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScriptProp {
    pub ticket: i32,
    pub item: mapper::Item,
    pub shared: bool,
    pub state: i32,
    pub out: u64,
    pub since: u64,
}

#[derive(Debug, Default)]
pub struct ScriptProps {
    pub props: VecDeque<ScriptProp>,
    pub done: BTreeMap<i32, ScriptProp>,
    pub prop_ticket: i32,
    pub prop_making: i32,
}

impl ScriptProps {
    pub fn new() -> ScriptProps {
        ScriptProps::default()
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct MapWorker {
    pub said: u64,
    pub last: mapper::Counters,
}

pub trait Host {
    fn now_ms(&mut self) -> u64;
    fn wait_frame(&mut self);
    fn model_valid(&mut self, model: u64) -> Option<bool>;
    fn has_model(&mut self, model: u64) -> Option<bool>;
    fn request_model(&mut self, model: u64) -> bool;
    fn guarded_spawn_object(&mut self, model: u64, pos: [f32; 3]) -> Option<u64>;
    fn invoke_model_hide(
        &mut self,
        native: u64,
        pos: [f32; 3],
        radius: f32,
        model: u64,
        include_scripts: bool,
    ) -> bool;
    fn set_mission_entity(&mut self, e: u64);
    fn set_entity_rotation(&mut self, e: u64, rot: [f32; 3], order: i32, dynamic: bool);
    fn freeze_entity_position(&mut self, e: u64, frozen: bool);
    fn set_entity_collision(&mut self, e: u64, on: bool, keep: bool, p4: bool);
    fn set_entity_load_collision_flag(&mut self, e: u64, on: bool);
    fn set_entity_invincible(&mut self, e: u64, on: bool);
    fn set_entity_can_be_damaged(&mut self, e: u64, on: bool);
    fn set_entity_visible(&mut self, e: u64, visible: bool);
    fn set_entity_lod_dist(&mut self, e: u64, dist: i32);
    fn does_entity_exist(&mut self, e: u64) -> bool;
    fn delete_object(&mut self, o: u64);
    fn delete_entity(&mut self, e: u64);
    fn propsync_made(&mut self, object: u64, model: u64, ticket: i32);
    fn player_ped(&mut self) -> u64;
    fn entity_coords(&mut self, e: u64) -> [f32; 3];
    fn log(&mut self, line: String);
}

pub fn guarded_model_hide<H: Host>(
    host: &mut H,
    native: u64,
    pos: [f32; 3],
    radius: f32,
    model: u64,
) -> bool {
    let include_scripts = native == K_CREATE_MODEL_HIDE_EXCLUDING_SCRIPT_OBJECTS;
    host.invoke_model_hide(native, pos, radius, model, include_scripts)
}

pub fn settle_prop<H: Host>(host: &mut H, o: u64, it: &mapper::Item) {
    host.set_mission_entity(o);
    host.set_entity_rotation(
        o,
        [
            it.rot[0] * K_RAD,
            it.rot[1] * K_RAD,
            it.rot[2] * K_RAD,
        ],
        2,
        true,
    );
    host.freeze_entity_position(o, it.frozen);
    host.set_entity_collision(o, it.collision, it.collision, false);
    if it.collision {
        host.set_entity_load_collision_flag(o, true);
    }
    host.set_entity_invincible(o, it.invincible);
    host.set_entity_can_be_damaged(o, !it.invincible);
    if !it.visible {
        host.set_entity_visible(o, false);
    }
    if it.lod > 0 {
        host.set_entity_lod_dist(o, it.lod);
    }
}

pub fn delete_prop<H: Host>(host: &mut H, o: u64) {
    if o == 0 || !host.does_entity_exist(o) {
        return;
    }
    host.set_mission_entity(o);
    host.delete_object(o);
    if host.does_entity_exist(o) {
        host.delete_entity(o);
    }
}

pub fn prop_model_state<H: Host>(host: &mut H, model: u64) -> i32 {
    match host.model_valid(model) {
        Some(true) => {}
        _ => return -1,
    }
    match host.has_model(model) {
        Some(true) => return 1,
        Some(false) => {}
        None => return -1,
    }
    let _ = host.request_model(model);
    0
}

pub fn ask_script_prop(
    state: &mut ScriptProps,
    model: u64,
    x: f32,
    y: f32,
    z: f32,
    dynamic: bool,
    shared: bool,
) -> i32 {
    if state.props.len() > K_MAX_PROPS || model == 0 {
        return 0;
    }
    state.prop_ticket += 1;
    let mut item = mapper::Item::default_item();
    item.model = model;
    item.pos = [x, y, z];
    item.frozen = !dynamic;
    item.invincible = false;
    let p = ScriptProp {
        ticket: state.prop_ticket,
        item,
        shared,
        state: 0,
        out: 0,
        since: 0,
    };
    state.props.push_back(p);
    state.prop_ticket
}

pub fn ask_stand_in(state: &mut ScriptProps, model: u64, pos: [f32; 3]) -> i32 {
    if state.props.len() > K_MAX_PROPS || model == 0 {
        return 0;
    }
    state.prop_ticket += 1;
    let mut item = mapper::Item::default_item();
    item.model = model;
    item.pos = pos;
    item.frozen = true;
    item.collision = false;
    item.invincible = true;
    let p = ScriptProp {
        ticket: state.prop_ticket,
        item,
        shared: false,
        state: 0,
        out: 0,
        since: 0,
    };
    state.props.push_back(p);
    state.prop_ticket
}

pub fn ask_shared_prop(
    state: &mut ScriptProps,
    model: u64,
    pos: [f32; 3],
    rot: [f32; 3],
    solid: bool,
) -> i32 {
    if state.props.len() > K_MAX_PROPS || model == 0 {
        return 0;
    }
    state.prop_ticket += 1;
    let mut item = mapper::Item::default_item();
    item.model = model;
    item.pos = pos;
    for i in 0..3 {
        item.rot[i] = rot[i] * 180.0f32 / 3.14159265f32;
    }
    item.frozen = true;
    item.collision = solid;
    item.invincible = true;
    let p = ScriptProp {
        ticket: state.prop_ticket,
        item,
        shared: false,
        state: 0,
        out: 0,
        since: 0,
    };
    state.props.push_back(p);
    state.prop_ticket
}

pub fn script_prop_result(state: &mut ScriptProps, ticket: i32, out: &mut u64) -> i32 {
    if let Some(p) = state.done.remove(&ticket) {
        *out = p.out;
        return p.state;
    }
    if ticket == state.prop_making {
        return 0;
    }
    for p in &state.props {
        if p.ticket == ticket {
            return 0;
        }
    }
    -1
}

pub fn script_prop_step<H: Host>(host: &mut H, state: &mut ScriptProps) {
    let mut p = match state.props.pop_front() {
        Some(p) => p,
        None => return,
    };
    state.prop_making = p.ticket;
    let t0 = host.now_ms();
    let mut m = prop_model_state(host, p.item.model);
    while m == 0 && host.now_ms().wrapping_sub(t0) < K_PROP_LOAD_MS {
        host.wait_frame();
        m = prop_model_state(host, p.item.model);
    }
    if m <= 0 {
        host.log(format!(
            "script prop {}: model 0x{:016X} {}",
            p.ticket,
            p.item.model,
            if m < 0 { "is no model" } else { "did not load in 10 s" }
        ));
        p.state = -1;
    } else if let Some(o) = host.guarded_spawn_object(p.item.model, p.item.pos) {
        p.out = o;
        settle_prop(host, o, &p.item);
        p.state = 1;
        if p.shared {
            host.propsync_made(o, p.item.model, p.ticket);
        }
        let made_ms = host.now_ms().wrapping_sub(t0);
        host.log(format!(
            "script prop {}: 0x{:016X} made in {} ms",
            p.ticket, p.item.model, made_ms
        ));
    } else {
        host.log(format!(
            "script prop {}: spawnObject 0x{:016X} refused",
            p.ticket, p.item.model
        ));
        p.state = -1;
    }
    state.done.insert(p.ticket, p);
    state.prop_making = 0;
    while state.done.len() > K_MAX_PROPS_DONE {
        let first = match state.done.keys().next() {
            Some(&k) => k,
            None => break,
        };
        state.done.remove(&first);
    }
}

pub struct MapGame<'a, H: Host> {
    pub host: &'a mut H,
}

fn handle_object(h: &mapper::Handle) -> u64 {
    if h.a != 0 {
        h.a
    } else {
        h.b
    }
}

impl<'a, H: Host> mapper::Game for MapGame<'a, H> {
    fn create(&mut self, it: &mapper::Item, h: &mut mapper::Handle) -> i32 {
        let m = prop_model_state(self.host, it.model);
        if m <= 0 {
            return m;
        }
        let o = match self.host.guarded_spawn_object(it.model, it.pos) {
            Some(o) => o,
            None => return -1,
        };
        settle_prop(self.host, o, it);
        h.a = o;
        h.b = 0;
        1
    }

    fn remove(&mut self, h: &mut mapper::Handle) {
        let o = handle_object(h);
        delete_prop(self.host, o);
        *h = mapper::Handle::default();
    }

    fn exists(&mut self, h: &mapper::Handle) -> bool {
        let o = handle_object(h);
        self.host.does_entity_exist(o)
    }

    fn hide(&mut self, x: &mapper::Hide) {
        let _ = guarded_model_hide(
            self.host,
            K_CREATE_MODEL_HIDE_EXCLUDING_SCRIPT_OBJECTS,
            x.pos,
            x.radius,
            x.model,
        );
    }

    fn restore(&mut self, x: &mapper::Hide) {
        let _ = guarded_model_hide(self.host, K_REMOVE_MODEL_HIDE, x.pos, x.radius, x.model);
    }
}

pub fn load_map<H: Host>(
    host: &mut H,
    maps: &mapper::Runtime,
    res: &str,
    path: &str,
    text: &str,
) -> Result<(), String> {
    if text.len() > mapper::K_MAX_FILE_BYTES {
        return Err(format!("over {} MB", mapper::K_MAX_FILE_BYTES >> 20));
    }
    let m = mapper::parse(path, text);
    let items = m.items.len();
    let hides = m.hides.len();
    let vehicles = m.vehicles;
    let err = m.error.clone();
    maps.load(res, path, m)?;
    let mut line = format!(
        "maps: {}/{}: {} props, {} hides",
        res, path, items, hides
    );
    if vehicles != 0 {
        line.push_str(&format!(", {} vehicles or people left out", vehicles));
    }
    if !err.is_empty() {
        line.push_str("; ");
        line.push_str(&err);
    }
    host.log(line);
    Ok(())
}

pub fn map_worker_step<H: Host>(
    host: &mut H,
    maps: &mapper::Runtime,
    state: &mut MapWorker,
) {
    if maps.maps() != 0 || maps.live() != 0 || maps.waiting() != 0 {
        let me = host.player_ped();
        if me != 0 {
            let at = host.entity_coords(me);
            let mut game = MapGame { host: &mut *host };
            maps.tick(&mut game, &at, true);
        }
        let now = host.now_ms();
        let c = maps.count();
        if now.wrapping_sub(state.said) >= K_MAP_SUMMARY_MS
            && (c.made != state.last.made
                || c.removed != state.last.removed
                || c.failed != state.last.failed)
        {
            state.said = now;
            state.last = c;
            host.log(format!(
                "maps: {} maps, {} props, {} made now; {} made, {} removed, {} refused, {} displaced",
                maps.maps(),
                maps.items(),
                maps.live(),
                c.made,
                c.removed,
                c.failed,
                c.displaced
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    struct Mock {
        now: u64,
        wait_frames: u64,
        wait_step: u64,
        logs: Vec<String>,
        model_valid: Option<bool>,
        model_valid_calls: Vec<u64>,
        has_model: Option<bool>,
        has_model_seq: VecDeque<Option<bool>>,
        has_model_calls: Vec<u64>,
        request_model_ok: bool,
        request_model_calls: Vec<u64>,
        guarded_spawn_object: Option<u64>,
        spawn_inserts: bool,
        spawn_object_calls: Vec<(u64, [f32; 3])>,
        model_hide_result: bool,
        model_hide_calls: Vec<(u64, [f32; 3], f32, u64, bool)>,
        mission_calls: Vec<u64>,
        rotation_calls: Vec<(u64, [f32; 3], i32, bool)>,
        freeze_calls: Vec<(u64, bool)>,
        collision_calls: Vec<(u64, bool, bool, bool)>,
        load_collision_calls: Vec<(u64, bool)>,
        invincible_calls: Vec<(u64, bool)>,
        can_be_damaged_calls: Vec<(u64, bool)>,
        visible_calls: Vec<(u64, bool)>,
        lod_calls: Vec<(u64, i32)>,
        exists: BTreeSet<u64>,
        delete_object_removes: bool,
        delete_object_calls: Vec<u64>,
        delete_entity_calls: Vec<u64>,
        propsync_calls: Vec<(u64, u64, i32)>,
        player_ped: u64,
        player_ped_calls: u32,
        coords: [f32; 3],
        coords_calls: Vec<u64>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                now: 0,
                wait_frames: 0,
                wait_step: 0,
                logs: Vec::new(),
                model_valid: Some(true),
                model_valid_calls: Vec::new(),
                has_model: Some(true),
                has_model_seq: VecDeque::new(),
                has_model_calls: Vec::new(),
                request_model_ok: true,
                request_model_calls: Vec::new(),
                guarded_spawn_object: Some(700),
                spawn_inserts: true,
                spawn_object_calls: Vec::new(),
                model_hide_result: true,
                model_hide_calls: Vec::new(),
                mission_calls: Vec::new(),
                rotation_calls: Vec::new(),
                freeze_calls: Vec::new(),
                collision_calls: Vec::new(),
                load_collision_calls: Vec::new(),
                invincible_calls: Vec::new(),
                can_be_damaged_calls: Vec::new(),
                visible_calls: Vec::new(),
                lod_calls: Vec::new(),
                exists: BTreeSet::new(),
                delete_object_removes: false,
                delete_object_calls: Vec::new(),
                delete_entity_calls: Vec::new(),
                propsync_calls: Vec::new(),
                player_ped: 0,
                player_ped_calls: 0,
                coords: [0.0; 3],
                coords_calls: Vec::new(),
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
        fn model_valid(&mut self, model: u64) -> Option<bool> {
            self.model_valid_calls.push(model);
            self.model_valid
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
        fn guarded_spawn_object(&mut self, model: u64, pos: [f32; 3]) -> Option<u64> {
            self.spawn_object_calls.push((model, pos));
            let o = self.guarded_spawn_object?;
            if self.spawn_inserts {
                self.exists.insert(o);
            }
            Some(o)
        }
        fn invoke_model_hide(
            &mut self,
            native: u64,
            pos: [f32; 3],
            radius: f32,
            model: u64,
            include_scripts: bool,
        ) -> bool {
            self.model_hide_calls
                .push((native, pos, radius, model, include_scripts));
            self.model_hide_result
        }
        fn set_mission_entity(&mut self, e: u64) {
            self.mission_calls.push(e);
        }
        fn set_entity_rotation(&mut self, e: u64, rot: [f32; 3], order: i32, dynamic: bool) {
            self.rotation_calls.push((e, rot, order, dynamic));
        }
        fn freeze_entity_position(&mut self, e: u64, frozen: bool) {
            self.freeze_calls.push((e, frozen));
        }
        fn set_entity_collision(&mut self, e: u64, on: bool, keep: bool, p4: bool) {
            self.collision_calls.push((e, on, keep, p4));
        }
        fn set_entity_load_collision_flag(&mut self, e: u64, on: bool) {
            self.load_collision_calls.push((e, on));
        }
        fn set_entity_invincible(&mut self, e: u64, on: bool) {
            self.invincible_calls.push((e, on));
        }
        fn set_entity_can_be_damaged(&mut self, e: u64, on: bool) {
            self.can_be_damaged_calls.push((e, on));
        }
        fn set_entity_visible(&mut self, e: u64, visible: bool) {
            self.visible_calls.push((e, visible));
        }
        fn set_entity_lod_dist(&mut self, e: u64, dist: i32) {
            self.lod_calls.push((e, dist));
        }
        fn does_entity_exist(&mut self, e: u64) -> bool {
            self.exists.contains(&e)
        }
        fn delete_object(&mut self, o: u64) {
            self.delete_object_calls.push(o);
            if self.delete_object_removes {
                self.exists.remove(&o);
            }
        }
        fn delete_entity(&mut self, e: u64) {
            self.delete_entity_calls.push(e);
            self.exists.remove(&e);
        }
        fn propsync_made(&mut self, object: u64, model: u64, ticket: i32) {
            self.propsync_calls.push((object, model, ticket));
        }
        fn player_ped(&mut self) -> u64 {
            self.player_ped_calls += 1;
            self.player_ped
        }
        fn entity_coords(&mut self, e: u64) -> [f32; 3] {
            self.coords_calls.push(e);
            self.coords
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    #[test]
    fn prop_model_state_maps_validation_loading_and_request_failures() {
        let mut h = Mock::new();
        assert_eq!(prop_model_state(&mut h, 0x10), 1);
        assert_eq!(h.model_valid_calls, vec![0x10]);
        assert_eq!(h.has_model_calls, vec![0x10]);
        assert!(h.request_model_calls.is_empty());

        let mut h = Mock::new();
        h.model_valid = Some(false);
        assert_eq!(prop_model_state(&mut h, 0x10), -1);
        assert!(h.has_model_calls.is_empty());
        assert!(h.request_model_calls.is_empty());

        let mut h = Mock::new();
        h.model_valid = None;
        assert_eq!(prop_model_state(&mut h, 0x10), -1);
        assert!(h.has_model_calls.is_empty());

        let mut h = Mock::new();
        h.has_model = None;
        assert_eq!(prop_model_state(&mut h, 0x10), -1);
        assert!(h.request_model_calls.is_empty());

        let mut h = Mock::new();
        h.has_model = Some(false);
        h.request_model_ok = false;
        assert_eq!(prop_model_state(&mut h, 0x10), 0);
        assert_eq!(h.request_model_calls, vec![0x10]);
    }

    #[test]
    fn settle_prop_applies_rotation_freeze_collision_invincibility_visibility_and_lod() {
        let mut h = Mock::new();
        let it = mapper::Item {
            model: 0x10,
            rot: [90.0, 180.0, 270.0],
            frozen: false,
            collision: true,
            visible: true,
            invincible: false,
            lod: 0,
            ..mapper::Item::default_item()
        };
        settle_prop(&mut h, 500, &it);
        assert_eq!(h.mission_calls, vec![500]);
        assert_eq!(
            h.rotation_calls,
            vec![(
                500,
                [90.0 * K_RAD, 180.0 * K_RAD, 270.0 * K_RAD],
                2,
                true
            )]
        );
        assert_eq!(h.freeze_calls, vec![(500, false)]);
        assert_eq!(h.collision_calls, vec![(500, true, true, false)]);
        assert_eq!(h.load_collision_calls, vec![(500, true)]);
        assert_eq!(h.invincible_calls, vec![(500, false)]);
        assert_eq!(h.can_be_damaged_calls, vec![(500, true)]);
        assert!(h.visible_calls.is_empty());
        assert!(h.lod_calls.is_empty());

        let mut h = Mock::new();
        let it = mapper::Item {
            model: 0x11,
            frozen: true,
            collision: false,
            visible: false,
            invincible: true,
            lod: 120,
            ..mapper::Item::default_item()
        };
        settle_prop(&mut h, 501, &it);
        assert_eq!(h.mission_calls, vec![501]);
        assert_eq!(h.freeze_calls, vec![(501, true)]);
        assert_eq!(h.collision_calls, vec![(501, false, false, false)]);
        assert!(h.load_collision_calls.is_empty());
        assert_eq!(h.invincible_calls, vec![(501, true)]);
        assert_eq!(h.can_be_damaged_calls, vec![(501, false)]);
        assert_eq!(h.visible_calls, vec![(501, false)]);
        assert_eq!(h.lod_calls, vec![(501, 120)]);
    }

    #[test]
    fn guarded_model_hide_sets_include_flag_by_native_and_returns_result() {
        let mut h = Mock::new();
        assert!(guarded_model_hide(
            &mut h,
            K_CREATE_MODEL_HIDE_EXCLUDING_SCRIPT_OBJECTS,
            [1.0, 2.0, 3.0],
            0.5,
            0x20
        ));
        assert!(guarded_model_hide(
            &mut h,
            K_REMOVE_MODEL_HIDE,
            [4.0, 5.0, 6.0],
            0.7,
            0x21
        ));
        assert!(guarded_model_hide(&mut h, 0x1234, [0.0; 3], 1.0, 0x22));
        assert_eq!(
            h.model_hide_calls,
            vec![
                (
                    K_CREATE_MODEL_HIDE_EXCLUDING_SCRIPT_OBJECTS,
                    [1.0, 2.0, 3.0],
                    0.5,
                    0x20,
                    true
                ),
                (K_REMOVE_MODEL_HIDE, [4.0, 5.0, 6.0], 0.7, 0x21, false),
                (0x1234, [0.0; 3], 1.0, 0x22, false),
            ]
        );
        h.model_hide_result = false;
        assert!(!guarded_model_hide(
            &mut h,
            K_REMOVE_MODEL_HIDE,
            [0.0; 3],
            0.5,
            0x20
        ));
    }

    #[test]
    fn delete_prop_checks_validity_existence_and_falls_back_to_delete_entity() {
        let mut h = Mock::new();
        delete_prop(&mut h, 0);
        delete_prop(&mut h, 10);
        assert!(h.mission_calls.is_empty());
        assert!(h.delete_object_calls.is_empty());
        assert!(h.delete_entity_calls.is_empty());

        let mut h = Mock::new();
        h.exists.insert(20);
        delete_prop(&mut h, 20);
        assert_eq!(h.mission_calls, vec![20]);
        assert_eq!(h.delete_object_calls, vec![20]);
        assert_eq!(h.delete_entity_calls, vec![20]);
        assert!(!h.exists.contains(&20));

        let mut h = Mock::new();
        h.exists.insert(30);
        h.delete_object_removes = true;
        delete_prop(&mut h, 30);
        assert_eq!(h.mission_calls, vec![30]);
        assert_eq!(h.delete_object_calls, vec![30]);
        assert!(h.delete_entity_calls.is_empty());
        assert!(!h.exists.contains(&30));
    }

    #[test]
    fn ask_functions_validate_limits_and_build_item_defaults() {
        let mut state = ScriptProps::new();
        assert_eq!(ask_script_prop(&mut state, 0, 0.0, 0.0, 0.0, true, true), 0);
        assert!(state.props.is_empty());
        assert_eq!(state.prop_ticket, 0);

        assert_eq!(
            ask_script_prop(&mut state, 0x10, 1.0, 2.0, 3.0, true, true),
            1
        );
        let p = &state.props[0];
        assert_eq!(p.ticket, 1);
        assert_eq!(p.item.model, 0x10);
        assert_eq!(p.item.pos, [1.0, 2.0, 3.0]);
        assert_eq!(p.item.rot, [0.0; 3]);
        assert!(!p.item.frozen);
        assert!(p.item.collision);
        assert!(p.item.visible);
        assert!(!p.item.invincible);
        assert_eq!(p.item.lod, 0);
        assert!(p.shared);
        assert_eq!(p.state, 0);
        assert_eq!(p.out, 0);
        assert_eq!(p.since, 0);

        assert_eq!(
            ask_script_prop(&mut state, 0x11, 0.0, 0.0, 0.0, false, false),
            2
        );
        let p = &state.props[1];
        assert!(p.item.frozen);
        assert!(!p.shared);
        assert!(!p.item.invincible);
        assert!(p.item.collision);

        assert_eq!(ask_stand_in(&mut state, 0x12, [4.0, 5.0, 6.0]), 3);
        let p = &state.props[2];
        assert_eq!(p.item.model, 0x12);
        assert_eq!(p.item.pos, [4.0, 5.0, 6.0]);
        assert!(p.item.frozen);
        assert!(!p.item.collision);
        assert!(p.item.invincible);
        assert!(!p.shared);
        assert_eq!(p.item.rot, [0.0; 3]);

        let rot = [std::f32::consts::FRAC_PI_2, 0.0, 3.14159265];
        assert_eq!(ask_shared_prop(&mut state, 0x13, [7.0, 8.0, 9.0], rot, true), 4);
        let p = &state.props[3];
        assert_eq!(p.item.model, 0x13);
        assert_eq!(p.item.pos, [7.0, 8.0, 9.0]);
        assert_eq!(p.item.rot[0], rot[0] * 180.0f32 / 3.14159265f32);
        assert_eq!(p.item.rot[1], 0.0);
        assert_eq!(p.item.rot[2], rot[2] * 180.0f32 / 3.14159265f32);
        assert!((p.item.rot[0] - 90.0).abs() < 0.001);
        assert!(p.item.frozen);
        assert!(p.item.collision);
        assert!(p.item.invincible);
        assert!(!p.shared);

        assert_eq!(ask_shared_prop(&mut state, 0x14, [0.0; 3], [0.0; 3], false), 5);
        assert!(!state.props[4].item.collision);
        assert!(state.props[4].item.frozen);
        assert!(state.props[4].item.invincible);
        assert_eq!(ask_stand_in(&mut state, 0, [0.0; 3]), 0);
        assert_eq!(ask_shared_prop(&mut state, 0, [0.0; 3], [0.0; 3], true), 0);
        assert_eq!(state.prop_ticket, 5);

        let mut full = ScriptProps::new();
        for i in 0..33 {
            assert_eq!(
                ask_script_prop(&mut full, 1, 0.0, 0.0, 0.0, true, false),
                i + 1
            );
        }
        assert_eq!(full.props.len(), 33);
        assert_eq!(
            ask_script_prop(&mut full, 1, 0.0, 0.0, 0.0, true, false),
            0
        );
        assert_eq!(ask_stand_in(&mut full, 1, [0.0; 3]), 0);
        assert_eq!(ask_shared_prop(&mut full, 1, [0.0; 3], [0.0; 3], true), 0);
        assert_eq!(full.prop_ticket, 33);
        assert_eq!(full.props.len(), 33);
    }

    #[test]
    fn script_prop_result_returns_making_queued_done_and_missing() {
        let mut state = ScriptProps::new();
        let t = ask_script_prop(&mut state, 0x10, 0.0, 0.0, 0.0, true, false);
        assert_eq!(t, 1);
        let mut out = 9;
        assert_eq!(script_prop_result(&mut state, 1, &mut out), 0);
        assert_eq!(out, 9);

        state.prop_making = 7;
        out = 11;
        assert_eq!(script_prop_result(&mut state, 7, &mut out), 0);
        assert_eq!(out, 11);

        state.done.insert(
            5,
            ScriptProp {
                ticket: 5,
                state: 1,
                out: 700,
                ..ScriptProp::default()
            },
        );
        out = 0;
        assert_eq!(script_prop_result(&mut state, 5, &mut out), 1);
        assert_eq!(out, 700);
        assert!(!state.done.contains_key(&5));
        out = 700;
        assert_eq!(script_prop_result(&mut state, 5, &mut out), -1);
        assert_eq!(out, 700);

        state.done.insert(
            6,
            ScriptProp {
                ticket: 6,
                state: -1,
                out: 0,
                ..ScriptProp::default()
            },
        );
        out = 42;
        assert_eq!(script_prop_result(&mut state, 6, &mut out), -1);
        assert_eq!(out, 0);
        assert!(!state.done.contains_key(&6));
    }

    #[test]
    fn script_prop_step_rejects_invalid_and_timed_out_models() {
        let mut h = Mock::new();
        let mut state = ScriptProps::new();
        assert_eq!(ask_script_prop(&mut state, 0x30, 1.0, 2.0, 3.0, true, false), 1);
        h.model_valid = Some(false);
        script_prop_step(&mut h, &mut state);
        assert_eq!(
            h.logs,
            vec!["script prop 1: model 0x0000000000000030 is no model"]
        );
        assert_eq!(state.done[&1].state, -1);
        assert_eq!(state.done[&1].out, 0);
        assert_eq!(state.prop_making, 0);
        assert!(state.props.is_empty());
        assert!(h.has_model_calls.is_empty());
        assert!(h.spawn_object_calls.is_empty());

        let mut h = Mock::new();
        let mut state = ScriptProps::new();
        assert_eq!(ask_script_prop(&mut state, 0x31, 0.0, 0.0, 0.0, true, false), 1);
        h.model_valid = None;
        script_prop_step(&mut h, &mut state);
        assert_eq!(
            h.logs,
            vec!["script prop 1: model 0x0000000000000031 is no model"]
        );
        assert_eq!(state.done[&1].state, -1);

        let mut h = Mock::new();
        let mut state = ScriptProps::new();
        h.has_model = Some(false);
        h.wait_step = 1_000;
        assert_eq!(ask_script_prop(&mut state, 0x30, 0.0, 0.0, 0.0, true, false), 1);
        script_prop_step(&mut h, &mut state);
        assert_eq!(h.wait_frames, 10);
        assert_eq!(h.model_valid_calls.len(), 11);
        assert_eq!(h.has_model_calls.len(), 11);
        assert_eq!(h.request_model_calls.len(), 11);
        assert_eq!(
            h.logs,
            vec!["script prop 1: model 0x0000000000000030 did not load in 10 s"]
        );
        assert_eq!(state.done[&1].state, -1);
        assert_eq!(state.prop_making, 0);
    }

    #[test]
    fn script_prop_step_makes_props_and_notifies_propsync_only_when_shared() {
        let mut h = Mock::new();
        let mut state = ScriptProps::new();
        h.now = 100;
        h.wait_step = 250;
        h.has_model_seq.push_back(Some(false));
        h.has_model_seq.push_back(Some(true));
        h.guarded_spawn_object = Some(800);
        assert_eq!(ask_script_prop(&mut state, 0x40, 1.0, 2.0, 3.0, true, false), 1);
        script_prop_step(&mut h, &mut state);
        assert_eq!(h.wait_frames, 1);
        assert_eq!(h.has_model_calls, vec![0x40, 0x40]);
        assert_eq!(h.request_model_calls, vec![0x40]);
        assert_eq!(h.spawn_object_calls, vec![(0x40, [1.0, 2.0, 3.0])]);
        assert_eq!(h.mission_calls, vec![800]);
        assert_eq!(h.freeze_calls, vec![(800, false)]);
        assert_eq!(
            h.logs,
            vec!["script prop 1: 0x0000000000000040 made in 250 ms"]
        );
        assert_eq!(state.done[&1].state, 1);
        assert_eq!(state.done[&1].out, 800);
        assert!(h.propsync_calls.is_empty());
        let mut out = 0;
        assert_eq!(script_prop_result(&mut state, 1, &mut out), 1);
        assert_eq!(out, 800);
        assert!(!state.done.contains_key(&1));

        let mut h = Mock::new();
        let mut state = ScriptProps::new();
        h.guarded_spawn_object = Some(901);
        assert_eq!(ask_script_prop(&mut state, 0x41, 0.0, 0.0, 0.0, false, true), 1);
        script_prop_step(&mut h, &mut state);
        assert_eq!(h.propsync_calls, vec![(901, 0x41, 1)]);
        assert_eq!(h.freeze_calls, vec![(901, true)]);
        assert_eq!(state.done[&1].state, 1);
        assert_eq!(state.done[&1].out, 901);
        assert_eq!(
            h.logs,
            vec!["script prop 1: 0x0000000000000041 made in 0 ms"]
        );

        let mut h = Mock::new();
        let mut state = ScriptProps::new();
        h.guarded_spawn_object = None;
        assert_eq!(ask_script_prop(&mut state, 0x42, 4.0, 5.0, 6.0, true, true), 1);
        script_prop_step(&mut h, &mut state);
        assert_eq!(
            h.logs,
            vec!["script prop 1: spawnObject 0x0000000000000042 refused"]
        );
        assert_eq!(state.done[&1].state, -1);
        assert_eq!(state.done[&1].out, 0);
        assert!(h.mission_calls.is_empty());
        assert!(h.propsync_calls.is_empty());
    }

    #[test]
    fn script_prop_step_caps_the_done_map_at_64_entries() {
        let mut h = Mock::new();
        let mut state = ScriptProps::new();
        for k in 1..=70 {
            state.done.insert(
                k,
                ScriptProp {
                    ticket: k,
                    ..ScriptProp::default()
                },
            );
        }
        state.prop_ticket = 70;
        h.guarded_spawn_object = Some(910);
        assert_eq!(ask_script_prop(&mut state, 0x50, 0.0, 0.0, 0.0, true, false), 71);
        script_prop_step(&mut h, &mut state);
        assert_eq!(state.done.len(), 64);
        for k in 1..=7 {
            assert!(!state.done.contains_key(&k));
        }
        assert!(state.done.contains_key(&8));
        assert!(state.done.contains_key(&71));
        assert_eq!(state.done[&71].state, 1);
        assert_eq!(state.done[&71].out, 910);
    }

    #[test]
    fn map_game_create_remove_exists_and_hide_restore() {
        let it = mapper::Item {
            model: 0x60,
            pos: [1.0, 2.0, 3.0],
            rot: [10.0, 20.0, 30.0],
            frozen: true,
            collision: true,
            visible: false,
            invincible: true,
            lod: 55,
        };

        let mut h = Mock::new();
        h.model_valid = Some(false);
        let mut handle = mapper::Handle::default();
        {
            let mut game = MapGame { host: &mut h };
            assert_eq!(mapper::Game::create(&mut game, &it, &mut handle), -1);
        }
        assert_eq!(handle, mapper::Handle::default());
        assert!(h.has_model_calls.is_empty());
        assert!(h.spawn_object_calls.is_empty());

        let mut h = Mock::new();
        h.has_model = Some(false);
        let mut handle = mapper::Handle::default();
        {
            let mut game = MapGame { host: &mut h };
            assert_eq!(mapper::Game::create(&mut game, &it, &mut handle), 0);
        }
        assert_eq!(handle, mapper::Handle::default());
        assert_eq!(h.request_model_calls, vec![0x60]);
        assert!(h.spawn_object_calls.is_empty());
        assert!(h.wait_frames == 0);

        let mut h = Mock::new();
        h.guarded_spawn_object = None;
        let mut handle = mapper::Handle::default();
        {
            let mut game = MapGame { host: &mut h };
            assert_eq!(mapper::Game::create(&mut game, &it, &mut handle), -1);
        }
        assert_eq!(handle, mapper::Handle::default());
        assert!(h.mission_calls.is_empty());

        let mut h = Mock::new();
        h.guarded_spawn_object = Some(700);
        let mut handle = mapper::Handle::default();
        {
            let mut game = MapGame { host: &mut h };
            assert_eq!(mapper::Game::create(&mut game, &it, &mut handle), 1);
        }
        assert_eq!(handle, mapper::Handle { a: 700, b: 0 });
        assert_eq!(h.mission_calls, vec![700]);
        assert_eq!(
            h.rotation_calls,
            vec![(700, [10.0 * K_RAD, 20.0 * K_RAD, 30.0 * K_RAD], 2, true)]
        );
        assert_eq!(h.freeze_calls, vec![(700, true)]);
        assert_eq!(h.collision_calls, vec![(700, true, true, false)]);
        assert_eq!(h.load_collision_calls, vec![(700, true)]);
        assert_eq!(h.invincible_calls, vec![(700, true)]);
        assert_eq!(h.can_be_damaged_calls, vec![(700, false)]);
        assert_eq!(h.visible_calls, vec![(700, false)]);
        assert_eq!(h.lod_calls, vec![(700, 55)]);
        assert!(h.exists.contains(&700));

        let mut h = Mock::new();
        h.exists.insert(700);
        h.exists.insert(701);
        let mut handle = mapper::Handle { a: 700, b: 0 };
        {
            let mut game = MapGame { host: &mut h };
            assert!(mapper::Game::exists(&mut game, &handle));
            let mut hb = mapper::Handle { a: 0, b: 701 };
            assert!(mapper::Game::exists(&mut game, &hb));
            mapper::Game::remove(&mut game, &mut handle);
            assert_eq!(handle, mapper::Handle::default());
            mapper::Game::remove(&mut game, &mut hb);
        }
        assert_eq!(h.mission_calls, vec![700, 701]);
        assert_eq!(h.delete_object_calls, vec![700, 701]);
        assert_eq!(h.delete_entity_calls, vec![700, 701]);
        assert!(!h.exists.contains(&700));
        assert!(!h.exists.contains(&701));

        let mut h = Mock::new();
        let x = mapper::Hide {
            model: 0x44,
            pos: [4.0, 5.0, 6.0],
            radius: 0.6,
        };
        {
            let mut game = MapGame { host: &mut h };
            mapper::Game::hide(&mut game, &x);
            mapper::Game::restore(&mut game, &x);
        }
        assert_eq!(
            h.model_hide_calls,
            vec![
                (
                    K_CREATE_MODEL_HIDE_EXCLUDING_SCRIPT_OBJECTS,
                    [4.0, 5.0, 6.0],
                    0.6,
                    0x44,
                    true
                ),
                (K_REMOVE_MODEL_HIDE, [4.0, 5.0, 6.0], 0.6, 0x44, false),
            ]
        );
    }

    #[test]
    fn load_map_rejects_large_and_bad_files_and_logs_loaded_counts() {
        let mut h = Mock::new();
        let maps = mapper::Runtime::new();
        let big = "x".repeat(mapper::K_MAX_FILE_BYTES + 1);
        assert_eq!(
            load_map(&mut h, &maps, "res", "maps/a.rmp", &big),
            Err("over 8 MB".to_string())
        );
        assert_eq!(maps.maps(), 0);
        assert!(h.logs.is_empty());

        let header = "MAPLOADER_WORLD 3\n";
        assert_eq!(
            load_map(&mut h, &maps, "res", "maps/a.rmp", header),
            Err("nothing to place".to_string())
        );
        assert_eq!(maps.maps(), 0);
        assert!(h.logs.is_empty());

        let rmp = "MAPLOADER_WORLD 3\n\
P 3 456 100 0 0 45 0 prop_a 0 1 80\n\
H 4 prop_bin_01a 5 5 5 0.5\n\
A 2 123 1 2 3 0 1 some_car\n\
X nonsense\n";
        let parsed = mapper::parse("maps/t.rmp", rmp);
        assert_eq!(
            load_map(&mut h, &maps, "res", "maps/t.rmp", rmp),
            Ok(())
        );
        assert_eq!(maps.maps(), 1);
        let expected = format!(
            "maps: res/maps/t.rmp: {} props, {} hides, {} vehicles or people left out; {}",
            parsed.items.len(),
            parsed.hides.len(),
            parsed.vehicles,
            parsed.error
        );
        assert_eq!(h.logs, vec![expected.clone()]);

        let clean = "MAPLOADER_WORLD 3\n\
P 3 456 100 0 0 45 0 prop_a 0 1 80\n\
H 4 prop_bin_01a 5 5 5 0.5\n";
        let parsed = mapper::parse("maps/c.rmp", clean);
        assert_eq!(parsed.items.len(), 1);
        assert_eq!(parsed.hides.len(), 1);
        assert_eq!(parsed.vehicles, 0);
        assert!(parsed.error.is_empty());
        assert_eq!(
            load_map(&mut h, &maps, "res", "maps/c.rmp", clean),
            Ok(())
        );
        assert_eq!(maps.maps(), 2);
        assert_eq!(
            h.logs,
            vec![
                expected,
                "maps: res/maps/c.rmp: 1 props, 1 hides".to_string()
            ]
        );
    }

    #[test]
    fn map_worker_ticks_maps_only_with_a_live_player_and_logs_changed_counters_each_minute() {
        let mut maps = mapper::Runtime::new();
        let mut m = mapper::Map::default();
        let mut it = mapper::Item::default_item();
        it.model = 0x50;
        it.pos = [0.0, 0.0, 0.0];
        m.items.push(it);
        assert_eq!(maps.load("res", "a.rmp", m), Ok(()));

        let mut h = Mock::new();
        h.player_ped = 5;
        h.coords = [0.0, 0.0, 0.0];
        h.guarded_spawn_object = Some(900);
        let mut state = MapWorker::default();
        map_worker_step(&mut h, &maps, &mut state);
        assert_eq!(h.player_ped_calls, 1);
        assert_eq!(h.coords_calls, vec![5]);
        assert_eq!(h.spawn_object_calls, vec![(0x50, [0.0, 0.0, 0.0])]);
        assert_eq!(h.mission_calls, vec![900]);
        assert_eq!(maps.count().made, 1);
        assert!(h.logs.is_empty());
        assert_eq!(state.said, 0);

        h.now = 60_000;
        map_worker_step(&mut h, &maps, &mut state);
        assert_eq!(
            h.logs,
            vec![
                "maps: 1 maps, 1 props, 1 made now; 1 made, 0 removed, 0 refused, 0 displaced"
            ]
        );
        assert_eq!(state.said, 60_000);
        assert_eq!(state.last.made, 1);
        assert_eq!(h.coords_calls.len(), 2);
        assert_eq!(h.spawn_object_calls.len(), 1);

        h.now = 120_000;
        map_worker_step(&mut h, &maps, &mut state);
        assert_eq!(h.logs.len(), 1);
        assert_eq!(state.said, 60_000);
        assert_eq!(h.coords_calls.len(), 3);

        let mut maps = mapper::Runtime::new();
        let mut m = mapper::Map::default();
        let mut it = mapper::Item::default_item();
        it.model = 0x51;
        m.items.push(it);
        assert_eq!(maps.load("res", "b.rmp", m), Ok(()));
        let mut h = Mock::new();
        h.player_ped = 0;
        h.now = 60_000;
        let mut state = MapWorker::default();
        map_worker_step(&mut h, &maps, &mut state);
        assert_eq!(h.player_ped_calls, 1);
        assert!(h.coords_calls.is_empty());
        assert!(h.spawn_object_calls.is_empty());
        assert!(h.logs.is_empty());
        assert_eq!(state.said, 0);

        let maps = mapper::Runtime::new();
        let mut h = Mock::new();
        let mut state = MapWorker::default();
        map_worker_step(&mut h, &maps, &mut state);
        assert_eq!(h.player_ped_calls, 0);
        assert!(h.coords_calls.is_empty());
    }
}
