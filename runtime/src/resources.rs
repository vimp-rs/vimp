use std::collections::{BTreeMap, BTreeSet, VecDeque};

use vimp_proto::blob;
use vimp_proto::latent;

use crate::runtime::JoinProgress;

pub const MAX_RESOURCE_NAME: usize = 64;
pub const MAX_FILE_PATH: usize = 260;
pub const MAX_FILES_BYTES: usize = 256 << 20;
pub const MAX_RESOURCE_FILES: usize = 4096;
pub const MAX_RESOURCES: usize = 256;
pub const JOIN_LOG_LINES: usize = 14;
pub const UI_PAGE_FILE: &str = "__vimp_ui_page";
pub const MAPS_FILE: &str = "__vimp_maps";
pub const SCRIPTS_HELLO_WINDOW_MS: u64 = 60_000;
pub const FILE_QUIET_MS: u64 = 500;

pub fn is_reserved_device_name(s: &str) -> bool {
    let stem = match s.find('.') {
        Some(at) => &s[..at],
        None => s,
    };
    let stem = stem.trim_end_matches(' ');
    let up: String = stem.chars().map(|c| c.to_ascii_uppercase()).collect();
    if matches!(up.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") {
        return true;
    }
    if up.len() == 4 && (up.starts_with("COM") || up.starts_with("LPT")) {
        let d = up.as_bytes()[3];
        if d.is_ascii_digit() {
            return true;
        }
    }
    if up.len() >= 4 && (up.starts_with("COM") || up.starts_with("LPT")) {
        let tail = &up[3..];
        if matches!(tail, "\u{00b9}" | "\u{00b2}" | "\u{00b3}") {
            return true;
        }
    }
    false
}

pub fn valid_resource_name(s: &str) -> bool {
    if s.is_empty() || s.len() > MAX_RESOURCE_NAME {
        return false;
    }
    if !s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-') {
        return false;
    }
    !is_reserved_device_name(s)
}

pub fn valid_resource_file(s: &str) -> bool {
    if s.is_empty() || s.len() > MAX_FILE_PATH || s.starts_with('/') {
        return false;
    }
    for part in s.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return false;
        }
        if part.ends_with('.') || part.ends_with(' ') {
            return false;
        }
        if part.chars().any(|c| {
            c.is_ascii_control()
                || matches!(c, '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        }) {
            return false;
        }
        if is_reserved_device_name(part) {
            return false;
        }
    }
    true
}

pub fn normalized_page_path(s: &str) -> String {
    let mut p = s.replace('\\', "/");
    loop {
        if let Some(rest) = p.strip_prefix("./") {
            p = rest.to_string();
        } else if let Some(rest) = p.strip_prefix('/') {
            p = rest.to_string();
        } else {
            return p;
        }
    }
}

pub fn is_script_blob(kind: u8) -> bool {
    (2..=7).contains(&kind) || kind == 33 || kind == 35 || (61..=63).contains(&kind)
}

pub fn accept_blob(kind: u8, scripts_enabled: bool) -> bool {
    scripts_enabled && is_script_blob(kind)
}

pub fn file_allowed(resource: &str, path: &str) -> bool {
    valid_resource_name(resource)
        && (path == UI_PAGE_FILE || path == MAPS_FILE || valid_resource_file(path))
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FileBudget {
    pub bytes: usize,
}

impl FileBudget {
    pub fn fits(
        &self,
        new_size: usize,
        old_size: usize,
        new_file: bool,
        resource_files: usize,
        new_resource: bool,
        resources: usize,
    ) -> bool {
        if new_resource && resources >= MAX_RESOURCES {
            return false;
        }
        if new_file && resource_files >= MAX_RESOURCE_FILES {
            return false;
        }
        let rest = self.bytes.saturating_sub(old_size);
        new_size <= MAX_FILES_BYTES && rest <= MAX_FILES_BYTES - new_size
    }

    pub fn kept(&mut self, new_size: usize, old_size: usize) {
        self.bytes = self.bytes.saturating_sub(old_size) + new_size;
    }

    pub fn dropped(&mut self, size: usize) {
        self.bytes = self.bytes.saturating_sub(size);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Waiting {
    paths: BTreeSet<String>,
    start: bool,
    scripts: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Resources {
    files: BTreeMap<String, BTreeMap<String, Vec<u8>>>,
    budget: FileBudget,
    started_count: usize,
    started: BTreeMap<String, Vec<String>>,
    waiting: BTreeMap<String, Waiting>,
    current: String,
    last_file_at: u64,
    scripts_hello_at: u64,
    join_log: VecDeque<String>,
    latent: bool,
    latent_in: latent::Inbox,
    outbox: Vec<(u8, Vec<u8>)>,
}

impl Resources {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        *self = Resources::new();
    }

    pub fn join_log(&self) -> &VecDeque<String> {
        &self.join_log
    }

    pub fn files(&self, resource: &str) -> Option<&BTreeMap<String, Vec<u8>>> {
        self.files.get(resource)
    }

    pub fn file(&self, resource: &str, path: &str) -> Option<&[u8]> {
        self.files.get(resource)?.get(path).map(Vec::as_slice)
    }

    pub fn running(&self) -> &BTreeMap<String, Vec<String>> {
        &self.started
    }

    pub fn scripts(&self, resource: &str) -> Option<&[String]> {
        self.started.get(resource).map(Vec::as_slice)
    }

    pub fn latent(&self) -> bool {
        self.latent
    }

    pub fn take_outbox(&mut self) -> Vec<(u8, Vec<u8>)> {
        std::mem::take(&mut self.outbox)
    }

    fn join_log_push(&mut self, line: String) {
        if line.is_empty() {
            return;
        }
        if self.join_log.back() == Some(&line) {
            return;
        }
        self.join_log.push_back(line);
        while self.join_log.len() > JOIN_LOG_LINES {
            self.join_log.pop_front();
        }
    }

    fn wanted(&self, resource: &str, path: &str) -> bool {
        self.waiting.get(resource).is_some_and(|w| w.paths.contains(path))
    }

    fn keep_file(
        &mut self,
        resource: &str,
        path: &str,
        bytes: Vec<u8>,
        how: &str,
        now: u64,
    ) -> bool {
        let n = bytes.len();
        let existing = self.files.get(resource);
        let have = existing.map_or(0, BTreeMap::len);
        let old = existing.and_then(|m| m.get(path)).map_or(0, Vec::len);
        let new_file = existing.is_none_or(|m| !m.contains_key(path));
        let new_resource = existing.is_none();
        if !self
            .budget
            .fits(n, old, new_file, have, new_resource, self.files.len())
        {
            return false;
        }
        self.budget.kept(n, old);
        self.files
            .entry(resource.to_string())
            .or_default()
            .insert(path.to_string(), bytes);
        self.current = format!("{resource}/{path}");
        self.last_file_at = now;
        self.join_log_push(format!("{how}{resource}/{path}"));
        true
    }

    fn run_start(&mut self, resource: &str, scripts: Vec<String>, now: u64) {
        self.join_log_push(format!("Starting {resource}"));
        self.started_count += 1;
        self.current = resource.to_string();
        self.last_file_at = now;
        self.started.insert(resource.to_string(), scripts);
    }

    fn arrived(&mut self, resource: &str, path: &str, now: u64) {
        let Some(w) = self.waiting.get_mut(resource) else { return };
        w.paths.remove(path);
        if !w.paths.is_empty() {
            return;
        }
        let done = self.waiting.remove(resource).unwrap_or_default();
        if done.start {
            self.run_start(resource, done.scripts, now);
        }
    }

    fn stop_resource(&mut self, resource: &str) {
        if let Some(scripts) = self.started.remove(resource) {
            drop(scripts);
        }
        self.waiting.remove(resource);
        if let Some(files) = self.files.remove(resource) {
            for bytes in files.values() {
                self.budget.dropped(bytes.len());
            }
        }
    }

    pub fn on_blob(&mut self, kind: u8, body: &[u8], now: u64) {
        match kind {
            blob::KIND_FILE => {
                if self.scripts_hello_at == 0 {
                    self.scripts_hello_at = now;
                }
                let Some((res, path, bytes)) = blob::read_file(body) else { return };
                if !file_allowed(&res, &path) {
                    return;
                }
                let asked = self.wanted(&res, &path);
                self.keep_file(&res, &path, bytes, "Downloading ", now);
                if asked {
                    self.arrived(&res, &path, now);
                }
            }
            blob::KIND_FILE_REF => {
                if self.scripts_hello_at == 0 {
                    self.scripts_hello_at = now;
                }
                let Some((res, path, sha, _size)) = blob::read_file_ref(body) else { return };
                if !file_allowed(&res, &path) {
                    return;
                }
                self.outbox.push((blob::KIND_FILE_WANT, blob::file_want(&res, &path, &sha)));
                self.waiting
                    .entry(res.clone())
                    .or_default()
                    .paths
                    .insert(path.clone());
                self.current = format!("{res}/{path}");
                self.last_file_at = now;
            }
            blob::KIND_START => {
                if self.scripts_hello_at == 0 {
                    self.scripts_hello_at = now;
                }
                let Some((res, scripts)) = blob::read_start(body) else { return };
                if !valid_resource_name(&res) {
                    return;
                }
                if let Some(w) = self.waiting.get_mut(&res) {
                    if !w.paths.is_empty() {
                        w.start = true;
                        w.scripts = scripts;
                        return;
                    }
                }
                self.run_start(&res, scripts, now);
            }
            blob::KIND_STOP => {
                let Some(res) = blob::read_stop(body) else { return };
                if !valid_resource_name(&res) {
                    return;
                }
                self.stop_resource(&res);
            }
            blob::KIND_HELLO_LATENT => {
                self.latent = true;
                self.scripts_hello_at = now;
                self.join_log_push("Requesting resources...".to_string());
            }
            blob::KIND_LATENT => {
                if let Some(event) = self.latent_in.push(body) {
                    self.on_blob(blob::KIND_EVENT, &event, now);
                }
            }
            _ => {}
        }
    }

    pub fn join_busy(&self, now: u64) -> bool {
        let res_n = self.files.len();
        if self.scripts_hello_at != 0
            && now.saturating_sub(self.scripts_hello_at) < SCRIPTS_HELLO_WINDOW_MS
        {
            if res_n == 0 {
                return true;
            }
            if self.started_count < res_n || !self.waiting.is_empty() {
                return true;
            }
            if self.last_file_at != 0 && now.saturating_sub(self.last_file_at) < FILE_QUIET_MS {
                return true;
            }
        }
        false
    }

    pub fn join_progress(&self, now: u64) -> JoinProgress {
        let file_count = self.files.values().map(BTreeMap::len).sum();
        JoinProgress {
            busy: self.join_busy(now),
            bytes: self.budget.bytes as u64,
            file_count,
            resource_count: self.files.len(),
            started_count: self.started_count,
            current: self.current.clone(),
            log: self.join_log.iter().cloned().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file_blob(res: &str, path: &str, bytes: &[u8]) -> Vec<u8> {
        blob::file(res, path, bytes)
    }

    fn start_blob(res: &str, scripts: &[&str]) -> Vec<u8> {
        let list: Vec<String> = scripts.iter().map(|s| s.to_string()).collect();
        blob::start(res, &list)
    }

    fn stop_blob(res: &str) -> Vec<u8> {
        blob::stop(res)
    }

    #[test]
    fn guard_checks_resource_names_and_paths_like_script_guard() {
        assert!(valid_resource_name("car"));
        assert!(valid_resource_name("a_b-9"));
        assert!(valid_resource_name(&"a".repeat(64)));
        assert!(!valid_resource_name(&"a".repeat(65)));
        assert!(!valid_resource_name(""));
        assert!(!valid_resource_name("a b"));
        assert!(!valid_resource_name("a/b"));
        assert!(!valid_resource_name("CON"));
        assert!(!valid_resource_name("con.txt"));
        assert!(!valid_resource_name("CON "));
        assert!(!valid_resource_name("NUL"));
        assert!(!valid_resource_name("AUX"));
        assert!(!valid_resource_name("PRN"));
        assert!(!valid_resource_name("CONIN$"));
        assert!(!valid_resource_name("CONOUT$"));
        assert!(!valid_resource_name("COM1"));
        assert!(!valid_resource_name("com9.txt"));
        assert!(!valid_resource_name("LPT0"));
        assert!(!valid_resource_name("COM\u{00b9}"));
        assert!(!valid_resource_name("LPT\u{00b3}.txt"));
        assert!(valid_resource_name("COM"));
        assert!(valid_resource_name("COM10"));
        assert!(valid_resource_name("CONS"));

        assert!(valid_resource_file("car.lua"));
        assert!(valid_resource_file("dir/sub/file.txt"));
        assert!(valid_resource_file("a.b/c"));
        assert!(valid_resource_file("a\u{00e9}.lua"));
        assert!(valid_resource_file(&"a".repeat(260)));
        assert!(!valid_resource_file(&"a".repeat(261)));
        assert!(!valid_resource_file(""));
        assert!(!valid_resource_file("/a"));
        assert!(!valid_resource_file("a/"));
        assert!(!valid_resource_file("a//b"));
        assert!(!valid_resource_file("a/./b"));
        assert!(!valid_resource_file("a/../b"));
        assert!(!valid_resource_file("a./b"));
        assert!(!valid_resource_file("a /b"));
        assert!(!valid_resource_file("CON"));
        assert!(!valid_resource_file("sub/NUL.txt"));
        assert!(!valid_resource_file("C:/x"));
        assert!(!valid_resource_file("a\\b"));
        assert!(!valid_resource_file("a*b"));
        assert!(!valid_resource_file("a?b"));
        assert!(!valid_resource_file("a\"b"));
        assert!(!valid_resource_file("a<b"));
        assert!(!valid_resource_file("a>b"));
        assert!(!valid_resource_file("a|b"));
        assert!(!valid_resource_file("a\u{7f}"));
        assert!(!valid_resource_file("a\u{1f}"));

        assert_eq!(normalized_page_path("\\\\ui\\index.html"), "ui/index.html");
        assert_eq!(normalized_page_path("././a/b"), "a/b");
        assert_eq!(normalized_page_path("/./a"), "a");
        assert_eq!(normalized_page_path("//a"), "a");

        for k in 2..=7u8 {
            assert!(is_script_blob(k));
            assert!(accept_blob(k, true));
            assert!(!accept_blob(k, false));
        }
        for k in [33u8, 35, 61, 62, 63] {
            assert!(is_script_blob(k));
        }
        for k in [0u8, 1, 8, 9, 12, 31, 32, 34, 36, 60, 64] {
            assert!(!is_script_blob(k));
        }
        assert!(file_allowed("car", UI_PAGE_FILE));
        assert!(file_allowed("car", MAPS_FILE));
        assert!(!file_allowed("../car", UI_PAGE_FILE));
        assert!(!file_allowed("car", "../")); 
    }

    #[test]
    fn file_budget_tracks_replacements_drops_and_limits() {
        let mut budget = FileBudget::default();
        assert!(budget.fits(100, 0, true, 0, true, 0));
        assert!(!budget.fits(MAX_FILES_BYTES + 1, 0, true, 0, true, 0));
        budget.kept(100, 0);
        assert_eq!(budget.bytes, 100);
        assert!(budget.fits(30, 100, false, 1, false, 1));
        assert!(!budget.fits(MAX_FILES_BYTES, 50, false, 1, false, 1));
        budget.kept(30, 100);
        assert_eq!(budget.bytes, 30);
        budget.dropped(50);
        assert_eq!(budget.bytes, 0);
        budget.dropped(10);
        assert_eq!(budget.bytes, 0);

        let full = FileBudget { bytes: MAX_FILES_BYTES - 10 };
        assert!(full.fits(10, 0, true, 0, true, 0));
        assert!(!full.fits(11, 0, true, 0, true, 0));
        assert!(full.fits(20, 10, false, 1, false, 1));
        assert!(!full.fits(20, 9, false, 1, false, 1));

        assert!(!budget.fits(1, 0, true, 0, true, MAX_RESOURCES));
        assert!(budget.fits(1, 0, false, 0, false, MAX_RESOURCES));
        assert!(!budget.fits(1, 0, true, MAX_RESOURCE_FILES, false, 1));
        assert!(budget.fits(1, 0, false, MAX_RESOURCE_FILES, false, 1));
    }

    #[test]
    fn files_download_keep_budget_and_join_log_without_duplicates() {
        let mut r = Resources::new();
        r.on_blob(blob::KIND_FILE, &file_blob("car", "a.lua", b"abc"), 100);
        r.on_blob(blob::KIND_FILE, &file_blob("car", "b.lua", b"defg"), 110);
        let p = r.join_progress(110);
        assert_eq!(p.bytes, 7);
        assert_eq!(p.resource_count, 1);
        assert_eq!(p.file_count, 2);
        assert_eq!(p.started_count, 0);
        assert_eq!(p.current, "car/b.lua");
        assert_eq!(p.log, vec!["Downloading car/a.lua", "Downloading car/b.lua"]);
        assert!(p.busy);
        assert_eq!(r.file("car", "a.lua"), Some(&b"abc"[..]));
        assert_eq!(r.file("car", "b.lua"), Some(&b"defg"[..]));

        r.on_blob(blob::KIND_FILE, &file_blob("car", "b.lua", b"xy"), 120);
        let p = r.join_progress(120);
        assert_eq!(p.bytes, 5);
        assert_eq!(p.file_count, 2);
        assert_eq!(p.log, vec!["Downloading car/a.lua", "Downloading car/b.lua"]);
        assert_eq!(r.file("car", "b.lua"), Some(&b"xy"[..]));

        r.on_blob(blob::KIND_FILE, &file_blob("../car", "x.lua", b"no"), 130);
        r.on_blob(blob::KIND_FILE, &file_blob("car", "../x.lua", b"no"), 130);
        r.on_blob(blob::KIND_FILE, &[1, 2, 3], 130);
        let p = r.join_progress(130);
        assert_eq!(p.bytes, 5);
        assert_eq!(p.resource_count, 1);
        assert_eq!(p.current, "car/b.lua");

        r.on_blob(blob::KIND_STOP, &stop_blob("car"), 140);
        let p = r.join_progress(140);
        assert_eq!(p.bytes, 0);
        assert_eq!(p.file_count, 0);
        assert_eq!(p.resource_count, 0);
        assert!(r.files("car").is_none());
    }

    #[test]
    fn join_log_dedupes_consecutive_and_caps_at_fourteen_lines() {
        let mut r = Resources::new();
        r.on_blob(blob::KIND_FILE, &file_blob("car", "same.lua", b"1"), 1);
        r.on_blob(blob::KIND_FILE, &file_blob("car", "same.lua", b"2"), 2);
        assert_eq!(r.join_progress(2).log.len(), 1);
        for i in 0..20 {
            let path = format!("f{i}.lua");
            r.on_blob(blob::KIND_FILE, &file_blob("car", &path, b"x"), 10 + i);
        }
        let p = r.join_progress(30);
        assert_eq!(p.log.len(), JOIN_LOG_LINES);
        assert_eq!(p.log[0], "Downloading car/f6.lua");
        assert_eq!(p.log[13], "Downloading car/f19.lua");
    }

    #[test]
    fn file_ref_asks_file_want_then_start_waits_for_the_last_file() {
        let mut r = Resources::new();
        let sha = [7u8; 32];
        r.on_blob(
            blob::KIND_FILE_REF,
            &blob::file_ref("car", "a.lua", &sha, 10),
            100,
        );
        let out = r.take_outbox();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, blob::KIND_FILE_WANT);
        assert_eq!(out[0].1, blob::file_want("car", "a.lua", &sha));
        assert!(r.take_outbox().is_empty());
        assert_eq!(r.join_progress(100).current, "car/a.lua");

        r.on_blob(blob::KIND_START, &start_blob("car", &["a.lua"]), 110);
        assert_eq!(r.join_progress(110).started_count, 0);
        assert!(r.running().is_empty());
        assert!(r.join_busy(110));

        r.on_blob(blob::KIND_FILE, &file_blob("car", "a.lua", b"0123456789"), 120);
        let p = r.join_progress(120);
        assert_eq!(p.started_count, 1);
        assert_eq!(p.current, "car");
        assert_eq!(p.log, vec![
            "Downloading car/a.lua",
            "Starting car"
        ]);
        assert_eq!(r.scripts("car"), Some(&["a.lua".to_string()][..]));
        assert!(r.join_busy(120));
        assert!(r.join_busy(619));
        assert!(!r.join_busy(620));

        r.on_blob(blob::KIND_START, &start_blob("car", &["b.lua", "c.lua"]), 700);
        let p = r.join_progress(700);
        assert_eq!(p.started_count, 2);
        assert_eq!(r.scripts("car"), Some(&["b.lua".to_string(), "c.lua".to_string()][..]));
        assert_eq!(p.log.last().map(String::as_str), Some("Starting car"));
        assert_eq!(p.log.iter().filter(|l| *l == "Starting car").count(), 1);
    }

    #[test]
    fn stop_removes_started_scripts_waiting_and_files() {
        let mut r = Resources::new();
        r.on_blob(blob::KIND_FILE, &file_blob("car", "a.lua", b"abc"), 10);
        r.on_blob(blob::KIND_START, &start_blob("car", &["a.lua"]), 20);
        assert_eq!(r.join_progress(20).bytes, 3);
        assert_eq!(r.join_progress(20).started_count, 1);
        r.on_blob(blob::KIND_STOP, &stop_blob("car"), 30);
        let p = r.join_progress(30);
        assert_eq!(p.bytes, 0);
        assert_eq!(p.file_count, 0);
        assert_eq!(p.resource_count, 0);
        assert!(r.scripts("car").is_none());
        assert_eq!(p.started_count, 1);

        r.on_blob(blob::KIND_START, &start_blob("car", &["a.lua"]), 40);
        assert_eq!(r.join_progress(40).started_count, 2);
    }

    #[test]
    fn join_busy_follows_the_scripts_hello_window_and_progress_reports_it() {
        let mut r = Resources::new();
        assert!(!r.join_busy(0));
        assert!(!r.join_progress(0).busy);
        r.on_blob(blob::KIND_HELLO_LATENT, &[], 1000);
        assert!(r.latent());
        assert_eq!(r.join_progress(1000).log, vec!["Requesting resources..."]);
        assert!(r.join_busy(1000));
        assert!(r.join_busy(1000 + SCRIPTS_HELLO_WINDOW_MS - 1));
        assert!(!r.join_busy(1000 + SCRIPTS_HELLO_WINDOW_MS));

        r.on_blob(blob::KIND_FILE, &file_blob("car", "a.lua", b"a"), 2000);
        let p = r.join_progress(2000);
        assert_eq!(p.resource_count, 1);
        assert!(p.busy);
        assert!(r.join_busy(2099));
        assert!(r.join_busy(2500));
        assert!(r.join_busy(2501));

        r.on_blob(blob::KIND_START, &start_blob("car", &["a.lua"]), 3000);
        assert!(r.join_busy(3499));
        assert!(!r.join_busy(3500));
        assert!(!r.join_busy(3000 + SCRIPTS_HELLO_WINDOW_MS));

        assert!(!r.join_progress(3500).busy);
        assert!(r.join_progress(3499).busy);
    }

    #[test]
    fn hello_latent_logs_again_and_opens_the_busy_window_for_an_empty_session() {
        let mut r = Resources::new();
        r.on_blob(blob::KIND_FILE, &file_blob("car", "a.lua", b"a"), 10);
        r.on_blob(blob::KIND_START, &start_blob("car", &["a.lua"]), 20);
        assert!(!r.join_busy(5000));
        r.on_blob(blob::KIND_HELLO_LATENT, &[], 200_000);
        assert!(!r.join_busy(200_000));
        assert_eq!(
            r.join_progress(200_000).log.last().map(String::as_str),
            Some("Requesting resources...")
        );

        let mut fresh = Resources::new();
        fresh.on_blob(blob::KIND_HELLO_LATENT, &[], 200_000);
        assert!(fresh.join_busy(200_000));
        assert!(fresh.join_busy(200_000 + SCRIPTS_HELLO_WINDOW_MS - 1));
        assert!(!fresh.join_busy(200_000 + SCRIPTS_HELLO_WINDOW_MS));
    }

    #[test]
    fn waiting_on_an_unstarted_file_keeps_join_busy_and_malformed_blobs_do_nothing() {
        let mut r = Resources::new();
        r.on_blob(blob::KIND_FILE, &file_blob("car", "a.lua", b"a"), 10);
        r.on_blob(blob::KIND_START, &start_blob("car", &["a.lua"]), 20);
        assert!(!r.join_busy(1000));

        let sha = [1u8; 32];
        r.on_blob(blob::KIND_FILE_REF, &blob::file_ref("car", "b.lua", &sha, 4), 1000);
        assert!(r.join_busy(5000));
        r.take_outbox();
        r.on_blob(blob::KIND_FILE, &file_blob("car", "b.lua", b"bbbb"), 1001);
        assert!(!r.join_busy(1001 + FILE_QUIET_MS));
        assert_eq!(r.join_progress(1001).bytes, 5);

        let before = r.join_progress(2000);
        r.on_blob(blob::KIND_START, &[1], 2000);
        r.on_blob(blob::KIND_STOP, b"bad name", 2000);
        r.on_blob(blob::KIND_STOP, &[0xff], 2000);
        r.on_blob(blob::KIND_START, &start_blob("bad name", &["a.lua"]), 2000);
        r.on_blob(blob::KIND_STOP, &stop_blob("bad name"), 2000);
        r.on_blob(blob::KIND_FILE_REF, &[0, 1], 2000);
        r.on_blob(blob::KIND_EVENT, &blob::event("x", &[]), 2000);
        let after = r.join_progress(2000);
        assert_eq!(before, after);
        assert_eq!(r.file("car", "a.lua"), Some(&b"a"[..]));
        assert_eq!(r.scripts("car"), Some(&["a.lua".to_string()][..]));
    }

    #[test]
    fn stop_clears_waiting_for_a_resource_and_drops_the_pending_start() {
        let mut r = Resources::new();
        let sha = [3u8; 32];
        r.on_blob(blob::KIND_FILE_REF, &blob::file_ref("car", "a.lua", &sha, 1), 10);
        r.on_blob(blob::KIND_START, &start_blob("car", &["a.lua"]), 20);
        r.on_blob(blob::KIND_STOP, &stop_blob("car"), 30);
        r.take_outbox();
        r.on_blob(blob::KIND_FILE, &file_blob("car", "a.lua", b"z"), 40);
        assert_eq!(r.join_progress(40).started_count, 0);
        assert!(r.running().is_empty());
        assert_eq!(r.join_progress(40).bytes, 1);
    }

    #[test]
    fn reset_clears_files_budget_log_and_started_scripts() {
        let mut r = Resources::new();
        r.on_blob(blob::KIND_HELLO_LATENT, &[], 10);
        r.on_blob(blob::KIND_FILE, &file_blob("car", "a.lua", b"abc"), 20);
        r.on_blob(blob::KIND_START, &start_blob("car", &["a.lua"]), 30);
        let sha = [2u8; 32];
        r.on_blob(blob::KIND_FILE_REF, &blob::file_ref("other", "b.lua", &sha, 1), 40);
        r.reset();
        let p = r.join_progress(50);
        assert_eq!(p, JoinProgress::default());
        assert!(!r.latent());
        assert!(r.take_outbox().is_empty());
        assert!(r.running().is_empty());
        assert!(r.files("car").is_none());
    }

    #[test]
    fn resource_limits_reject_new_resources_after_two_hundred_fifty_six() {
        let mut r = Resources::new();
        for i in 0..MAX_RESOURCES {
            let res = format!("r{i}");
            r.on_blob(blob::KIND_FILE, &file_blob(&res, "f", b""), 10);
        }
        assert_eq!(r.join_progress(10).resource_count, MAX_RESOURCES);
        r.on_blob(blob::KIND_FILE, &file_blob("overflow", "f", b""), 11);
        assert_eq!(r.join_progress(11).resource_count, MAX_RESOURCES);
        assert!(r.files("overflow").is_none());
        r.on_blob(blob::KIND_FILE, &file_blob("r0", "g", b"x"), 12);
        assert_eq!(r.join_progress(12).file_count, MAX_RESOURCES + 1);
        assert_eq!(r.file("r0", "g"), Some(&b"x"[..]));
    }
}
