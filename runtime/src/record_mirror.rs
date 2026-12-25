use crate::jitter;
use crate::player_spawn;
use crate::remote_state;
use crate::wire;
use std::collections::VecDeque;

pub const MIRROR_ID: u16 = 0xFFFF;

#[derive(Clone, Debug)]
pub struct RecordConfig {
    pub record: bool,
    pub name: String,
    pub dir: String,
}

impl Default for RecordConfig {
    fn default() -> Self {
        RecordConfig {
            record: false,
            name: String::new(),
            dir: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct MirrorConfig {
    pub mirror: bool,
    pub mirror_delay_ms: i32,
    pub mirror_offset: [f32; 2],
}

impl Default for MirrorConfig {
    fn default() -> Self {
        MirrorConfig {
            mirror: false,
            mirror_delay_ms: 1500,
            mirror_offset: [0.0; 2],
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct RecordState {
    pub open: bool,
    pub last_flush: u64,
}

#[derive(Clone, Debug)]
pub struct MirrorRemote {
    pub first_seen: u64,
    pub name: String,
    pub player_spawn: player_spawn::Stamp,
    pub model: u64,
    pub have_info: bool,
    pub local_clock: bool,
    pub samples: VecDeque<(u32, wire::Pose)>,
    pub interval: jitter::Interval,
    pub pose_stats: remote_state::PoseStats,
    pub last_data: u64,
    pub last_seen: u64,
}

impl Default for MirrorRemote {
    fn default() -> Self {
        MirrorRemote {
            first_seen: 0,
            name: String::new(),
            player_spawn: player_spawn::Stamp::default(),
            model: 0,
            have_info: false,
            local_clock: false,
            samples: VecDeque::new(),
            interval: jitter::Interval::default(),
            pose_stats: remote_state::PoseStats::default(),
            last_data: 0,
            last_seen: 0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MirrorState {
    pub rm: MirrorRemote,
    pub player_occurrences: u64,
}

pub trait Host {
    fn trace_enabled(&mut self) -> bool;
    fn trace_csv_compat(&mut self) -> bool;
    fn log_server_time(&mut self) -> Option<u32>;
    fn trace_sample_pose(&mut self, now: u64, srv: u32, have_srv: bool, data: &str);
    fn open_record(&mut self, path: &str) -> bool;
    fn write_record(&mut self, line: &str);
    fn flush_record(&mut self);
    fn log(&mut self, line: String);
}

pub fn record_pose<H: Host>(
    host: &mut H,
    cfg: &RecordConfig,
    st: &mut RecordState,
    now: u64,
    p: &wire::Pose,
    model: u64,
) {
    if !cfg.record && !host.trace_enabled() {
        return;
    }
    if host.trace_enabled() {
        let time = host.log_server_time();
        let (srv, have_srv) = match time {
            Some(v) => (v, true),
            None => (0, false),
        };
        let data = format!(
            "{{\"t_wall_ms\":{},\"t_srv_ms\":{},\"have_srv\":{},\"x\":{:.3},\"y\":{:.3},\"z\":{:.3},\"heading\":{:.2},\"vx\":{:.3},\"vy\":{:.3},\"vz\":{:.3},\"flags\":{},\"model\":\"0x{:016X}\"}}",
            now,
            srv,
            if have_srv { "true" } else { "false" },
            p.pos[0],
            p.pos[1],
            p.pos[2],
            p.heading,
            p.vel[0],
            p.vel[1],
            p.vel[2],
            p.flags,
            model
        );
        host.trace_sample_pose(now, srv, have_srv, &data);
    }
    if !cfg.record {
        return;
    }
    if !st.open {
        let mut safe = String::new();
        for &b in cfg.name.as_bytes() {
            let c = b as char;
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                safe.push(c);
            } else {
                safe.push('_');
            }
        }
        let csv = host.trace_csv_compat();
        if csv {
            let path = format!("{}vimp-rec-{}.csv", cfg.dir, safe);
            if !host.open_record(&path) {
                return;
            }
            st.open = true;
            host.write_record("t_ms,x,y,z,heading,vx,vy,vz,flags,model\n");
        }
        host.log(format!(
            "record: {} vimp-rec-{}.csv",
            if csv {
                "writing"
            } else {
                "samples in trace only (trace_csv=1 for csv)"
            },
            safe
        ));
        if !csv {
            return;
        }
    }
    let line = format!(
        "{},{:.3},{:.3},{:.3},{:.2},{:.3},{:.3},{:.3},{},0x{:016X}\n",
        now,
        p.pos[0],
        p.pos[1],
        p.pos[2],
        p.heading,
        p.vel[0],
        p.vel[1],
        p.vel[2],
        p.flags,
        model
    );
    host.write_record(&line);
    if now.wrapping_sub(st.last_flush) > 1000 {
        host.flush_record();
        st.last_flush = now;
    }
}

pub fn feed_mirror<H: Host>(
    host: &mut H,
    cfg: &MirrorConfig,
    st: &mut MirrorState,
    now: u64,
    mut p: wire::Pose,
    model: u64,
) {
    if !cfg.mirror {
        return;
    }
    let rm = &mut st.rm;
    if rm.first_seen == 0 {
        rm.first_seen = now;
        rm.name = "espejo".to_string();
        st.player_occurrences += 1;
        rm.player_spawn.begin(st.player_occurrences);
        rm.model = model;
        rm.have_info = true;
        rm.local_clock = true;
        host.log(format!(
            "mirror: on, {} ms behind, {:.1} {:.1} m aside, model 0x{:016X}",
            cfg.mirror_delay_ms, cfg.mirror_offset[0], cfg.mirror_offset[1], model
        ));
    }
    p.pos[0] += cfg.mirror_offset[0];
    p.pos[1] += cfg.mirror_offset[1];
    remote_state::push_sample(
        &mut rm.samples,
        &mut rm.interval,
        &mut rm.pose_stats,
        &mut rm.last_data,
        now,
        now as u32,
        p,
        200,
    );
    rm.last_seen = now;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        trace: bool,
        csv: bool,
        srv: Option<u32>,
        open_ok: bool,
        calls: Vec<String>,
        logs: Vec<String>,
        trace_calls: Vec<(u64, u32, bool, String)>,
        opened: Vec<String>,
        written: Vec<String>,
        flushes: usize,
    }

    impl Host for Mock {
        fn trace_enabled(&mut self) -> bool {
            self.trace
        }
        fn trace_csv_compat(&mut self) -> bool {
            self.csv
        }
        fn log_server_time(&mut self) -> Option<u32> {
            self.calls.push("server_time".to_string());
            self.srv
        }
        fn trace_sample_pose(&mut self, now: u64, srv: u32, have_srv: bool, data: &str) {
            self.calls.push("trace_sample".to_string());
            self.trace_calls
                .push((now, srv, have_srv, data.to_string()));
        }
        fn open_record(&mut self, path: &str) -> bool {
            self.calls.push(format!("open {}", path));
            self.opened.push(path.to_string());
            self.open_ok
        }
        fn write_record(&mut self, line: &str) {
            self.calls.push("write".to_string());
            self.written.push(line.to_string());
        }
        fn flush_record(&mut self) {
            self.calls.push("flush".to_string());
            self.flushes += 1;
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".to_string());
            self.logs.push(line);
        }
    }

    fn mock() -> Mock {
        Mock {
            trace: false,
            csv: false,
            srv: None,
            open_ok: true,
            calls: Vec::new(),
            logs: Vec::new(),
            trace_calls: Vec::new(),
            opened: Vec::new(),
            written: Vec::new(),
            flushes: 0,
        }
    }

    fn pose() -> wire::Pose {
        wire::Pose {
            pos: [1.5, -2.25, 3.0],
            heading: 1.25,
            vel: [0.5, -0.75, 2.0],
            flags: 10,
            rot: [0.0; 2],
            has_spin: false,
            spin: [0.0; 3],
        }
    }

    #[test]
    fn record_pose_disabled_is_silent() {
        let mut h = mock();
        let cfg = RecordConfig::default();
        let mut st = RecordState::default();
        record_pose(&mut h, &cfg, &mut st, 5000, &pose(), 0x1234);
        assert!(h.calls.is_empty());
        assert!(h.logs.is_empty());
        assert!(h.trace_calls.is_empty());
        assert!(!st.open);
    }

    #[test]
    fn record_pose_trace_only_emits_json_with_and_without_server_time() {
        let mut h = mock();
        h.trace = true;
        h.srv = Some(1234);
        let cfg = RecordConfig::default();
        let mut st = RecordState::default();
        let p = pose();
        record_pose(&mut h, &cfg, &mut st, 5000, &p, 0x1234);
        assert_eq!(h.logs.len(), 0);
        assert!(!st.open);
        assert_eq!(h.trace_calls.len(), 1);
        let (now, srv, have, data) = &h.trace_calls[0];
        assert_eq!(*now, 5000);
        assert_eq!(*srv, 1234);
        assert!(*have);
        assert_eq!(
            data,
            "{\"t_wall_ms\":5000,\"t_srv_ms\":1234,\"have_srv\":true,\"x\":1.500,\"y\":-2.250,\"z\":3.000,\"heading\":1.25,\"vx\":0.500,\"vy\":-0.750,\"vz\":2.000,\"flags\":10,\"model\":\"0x0000000000001234\"}"
        );
        assert_eq!(h.calls, vec!["server_time", "trace_sample"]);

        h.trace_calls.clear();
        h.calls.clear();
        h.srv = None;
        let mut p2 = p;
        p2.flags = 3;
        record_pose(&mut h, &cfg, &mut st, 6000, &p2, 0xAB);
        let (now, srv, have, data) = &h.trace_calls[0];
        assert_eq!(*now, 6000);
        assert_eq!(*srv, 0);
        assert!(!*have);
        assert!(data.contains("\"t_srv_ms\":0,\"have_srv\":false,"));
        assert!(data.contains("\"flags\":3,\"model\":\"0x00000000000000AB\"}"));
        assert!(h.logs.is_empty());
    }

    #[test]
    fn record_pose_without_csv_logs_each_call_and_never_opens() {
        let mut h = mock();
        h.trace = true;
        h.csv = false;
        let cfg = RecordConfig {
            record: true,
            name: "Bob Smith!é".to_string(),
            dir: "C:/dir/".to_string(),
        };
        let mut st = RecordState::default();
        record_pose(&mut h, &cfg, &mut st, 5000, &pose(), 1);
        assert_eq!(
            h.logs,
            vec!["record: samples in trace only (trace_csv=1 for csv) vimp-rec-Bob_Smith___.csv"]
        );
        assert!(h.written.is_empty());
        assert!(!st.open);
        record_pose(&mut h, &cfg, &mut st, 5100, &pose(), 1);
        assert_eq!(h.logs.len(), 2);
        assert!(h.opened.is_empty());
        assert_eq!(h.trace_calls.len(), 2);
    }

    #[test]
    fn record_pose_csv_open_failure_retries_without_log() {
        let mut h = mock();
        h.csv = true;
        h.open_ok = false;
        let cfg = RecordConfig {
            record: true,
            name: "Ann".to_string(),
            dir: "D:/".to_string(),
        };
        let mut st = RecordState::default();
        record_pose(&mut h, &cfg, &mut st, 5000, &pose(), 1);
        assert_eq!(h.opened, vec!["D:/vimp-rec-Ann.csv"]);
        assert!(h.logs.is_empty());
        assert!(h.written.is_empty());
        assert!(!st.open);

        h.open_ok = true;
        record_pose(&mut h, &cfg, &mut st, 5100, &pose(), 1);
        assert_eq!(h.opened.len(), 2);
        assert!(st.open);
        assert_eq!(h.logs, vec!["record: writing vimp-rec-Ann.csv"]);
        assert_eq!(
            h.written,
            vec![
                "t_ms,x,y,z,heading,vx,vy,vz,flags,model\n".to_string(),
                "5100,1.500,-2.250,3.000,1.25,0.500,-0.750,2.000,10,0x0000000000000001\n".to_string()
            ]
        );
    }

    #[test]
    fn record_pose_csv_writes_header_lines_and_flushes_after_a_second() {
        let mut h = mock();
        h.csv = true;
        let cfg = RecordConfig {
            record: true,
            name: "Bob_1-x".to_string(),
            dir: "D:/".to_string(),
        };
        let mut st = RecordState::default();
        let p = pose();
        record_pose(&mut h, &cfg, &mut st, 5000, &p, 0x1234);
        assert_eq!(
            h.calls,
            vec![
                "open D:/vimp-rec-Bob_1-x.csv",
                "write",
                "log",
                "write",
                "flush"
            ]
        );
        assert_eq!(
            h.written[1],
            "5000,1.500,-2.250,3.000,1.25,0.500,-0.750,2.000,10,0x0000000000001234\n"
        );
        assert_eq!(st.last_flush, 5000);
        assert_eq!(h.flushes, 1);

        h.calls.clear();
        h.written.clear();
        record_pose(&mut h, &cfg, &mut st, 6000, &p, 0x1234);
        assert_eq!(h.calls, vec!["write"]);
        assert_eq!(st.last_flush, 5000);
        record_pose(&mut h, &cfg, &mut st, 6001, &p, 0x1234);
        assert_eq!(h.calls, vec!["write", "write", "flush"]);
        assert_eq!(st.last_flush, 6001);
        assert_eq!(h.flushes, 2);
        assert_eq!(h.opened.len(), 1);
        assert_eq!(h.logs.len(), 1);
    }

    #[test]
    fn mirror_disabled_leaves_state() {
        let mut h = mock();
        let cfg = MirrorConfig::default();
        let mut st = MirrorState {
            player_occurrences: 4,
            ..MirrorState::default()
        };
        feed_mirror(&mut h, &cfg, &mut st, 1000, pose(), 0x1234);
        assert_eq!(st.rm.first_seen, 0);
        assert_eq!(st.player_occurrences, 4);
        assert!(h.calls.is_empty());
        assert!(st.rm.samples.is_empty());
    }

    #[test]
    fn mirror_first_feed_initializes_copy_logs_and_offsets() {
        let mut h = mock();
        let cfg = MirrorConfig {
            mirror: true,
            mirror_delay_ms: 1500,
            mirror_offset: [1.5, -2.0],
        };
        let mut st = MirrorState {
            player_occurrences: 4,
            ..MirrorState::default()
        };
        let p = pose();
        feed_mirror(&mut h, &cfg, &mut st, 1000, p.clone(), 0x1234);
        let rm = &st.rm;
        assert_eq!(rm.first_seen, 1000);
        assert_eq!(rm.name, "espejo");
        assert_eq!(st.player_occurrences, 5);
        assert_eq!(rm.player_spawn.occurrence, 5);
        assert_eq!(rm.player_spawn.appearance, 0);
        assert_eq!(rm.model, 0x1234);
        assert!(rm.have_info);
        assert!(rm.local_clock);
        assert_eq!(rm.samples.len(), 1);
        assert_eq!(rm.samples[0].0, 1000);
        assert_eq!(rm.samples[0].1.pos, [3.0, -4.25, 3.0]);
        assert_eq!(rm.pose_stats.poses, 1);
        assert_eq!(rm.last_data, 1000);
        assert_eq!(rm.last_seen, 1000);
        assert_eq!(
            h.logs,
            vec!["mirror: on, 1500 ms behind, 1.5 -2.0 m aside, model 0x0000000000001234"]
        );

        h.logs.clear();
        feed_mirror(&mut h, &cfg, &mut st, 1050, p, 0x9999);
        assert!(h.logs.is_empty());
        assert_eq!(st.player_occurrences, 5);
        assert_eq!(st.rm.model, 0x1234);
        assert_eq!(st.rm.samples.len(), 2);
        assert_eq!(st.rm.samples[1].0, 1050);
        assert_eq!(st.rm.samples[1].1.pos, [3.0, -4.25, 3.0]);
        assert_eq!(st.rm.pose_stats.poses, 2);
        assert_eq!(st.rm.last_seen, 1050);
    }

    #[test]
    fn mirror_push_dedupes_same_time_and_caps_samples() {
        let mut h = mock();
        let cfg = MirrorConfig {
            mirror: true,
            mirror_delay_ms: 1500,
            mirror_offset: [0.0, 0.0],
        };
        let mut st = MirrorState::default();
        let p = pose();
        feed_mirror(&mut h, &cfg, &mut st, 1000, p.clone(), 1);
        feed_mirror(&mut h, &cfg, &mut st, 1000, p.clone(), 1);
        assert_eq!(st.rm.samples.len(), 1);
        assert_eq!(st.rm.pose_stats.poses, 1);
        assert_eq!(st.rm.last_seen, 1000);
        assert_eq!(st.rm.last_data, 1000);

        for i in 1..=205u32 {
            feed_mirror(&mut h, &cfg, &mut st, 1000 + u64::from(i) * 50, p.clone(), 1);
        }
        assert_eq!(st.rm.samples.len(), 200);
        assert_eq!(st.rm.samples.front().unwrap().0, 1000 + 6 * 50);
        assert_eq!(st.rm.samples.back().unwrap().0, 1000 + 205 * 50);
        assert_eq!(st.rm.pose_stats.poses, 206);
        assert_eq!(h.logs.len(), 1);
    }
}
