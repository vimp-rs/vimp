use crate::entity_mem::{self, KeyPath};
use crate::mapper;
use crate::props::{self, ScriptProps};
use crate::propsync;

pub fn ask_object(
    state: &mut ScriptProps,
    model: u64,
    x: f32,
    y: f32,
    z: f32,
    dynamic: bool,
    shared: bool,
) -> i32 {
    props::ask_script_prop(state, model, x, y, z, dynamic, shared)
}

pub fn object_result(state: &mut ScriptProps, ticket: i32, out: &mut u64) -> i32 {
    props::script_prop_result(state, ticket, out)
}

pub fn attached(sync: &mut propsync::PropSync, a: &propsync::Attach) {
    sync.attached(a);
}

pub fn map_load<H: props::Host>(
    host: &mut H,
    maps: &mapper::Runtime,
    res: &str,
    path: &str,
    text: &str,
    why: &mut String,
) -> bool {
    match props::load_map(host, maps, res, path, text) {
        Ok(()) => true,
        Err(err) => {
            *why = err;
            false
        }
    }
}

pub fn map_unload(maps: &mapper::Runtime, res: &str) {
    maps.unload(res, "");
}

pub fn model_name_hash<H: entity_mem::Host>(host: &mut H, entity: u64) -> u32 {
    entity_mem::model_name_hash_of(host, entity)
}

pub fn loaded_vehicle_models<H: entity_mem::Host>(host: &mut H) -> Vec<crate::scripts::env::LoadedModel> {
    entity_mem::pool_models(host, 2, 8192, KeyPath::default())
        .models
        .into_iter()
        .map(|m| crate::scripts::env::LoadedModel {
            key: m.key,
            name_hash: m.name_hash,
            count: m.count,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    struct MockProps {
        now: u64,
        exists: BTreeSet<u64>,
        spawn: Option<u64>,
        propsync_calls: Vec<(u64, u64, i32)>,
        logs: Vec<String>,
    }

    impl MockProps {
        fn new() -> MockProps {
            MockProps {
                now: 0,
                exists: BTreeSet::new(),
                spawn: Some(700),
                propsync_calls: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    impl props::Host for MockProps {
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn wait_frame(&mut self) {}
        fn model_valid(&mut self, _model: u64) -> Option<bool> {
            Some(true)
        }
        fn has_model(&mut self, _model: u64) -> Option<bool> {
            Some(true)
        }
        fn request_model(&mut self, _model: u64) -> bool {
            true
        }
        fn guarded_spawn_object(&mut self, _model: u64, _pos: [f32; 3]) -> Option<u64> {
            if let Some(o) = self.spawn {
                self.exists.insert(o);
            }
            self.spawn
        }
        fn invoke_model_hide(
            &mut self,
            _native: u64,
            _pos: [f32; 3],
            _radius: f32,
            _model: u64,
            _include_scripts: bool,
        ) -> bool {
            true
        }
        fn set_mission_entity(&mut self, _e: u64) {}
        fn set_entity_rotation(&mut self, _e: u64, _rot: [f32; 3], _order: i32, _dynamic: bool) {}
        fn freeze_entity_position(&mut self, _e: u64, _frozen: bool) {}
        fn set_entity_collision(&mut self, _e: u64, _on: bool, _keep: bool, _p4: bool) {}
        fn set_entity_load_collision_flag(&mut self, _e: u64, _on: bool) {}
        fn set_entity_invincible(&mut self, _e: u64, _on: bool) {}
        fn set_entity_can_be_damaged(&mut self, _e: u64, _on: bool) {}
        fn set_entity_visible(&mut self, _e: u64, _visible: bool) {}
        fn set_entity_lod_dist(&mut self, _e: u64, _dist: i32) {}
        fn does_entity_exist(&mut self, e: u64) -> bool {
            self.exists.contains(&e)
        }
        fn delete_object(&mut self, o: u64) {
            self.exists.remove(&o);
        }
        fn delete_entity(&mut self, e: u64) {
            self.exists.remove(&e);
        }
        fn propsync_made(&mut self, object: u64, model: u64, ticket: i32) {
            self.propsync_calls.push((object, model, ticket));
        }
        fn player_ped(&mut self) -> u64 {
            0
        }
        fn entity_coords(&mut self, _e: u64) -> [f32; 3] {
            [0.0; 3]
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    struct MockMem {
        base: u64,
        resolved: BTreeMap<u64, u64>,
        u64s: BTreeMap<u64, u64>,
        u32s: BTreeMap<u64, u32>,
        mi: BTreeMap<u32, u64>,
    }

    impl MockMem {
        fn new() -> MockMem {
            MockMem {
                base: 0,
                resolved: BTreeMap::new(),
                u64s: BTreeMap::new(),
                u32s: BTreeMap::new(),
                mi: BTreeMap::new(),
            }
        }
    }

    impl entity_mem::Host for MockMem {
        fn game_base(&mut self) -> u64 {
            self.base
        }
        fn read_u64(&mut self, addr: u64) -> Option<u64> {
            self.u64s.get(&addr).copied()
        }
        fn read_u32(&mut self, addr: u64) -> Option<u32> {
            self.u32s.get(&addr).copied()
        }
        fn model_info_of(&mut self, index: u32) -> u64 {
            self.mi.get(&index).copied().unwrap_or(0)
        }
        fn resolve_entity(&mut self, entity: u64) -> u64 {
            self.resolved.get(&entity).copied().unwrap_or(0)
        }
        fn model_of(&mut self, _entity: u64) -> u64 {
            0
        }
        fn is_model_a_vehicle(&mut self, _model: u64) -> bool {
            true
        }
        fn log(&mut self, _line: String) {}
    }

    #[test]
    fn ask_object_and_object_result_track_pending_ready_and_missing_tickets() {
        let mut h = MockProps::new();
        let mut st = ScriptProps::new();
        let t = ask_object(&mut st, 0x1234, 1.0, 2.0, 3.0, false, true);
        assert_eq!(t, 1);
        let mut out = 0u64;
        assert_eq!(object_result(&mut st, t, &mut out), 0);
        props::script_prop_step(&mut h, &mut st);
        assert_eq!(h.propsync_calls, vec![(700, 0x1234, t)]);
        assert_eq!(object_result(&mut st, t, &mut out), 1);
        assert_eq!(out, 700);
        assert_eq!(object_result(&mut st, t, &mut out), -1);
        assert_eq!(ask_object(&mut st, 0, 0.0, 0.0, 0.0, true, false), 0);
    }

    #[test]
    fn attached_updates_only_the_matching_held_prop() {
        let mut sync = propsync::PropSync::new();
        sync.mine.insert(
            2,
            propsync::Mine {
                r#ref: 200,
                holder: 42,
                ..propsync::Mine::default()
            },
        );
        let a = propsync::Attach {
            what: 200,
            to: 300,
            bone: -4,
            off: [0.5, 0.25, -1.5],
            rot: [0.0, 1.5, 3.0],
            bits: 5,
            order: 257,
        };
        attached(&mut sync, &a);
        let m = &sync.mine[&2];
        assert_eq!(m.holder, 300);
        assert_eq!(m.how.net, 0);
        assert_eq!(m.how.bone, -4);
        assert_eq!(m.how.off, a.off);
        assert_eq!(m.how.rot, a.rot);
        assert_eq!(m.how.bits, 5);
        assert_eq!(m.how.order, 1);
        assert_eq!(m.holder_at, 0);
    }

    #[test]
    fn map_load_unload_logs_and_fills_why_on_failures() {
        let mut h = MockProps::new();
        let maps = mapper::Runtime::new();
        let imz = "<IMZMap version=\"1\">\n<Item kind=\"prop\" model=\"prop_a\" key=\"0x1F\" x=\"1\" y=\"2\" z=\"3\"/>\n</IMZMap>\n";
        let mut why = String::new();
        assert!(map_load(&mut h, &maps, "res", "maps/a.xml", imz, &mut why));
        assert_eq!(maps.maps(), 1);
        assert_eq!(
            h.logs,
            vec!["maps: res/maps/a.xml: 1 props, 0 hides"]
        );

        let mut why = String::new();
        assert!(!map_load(&mut h, &maps, "res2", "maps/b.json", "{}", &mut why));
        assert!(!why.is_empty());

        let big = "x".repeat(mapper::K_MAX_FILE_BYTES + 1);
        let mut why = String::new();
        assert!(!map_load(&mut h, &maps, "res3", "maps/c.xml", &big, &mut why));
        assert_eq!(why, "over 8 MB");
        assert_eq!(h.logs.len(), 1);

        map_unload(&maps, "res");
        assert_eq!(maps.maps(), 0);
    }

    #[test]
    fn model_name_hash_follows_entity_dynamic_and_model_info_reads() {
        let mut m = MockMem::new();
        assert_eq!(model_name_hash(&mut m, 10), 0);
        m.resolved.insert(10, 0x1000);
        m.u64s.insert(0x1020, 0x2000);
        m.u32s.insert(0x205C, 7);
        m.mi.insert(7, 0x3000);
        m.u32s.insert(0x3068, 0xABCD_1234);
        assert_eq!(model_name_hash(&mut m, 10), 0xABCD_1234);
        m.u32s.remove(&0x3068);
        assert_eq!(model_name_hash(&mut m, 10), 0);
    }

    #[test]
    fn loaded_vehicle_models_is_empty_without_a_pool_base() {
        let mut m = MockMem::new();
        assert!(loaded_vehicle_models(&mut m).is_empty());
        m.base = 0x10000;
        assert!(loaded_vehicle_models(&mut m).is_empty());
    }
}
