use crate::scripts::env::WorldMarkerSpec;
use crate::world_marker::{self, Counters, MarkerObj};

#[derive(Default)]
pub struct EnvMarkerState {
    pub counters: Counters,
}

pub fn create_marker<H: world_marker::Host>(
    host: &mut H,
    st: &mut EnvMarkerState,
    spec: &WorldMarkerSpec,
) -> i32 {
    let m = MarkerObj {
        ty: spec.kind,
        pos: spec.pos,
        colour: spec.colour,
        rot: spec.rot,
        scale: spec.scale,
        opacity: spec.opacity,
    };
    world_marker::make(host, &mut st.counters, &m)
}

pub fn remove_marker<H: world_marker::Host>(
    host: &mut H,
    st: &mut EnvMarkerState,
    id: i32,
) -> bool {
    world_marker::remove(host, &mut st.counters, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        ready: bool,
        create: Option<i32>,
        remove: Option<i32>,
        created: Vec<MarkerObj>,
        removed: Vec<i32>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                ready: true,
                create: Some(7),
                remove: Some(1),
                created: Vec::new(),
                removed: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    impl world_marker::Host for Mock {
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn ready(&mut self) -> bool {
            self.ready
        }
        fn create_marker(&mut self, obj: &MarkerObj) -> Option<i32> {
            self.created.push(*obj);
            self.create
        }
        fn remove_marker(&mut self, id: i32) -> Option<i32> {
            self.removed.push(id);
            self.remove
        }
    }

    fn spec() -> WorldMarkerSpec {
        WorldMarkerSpec {
            kind: 0x0C5B4035,
            colour: 0x11223344,
            pos: [1.5, -2.25, 3.0],
            rot: [0.1, 0.2, 0.3],
            scale: [1.0, 2.0, 3.0],
            opacity: 0.75,
        }
    }

    #[test]
    fn create_marker_maps_spec_fields_and_tracks_counters() {
        let mut h = Mock::new();
        let mut st = EnvMarkerState::default();
        assert_eq!(create_marker(&mut h, &mut st, &spec()), 7);
        assert_eq!(h.created.len(), 1);
        let m = h.created[0];
        assert_eq!(m.ty, 0x0C5B4035);
        assert_eq!(m.colour, 0x11223344);
        assert_eq!(m.pos, [1.5, -2.25, 3.0]);
        assert_eq!(m.rot, [0.1, 0.2, 0.3]);
        assert_eq!(m.scale, [1.0, 2.0, 3.0]);
        assert_eq!(m.opacity, 0.75);
        assert_eq!(st.counters.made, 1);
        assert_eq!(st.counters.failed, 0);
        assert_eq!(
            h.logs,
            vec![
                "marker: type 0x0C5B4035 colour 0x11223344 at 1.5 -2.2 3.0 scale 1.00 2.00 3.00 alpha 0.75 -> id 7"
                    .to_string()
            ]
        );
    }

    #[test]
    fn create_marker_returns_minus_one_when_game_refuses_or_faults() {
        let mut h = Mock::new();
        h.create = Some(-1);
        let mut st = EnvMarkerState::default();
        assert_eq!(create_marker(&mut h, &mut st, &spec()), -1);
        assert_eq!(st.counters.failed, 1);
        assert_eq!(st.counters.made, 0);

        let mut h = Mock::new();
        h.create = None;
        let mut st = EnvMarkerState::default();
        assert_eq!(create_marker(&mut h, &mut st, &spec()), -1);
        assert_eq!(st.counters.failed, 1);
        assert_eq!(
            h.logs,
            vec![
                "marker: the game faulted making type 0x0C5B4035 (caught); nothing was made"
                    .to_string()
            ]
        );
    }

    #[test]
    fn create_marker_skips_game_when_not_ready() {
        let mut h = Mock::new();
        h.ready = false;
        let mut st = EnvMarkerState::default();
        assert_eq!(create_marker(&mut h, &mut st, &spec()), -2);
        assert!(h.created.is_empty());
        assert_eq!(st.counters, Counters::default());
        assert!(h.logs.is_empty());
    }

    #[test]
    fn remove_marker_forwards_id_and_updates_counters() {
        let mut h = Mock::new();
        let mut st = EnvMarkerState::default();
        assert!(remove_marker(&mut h, &mut st, 12));
        assert_eq!(h.removed, vec![12]);
        assert_eq!(st.counters.removed, 1);
        assert_eq!(
            h.logs,
            vec!["marker: removed id 12 -> 1 (0 made, 0 refused, 1 removed)".to_string()]
        );

        let mut h = Mock::new();
        h.remove = None;
        let mut st = EnvMarkerState::default();
        assert!(!remove_marker(&mut h, &mut st, 13));
        assert_eq!(st.counters.removed, 0);
        assert_eq!(
            h.logs,
            vec!["marker: the game faulted removing id 13 (caught)".to_string()]
        );
    }
}
