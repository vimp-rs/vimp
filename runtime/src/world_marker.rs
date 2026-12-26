pub const K_TYPE_HASH: u64 = 0x5BEA_AD65_474B_79D6;
pub const K_CREATE: u64 = 0x3EE3_A8ED_B00C_611A;
pub const K_REMOVE: u64 = 0xAD5D_E3C4_D6CD_6A2C;
pub const K_LOG_LIMIT: i32 = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkerObj {
    pub ty: u32,
    pub pos: [f32; 3],
    pub colour: u32,
    pub rot: [f32; 3],
    pub scale: [f32; 3],
    pub opacity: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counters {
    pub made: i32,
    pub failed: i32,
    pub removed: i32,
}

pub trait Host {
    fn log(&mut self, line: String);
    fn ready(&mut self) -> bool;
    fn create_marker(&mut self, obj: &MarkerObj) -> Option<i32>;
    fn remove_marker(&mut self, id: i32) -> Option<i32>;
}

pub fn make<H: Host>(host: &mut H, st: &mut Counters, m: &MarkerObj) -> i32 {
    if !host.ready() {
        return -2;
    }
    let id = match host.create_marker(m) {
        Some(id) => id,
        None => {
            st.failed += 1;
            host.log(format!(
                "marker: the game faulted making type 0x{:08X} (caught); nothing was made",
                m.ty
            ));
            return -1;
        }
    };
    if st.made + st.failed < K_LOG_LIMIT || id < 0 {
        host.log(format!(
            "marker: type 0x{:08X} colour 0x{:08X} at {:.1} {:.1} {:.1} scale {:.2} {:.2} {:.2} alpha {:.2} -> id {}",
            m.ty, m.colour, m.pos[0], m.pos[1], m.pos[2], m.scale[0], m.scale[1], m.scale[2], m.opacity, id
        ));
    }
    if id < 0 {
        st.failed += 1;
        return -1;
    }
    st.made += 1;
    id
}

pub fn remove<H: Host>(host: &mut H, st: &mut Counters, id: i32) -> bool {
    let out = match host.remove_marker(id) {
        Some(out) => out,
        None => {
            host.log(format!(
                "marker: the game faulted removing id {} (caught)",
                id
            ));
            return false;
        }
    };
    st.removed += 1;
    if st.removed <= K_LOG_LIMIT {
        host.log(format!(
            "marker: removed id {} -> {} ({} made, {} refused, {} removed)",
            id, out, st.made, st.failed, st.removed
        ));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        logs: Vec<String>,
        ready: bool,
        create: Option<i32>,
        remove: Option<i32>,
        created: Vec<MarkerObj>,
        removed: Vec<i32>,
    }

    impl Host for Mock {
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

    fn marker() -> MarkerObj {
        MarkerObj {
            ty: 0x1234_ABCD,
            pos: [1.25, -2.5, 3.75],
            colour: 0x00FF_00AA,
            rot: [0.1, 0.2, 0.3],
            scale: [0.5, 0.75, 1.0],
            opacity: 0.8,
        }
    }

    #[test]
    fn make_requires_ready_player_and_forwards_the_object() {
        let mut h = Mock::default();
        let mut st = Counters::default();
        let m = marker();
        assert_eq!(make(&mut h, &mut st, &m), -2);
        assert!(h.created.is_empty());
        assert!(h.logs.is_empty());

        h.ready = true;
        h.create = Some(42);
        assert_eq!(make(&mut h, &mut st, &m), 42);
        assert_eq!(h.created, vec![m]);
        assert_eq!(st.made, 1);
        assert_eq!(st.failed, 0);
        assert_eq!(
            h.logs,
            vec![
                "marker: type 0x1234ABCD colour 0x00FF00AA at 1.2 -2.5 3.8 scale 0.50 0.75 1.00 alpha 0.80 -> id 42"
            ]
        );
    }

    #[test]
    fn create_fault_counts_refused_and_logs() {
        let mut h = Mock::default();
        h.ready = true;
        h.create = None;
        let mut st = Counters::default();
        let m = marker();
        assert_eq!(make(&mut h, &mut st, &m), -1);
        assert_eq!(st.failed, 1);
        assert_eq!(st.made, 0);
        assert_eq!(
            h.logs,
            vec!["marker: the game faulted making type 0x1234ABCD (caught); nothing was made"]
        );
    }

    #[test]
    fn negative_id_logs_and_counts_refused() {
        let mut h = Mock::default();
        h.ready = true;
        h.create = Some(-1);
        let mut st = Counters {
            made: 5,
            failed: 7,
            removed: 0,
        };
        let m = marker();
        assert_eq!(make(&mut h, &mut st, &m), -1);
        assert_eq!(st.failed, 8);
        assert_eq!(st.made, 5);
        assert_eq!(h.logs.len(), 1);
        assert!(h.logs[0].ends_with("-> id -1"));
        assert!(h.logs[0].starts_with("marker: type 0x1234ABCD colour 0x00FF00AA"));
    }

    #[test]
    fn make_logs_only_first_twelve_attempts_unless_id_negative() {
        let mut h = Mock::default();
        h.ready = true;
        h.create = Some(7);
        let mut st = Counters::default();
        let m = marker();
        for i in 0..12 {
            assert_eq!(make(&mut h, &mut st, &m), 7);
            assert_eq!(h.logs.len(), i + 1);
        }
        assert_eq!(make(&mut h, &mut st, &m), 7);
        assert_eq!(h.logs.len(), 12);
        assert_eq!(st.made, 13);

        h.create = Some(-3);
        assert_eq!(make(&mut h, &mut st, &m), -1);
        assert_eq!(h.logs.len(), 13);
        assert!(h.logs[12].ends_with("-> id -3"));
        h.create = None;
        assert_eq!(make(&mut h, &mut st, &m), -1);
        assert_eq!(h.logs.len(), 14);
        assert_eq!(st.failed, 2);
    }

    #[test]
    fn remove_reports_result_and_logs_first_twelve_removals() {
        let mut h = Mock::default();
        let mut st = Counters {
            made: 20,
            failed: 3,
            removed: 0,
        };
        h.remove = None;
        assert!(!remove(&mut h, &mut st, 9));
        assert_eq!(st.removed, 0);
        assert_eq!(
            h.logs,
            vec!["marker: the game faulted removing id 9 (caught)"]
        );
        assert_eq!(h.removed, vec![9]);

        h.logs.clear();
        h.removed.clear();
        h.remove = Some(1);
        for i in 0..12 {
            assert!(remove(&mut h, &mut st, 100 + i));
            assert_eq!(h.logs.len(), i as usize + 1);
        }
        assert_eq!(
            h.logs[0],
            "marker: removed id 100 -> 1 (20 made, 3 refused, 1 removed)"
        );
        assert_eq!(
            h.logs[11],
            "marker: removed id 111 -> 1 (20 made, 3 refused, 12 removed)"
        );
        assert!(remove(&mut h, &mut st, 500));
        assert_eq!(h.logs.len(), 12);
        assert_eq!(st.removed, 13);
        assert_eq!(h.removed.len(), 13);
        assert_eq!(h.removed[12], 500);
    }
}
