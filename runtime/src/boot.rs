use crate::crashlog::{self, LogIdentity};
use crate::filecache;
use crate::serverkeys::{self, Choice};

pub const K_LOG_NAME: &str = "vimp.log";
pub const K_STREAM_REV_ENV: &str = "VIMP_STREAM_REV";
pub const K_SYNCTEST_RUN_ENV: &str = "VIMP_SYNCTEST_ACTION_RUN";
pub const K_SYNCTEST_MAX: u32 = 512;
pub const K_ENV_BUF: usize = 256;
pub const K_DISCORD_BUF: usize = 512;
pub const K_KNOWN_BUF: usize = 8;
pub const K_PATH_BUF: usize = 260;
pub const K_KEY_READ: usize = 79;
pub const K_LIST_CHUNK: usize = 4096;
pub const K_LIST_CAP: usize = 1 << 20;
pub const K_MARKER_LINE: usize = 192;
pub const K_NO_ORIGIN: &str = "VI:MP is running (no log origin available).\n";
pub const K_SWITCH_CLOSE: &str = "lobby: the game closes for the server picked";
pub const K_CRASH_SCOPE_PREFIX: &str = "vimp-crash-origin-v1:";

pub trait Host {
    fn env(&mut self, name: &str) -> Option<String>;
    fn ini_get(&mut self, section: &str, key: &str, def: &str, path: &str) -> String;
    fn stream_state(&mut self) -> Option<i32>;
    fn random_bytes(&mut self, len: usize) -> Option<Vec<u8>>;
    fn create_dir(&mut self, dir: &str);
    fn read_file(&mut self, path: &str) -> Option<Vec<u8>>;
    fn write_file(&mut self, path: &str, data: &[u8]) -> bool;
    fn append_file(&mut self, path: &str, data: &[u8]) -> bool;
    fn move_replace(&mut self, from: &str, to: &str) -> bool;
    fn file_exists(&mut self, path: &str) -> bool;
    fn local_time(&mut self) -> (u32, u32, u32, u32);
    fn log_server_time(&mut self) -> Option<u32>;
    fn trace_log_line(&mut self, line: &str);
    fn trace_skips_legacy(&self) -> bool;
    fn console_push(&mut self, line: &str);
    fn log_open(&mut self, path: &str) -> bool;
    fn log_write(&mut self, text: &str);
    fn log_open_marker(&mut self, path: &str) -> bool;
    fn log_marker_write(&mut self, text: &str);
    fn log_identity(&mut self, path: &str) -> Option<LogIdentity>;
    fn file_tail(&mut self, path: &str, limit: usize) -> Option<String>;
}

pub struct Boot {
    pub dir: String,
    pub log_name: String,
    pub log_open: bool,
    pub log_path: String,
    pub log_joined: bool,
    pub install_key: String,
    pub server_key_secret: String,
    pub key_dir: String,
    pub stream_live_rev: Vec<u8>,
    pub prev_log: String,
    pub prev_unclean: bool,
    pub session_mark: String,
    pub prev_log_origin: String,
    pub prev_switch_intent: String,
    pub crash_log_scope: String,
    pub own_log_marker: bool,
    pub keep_done: bool,
    pub synctest_run: Option<String>,
    pub synctest_resolved: bool,
    pub synctest_count: u32,
    pub discord_for: String,
    pub discord_pass: String,
    pub discord_made: bool,
    pub hello_for: String,
    pub hello_choice: Choice,
    pub hello_made: bool,
}

impl Default for Boot {
    fn default() -> Self {
        Self::new()
    }
}

impl Boot {
    pub fn new() -> Self {
        Boot {
            dir: String::new(),
            log_name: K_LOG_NAME.to_string(),
            log_open: false,
            log_path: String::new(),
            log_joined: false,
            install_key: String::new(),
            server_key_secret: String::new(),
            key_dir: String::new(),
            stream_live_rev: Vec::new(),
            prev_log: String::new(),
            prev_unclean: false,
            session_mark: String::new(),
            prev_log_origin: String::new(),
            prev_switch_intent: String::new(),
            crash_log_scope: String::new(),
            own_log_marker: false,
            keep_done: false,
            synctest_run: None,
            synctest_resolved: false,
            synctest_count: 0,
            discord_for: String::new(),
            discord_pass: String::new(),
            discord_made: false,
            hello_for: String::new(),
            hello_choice: Choice::default(),
            hello_made: false,
        }
    }
}

pub fn good_key(k: &str) -> bool {
    let b = k.as_bytes();
    if b.len() < 16 || b.len() > 64 {
        return false;
    }
    b.iter()
        .all(|&c| c.is_ascii_digit() || c.is_ascii_lowercase() || c.is_ascii_uppercase())
}

pub fn log_base(name: &str) -> String {
    match name.rfind('.') {
        Some(dot) => name[..dot].to_string(),
        None => name.to_string(),
    }
}

fn nibble(c: u8) -> i32 {
    match c {
        b'0'..=b'9' => (c - b'0') as i32,
        b'a'..=b'f' => (c - b'a' + 10) as i32,
        b'A'..=b'F' => (c - b'A' + 10) as i32,
        _ => -1,
    }
}

fn hex_string(bytes: &[u8]) -> String {
    let mut out = String::new();
    for b in bytes {
        out.push_str(&format!("{:02x}", b));
    }
    out
}

fn env_within(host: &mut impl Host, name: &str, cap: usize) -> Option<String> {
    match host.env(name) {
        Some(v) if !v.is_empty() && v.len() < cap => Some(v),
        _ => None,
    }
}

fn wins_env_name(key: &str) -> String {
    let mut env = String::from("VIMP_");
    for c in key.chars() {
        if c.is_ascii_lowercase() {
            env.push(c.to_ascii_uppercase());
        } else {
            env.push(c);
        }
    }
    env
}

fn truncate_line(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

fn fgets_line(bytes: &[u8], pos: &mut usize, cap: usize) -> Option<String> {
    if *pos >= bytes.len() {
        return None;
    }
    let max = cap.saturating_sub(1).max(1);
    let start = *pos;
    let end = (start + max).min(bytes.len());
    let mut take = end;
    if let Some(nl) = bytes[start..end].iter().position(|&b| b == b'\n') {
        take = start + nl + 1;
    }
    *pos = take;
    Some(String::from_utf8_lossy(&bytes[start..take]).into_owned())
}

impl Boot {
    pub fn stream_revision(&mut self, host: &mut impl Host) -> Vec<u8> {
        if !self.stream_live_rev.is_empty() {
            return self.stream_live_rev.clone();
        }
        let hex = match host.env(K_STREAM_REV_ENV) {
            Some(v) if v.len() == 64 => v,
            _ => return Vec::new(),
        };
        match host.stream_state() {
            Some(2) => {}
            _ => return vec![0],
        }
        let b = hex.as_bytes();
        let mut out = Vec::with_capacity(32);
        let mut i = 0usize;
        while i < 64 {
            let h = nibble(b[i]);
            let l = nibble(b[i + 1]);
            if h < 0 || l < 0 {
                return Vec::new();
            }
            out.push((h * 16 + l) as u8);
            i += 2;
        }
        out
    }

    pub fn ini_string(&mut self, host: &mut impl Host, key: &str, def: &str) -> String {
        let env = wins_env_name(key);
        if let Some(v) = env_within(host, &env, K_ENV_BUF) {
            return v;
        }
        let path = format!("{}vimp.ini", self.dir);
        host.ini_get("vimp", key, def, &path)
    }

    pub fn ini_text(&mut self, host: &mut impl Host, key: &str, def: &str) -> String {
        let env = wins_env_name(key);
        if let Some(v) = host.env(&env) {
            let n = v.encode_utf16().count();
            if n > 0 && n < K_ENV_BUF {
                return v;
            }
        }
        self.ini_string(host, key, def)
    }

    pub fn load_install_key(&mut self, host: &mut impl Host) {
        if let Some(v) = env_within(host, "VIMP_LICENSE_KEY", K_PATH_BUF) {
            if good_key(&v) {
                self.install_key = v;
                return;
            }
        }
        let dir = match env_within(host, "LOCALAPPDATA", K_PATH_BUF) {
            Some(v) => format!("{}\\VIMP\\", v),
            None => self.dir.clone(),
        };
        host.create_dir(&dir);
        let file = format!("{}license.key", dir);
        if let Some(bytes) = host.read_file(&file) {
            let taken = bytes.len().min(K_KEY_READ);
            let mut key = String::from_utf8_lossy(&bytes[..taken]).into_owned();
            while key.ends_with('\n') || key.ends_with('\r') || key.ends_with(' ') {
                key.pop();
            }
            if good_key(&key) {
                self.install_key = key;
                return;
            }
        }
        let Some(rnd) = host.random_bytes(20) else {
            return;
        };
        let key = hex_string(&rnd);
        if host.write_file(&file, key.as_bytes()) {
            self.install_key = key;
        }
    }

    pub fn key_dir(&mut self, host: &mut impl Host) -> String {
        if self.key_dir.is_empty() {
            self.key_dir = match env_within(host, "LOCALAPPDATA", K_PATH_BUF) {
                Some(v) => format!("{}\\VIMP\\", v),
                None => self.dir.clone(),
            };
            let dir = self.key_dir.clone();
            host.create_dir(&dir);
        }
        self.key_dir.clone()
    }

    pub fn load_server_key_secret(&mut self, host: &mut impl Host) {
        if let Some(v) = env_within(host, "VIMP_SERVER_KEYS_SECRET", K_PATH_BUF) {
            if v.len() >= 32 && good_key(&v) {
                self.server_key_secret = v;
                return;
            }
        }
        let file = format!("{}server-keys.key", self.key_dir(host));
        if let Some(bytes) = host.read_file(&file) {
            let taken = bytes.len().min(K_KEY_READ);
            let mut key = String::from_utf8_lossy(&bytes[..taken]).into_owned();
            while key.ends_with('\n') || key.ends_with('\r') || key.ends_with(' ') {
                key.pop();
            }
            if key.len() >= 32 && good_key(&key) {
                self.server_key_secret = key;
                return;
            }
        }
        let Some(rnd) = host.random_bytes(32) else {
            return;
        };
        let key = hex_string(&rnd);
        if host.write_file(&file, key.as_bytes()) {
            self.server_key_secret = key;
        }
    }

    pub fn runtime_dir(&mut self, host: &mut impl Host, name: &str) -> String {
        let nui = env_within(host, "VIMP_NUI_HOST", K_PATH_BUF);
        runtime_dir_with(&self.dir, nui.as_deref(), |dir| host.file_exists(dir), name)
    }
}

pub fn runtime_dir_with(
    dir: &str,
    nui_host: Option<&str>,
    mut exists: impl FnMut(&str) -> bool,
    name: &str,
) -> String {
    if let Some(h) = nui_host.filter(|v| !v.is_empty() && v.len() < K_PATH_BUF) {
        let cut = match h.rfind(|c| c == '\\' || c == '/') {
            Some(pos) => pos + 1,
            None => 0,
        };
        let candidate = format!("{}{}\\", &h[..cut], name);
        if exists(&candidate) {
            return candidate;
        }
    }
    format!("{}{}\\", dir, name)
}

pub fn csharp_for(list: &str, server: &str) -> bool {
    if list == "1" {
        return true;
    }
    let want = serverkeys::normalize(server);
    let mut at = 0usize;
    while at <= list.len() && !want.is_empty() {
        let comma = match list[at..].find(',') {
            Some(pos) => at + pos,
            None => list.len(),
        };
        if serverkeys::normalize(&list[at..comma]) == want {
            return true;
        }
        at = comma + 1;
    }
    false
}

impl Boot {
    pub fn logf(&mut self, host: &mut impl Host, line: &str) {
        let line = truncate_line(line, 1023);
        host.console_push(line);
        self.log_to_file(host, line);
    }

    pub fn log_to_file(&mut self, host: &mut impl Host, line: &str) {
        host.trace_log_line(line);
        if host.trace_skips_legacy() {
            return;
        }
        if !self.log_open {
            let path = format!("{}{}", self.dir, self.log_name);
            if host.log_open(&path) {
                self.log_open = true;
                self.log_path = path;
                self.write_log_origin_marker(host);
            }
        }
        if self.log_open {
            let (hour, minute, second, ms) = host.local_time();
            let text = match host.log_server_time() {
                Some(srv) => format!(
                    "[{:02}:{:02}:{:02}.{:03} s{}.{:03}] {}\n",
                    hour,
                    minute,
                    second,
                    ms,
                    srv / 1000,
                    srv % 1000,
                    line
                ),
                None => format!(
                    "[{:02}:{:02}:{:02}.{:03}] {}\n",
                    hour, minute, second, ms, line
                ),
            };
            host.log_write(&text);
        }
    }

    pub fn discord_pass(&mut self, host: &mut impl Host, server: &str) -> String {
        if self.discord_made && self.discord_for == server {
            return self.discord_pass.clone();
        }
        self.discord_made = true;
        self.discord_for = server.to_string();
        self.discord_pass.clear();
        let v = match env_within(host, "VIMP_DISCORD_PASS", K_DISCORD_BUF) {
            Some(v) => v,
            None => return String::new(),
        };
        let Some(bar) = v.rfind('|') else {
            return String::new();
        };
        if serverkeys::normalize(&v[..bar]) != serverkeys::normalize(server) {
            return String::new();
        }
        let p = &v[bar + 1..];
        let hex = p.len() == 64
            && p.bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c));
        if hex {
            self.discord_pass = p.to_string();
        }
        let line = if hex {
            "discord: this PC is linked: HELLO carries the pass for this server"
        } else {
            "discord: the launcher's pass is not right: none sent"
        };
        self.logf(host, line);
        self.discord_pass.clone()
    }
}

impl Boot {
    pub fn hello_keys(
        &mut self,
        host: &mut impl Host,
        server: &str,
        server_keys_on: bool,
    ) -> Choice {
        if self.hello_made && self.hello_for == server {
            return self.hello_choice.clone();
        }
        self.hello_made = true;
        self.hello_for = server.to_string();
        if server_keys_on && self.server_key_secret.is_empty() {
            self.load_server_key_secret(host);
        }
        let launcher_knows = matches!(
            host.env("VIMP_KNOWN_SERVER"),
            Some(v) if !v.is_empty() && v.len() < K_KNOWN_BUF && v.as_bytes()[0] == b'1'
        );
        let list_file = format!("{}license-servers.txt", self.key_dir(host));
        let mut list = String::new();
        if let Some(bytes) = host.read_file(&list_file) {
            let mut pos = 0usize;
            while pos < bytes.len() && list.len() < K_LIST_CAP {
                let end = (pos + K_LIST_CHUNK).min(bytes.len());
                list.push_str(&String::from_utf8_lossy(&bytes[pos..end]));
                pos = end;
            }
        }
        let given = serverkeys::listed(&list, server);
        self.hello_choice = serverkeys::choose(
            server_keys_on,
            &self.install_key,
            &self.server_key_secret,
            server,
            launcher_knows,
            given,
        );
        if self.hello_choice.install_key && !given {
            let line = format!("{}\n", serverkeys::normalize(server));
            host.append_file(&list_file, line.as_bytes());
        }
        let secret_empty = self.server_key_secret.is_empty();
        if server_keys_on && secret_empty {
            let dir = self.key_dir(host);
            let line = format!(
                "server keys: on, but server-keys.key could not be kept in {}: the install's key is said as before",
                dir
            );
            self.logf(host, &line);
        } else if server_keys_on {
            let state = if self.hello_choice.install_key {
                "its server key and the install's key it already has (played on before), to keep the license"
            } else {
                "only its server key (new to this PC): it never sees the install's key"
            };
            let line = format!("server keys: on: {} gets {}", server, state);
            self.logf(host, &line);
        }
        self.hello_choice.clone()
    }

    pub fn write_log_origin_marker(&mut self, host: &mut impl Host) {
        if self.session_mark.is_empty() {
            return;
        }
        let mark = self.session_mark.clone();
        if !host.log_open_marker(&mark) {
            return;
        }
        self.own_log_marker = true;
        let mut line = if self.log_joined {
            let id = host.log_identity(&self.log_path).unwrap_or_default();
            crashlog::origin_line(&self.crash_log_scope, id)
        } else {
            String::new()
        };
        if line.is_empty() {
            line = K_NO_ORIGIN.to_string();
        }
        host.log_marker_write(&line);
    }

    pub fn mark_server_switch_intent(&mut self, host: &mut impl Host) {
        if !self.log_open || !self.own_log_marker {
            return;
        }
        let id = host.log_identity(&self.log_path).unwrap_or_default();
        let line = crashlog::switch_intent_line(id);
        if line.is_empty() {
            return;
        }
        host.append_file(&self.session_mark, line.as_bytes());
    }

    pub fn previous_log_ended_with_switch_request(&mut self, host: &mut impl Host) -> bool {
        if !self.prev_unclean || self.prev_log.is_empty() || self.prev_switch_intent.is_empty() {
            return false;
        }
        let path = format!("{}{}", self.dir, self.prev_log);
        if !host.file_exists(&path) {
            return false;
        }
        let id = host.log_identity(&path).unwrap_or_default();
        crashlog::switch_was_last(&self.prev_switch_intent, id, |limit| {
            host.file_tail(&path, limit).unwrap_or_default()
        })
    }

    pub fn keep_previous_log(&mut self, host: &mut impl Host, server: &str) {
        if self.keep_done {
            return;
        }
        self.keep_done = true;
        let base = log_base(&self.log_name);
        self.session_mark = format!("{}{}-sesion.txt", self.dir, base);
        let endpoint = serverkeys::normalize(server);
        if !endpoint.is_empty() {
            let scope = format!("{}{}", K_CRASH_SCOPE_PREFIX, endpoint);
            self.crash_log_scope = filecache::hex(&filecache::sha256(scope.as_bytes()));
        }
        self.prev_unclean = host.file_exists(&self.session_mark);
        if self.prev_unclean {
            let mark = self.session_mark.clone();
            if let Some(bytes) = host.read_file(&mark) {
                let mut pos = 0usize;
                if let Some(line) = fgets_line(&bytes, &mut pos, K_MARKER_LINE) {
                    self.prev_log_origin = line;
                    if let Some(line) = fgets_line(&bytes, &mut pos, K_MARKER_LINE) {
                        self.prev_switch_intent = line;
                    }
                }
            }
        }
        let from = format!("{}{}", self.dir, self.log_name);
        let to = format!("{}{}-anterior.log", self.dir, base);
        if host.file_exists(&from) && host.move_replace(&from, &to) {
            self.prev_log = format!("{}-anterior.log", base);
        }
        let boxed = format!("{}{}-cajanegra.log", self.dir, base);
        if host.file_exists(&boxed) {
            let target = format!("{}{}-cajanegra-anterior.log", self.dir, base);
            host.move_replace(&boxed, &target);
        }
    }

    pub fn synctest_action(
        &mut self,
        host: &mut impl Host,
        stage: &str,
        actor: u16,
        t: u32,
    ) {
        if !self.synctest_resolved {
            self.synctest_resolved = true;
            self.synctest_run = match host.env(K_SYNCTEST_RUN_ENV) {
                Some(v) if !v.is_empty() && v.len() < 65 => {
                    let b = v.as_bytes();
                    let mut ok = true;
                    for (i, &c) in b.iter().enumerate() {
                        let alnum = c.is_ascii_alphanumeric();
                        if !alnum && (i == 0 || (c != b'_' && c != b'-')) {
                            ok = false;
                            break;
                        }
                    }
                    if ok {
                        Some(v)
                    } else {
                        None
                    }
                }
                _ => None,
            };
        }
        let Some(run) = self.synctest_run.clone() else {
            return;
        };
        if self.synctest_count > K_SYNCTEST_MAX {
            return;
        }
        let n = self.synctest_count;
        self.synctest_count += 1;
        let (stage, actor, t) = if n == K_SYNCTEST_MAX {
            ("overflow", 0u16, 0u32)
        } else {
            (stage, actor, t)
        };
        let line = format!(
            "[synctest-action] schema=1 run={} stage={} actor={} wire_ms={} value=0",
            run, stage, actor as u32, t
        );
        self.logf(host, &line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, VecDeque};

    const DIR: &str = "C:\\vimp\\";

    struct Mock {
        calls: Vec<String>,
        env: BTreeMap<String, String>,
        ini: BTreeMap<(String, String), String>,
        stream: Option<i32>,
        rand: VecDeque<Option<Vec<u8>>>,
        files: BTreeMap<String, Vec<u8>>,
        fail_write: bool,
        created: Vec<String>,
        time: (u32, u32, u32, u32),
        srv: Option<u32>,
        trace: Vec<String>,
        skip_legacy: bool,
        console: Vec<String>,
        log: Vec<String>,
        log_fail: bool,
        marker_fail: bool,
        markers_opened: Vec<String>,
        marker_written: Vec<String>,
        identities: BTreeMap<String, LogIdentity>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                calls: Vec::new(),
                env: BTreeMap::new(),
                ini: BTreeMap::new(),
                stream: Some(2),
                rand: VecDeque::new(),
                files: BTreeMap::new(),
                fail_write: false,
                created: Vec::new(),
                time: (9, 5, 7, 42),
                srv: None,
                trace: Vec::new(),
                skip_legacy: false,
                console: Vec::new(),
                log: Vec::new(),
                log_fail: false,
                marker_fail: false,
                markers_opened: Vec::new(),
                marker_written: Vec::new(),
                identities: BTreeMap::new(),
            }
        }

        fn boot() -> (Boot, Mock) {
            let mut b = Boot::new();
            b.dir = DIR.to_string();
            (b, Mock::new())
        }
    }

    impl Host for Mock {
        fn env(&mut self, name: &str) -> Option<String> {
            self.calls.push(format!("env:{}", name));
            self.env.get(name).cloned()
        }
        fn ini_get(&mut self, section: &str, key: &str, def: &str, path: &str) -> String {
            self.calls.push(format!("ini:{}:{}:{}:{}", section, key, def, path));
            self.ini.get(&(section.to_string(), key.to_string())).cloned().unwrap_or_else(|| def.to_string())
        }
        fn stream_state(&mut self) -> Option<i32> {
            self.calls.push("stream_state".to_string());
            self.stream
        }
        fn random_bytes(&mut self, len: usize) -> Option<Vec<u8>> {
            self.calls.push(format!("random:{}", len));
            self.rand.pop_front().flatten()
        }
        fn create_dir(&mut self, dir: &str) {
            self.calls.push(format!("create_dir:{}", dir));
            self.created.push(dir.to_string());
        }
        fn read_file(&mut self, path: &str) -> Option<Vec<u8>> {
            self.calls.push(format!("read_file:{}", path));
            self.files.get(path).cloned()
        }
        fn write_file(&mut self, path: &str, data: &[u8]) -> bool {
            self.calls.push(format!("write_file:{}:{}", path, String::from_utf8_lossy(data)));
            if self.fail_write {
                return false;
            }
            self.files.insert(path.to_string(), data.to_vec());
            true
        }
        fn append_file(&mut self, path: &str, data: &[u8]) -> bool {
            self.calls.push(format!("append_file:{}:{}", path, String::from_utf8_lossy(data)));
            self.files.entry(path.to_string()).or_default().extend_from_slice(data);
            true
        }
        fn move_replace(&mut self, from: &str, to: &str) -> bool {
            self.calls.push(format!("move:{}:{}", from, to));
            if let Some(data) = self.files.remove(from) {
                self.files.insert(to.to_string(), data);
                true
            } else {
                false
            }
        }
        fn file_exists(&mut self, path: &str) -> bool {
            self.calls.push(format!("exists:{}", path));
            self.files.contains_key(path)
        }
        fn local_time(&mut self) -> (u32, u32, u32, u32) {
            self.time
        }
        fn log_server_time(&mut self) -> Option<u32> {
            self.srv
        }
        fn trace_log_line(&mut self, line: &str) {
            self.trace.push(line.to_string());
        }
        fn trace_skips_legacy(&self) -> bool {
            self.skip_legacy
        }
        fn console_push(&mut self, line: &str) {
            self.console.push(line.to_string());
        }
        fn log_open(&mut self, path: &str) -> bool {
            self.calls.push(format!("log_open:{}", path));
            !self.log_fail
        }
        fn log_write(&mut self, text: &str) {
            self.calls.push("log_write".to_string());
            self.log.push(text.to_string());
        }
        fn log_open_marker(&mut self, path: &str) -> bool {
            self.calls.push(format!("marker_open:{}", path));
            if self.marker_fail {
                return false;
            }
            self.markers_opened.push(path.to_string());
            true
        }
        fn log_marker_write(&mut self, text: &str) {
            self.calls.push("marker_write".to_string());
            self.marker_written.push(text.to_string());
        }
        fn log_identity(&mut self, path: &str) -> Option<LogIdentity> {
            self.calls.push(format!("identity:{}", path));
            self.identities.get(path).copied()
        }
        fn file_tail(&mut self, path: &str, limit: usize) -> Option<String> {
            self.calls.push(format!("tail:{}:{}", path, limit));
            let bytes = self.files.get(path)?;
            let from = bytes.len().saturating_sub(limit);
            Some(String::from_utf8_lossy(&bytes[from..]).into_owned())
        }
    }

    fn identity() -> LogIdentity {
        LogIdentity {
            volume: 7,
            index: [0x11; 16],
            created: 99,
        }
    }

    #[test]
    fn good_key_and_log_base_rules() {
        assert!(good_key("abcdefghijklmnop"));
        assert!(good_key("ABCDEF0123456789abcdef"));
        assert!(good_key(&"a".repeat(64)));
        assert!(!good_key(&"a".repeat(15)));
        assert!(!good_key(&"a".repeat(65)));
        assert!(!good_key("abcdefghijklmno_"));
        assert!(!good_key("abcdefghijklmno-"));
        assert!(!good_key("abcdefghijklmno "));
        assert_eq!(log_base("vimp.log"), "vimp");
        assert_eq!(log_base("vimp.server.log"), "vimp.server");
        assert_eq!(log_base("vi:mplog"), "vi:mplog");
        assert_eq!(log_base("a."), "a");
        assert_eq!(log_base(""), "");
    }

    #[test]
    fn stream_revision_rules() {
        let (mut b, mut m) = Mock::boot();
        b.stream_live_rev = vec![9, 8];
        assert_eq!(b.stream_revision(&mut m), vec![9, 8]);
        assert!(m.calls.is_empty());
        let (mut b, mut m) = Mock::boot();
        assert!(b.stream_revision(&mut m).is_empty());
        m.env.insert(K_STREAM_REV_ENV.to_string(), "ab".repeat(31));
        assert!(b.stream_revision(&mut m).is_empty());
        m.env.insert(K_STREAM_REV_ENV.to_string(), "ab".repeat(32));
        m.stream = None;
        assert_eq!(b.stream_revision(&mut m), vec![0]);
        m.stream = Some(1);
        assert_eq!(b.stream_revision(&mut m), vec![0]);
        m.stream = Some(2);
        assert_eq!(b.stream_revision(&mut m), vec![0xab; 32]);
        m.env.insert(K_STREAM_REV_ENV.to_string(), format!("{}{}", "0f".repeat(31), "zz"));
        assert!(b.stream_revision(&mut m).is_empty());
        m.env.insert(K_STREAM_REV_ENV.to_string(), format!("{}{}", "AB".repeat(31), "cD"));
        assert_eq!(b.stream_revision(&mut m)[31], 0xcd);
        assert_eq!(b.stream_revision(&mut m)[0], 0xab);
    }

    #[test]
    fn ini_string_and_text_rules() {
        let (mut b, mut m) = Mock::boot();
        m.ini.insert(("vimp".to_string(), "name".to_string()), "FromIni".to_string());
        assert_eq!(b.ini_string(&mut m, "name", "def"), "FromIni");
        assert!(m.calls.contains(&"ini:vimp:name:def:C:\\vimp\\vimp.ini".to_string()));
        m.env.insert("VIMP_NAME".to_string(), "FromEnv".to_string());
        assert_eq!(b.ini_string(&mut m, "name", "def"), "FromEnv");
        m.env.insert("VIMP_NAME".to_string(), "x".repeat(256));
        assert_eq!(b.ini_string(&mut m, "name", "def"), "FromIni");
        m.env.insert("VIMP_NAME".to_string(), "x".repeat(255));
        assert_eq!(b.ini_string(&mut m, "name", "def"), "x".repeat(255));
        m.env.insert("VIMP_NAME".to_string(), String::new());
        assert_eq!(b.ini_string(&mut m, "name", "def"), "FromIni");
        m.env.insert("VIMP_NAME".to_string(), "Dómasosoy".to_string());
        assert_eq!(b.ini_text(&mut m, "name", "def"), "Dómasosoy");
        m.env.insert("VIMP_NAME".to_string(), "é".repeat(256));
        assert_eq!(b.ini_text(&mut m, "name", "def"), "FromIni");
        m.env.remove("VIMP_NAME");
        assert_eq!(b.ini_text(&mut m, "name", "def"), "FromIni");
        assert_eq!(b.ini_string(&mut m, "voice_key", "N"), "N");
        let mut m2 = Mock::new();
        let (mut b2, _) = Mock::boot();
        m2.ini.insert(("vimp".to_string(), "x".to_string()), "ix".to_string());
        m2.env.insert("VIMP_X".to_string(), "ex".to_string());
        assert_eq!(b2.ini_text(&mut m2, "x", "d"), "ex");
    }

    #[test]
    fn load_install_key_rules() {
        let (mut b, mut m) = Mock::boot();
        m.env.insert("VIMP_LICENSE_KEY".to_string(), "AbCdEf0123456789".to_string());
        b.load_install_key(&mut m);
        assert_eq!(b.install_key, "AbCdEf0123456789");
        assert!(m.created.is_empty());

        let (mut b, mut m) = Mock::boot();
        m.env.insert("VIMP_LICENSE_KEY".to_string(), "short".to_string());
        m.env.insert("LOCALAPPDATA".to_string(), "C:\\Local".to_string());
        m.files.insert("C:\\Local\\VIMP\\license.key".to_string(), b"0123456789abcdef \n\r".to_vec());
        b.load_install_key(&mut m);
        assert_eq!(b.install_key, "0123456789abcdef");
        assert_eq!(m.created, vec!["C:\\Local\\VIMP\\".to_string()]);

        let (mut b, mut m) = Mock::boot();
        m.files.insert(format!("{}license.key", DIR), b"bad\n".to_vec());
        m.rand.push_back(Some((0..20u8).collect()));
        b.load_install_key(&mut m);
        assert_eq!(b.install_key, "000102030405060708090a0b0c0d0e0f10111213");
        assert!(m.calls.contains(&format!("write_file:{}license.key:{}", DIR, b.install_key)));

        let (mut b, mut m) = Mock::boot();
        m.rand.push_back(None);
        b.load_install_key(&mut m);
        assert_eq!(b.install_key, "");

        let (mut b, mut m) = Mock::boot();
        m.rand.push_back(Some(vec![1u8; 20]));
        m.fail_write = true;
        b.load_install_key(&mut m);
        assert_eq!(b.install_key, "");

        let (mut b, mut m) = Mock::boot();
        m.files.insert(format!("{}license.key", DIR), vec![b'a'; 100]);
        m.rand.push_back(None);
        b.load_install_key(&mut m);
        assert_eq!(b.install_key, "");

        let (mut b, mut m) = Mock::boot();
        m.env.insert(
            "VIMP_LICENSE_KEY".to_string(),
            "a".repeat(259),
        );
        m.rand.push_back(None);
        b.load_install_key(&mut m);
        assert_eq!(b.install_key, "");
    }

    #[test]
    fn load_server_key_secret_rules() {
        let secret = "s".repeat(32);
        let (mut b, mut m) = Mock::boot();
        m.env.insert("VIMP_SERVER_KEYS_SECRET".to_string(), secret.clone());
        b.load_server_key_secret(&mut m);
        assert_eq!(b.server_key_secret, secret);
        assert!(b.key_dir.is_empty());

        let (mut b, mut m) = Mock::boot();
        m.env.insert("VIMP_SERVER_KEYS_SECRET".to_string(), "s".repeat(31));
        m.env.insert("LOCALAPPDATA".to_string(), "C:\\Local".to_string());
        m.files.insert("C:\\Local\\VIMP\\server-keys.key".to_string(), format!("{}\n\r ", "k".repeat(64)).into_bytes());
        b.load_server_key_secret(&mut m);
        assert_eq!(b.server_key_secret, "k".repeat(64));
        assert_eq!(b.key_dir, "C:\\Local\\VIMP\\");
        assert_eq!(m.created, vec!["C:\\Local\\VIMP\\".to_string()]);

        let (mut b, mut m) = Mock::boot();
        m.env.insert("LOCALAPPDATA".to_string(), "C:\\Local".to_string());
        m.files.insert("C:\\Local\\VIMP\\server-keys.key".to_string(), b"too-short".to_vec());
        m.rand.push_back(Some(vec![0xABu8; 32]));
        b.load_server_key_secret(&mut m);
        assert_eq!(b.server_key_secret, "ab".repeat(32));
        assert!(m.calls.contains(&format!("write_file:C:\\Local\\VIMP\\server-keys.key:{}", "ab".repeat(32))));

        let (mut b, mut m) = Mock::boot();
        m.files.insert(format!("{}server-keys.key", DIR), b"x".to_vec());
        m.rand.push_back(Some(vec![0u8; 32]));
        m.fail_write = true;
        b.load_server_key_secret(&mut m);
        assert_eq!(b.server_key_secret, "");
        assert_eq!(b.key_dir, DIR);

        let (mut b, mut m) = Mock::boot();
        b.key_dir = "Cached\\".to_string();
        b.load_server_key_secret(&mut m);
        assert!(!m.created.contains(&"Cached\\".to_string()));
        assert!(m.calls.iter().any(|c| c.starts_with("read_file:Cached\\server-keys.key")));
    }

    #[test]
    fn runtime_dir_and_csharp_for() {
        let (mut b, mut m) = Mock::boot();
        assert_eq!(b.runtime_dir(&mut m, "cs"), "C:\\vimp\\cs\\");
        m.env.insert("VIMP_NUI_HOST".to_string(), "C:\\host\\nui.exe".to_string());
        m.files.insert("C:\\host\\v8\\".to_string(), Vec::new());
        assert_eq!(b.runtime_dir(&mut m, "v8"), "C:\\host\\v8\\");
        m.files.clear();
        assert_eq!(b.runtime_dir(&mut m, "v8"), "C:\\vimp\\v8\\");
        m.env.insert("VIMP_NUI_HOST".to_string(), "C:/host/tool.exe".to_string());
        m.files.insert("C:/host/cs\\".to_string(), Vec::new());
        assert_eq!(b.runtime_dir(&mut m, "cs"), "C:/host/cs\\");
        m.env.insert("VIMP_NUI_HOST".to_string(), "tool.exe".to_string());
        m.files.insert("v8\\".to_string(), Vec::new());
        assert_eq!(b.runtime_dir(&mut m, "v8"), "v8\\");
        m.env.insert("VIMP_NUI_HOST".to_string(), "x".repeat(260));
        assert_eq!(b.runtime_dir(&mut m, "v8"), "C:\\vimp\\v8\\");
        assert_eq!(
            runtime_dir_with("C:\\vimp\\", Some("C:\\host\\nui.exe"), |_| true, "v8"),
            "C:\\host\\v8\\"
        );
        assert_eq!(
            runtime_dir_with("C:\\vimp\\", Some("C:\\host\\nui.exe"), |_| false, "v8"),
            "C:\\vimp\\v8\\"
        );
        assert_eq!(
            runtime_dir_with("C:\\vimp\\", Some(""), |_| true, "cs"),
            "C:\\vimp\\cs\\"
        );
        let long = "x".repeat(260);
        assert_eq!(
            runtime_dir_with("C:\\vimp\\", Some(&long), |_| true, "cs"),
            "C:\\vimp\\cs\\"
        );

        assert!(csharp_for("1", "anything"));
        assert!(!csharp_for("0", "anything"));
        assert!(!csharp_for("", "play.example.com:7788"));
        assert!(csharp_for("other:1, Play.Example.com:7788 ", "play.example.com:7788"));
        assert!(csharp_for("a,b", " B "));
        assert!(!csharp_for("a,b", "c"));
        assert!(!csharp_for("a,,b", ""));
        assert!(csharp_for("a,,Server:7788", "server:7788"));
    }

    #[test]
    fn logf_and_log_file_rules() {
        let (mut b, mut m) = Mock::boot();
        b.logf(&mut m, "hello");
        assert_eq!(m.console, vec!["hello".to_string()]);
        assert_eq!(m.trace, vec!["hello".to_string()]);
        assert!(b.log_open);
        assert_eq!(b.log_path, "C:\\vimp\\vimp.log");
        assert_eq!(m.log, vec!["[09:05:07.042] hello\n".to_string()]);
        assert!(m.calls.contains(&"log_open:C:\\vimp\\vimp.log".to_string()));
        b.logf(&mut m, "world");
        m.srv = Some(123456);
        b.logf(&mut m, "timed");
        assert_eq!(
            m.log,
            vec![
                "[09:05:07.042] hello\n".to_string(),
                "[09:05:07.042] world\n".to_string(),
                "[09:05:07.042 s123.456] timed\n".to_string(),
            ]
        );
        assert_eq!(m.calls.iter().filter(|c| c.starts_with("log_open:")).count(), 1);
        assert_eq!(
            m.console,
            vec!["hello".to_string(), "world".to_string(), "timed".to_string()]
        );

        let (mut b, mut m) = Mock::boot();
        m.skip_legacy = true;
        b.logf(&mut m, "skip me");
        assert_eq!(m.console, vec!["skip me".to_string()]);
        assert_eq!(m.trace, vec!["skip me".to_string()]);
        assert!(!b.log_open);
        assert!(m.log.is_empty());
        assert!(m.calls.iter().all(|c| !c.starts_with("log_open:")));

        let (mut b, mut m) = Mock::boot();
        m.log_fail = true;
        b.logf(&mut m, "one");
        assert!(!b.log_open);
        assert!(m.log.is_empty());
        m.log_fail = false;
        b.logf(&mut m, "two");
        assert!(b.log_open);
        assert_eq!(m.log, vec!["[09:05:07.042] two\n".to_string()]);
        assert_eq!(m.calls.iter().filter(|c| c.starts_with("log_open:")).count(), 2);

        let (mut b, mut m) = Mock::boot();
        let long = "é".repeat(1100);
        b.logf(&mut m, &long);
        assert_eq!(m.console[0].len(), 1022);
        assert_eq!(m.trace[0].len(), 1022);
        assert_eq!(m.log[0], format!("[09:05:07.042] {}\n", "é".repeat(511)));
    }

    #[test]
    fn origin_marker_and_switch_intent_rules() {
        let (mut b, mut m) = Mock::boot();
        b.write_log_origin_marker(&mut m);
        assert!(m.markers_opened.is_empty());
        assert!(!b.own_log_marker);
        b.session_mark = "C:\\vimp\\vimp-sesion.txt".to_string();
        m.marker_fail = true;
        b.write_log_origin_marker(&mut m);
        assert!(!b.own_log_marker);
        assert!(m.marker_written.is_empty());
        m.marker_fail = false;
        b.write_log_origin_marker(&mut m);
        assert!(b.own_log_marker);
        assert_eq!(m.markers_opened, vec!["C:\\vimp\\vimp-sesion.txt".to_string()]);
        assert_eq!(m.marker_written, vec![K_NO_ORIGIN.to_string()]);

        let (mut b, mut m) = Mock::boot();
        b.session_mark = "mark".to_string();
        b.log_joined = true;
        b.crash_log_scope = "scope".to_string();
        b.log_path = "C:\\vimp\\vimp.log".to_string();
        m.identities.insert(b.log_path.clone(), identity());
        b.write_log_origin_marker(&mut m);
        assert_eq!(m.marker_written, vec![crashlog::origin_line("scope", identity())]);
        assert!(m.marker_written[0].starts_with("VI:MP crash origin 1 scope 7:"));
        assert!(m.marker_written[0].ends_with(":99\n"));

        let (mut b, mut m) = Mock::boot();
        b.session_mark = "mark".to_string();
        b.log_joined = true;
        b.log_path = "p".to_string();
        b.crash_log_scope = "scope".to_string();
        b.write_log_origin_marker(&mut m);
        assert_eq!(m.marker_written, vec![K_NO_ORIGIN.to_string()]);
        b.own_log_marker = false;
        b.log_joined = false;
        b.write_log_origin_marker(&mut m);
        assert_eq!(m.marker_written.len(), 2);
        assert_eq!(m.marker_written[1], K_NO_ORIGIN.to_string());

        let (mut b, mut m) = Mock::boot();
        b.session_mark = "mark".to_string();
        b.log_open = true;
        b.own_log_marker = true;
        b.log_path = "p".to_string();
        b.mark_server_switch_intent(&mut m);
        assert!(m.files.get("mark").is_none());
        m.identities.insert("p".to_string(), identity());
        b.mark_server_switch_intent(&mut m);
        let expected = crashlog::switch_intent_line(identity());
        assert!(!expected.is_empty());
        assert_eq!(m.files.get("mark").unwrap(), expected.as_bytes());
        b.log_open = false;
        m.files.remove("mark");
        b.mark_server_switch_intent(&mut m);
        assert!(m.files.get("mark").is_none());
        b.log_open = true;
        b.own_log_marker = false;
        b.mark_server_switch_intent(&mut m);
        assert!(m.files.get("mark").is_none());
    }

    #[test]
    fn discord_pass_rules() {
        let (mut b, mut m) = Mock::boot();
        assert_eq!(b.discord_pass(&mut m, "play.example.com:7788"), "");
        assert!(b.discord_made);
        assert_eq!(b.discord_for, "play.example.com:7788");
        assert!(m.console.is_empty());
        assert!(m.log.is_empty());

        let pass = "ab".repeat(32);
        let (mut b, mut m) = Mock::boot();
        m.env.insert(
            "VIMP_DISCORD_PASS".to_string(),
            format!("Play.Example.com:7788|{}", pass),
        );
        assert_eq!(b.discord_pass(&mut m, "play.example.com:7788"), pass);
        assert_eq!(
            m.console,
            vec!["discord: this PC is linked: HELLO carries the pass for this server".to_string()]
        );
        assert_eq!(
            m.log,
            vec!["[09:05:07.042] discord: this PC is linked: HELLO carries the pass for this server\n".to_string()]
        );
        let env_calls = m.calls.iter().filter(|c| *c == "env:VIMP_DISCORD_PASS").count();
        m.env.insert(
            "VIMP_DISCORD_PASS".to_string(),
            format!("play.example.com:7788|{}", "cd".repeat(32)),
        );
        assert_eq!(b.discord_pass(&mut m, "play.example.com:7788"), pass);
        assert_eq!(
            m.calls.iter().filter(|c| *c == "env:VIMP_DISCORD_PASS").count(),
            env_calls
        );
        assert_eq!(m.console.len(), 1);
        assert_eq!(b.discord_pass(&mut m, "s:1"), "");
        assert_eq!(
            m.calls.iter().filter(|c| *c == "env:VIMP_DISCORD_PASS").count(),
            env_calls + 1
        );
        assert_eq!(m.console.len(), 1);

        let (mut b, mut m) = Mock::boot();
        m.env.insert(
            "VIMP_DISCORD_PASS".to_string(),
            format!("s:1|{}", "AB".repeat(32)),
        );
        assert_eq!(b.discord_pass(&mut m, "s:1"), "");
        assert_eq!(
            m.console,
            vec!["discord: the launcher's pass is not right: none sent".to_string()]
        );
        assert!(b.discord_pass.is_empty());

        let (mut b, mut m) = Mock::boot();
        let long = format!("s:1|{}", "a".repeat(64)) + &"x".repeat(450);
        assert!(long.len() >= 512);
        m.env.insert("VIMP_DISCORD_PASS".to_string(), long);
        assert_eq!(b.discord_pass(&mut m, "s:1"), "");
        assert!(m.console.is_empty());

        let (mut b, mut m) = Mock::boot();
        m.env.insert(
            "VIMP_DISCORD_PASS".to_string(),
            format!("s:1{}", "a".repeat(64)),
        );
        assert_eq!(b.discord_pass(&mut m, "s:1"), "");
        assert!(m.console.is_empty());

        let (mut b, mut m) = Mock::boot();
        m.env.insert(
            "VIMP_DISCORD_PASS".to_string(),
            format!("s:1|junk|{}", "a".repeat(64)),
        );
        assert_eq!(b.discord_pass(&mut m, "s:1"), "");
        assert!(m.console.is_empty());

        let (mut b, mut m) = Mock::boot();
        m.env.insert(
            "VIMP_DISCORD_PASS".to_string(),
            format!("s:1|{}", "a".repeat(63)),
        );
        assert_eq!(b.discord_pass(&mut m, "s:1"), "");
        assert_eq!(
            m.console,
            vec!["discord: the launcher's pass is not right: none sent".to_string()]
        );
    }

    #[test]
    fn fgets_line_and_keep_previous_log_rules() {
        let mut more = vec![b'a'; 300];
        more.push(b'\n');
        let mut pos = 0usize;
        let first = fgets_line(&more, &mut pos, K_MARKER_LINE).unwrap();
        assert_eq!(first.len(), 191);
        assert!(first.bytes().all(|b| b == b'a'));
        let second = fgets_line(&more, &mut pos, K_MARKER_LINE).unwrap();
        assert_eq!(second.len(), 110);
        assert!(second.ends_with('\n'));
        assert!(fgets_line(&more, &mut pos, K_MARKER_LINE).is_none());

        let (mut b, mut m) = Mock::boot();
        b.log_name = "vimp-alex.log".to_string();
        b.keep_previous_log(&mut m, "Play.Example.com:7788");
        assert!(b.keep_done);
        assert_eq!(b.session_mark, "C:\\vimp\\vimp-alex-sesion.txt");
        let scope = filecache::hex(&filecache::sha256(b"vimp-crash-origin-v1:play.example.com:7788"));
        assert_eq!(b.crash_log_scope, scope);
        assert!(!b.prev_unclean);
        assert!(b.prev_log.is_empty());
        assert!(b.prev_log_origin.is_empty());
        assert!(b.prev_switch_intent.is_empty());

        let (mut b, mut m) = Mock::boot();
        b.log_name = "vimp-alex.log".to_string();
        m.files.insert(
            "C:\\vimp\\vimp-alex-sesion.txt".to_string(),
            b"origin line\nswitch line\nextra\n".to_vec(),
        );
        m.files.insert("C:\\vimp\\vimp-alex.log".to_string(), b"old log".to_vec());
        m.files.insert("C:\\vimp\\vimp-alex-cajanegra.log".to_string(), b"box".to_vec());
        b.keep_previous_log(&mut m, "");
        assert!(b.prev_unclean);
        assert_eq!(b.crash_log_scope, "");
        assert_eq!(b.prev_log_origin, "origin line\n");
        assert_eq!(b.prev_switch_intent, "switch line\n");
        assert_eq!(b.prev_log, "vimp-alex-anterior.log");
        assert_eq!(
            m.files.get("C:\\vimp\\vimp-alex-anterior.log").unwrap(),
            b"old log"
        );
        assert_eq!(
            m.files.get("C:\\vimp\\vimp-alex-cajanegra-anterior.log").unwrap(),
            b"box"
        );
        assert!(m.files.get("C:\\vimp\\vimp-alex.log").is_none());
        assert!(m.files.get("C:\\vimp\\vimp-alex-cajanegra.log").is_none());
        let before = m.calls.len();
        m.files.insert("C:\\vimp\\vimp-alex.log".to_string(), b"new".to_vec());
        b.keep_previous_log(&mut m, "other:7788");
        assert_eq!(m.calls.len(), before);
        assert!(b.crash_log_scope.is_empty());
        assert_eq!(m.files.get("C:\\vimp\\vimp-alex.log").unwrap(), b"new");

        let (mut b, mut m) = Mock::boot();
        b.log_name = "vimp.log".to_string();
        m.files.insert("C:\\vimp\\vimp-sesion.txt".to_string(), b"only line\n".to_vec());
        b.keep_previous_log(&mut m, "s:1");
        assert!(b.prev_unclean);
        assert_eq!(b.prev_log_origin, "only line\n");
        assert_eq!(b.prev_switch_intent, "");
        assert!(b.prev_log.is_empty());

        let (mut b, mut m) = Mock::boot();
        b.log_name = "vimp.log".to_string();
        m.files.insert("C:\\vimp\\vimp.log".to_string(), b"last".to_vec());
        b.keep_previous_log(&mut m, "s:1");
        assert!(!b.prev_unclean);
        assert_eq!(b.prev_log, "vimp-anterior.log");
        assert_eq!(m.files.get("C:\\vimp\\vimp-anterior.log").unwrap(), b"last");
    }

    #[test]
    fn previous_log_switch_request_rules() {
        let marker = crashlog::switch_intent_line(identity());
        let line = format!("[09:05:07.042] {}\n", K_SWITCH_CLOSE);
        let path = "C:\\vimp\\vimp-anterior.log";
        let setup = |content: &[u8]| {
            let (mut b, mut m) = Mock::boot();
            b.prev_unclean = true;
            b.prev_log = "vimp-anterior.log".to_string();
            b.prev_switch_intent = marker.clone();
            m.files.insert(path.to_string(), content.to_vec());
            m.identities.insert(path.to_string(), identity());
            (b, m)
        };
        let (mut b, mut m) = setup(line.as_bytes());
        assert!(b.previous_log_ended_with_switch_request(&mut m));
        let (mut b, mut m) =
            setup(b"earlier\n[09:05:07.042] lobby: the game closes for the server picked\n".as_slice());
        assert!(b.previous_log_ended_with_switch_request(&mut m));
        let (mut b, mut m) = setup(b"[09:05:07.042] something else\n");
        assert!(!b.previous_log_ended_with_switch_request(&mut m));
        let (mut b, mut m) = setup(b"[09:05:07.042] lobby: the game closes for the server picked");
        assert!(!b.previous_log_ended_with_switch_request(&mut m));
        let (mut b, mut m) = setup(line.as_bytes());
        b.prev_unclean = false;
        assert!(!b.previous_log_ended_with_switch_request(&mut m));
        let (mut b, mut m) = setup(line.as_bytes());
        b.prev_log.clear();
        assert!(!b.previous_log_ended_with_switch_request(&mut m));
        let (mut b, mut m) = setup(line.as_bytes());
        b.prev_switch_intent.clear();
        assert!(!b.previous_log_ended_with_switch_request(&mut m));
        let (mut b, mut m) = setup(line.as_bytes());
        b.prev_switch_intent = "wrong marker\n".to_string();
        assert!(!b.previous_log_ended_with_switch_request(&mut m));
        let (mut b, mut m) = setup(line.as_bytes());
        m.files.remove(path);
        assert!(!b.previous_log_ended_with_switch_request(&mut m));
        let (mut b, mut m) = setup(line.as_bytes());
        m.identities.remove(path);
        assert!(!b.previous_log_ended_with_switch_request(&mut m));
    }

    #[test]
    fn hello_keys_rules() {
        let install = "0123456789abcdef0123456789abcdef01234567";
        let secret = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
        let server = "play.example.com:7788";
        let list_path = "C:\\keys\\license-servers.txt";

        let (mut b, mut m) = Mock::boot();
        b.install_key = install.to_string();
        b.server_key_secret = secret.to_string();
        b.key_dir = "C:\\keys\\".to_string();
        m.files.insert(list_path.to_string(), format!("{}\n", server).into_bytes());
        let c = b.hello_keys(&mut m, server, false);
        assert_eq!(c, serverkeys::choose(false, install, secret, server, false, true));
        assert_eq!(c.key, install);
        assert!(c.install_key);
        assert!(m.console.is_empty());
        assert!(!m.calls.iter().any(|x| x.starts_with("append_file")));

        let (mut b, mut m) = Mock::boot();
        b.install_key = install.to_string();
        b.key_dir = "C:\\keys\\".to_string();
        let c = b.hello_keys(&mut m, server, true);
        assert_eq!(c, serverkeys::choose(true, install, "", server, false, false));
        assert_eq!(c.key, install);
        assert!(c.install_key);
        assert_eq!(b.server_key_secret, "");
        assert_eq!(
            m.files.get(list_path).unwrap(),
            format!("{}\n", server).as_bytes()
        );
        assert_eq!(
            m.console,
            vec!["server keys: on, but server-keys.key could not be kept in C:\\keys\\: the install's key is said as before".to_string()]
        );

        let (mut b, mut m) = Mock::boot();
        b.install_key = install.to_string();
        b.server_key_secret = secret.to_string();
        b.key_dir = "C:\\keys\\".to_string();
        m.env.insert("VIMP_KNOWN_SERVER".to_string(), "1".to_string());
        let c = b.hello_keys(&mut m, server, true);
        assert_eq!(c, serverkeys::choose(true, install, secret, server, true, false));
        assert_eq!(c.key, install);
        assert!(c.install_key);
        assert_eq!(
            m.files.get(list_path).unwrap(),
            format!("{}\n", server).as_bytes()
        );
        assert_eq!(
            m.console,
            vec!["server keys: on: play.example.com:7788 gets its server key and the install's key it already has (played on before), to keep the license".to_string()]
        );

        let (mut b, mut m) = Mock::boot();
        b.install_key = install.to_string();
        b.server_key_secret = secret.to_string();
        b.key_dir = "C:\\keys\\".to_string();
        let c = b.hello_keys(&mut m, server, true);
        let expected = serverkeys::choose(true, install, secret, server, false, false);
        assert_eq!(c, expected);
        assert!(!c.install_key);
        assert_eq!(c.key, c.server_key);
        assert_ne!(c.key, install);
        assert!(m.files.get(list_path).is_none());
        assert_eq!(
            m.console,
            vec!["server keys: on: play.example.com:7788 gets only its server key (new to this PC): it never sees the install's key".to_string()]
        );
        let calls = m.calls.len();
        m.env.insert("VIMP_KNOWN_SERVER".to_string(), "1".to_string());
        let again = b.hello_keys(&mut m, server, true);
        assert_eq!(again, expected);
        assert_eq!(m.calls.len(), calls);
        let other = "other.example.com:7788";
        m.files.insert(list_path.to_string(), format!("{}\n", other).into_bytes());
        let c2 = b.hello_keys(&mut m, other, true);
        assert_eq!(c2, serverkeys::choose(true, install, secret, other, true, true));
        assert!(c2.install_key);
        assert_eq!(c2.key, install);
        assert!(!m.calls.iter().any(|x| x.starts_with("append_file")));

        let (mut b, mut m) = Mock::boot();
        b.install_key = install.to_string();
        b.server_key_secret = secret.to_string();
        b.key_dir = "C:\\keys\\".to_string();
        m.env.insert("VIMP_KNOWN_SERVER".to_string(), "10".to_string());
        let c = b.hello_keys(&mut m, server, true);
        assert!(c.install_key);
        let (mut b, mut m) = Mock::boot();
        b.install_key = install.to_string();
        b.server_key_secret = secret.to_string();
        b.key_dir = "C:\\keys\\".to_string();
        m.env.insert("VIMP_KNOWN_SERVER".to_string(), "12345678".to_string());
        let c = b.hello_keys(&mut m, server, true);
        assert!(!c.install_key);

        let (mut b, mut m) = Mock::boot();
        b.install_key = install.to_string();
        b.server_key_secret = secret.to_string();
        b.key_dir = "C:\\keys\\".to_string();
        m.files
            .insert(list_path.to_string(), b"  PLAY.EXAMPLE.COM:7788 \r\n".to_vec());
        let c = b.hello_keys(&mut m, server, true);
        assert!(c.install_key);
        assert!(!m.calls.iter().any(|x| x.starts_with("append_file")));
    }

    #[test]
    fn synctest_action_rules() {
        let (mut b, mut m) = Mock::boot();
        b.synctest_action(&mut m, "stage", 1, 2);
        assert!(b.synctest_resolved);
        assert_eq!(b.synctest_run, None);
        assert!(m.console.is_empty());
        m.env.insert(K_SYNCTEST_RUN_ENV.to_string(), "late".to_string());
        b.synctest_action(&mut m, "stage", 1, 2);
        assert!(m.console.is_empty());

        for bad in [
            "",
            "_start",
            "-start",
            "a.b",
            "a b",
            "ábc",
            "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklm",
        ] {
            let (mut b, mut m) = Mock::boot();
            m.env.insert(K_SYNCTEST_RUN_ENV.to_string(), bad.to_string());
            b.synctest_action(&mut m, "stage", 1, 2);
            assert_eq!(b.synctest_run, None);
            assert!(m.console.is_empty());
        }

        let (mut b, mut m) = Mock::boot();
        m.env.insert(K_SYNCTEST_RUN_ENV.to_string(), "run_1-a".to_string());
        b.synctest_action(&mut m, "jump", 3, 42);
        assert_eq!(b.synctest_run.as_deref(), Some("run_1-a"));
        assert_eq!(
            m.console,
            vec!["[synctest-action] schema=1 run=run_1-a stage=jump actor=3 wire_ms=42 value=0".to_string()]
        );
        assert_eq!(b.synctest_count, 1);

        let run64 = "a".repeat(64);
        let (mut b, mut m) = Mock::boot();
        m.env.insert(K_SYNCTEST_RUN_ENV.to_string(), run64.clone());
        b.synctest_action(&mut m, "x", 0, 0);
        assert_eq!(b.synctest_run.as_deref(), Some(run64.as_str()));
        assert_eq!(m.console.len(), 1);

        let (mut b, mut m) = Mock::boot();
        m.env.insert(K_SYNCTEST_RUN_ENV.to_string(), "r1".to_string());
        for i in 0..513u32 {
            b.synctest_action(&mut m, "s", 1, i);
        }
        assert_eq!(m.console.len(), 513);
        assert_eq!(
            m.console[0],
            "[synctest-action] schema=1 run=r1 stage=s actor=1 wire_ms=0 value=0"
        );
        assert_eq!(
            m.console[511],
            "[synctest-action] schema=1 run=r1 stage=s actor=1 wire_ms=511 value=0"
        );
        assert_eq!(
            m.console[512],
            "[synctest-action] schema=1 run=r1 stage=overflow actor=0 wire_ms=0 value=0"
        );
        assert_eq!(b.synctest_count, 513);
        b.synctest_action(&mut m, "s", 1, 999);
        assert_eq!(m.console.len(), 513);
    }
}
