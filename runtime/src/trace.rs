use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Error = 0,
    Warn = 1,
    Info = 2,
    Debug = 3,
}

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Level::Error => "error",
            Level::Warn => "warn",
            Level::Info => "info",
            Level::Debug => "debug",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub enabled: bool,
    pub file: String,
    pub legacy_log: bool,
    pub min_level: Level,
    pub snapshot_hz: i32,
    pub csv_compat: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            enabled: false,
            file: String::new(),
            legacy_log: true,
            min_level: Level::Info,
            snapshot_hz: 0,
            csv_compat: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bucket {
    pub start: u64,
    pub n: i32,
    pub dropped: i32,
}

#[derive(Debug, Clone, Default)]
pub struct Trace {
    pub opt: Options,
    pub out: Vec<String>,
    pub seq: u64,
    pub last_snapshot: Option<u64>,
    pub snapshot_interval: u64,
    pub buckets: BTreeMap<String, Bucket>,
}

fn escape_into(out: &mut String, s: &str) {
    out.push('"');
    for b in s.bytes() {
        match b {
            b'"' | b'\\' => {
                out.push('\\');
                out.push(b as char);
            }
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            0..=31 => out.push_str(&format!("\\u{:04x}", b)),
            _ => out.push(b as char),
        }
    }
    out.push('"');
}

pub fn append_escaped(out: &mut String, s: &str) {
    escape_into(out, s);
}

pub fn parse_category(line: &str) -> String {
    let Some(colon) = line.find(':') else {
        return "log".to_string();
    };
    if colon == 0 {
        return "log".to_string();
    }
    let mut cat = line[..colon.min(63)].to_string();
    while cat.ends_with(' ') {
        cat.pop();
    }
    cat
}

pub fn rotate_target(file: &str, base: &str) -> String {
    if base.is_empty() || file.is_empty() {
        return String::new();
    }
    let dir_end = file.rfind(|c| c == '\\' || c == '/').map(|i| i + 1).unwrap_or(0);
    format!("{}{}-anterior.trace.jsonl", &file[..dir_end], base)
}

impl Trace {
    pub fn new() -> Self {
        Trace::default()
    }

    pub fn configure(&mut self, opt: Options) {
        self.opt = opt;
        self.out.clear();
        self.seq = 0;
        self.buckets.clear();
        self.last_snapshot = None;
        self.snapshot_interval = if self.opt.snapshot_hz > 0 {
            (1000 / self.opt.snapshot_hz) as u64
        } else {
            0
        };
        if self.snapshot_interval == 0 && self.opt.snapshot_hz > 0 {
            self.snapshot_interval = 1;
        }
        if !self.opt.enabled || self.opt.file.is_empty() {
            return;
        }
        self.emit(
            Level::Info,
            "trace",
            "trace.start",
            "trace channel open",
            Some("{\"channel\":1}"),
            0,
            None,
        );
    }

    pub fn enabled(&self) -> bool {
        self.opt.enabled
    }

    pub fn csv_compat(&self) -> bool {
        self.opt.csv_compat
    }

    pub fn skips_legacy_log(&self) -> bool {
        self.opt.enabled && !self.opt.legacy_log
    }

    fn write_event(
        &mut self,
        level: Level,
        cat: Option<&str>,
        kind: Option<&str>,
        msg: Option<&str>,
        data_json: Option<&str>,
        wall: u64,
        srv: Option<u64>,
    ) {
        if !self.opt.enabled || level > self.opt.min_level {
            return;
        }
        self.seq += 1;
        let mut line = String::with_capacity(512);
        line.push_str("{\"v\":1,\"seq\":");
        line.push_str(&self.seq.to_string());
        line.push_str(",\"t_wall_ms\":");
        line.push_str(&wall.to_string());
        if let Some(s) = srv {
            line.push_str(",\"t_srv_ms\":");
            line.push_str(&s.to_string());
            line.push_str(",\"clock\":\"synced\"");
        } else {
            line.push_str(",\"clock\":\"local\"");
        }
        line.push_str(",\"level\":\"");
        line.push_str(level.name());
        line.push_str("\",\"cat\":");
        escape_into(&mut line, cat.unwrap_or("misc"));
        line.push_str(",\"type\":");
        escape_into(&mut line, kind.unwrap_or("event"));
        line.push_str(",\"msg\":");
        escape_into(&mut line, msg.unwrap_or(""));
        if let Some(d) = data_json {
            if d.starts_with('{') {
                line.push_str(",\"data\":");
                line.push_str(d);
            }
        }
        line.push_str("}\n");
        self.out.push(line);
    }

    pub fn emit(
        &mut self,
        level: Level,
        cat: &str,
        kind: &str,
        msg: &str,
        data_json: Option<&str>,
        wall: u64,
        srv: Option<u64>,
    ) {
        self.write_event(level, Some(cat), Some(kind), Some(msg), data_json, wall, srv);
    }

    pub fn emit_dropped(&mut self, wall: u64, bucket: Option<&str>, count: i32) {
        let data = format!(
            "{{\"bucket\":\"{}\",\"dropped\":{},\"t_wall_ms\":{}}}",
            bucket.unwrap_or("?"),
            count,
            wall
        );
        self.write_event(
            Level::Warn,
            Some("trace"),
            Some("trace.dropped"),
            Some("events suppressed by rate limit"),
            Some(&data),
            wall,
            None,
        );
    }

    pub fn rate_ok(&mut self, wall: u64, bucket: Option<&str>) -> bool {
        let Some(name) = bucket else {
            return true;
        };
        let b = *self.buckets.get(name).unwrap_or(&Bucket::default());
        let mut b = b;
        if b.start == 0 || wall.saturating_sub(b.start) >= 60000 {
            if b.dropped > 0 {
                self.emit_dropped(wall, Some(name), b.dropped);
            }
            b.start = wall;
            b.n = 0;
            b.dropped = 0;
        }
        if b.n >= 30 {
            b.dropped += 1;
            self.buckets.insert(name.to_string(), b);
            return false;
        }
        b.n += 1;
        self.buckets.insert(name.to_string(), b);
        true
    }

    pub fn on_log_line(&mut self, line: Option<&str>, wall: u64, srv: Option<u64>) {
        let Some(line) = line else {
            return;
        };
        if !self.opt.enabled {
            return;
        }
        let cat = parse_category(line);
        self.write_event(Level::Info, Some(&cat), Some("log"), Some(line), None, wall, srv);
    }

    pub fn sample_pose(&mut self, srv_ms: u64, have_srv: bool, data_json: Option<&str>, wall: u64) {
        if !self.opt.enabled {
            return;
        }
        let hdr = if have_srv {
            format!("pose sample @srv {}", srv_ms)
        } else {
            "pose sample".to_string()
        };
        self.write_event(Level::Debug, Some("dev"), Some("sample.pose"), Some(&hdr), data_json, wall, None);
    }

    pub fn sample_vista(&mut self, data_json: Option<&str>, wall: u64) {
        if !self.opt.enabled {
            return;
        }
        self.write_event(
            Level::Debug,
            Some("dev"),
            Some("sample.vista"),
            Some("vista track row"),
            data_json,
            wall,
            None,
        );
    }

    pub fn autotest_tramo(&mut self, part: i32, part_name: Option<&str>, wall: u64) {
        if !self.opt.enabled {
            return;
        }
        let mut d = format!("{{\"part\":{},\"name\":", part);
        d.push('"');
        if let Some(name) = part_name {
            for c in name.chars() {
                if c == '"' || c == '\\' {
                    d.push('\\');
                }
                d.push(c);
            }
        }
        d.push('"');
        d.push_str(&format!(",\"t_wall_ms\":{}}}", wall));
        self.write_event(
            Level::Info,
            Some("dev"),
            Some("autotest.tramo"),
            Some("autotest segment marker"),
            Some(&d),
            wall,
            None,
        );
    }

    pub fn snapshot_due(&self, wall: u64) -> bool {
        if !self.opt.enabled || self.snapshot_interval == 0 {
            return false;
        }
        match self.last_snapshot {
            None => true,
            Some(last) => wall >= last && wall - last >= self.snapshot_interval,
        }
    }

    pub fn mark_snapshot(&mut self, wall: u64) {
        self.last_snapshot = Some(wall);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_escape_and_levels() {
        let mut t = Trace::new();
        let mut opt = Options::default();
        opt.enabled = true;
        opt.file = "trace_test_out\\t.trace.jsonl".to_string();
        opt.legacy_log = false;
        opt.min_level = Level::Debug;
        opt.snapshot_hz = 10;
        assert_eq!(
            rotate_target(&opt.file, "t"),
            "trace_test_out\\t-anterior.trace.jsonl"
        );
        assert!(rotate_target("", "t").is_empty());
        t.configure(opt);

        assert!(t.enabled() && t.skips_legacy_log() && !t.csv_compat());
        t.emit(
            Level::Info,
            "sync",
            "test.emit",
            "hello {\"json\":\"ok\"}",
            Some("{\"n\":1}"),
            100,
            Some(424242),
        );
        t.on_log_line(Some("weapon: line with \"quotes\" and: colons"), 100, None);
        assert!(t.rate_ok(1000, Some("bucket")));
        for _ in 0..40 {
            t.rate_ok(1000, Some("bucket"));
        }
        assert!(!t.rate_ok(1000, Some("bucket")));
        t.emit_dropped(61000, Some("bucket"), 11);
        t.sample_pose(424242, true, Some("{\"x\":1.0}"), 5000);
        assert!(t.snapshot_due(1000));
        t.mark_snapshot(1000);
        assert!(!t.snapshot_due(1050));
        assert!(t.snapshot_due(1100));

        let all = t.out.join("");
        assert!(all.contains("\"type\":\"trace.start\""));
        assert!(all.contains("\"t_srv_ms\":424242"));
        assert!(all.contains("\"cat\":\"weapon\""));
        assert!(all.contains("trace.dropped"));
        assert!(all.contains("sample.pose"));
        assert!(all.contains("hello {\\\"json\\\":\\\"ok\\\"}"));
        assert!(t.out.iter().all(|l| l.ends_with("}\n")));
    }

    #[test]
    fn rate_buckets_and_snapshots() {
        let mut t = Trace::new();
        let mut opt = Options::default();
        opt.enabled = true;
        opt.file = "x.trace.jsonl".to_string();
        opt.min_level = Level::Info;
        opt.snapshot_hz = 10;
        t.configure(opt);
        for _ in 0..30 {
            assert!(t.rate_ok(1000, Some("b")));
        }
        assert!(!t.rate_ok(1000, Some("b")));
        assert!(!t.rate_ok(1000, Some("b")));
        assert!(t.rate_ok(1000, None));
        t.rate_ok(61000, Some("b"));
        assert!(t.out.iter().any(|l| l.contains("trace.dropped") && l.contains("\"dropped\":2")));

        assert!(t.snapshot_due(1000));
        t.mark_snapshot(1000);
        assert!(!t.snapshot_due(1050));
        assert!(t.snapshot_due(1100));

        assert_eq!(parse_category("weapon: x"), "weapon");
        assert_eq!(parse_category("no colon"), "log");
        assert_eq!(parse_category(":leading"), "log");
        assert_eq!(parse_category("cat :x"), "cat");
        assert!(!parse_category("weapon: x").ends_with(' '));
        let mut odd = Trace::new();
        odd.opt.enabled = true;
        odd.opt.min_level = Level::Info;
        odd.autotest_tramo(3, Some("a\"b"), 77);
        assert!(odd.out.len() == 1 && odd.out[0].contains("{\"part\":3,\"name\":\"a\\\"b\",\"t_wall_ms\":77}"));
    }
}
