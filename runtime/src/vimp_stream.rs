use crate::stream_index::{
    is_ignored_stream_file, parse_stream_relative_path, StreamEventKind, StreamIndex,
    StreamRouter, StreamSyncSummary,
};
use std::path::Path;

pub const K_STATE_IDLE: i32 = 0;
pub const K_STATE_WAITING: i32 = 1;
pub const K_STATE_HOOKED: i32 = 2;
pub const K_STATE_OFF: i32 = -1;
pub const K_BOUND_LOG_LIMIT: u32 = 20;
pub const K_LAST_CAP: usize = 511;
pub const K_NAME_LIST_LIMIT: usize = 300;
pub const K_WATCH_GAME_IMAGE_GRACE_MS: u64 = 30_000;
pub const K_WATCH_LIMIT_MS: u64 = 600_000;
pub const K_WATCH_SLEEP_MS: u64 = 1;
pub const K_SYNC_FRAME_PERIOD: u64 = 60;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamHookInstallResult {
    Installed = 0,
    AlreadyInstalled = 1,
    GameImageNotFound = 2,
    RawStreamerNotReady = 3,
    PrologueMismatch = 4,
    TrampolineAllocFailed = 5,
    ProtectFailed = 6,
    UnsupportedPlatform = 7,
    PatchBusy = 8,
}

impl StreamHookInstallResult {
    pub fn name(self) -> &'static str {
        stream_hook_result_name(self)
    }
}

pub fn stream_hook_result_name(result: StreamHookInstallResult) -> &'static str {
    match result {
        StreamHookInstallResult::Installed => "installed",
        StreamHookInstallResult::AlreadyInstalled => "already_installed",
        StreamHookInstallResult::GameImageNotFound => "game_image_not_found",
        StreamHookInstallResult::RawStreamerNotReady => "raw_streamer_not_ready",
        StreamHookInstallResult::PrologueMismatch => "prologue_mismatch",
        StreamHookInstallResult::TrampolineAllocFailed => "trampoline_alloc_failed",
        StreamHookInstallResult::ProtectFailed => "protect_failed",
        StreamHookInstallResult::UnsupportedPlatform => "unsupported_platform",
        StreamHookInstallResult::PatchBusy => "patch_busy",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveFile {
    pub full_path: String,
    pub file_name: String,
    pub regular: bool,
    pub size: u64,
}

pub trait Host: crate::stream_index::Host {
    fn env(&mut self, name: &str) -> String;
    fn now_ms(&mut self) -> u64;
    fn sleep_ms(&mut self, ms: u64);
    fn spawn_watcher(&mut self);
    fn local_time(&mut self) -> (u16, u16, u16, u16);
    fn append_log(&mut self, path: &str, record: &str);
    fn install_stream_hook(&mut self) -> (StreamHookInstallResult, String);
    fn live_files(&mut self, root: &str) -> Result<Vec<LiveFile>, ()>;
    fn files_same(&mut self, a: &str, b: &str) -> bool;
}

struct StreamLog {
    path: String,
    last: Vec<u8>,
    bound_logged: u32,
}

impl StreamLog {
    fn new() -> Self {
        StreamLog {
            path: String::new(),
            last: Vec::new(),
            bound_logged: 0,
        }
    }

    fn log_line<H: Host + ?Sized>(&mut self, host: &mut H, line: &str) {
        let end = line.find('\0').unwrap_or(line.len());
        let text = &line[..end];
        let bytes = text.as_bytes();
        self.last.clear();
        self.last.extend_from_slice(&bytes[..bytes.len().min(K_LAST_CAP)]);
        if self.path.is_empty() {
            return;
        }
        let (hour, minute, second, millis) = host.local_time();
        let record = format!(
            "{:02}:{:02}:{:02}.{:03} {}\n",
            hour, minute, second, millis, text
        );
        host.append_log(&self.path, &record);
    }

    fn on_event<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        kind: StreamEventKind,
        name: &str,
        detail: &str,
    ) {
        if kind == StreamEventKind::Bound {
            let old = self.bound_logged;
            self.bound_logged = old.wrapping_add(1);
            if old >= K_BOUND_LOG_LIMIT {
                return;
            }
        }
        let mut line = format!("stream: {} {}", kind.name(), name);
        if !detail.is_empty() {
            line.push_str(": ");
            line.push_str(detail);
        }
        self.log_line(host, &line);
    }
}

struct EventHost<'a, H: Host + ?Sized> {
    inner: &'a mut H,
    log: &'a mut StreamLog,
}

impl<H: Host + ?Sized> crate::stream_index::Host for EventHost<'_, H> {
    fn weakly_canonical(&mut self, path: &str) -> Option<String> {
        self.inner.weakly_canonical(path)
    }

    fn exists(&mut self, path: &str) -> bool {
        self.inner.exists(path)
    }

    fn is_directory(&mut self, path: &str) -> bool {
        self.inner.is_directory(path)
    }

    fn walk_files(&mut self, root: &str) -> Vec<crate::stream_index::WalkEntry> {
        self.inner.walk_files(root)
    }

    fn emit_event(&mut self, kind: StreamEventKind, path: &str, detail: &str) {
        self.log.on_event(&mut *self.inner, kind, path, detail);
    }

    fn bind_raw_file(
        &mut self,
        local_utf8_path: &str,
    ) -> (u16, crate::stream_index::StreamAssetMeta) {
        self.inner.bind_raw_file(local_utf8_path)
    }

    fn query_collection_asset(
        &mut self,
        handle: u32,
    ) -> Option<crate::stream_index::StreamAssetMeta> {
        self.inner.query_collection_asset(handle)
    }

    fn call_register_streaming_file(&mut self, handle: u32, out_str_index: &mut u32) -> bool {
        self.inner.call_register_streaming_file(handle, out_str_index)
    }

    fn find_existing_slot(
        &mut self,
        file_type_id: u32,
        hash32: u32,
        hash64: u64,
        out_local_idx: &mut u32,
        out_str_index: &mut u32,
    ) -> bool {
        self.inner.find_existing_slot(
            file_type_id,
            hash32,
            hash64,
            out_local_idx,
            out_str_index,
        )
    }

    fn is_loaded(&mut self, str_index: u32) -> bool {
        self.inner.is_loaded(str_index)
    }

    fn replace_object_handle(&mut self, str_index: u32, raw_handle: u32, is_resource: bool) {
        self.inner
            .replace_object_handle(str_index, raw_handle, is_resource)
    }
}

pub struct VimpStream {
    log: StreamLog,
    state: i32,
    frames: u64,
    last_kept: usize,
    index: StreamIndex,
    router: StreamRouter,
}

impl Default for VimpStream {
    fn default() -> Self {
        Self::new()
    }
}

impl VimpStream {
    pub fn new() -> Self {
        VimpStream {
            log: StreamLog::new(),
            state: K_STATE_IDLE,
            frames: 0,
            last_kept: 0,
            index: StreamIndex::new(),
            router: StreamRouter::new(),
        }
    }

    pub fn state(&self) -> i32 {
        self.state
    }

    pub fn frames(&self) -> u64 {
        self.frames
    }

    pub fn log_path(&self) -> &str {
        &self.log.path
    }

    pub fn status_bytes(&self) -> &[u8] {
        &self.log.last
    }

    pub fn status_lossy(&self) -> String {
        String::from_utf8_lossy(&self.log.last).into_owned()
    }

    pub fn on_event<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        kind: StreamEventKind,
        name: &str,
        detail: &str,
    ) {
        self.log.on_event(host, kind, name, detail);
    }

    pub fn on_process_attach<H: Host + ?Sized>(&mut self, host: &mut H) {
        self.start(host);
    }

    pub fn start<H: Host + ?Sized>(&mut self, host: &mut H) {
        let dir = host.env("VIMP_STREAM_DIR");
        if dir.is_empty() {
            return;
        }
        self.log.path = log_path_for(&dir);
        if !host.is_directory(&dir) {
            self.log
                .log_line(host, "stream: VIMP_STREAM_DIR is not a folder");
            return;
        }
        self.index = StreamIndex::new();
        self.router = StreamRouter::new();
        let stats = self.index.scan(host, &dir);
        let mut line = format!(
            "stream: {} files ({} KB) in {}",
            stats.file_count,
            stats.total_bytes / 1024,
            dir
        );
        if stats.skipped_long_paths != 0 {
            line.push_str(&format!(
                ", {} with too long a path left out",
                stats.skipped_long_paths
            ));
        }
        if stats.skipped_symlinks != 0 {
            line.push_str(&format!(", {} links left out", stats.skipped_symlinks));
        }
        self.log.log_line(host, &line);
        if stats.file_count == 0 {
            return;
        }
        self.router.register_addons_at_next_mount();
        self.state = K_STATE_WAITING;
        host.spawn_watcher();
    }

    pub fn watch<H: Host + ?Sized>(&mut self, host: &mut H) {
        let t0 = host.now_ms();
        while self.state == K_STATE_WAITING {
            let (result, detail) = host.install_stream_hook();
            if result == StreamHookInstallResult::Installed
                || result == StreamHookInstallResult::AlreadyInstalled
            {
                let ms = host.now_ms().saturating_sub(t0);
                let line = format!("stream: hooked {} ms after load: {}", ms, detail);
                self.log.log_line(host, &line);
                self.state = K_STATE_HOOKED;
                return;
            }
            match result {
                StreamHookInstallResult::PrologueMismatch
                | StreamHookInstallResult::TrampolineAllocFailed
                | StreamHookInstallResult::ProtectFailed
                | StreamHookInstallResult::UnsupportedPlatform
                | StreamHookInstallResult::GameImageNotFound => {
                    if result != StreamHookInstallResult::GameImageNotFound
                        || host.now_ms().saturating_sub(t0) > K_WATCH_GAME_IMAGE_GRACE_MS
                    {
                        let line = format!(
                            "stream: off ({}): {}; the server's own models will be missing",
                            stream_hook_result_name(result),
                            detail
                        );
                        self.log.log_line(host, &line);
                        self.state = K_STATE_OFF;
                        return;
                    }
                }
                _ => {}
            }
            if host.now_ms().saturating_sub(t0) > K_WATCH_LIMIT_MS {
                self.log.log_line(
                    host,
                    "stream: the game's streamer never came up in 10 minutes: off",
                );
                self.state = K_STATE_OFF;
                return;
            }
            host.sleep_ms(K_WATCH_SLEEP_MS);
        }
    }

    pub fn sync<H: Host + ?Sized>(&mut self, host: &mut H) -> i32 {
        let state = self.state;
        if state != K_STATE_HOOKED {
            return state;
        }
        self.frames = self.frames.wrapping_add(1);
        let frame = self.frames;
        if frame == 1 || frame % K_SYNC_FRAME_PERIOD == 0 {
            let counts = self.index.state_counts();
            if counts.pending > 0 || counts.bound_to_raw > 0 {
                let summary = self.sync_pending_on_main_thread(host);
                let kept_changed = summary.skipped_loaded != self.last_kept;
                self.last_kept = summary.skipped_loaded;
                if summary.bound_now != 0
                    || summary.addons_registered != 0
                    || summary.late_replacements != 0
                    || kept_changed
                    || summary.failures != 0
                {
                    let line = format!(
                        "stream: sync: {} bound, {} added, {} replaced late, {} already loaded (kept the game's), {} failed",
                        summary.bound_now,
                        summary.addons_registered,
                        summary.late_replacements,
                        summary.skipped_loaded,
                        summary.failures
                    );
                    self.log.log_line(host, &line);
                }
            }
        }
        K_STATE_HOOKED
    }

    fn sync_pending_on_main_thread<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
    ) -> StreamSyncSummary {
        let VimpStream {
            log, index, router, ..
        } = self;
        let mut adapter = EventHost { inner: host, log };
        router.sync_pending(index, &mut adapter, false)
    }

    pub fn add<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        dir: Option<&str>,
        mut out: Option<&mut [u8]>,
    ) -> i32 {
        if let Some(buf) = out.as_deref_mut() {
            if !buf.is_empty() {
                buf[0] = 0;
            }
        }
        if self.state != K_STATE_HOOKED {
            return -1;
        }
        let Some(root) = dir else {
            return -1;
        };
        if !host.is_directory(root) {
            return -1;
        }
        let live = match host.live_files(root) {
            Ok(files) => files,
            Err(()) => {
                self.log
                    .log_line(host, "stream: live change: could not read the new files");
                return -1;
            }
        };
        let (have, _generation) = self.index.snapshot_entries();
        let mut added = 0i32;
        let mut changed = 0i32;
        let mut removed = 0i32;
        let mut added_names = String::new();
        let mut rejoin_names = String::new();
        let mut seen: Vec<String> = Vec::new();
        for entry in live {
            if !entry.regular {
                continue;
            }
            let mut stem = String::new();
            let mut ext = String::new();
            if !parse_stream_relative_path(&entry.file_name, &mut stem, &mut ext)
                || is_ignored_stream_file(&stem, &ext)
            {
                continue;
            }
            let name = format!("{}.{}", stem, ext);
            seen.push(name.clone());
            let mut old_path: Option<&str> = None;
            for existing in &have {
                if existing.stem == stem && existing.ext == ext {
                    old_path = Some(existing.local_utf8_path.as_str());
                }
            }
            if let Some(old_path) = old_path {
                if !host.files_same(old_path, &entry.full_path) {
                    changed += 1;
                    add_to(&mut rejoin_names, &name);
                }
                continue;
            }
            if self
                .index
                .add_entry(entry.full_path.clone(), &stem, &ext, entry.size)
                .is_some()
            {
                added += 1;
                add_to(&mut added_names, &name);
            }
        }
        for existing in &have {
            let name = format!("{}.{}", existing.stem, existing.ext);
            let still = seen.iter().any(|seen_name| seen_name == &name);
            if !still {
                removed += 1;
                add_to(&mut rejoin_names, &name);
            }
        }
        let mut line = format!(
            "stream: live change from {}: {} new ({}), {} changed and {} gone wait for the next join",
            root, added, added_names, changed, removed
        );
        if !rejoin_names.is_empty() {
            line.push_str(&format!(" ({})", rejoin_names));
        }
        self.log.log_line(host, &line);
        if let Some(buf) = out.as_deref_mut() {
            if !buf.is_empty() {
                let text = format!(
                    "{}\t{}\t{}\t{}\t{}",
                    added, changed, removed, added_names, rejoin_names
                );
                let bytes = text.as_bytes();
                let n = bytes.len().min(buf.len() - 1);
                buf[..n].copy_from_slice(&bytes[..n]);
                buf[n] = 0;
            }
        }
        added
    }
}

fn log_path_for(root: &str) -> String {
    let mut path = Path::new(root);
    for _ in 0..3 {
        path = match path.parent() {
            Some(parent) => parent,
            None => {
                if path.has_root() {
                    path
                } else {
                    Path::new("")
                }
            }
        };
    }
    path.join("vimp_stream.log")
        .to_string_lossy()
        .into_owned()
}

fn add_to(list: &mut String, name: &str) {
    if list.len() > K_NAME_LIST_LIMIT {
        return;
    }
    if !list.is_empty() {
        list.push_str(", ");
    }
    list.push_str(name);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream_index::{
        StreamAssetMeta, StreamEntryState, WalkEntry, K_INVALID_LOCAL_SLOT,
        K_INVALID_RAW_ENTRY_INDEX, K_INVALID_STR_INDEX,
    };
    use std::collections::{BTreeMap, BTreeSet, VecDeque};

    #[derive(Clone)]
    struct InstallStep {
        result: StreamHookInstallResult,
        detail: String,
        jump: u64,
    }

    struct Mock {
        env: BTreeMap<String, String>,
        canon: BTreeMap<String, String>,
        canon_fail: BTreeSet<String>,
        exists_set: BTreeSet<String>,
        dirs: BTreeSet<String>,
        is_dir_calls: Vec<String>,
        walk: BTreeMap<String, Vec<WalkEntry>>,
        walk_calls: Vec<String>,
        binds: BTreeMap<String, (u16, StreamAssetMeta)>,
        bind_calls: Vec<String>,
        collection: BTreeMap<u32, StreamAssetMeta>,
        register_fail: BTreeSet<u32>,
        register_str: BTreeMap<u32, u32>,
        register_calls: Vec<(u32, u32)>,
        slots: BTreeMap<(u32, u32, u64), (bool, u32, u32)>,
        slot_calls: Vec<(u32, u32, u64)>,
        loaded: BTreeSet<u32>,
        loaded_calls: Vec<u32>,
        replace_calls: Vec<(u32, u32, bool)>,
        now: u64,
        now_calls: usize,
        sleep_calls: Vec<u64>,
        spawn_calls: usize,
        time: (u16, u16, u16, u16),
        log_writes: Vec<(String, String)>,
        installs: VecDeque<InstallStep>,
        install_default: Option<InstallStep>,
        install_calls: usize,
        live: BTreeMap<String, Result<Vec<LiveFile>, ()>>,
        live_calls: Vec<String>,
        contents: BTreeMap<String, String>,
        same_calls: Vec<(String, String)>,
    }

    fn meta(file_type_id: u32, hash32: u32, hash64: u64, is_resource: bool) -> StreamAssetMeta {
        StreamAssetMeta {
            file_type_id,
            hash32,
            hash64,
            is_resource,
        }
    }

    fn walk_file(full_path: &str, rel: &str, size: Option<u64>) -> WalkEntry {
        WalkEntry {
            full_path: full_path.to_string(),
            rel_path: Some(rel.to_string()),
            symlink: false,
            regular: true,
            file_size: size,
        }
    }

    fn live_file(root: &str, name: &str, size: u64) -> LiveFile {
        LiveFile {
            full_path: format!("{}\\{}", root, name),
            file_name: name.to_string(),
            regular: true,
            size,
        }
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                env: BTreeMap::new(),
                canon: BTreeMap::new(),
                canon_fail: BTreeSet::new(),
                exists_set: BTreeSet::new(),
                dirs: BTreeSet::new(),
                is_dir_calls: Vec::new(),
                walk: BTreeMap::new(),
                walk_calls: Vec::new(),
                binds: BTreeMap::new(),
                bind_calls: Vec::new(),
                collection: BTreeMap::new(),
                register_fail: BTreeSet::new(),
                register_str: BTreeMap::new(),
                register_calls: Vec::new(),
                slots: BTreeMap::new(),
                slot_calls: Vec::new(),
                loaded: BTreeSet::new(),
                loaded_calls: Vec::new(),
                replace_calls: Vec::new(),
                now: 0,
                now_calls: 0,
                sleep_calls: Vec::new(),
                spawn_calls: 0,
                time: (0, 0, 0, 0),
                log_writes: Vec::new(),
                installs: VecDeque::new(),
                install_default: None,
                install_calls: 0,
                live: BTreeMap::new(),
                live_calls: Vec::new(),
                contents: BTreeMap::new(),
                same_calls: Vec::new(),
            }
        }

        fn add_dir(&mut self, root: &str) {
            self.dirs.insert(root.to_string());
        }

        fn add_walk(&mut self, root: &str, entry: WalkEntry) {
            self.walk.entry(root.to_string()).or_default().push(entry);
        }

        fn push_install(&mut self, result: StreamHookInstallResult, detail: &str, jump: u64) {
            self.installs.push_back(InstallStep {
                result,
                detail: detail.to_string(),
                jump,
            });
        }
    }

    impl Host for Mock {
        fn env(&mut self, name: &str) -> String {
            self.env.get(name).cloned().unwrap_or_default()
        }

        fn now_ms(&mut self) -> u64 {
            self.now_calls += 1;
            self.now
        }

        fn sleep_ms(&mut self, ms: u64) {
            self.sleep_calls.push(ms);
            self.now = self.now.saturating_add(ms);
        }

        fn spawn_watcher(&mut self) {
            self.spawn_calls += 1;
        }

        fn local_time(&mut self) -> (u16, u16, u16, u16) {
            self.time
        }

        fn append_log(&mut self, path: &str, record: &str) {
            self.log_writes.push((path.to_string(), record.to_string()));
        }

        fn install_stream_hook(&mut self) -> (StreamHookInstallResult, String) {
            self.install_calls += 1;
            let step = self
                .installs
                .pop_front()
                .or_else(|| self.install_default.clone())
                .unwrap_or(InstallStep {
                    result: StreamHookInstallResult::RawStreamerNotReady,
                    detail: String::new(),
                    jump: 0,
                });
            self.now = self.now.saturating_add(step.jump);
            (step.result, step.detail)
        }

        fn live_files(&mut self, root: &str) -> Result<Vec<LiveFile>, ()> {
            self.live_calls.push(root.to_string());
            match self.live.get(root) {
                Some(Ok(files)) => Ok(files.clone()),
                Some(Err(())) => Err(()),
                None => Ok(Vec::new()),
            }
        }

        fn files_same(&mut self, a: &str, b: &str) -> bool {
            self.same_calls.push((a.to_string(), b.to_string()));
            match (self.contents.get(a), self.contents.get(b)) {
                (Some(x), Some(y)) => x == y,
                _ => false,
            }
        }
    }

    impl crate::stream_index::Host for Mock {
        fn weakly_canonical(&mut self, path: &str) -> Option<String> {
            if self.canon_fail.contains(path) {
                None
            } else {
                Some(self.canon.get(path).cloned().unwrap_or_else(|| path.to_string()))
            }
        }

        fn exists(&mut self, path: &str) -> bool {
            self.exists_set.contains(path) || self.dirs.contains(path)
        }

        fn is_directory(&mut self, path: &str) -> bool {
            self.is_dir_calls.push(path.to_string());
            self.dirs.contains(path)
        }

        fn walk_files(&mut self, root: &str) -> Vec<WalkEntry> {
            self.walk_calls.push(root.to_string());
            self.walk.get(root).cloned().unwrap_or_default()
        }

        fn emit_event(&mut self, _kind: StreamEventKind, _path: &str, _detail: &str) {}

        fn bind_raw_file(&mut self, local_utf8_path: &str) -> (u16, StreamAssetMeta) {
            self.bind_calls.push(local_utf8_path.to_string());
            self.binds
                .get(local_utf8_path)
                .cloned()
                .unwrap_or((K_INVALID_RAW_ENTRY_INDEX, StreamAssetMeta::default()))
        }

        fn query_collection_asset(&mut self, handle: u32) -> Option<StreamAssetMeta> {
            self.collection.get(&handle).copied()
        }

        fn call_register_streaming_file(&mut self, handle: u32, out_str_index: &mut u32) -> bool {
            self.register_calls.push((handle, *out_str_index));
            if self.register_fail.contains(&handle) {
                return false;
            }
            *out_str_index = self
                .register_str
                .get(&handle)
                .copied()
                .unwrap_or_else(|| 0x1000u32.wrapping_add(handle));
            true
        }

        fn find_existing_slot(
            &mut self,
            file_type_id: u32,
            hash32: u32,
            hash64: u64,
            out_local_idx: &mut u32,
            out_str_index: &mut u32,
        ) -> bool {
            self.slot_calls.push((file_type_id, hash32, hash64));
            match self.slots.get(&(file_type_id, hash32, hash64)) {
                Some(&(found, local, str_index)) => {
                    *out_local_idx = local;
                    *out_str_index = str_index;
                    found
                }
                None => false,
            }
        }

        fn is_loaded(&mut self, str_index: u32) -> bool {
            self.loaded_calls.push(str_index);
            self.loaded.contains(&str_index)
        }

        fn replace_object_handle(&mut self, str_index: u32, raw_handle: u32, is_resource: bool) {
            self.replace_calls
                .push((str_index, raw_handle, is_resource));
        }
    }

    #[test]
    fn constants_result_names_and_enum_values_match_header() {
        assert_eq!(K_STATE_IDLE, 0);
        assert_eq!(K_STATE_WAITING, 1);
        assert_eq!(K_STATE_HOOKED, 2);
        assert_eq!(K_STATE_OFF, -1);
        assert_eq!(K_BOUND_LOG_LIMIT, 20);
        assert_eq!(K_LAST_CAP, 511);
        assert_eq!(K_NAME_LIST_LIMIT, 300);
        assert_eq!(K_WATCH_GAME_IMAGE_GRACE_MS, 30_000);
        assert_eq!(K_WATCH_LIMIT_MS, 600_000);
        assert_eq!(K_WATCH_SLEEP_MS, 1);
        assert_eq!(K_SYNC_FRAME_PERIOD, 60);
        let table = [
            (StreamHookInstallResult::Installed, 0, "installed"),
            (
                StreamHookInstallResult::AlreadyInstalled,
                1,
                "already_installed",
            ),
            (
                StreamHookInstallResult::GameImageNotFound,
                2,
                "game_image_not_found",
            ),
            (
                StreamHookInstallResult::RawStreamerNotReady,
                3,
                "raw_streamer_not_ready",
            ),
            (
                StreamHookInstallResult::PrologueMismatch,
                4,
                "prologue_mismatch",
            ),
            (
                StreamHookInstallResult::TrampolineAllocFailed,
                5,
                "trampoline_alloc_failed",
            ),
            (
                StreamHookInstallResult::ProtectFailed,
                6,
                "protect_failed",
            ),
            (
                StreamHookInstallResult::UnsupportedPlatform,
                7,
                "unsupported_platform",
            ),
            (StreamHookInstallResult::PatchBusy, 8, "patch_busy"),
        ];
        for (value, discriminant, name) in table {
            assert_eq!(value as u8, discriminant);
            assert_eq!(value.name(), name);
            assert_eq!(stream_hook_result_name(value), name);
        }
    }

    #[test]
    fn log_line_updates_last_truncates_and_writes_timestamped_records() {
        let mut m = Mock::new();
        m.time = (23, 59, 58, 7);
        let mut vs = VimpStream::new();
        vs.log.log_line(&mut m, "hello");
        assert_eq!(vs.status_bytes(), b"hello");
        assert_eq!(vs.status_lossy(), "hello");
        assert!(m.log_writes.is_empty());
        assert_eq!(vs.log_path(), "");

        let path = r"C:\cache\stream\vimp_stream.log";
        vs.log.path = path.to_string();
        vs.log.log_line(&mut m, "short");
        assert_eq!(
            m.log_writes,
            vec![(path.to_string(), "23:59:58.007 short\n".to_string())]
        );
        m.time = (1, 2, 3, 4);
        let long = "x".repeat(600);
        vs.log.log_line(&mut m, &long);
        assert_eq!(vs.status_bytes().len(), K_LAST_CAP);
        assert_eq!(vs.status_bytes(), &long.as_bytes()[..K_LAST_CAP]);
        assert_eq!(
            m.log_writes[1],
            (
                path.to_string(),
                format!("01:02:03.004 {}\n", long),
            )
        );

        let multi = "é".repeat(300);
        vs.log.log_line(&mut m, &multi);
        assert_eq!(vs.status_bytes().len(), K_LAST_CAP);
        assert_eq!(vs.status_bytes(), &multi.as_bytes()[..K_LAST_CAP]);
        assert_eq!(
            vs.status_lossy(),
            String::from_utf8_lossy(&multi.as_bytes()[..K_LAST_CAP])
        );

        vs.log.log_line(&mut m, "ab\0cd");
        assert_eq!(vs.status_bytes(), b"ab");
        assert_eq!(
            m.log_writes[3],
            (path.to_string(), "01:02:03.004 ab\n".to_string())
        );
        vs.log.log_line(&mut m, "");
        assert_eq!(vs.status_bytes(), b"");
        assert_eq!(m.log_writes[4].1, "01:02:03.004 \n");
    }

    #[test]
    fn on_event_formats_names_and_caps_bound_at_twenty() {
        let mut m = Mock::new();
        m.time = (1, 2, 3, 4);
        let mut vs = VimpStream::new();
        let path = r"C:\cache\stream\vimp_stream.log";
        vs.log.path = path.to_string();
        vs.on_event(
            &mut m,
            StreamEventKind::Bound,
            r"C:\s\a.zdr",
            "bound to RawStreamer collection 0",
        );
        assert_eq!(
            m.log_writes[0].1,
            "01:02:03.004 stream: bound C:\\s\\a.zdr: bound to RawStreamer collection 0\n"
        );
        assert_eq!(
            vs.status_bytes(),
            b"stream: bound C:\\s\\a.zdr: bound to RawStreamer collection 0"
        );
        for i in 1..25 {
            vs.on_event(
                &mut m,
                StreamEventKind::Bound,
                &format!("p{}", i),
                "",
            );
        }
        assert_eq!(m.log_writes.len(), 20);
        assert_eq!(vs.log.bound_logged, 25);
        let last = m.log_writes[19].clone();
        assert_eq!(
            last.1,
            "01:02:03.004 stream: bound p19\n"
        );
        vs.on_event(&mut m, StreamEventKind::Bound, "dropped", "ignored");
        assert_eq!(m.log_writes.len(), 20);
        assert_eq!(m.log_writes[19], last);
        assert_eq!(vs.log.bound_logged, 26);
        assert_eq!(vs.status_bytes(), b"stream: bound p19");

        vs.on_event(
            &mut m,
            StreamEventKind::BindFailed,
            r"C:\s\b.zdr",
            "RawStreamer::GetEntryIndex failed",
        );
        assert_eq!(
            m.log_writes[20].1,
            "01:02:03.004 stream: bind_failed C:\\s\\b.zdr: RawStreamer::GetEntryIndex failed\n"
        );
        let kinds = [
            StreamEventKind::InterceptedAtMount,
            StreamEventKind::RegisteredAddon,
            StreamEventKind::ReplacedLate,
            StreamEventKind::SkippedLoaded,
            StreamEventKind::SyncError,
        ];
        for kind in kinds {
            for _ in 0..22 {
                vs.on_event(&mut m, kind, "n", "d");
            }
            assert_eq!(
                m.log_writes.last().unwrap().1,
                format!("01:02:03.004 stream: {} n: d\n", kind.name())
            );
        }
        assert_eq!(m.log_writes.len(), 21 + 5 * 22);
        vs.on_event(&mut m, StreamEventKind::BindFailed, "", "");
        assert_eq!(
            m.log_writes.last().unwrap().1,
            "01:02:03.004 stream: bind_failed \n"
        );
    }

    #[test]
    fn log_path_for_three_parents() {
        assert_eq!(
            log_path_for(r"C:\cache\stream\servers\srv\rev"),
            r"C:\cache\stream\vimp_stream.log"
        );
        assert_eq!(log_path_for(r"C:\a\b\c"), r"C:\vimp_stream.log");
        assert_eq!(log_path_for(r"C:\a\b"), r"C:\vimp_stream.log");
        assert_eq!(log_path_for(r"C:\"), r"C:\vimp_stream.log");
        assert_eq!(log_path_for("a/b/c"), "vimp_stream.log");
        assert_eq!(log_path_for("a/b"), "vimp_stream.log");
        assert_eq!(log_path_for("a"), "vimp_stream.log");
        assert_eq!(log_path_for(""), "vimp_stream.log");
    }

    #[test]
    fn start_empty_env_not_a_folder_and_zero_files() {
        let mut m = Mock::new();
        m.time = (9, 5, 7, 42);
        let mut vs = VimpStream::new();
        vs.start(&mut m);
        assert_eq!(vs.state(), K_STATE_IDLE);
        assert_eq!(vs.log_path(), "");
        assert!(m.log_writes.is_empty());
        assert!(m.is_dir_calls.is_empty());
        assert_eq!(m.spawn_calls, 0);
        assert!(m.walk_calls.is_empty());

        let root = r"C:\cache\stream\servers\srv\rev";
        let log_path = r"C:\cache\stream\vimp_stream.log";
        m.env.insert("VIMP_STREAM_DIR".to_string(), root.to_string());
        vs.start(&mut m);
        assert_eq!(vs.state(), K_STATE_IDLE);
        assert_eq!(vs.log_path(), log_path);
        assert_eq!(m.is_dir_calls, vec![root.to_string()]);
        assert_eq!(
            m.log_writes,
            vec![(
                log_path.to_string(),
                "09:05:07.042 stream: VIMP_STREAM_DIR is not a folder\n".to_string()
            )]
        );
        assert_eq!(m.spawn_calls, 0);
        assert!(m.walk_calls.is_empty());

        let mut m2 = Mock::new();
        let empty_root = r"C:\cache\stream\servers\srv\empty";
        m2.add_dir(empty_root);
        m2.env
            .insert("VIMP_STREAM_DIR".to_string(), empty_root.to_string());
        let mut vs2 = VimpStream::new();
        vs2.start(&mut m2);
        assert_eq!(vs2.state(), K_STATE_IDLE);
        assert_eq!(m2.spawn_calls, 0);
        assert_eq!(m2.walk_calls, vec![empty_root.to_string()]);
        assert!(!vs2.router.early_addons_armed());
        assert_eq!(vs2.index.size(), 0);
        assert_eq!(vs2.index.generation(), 1);
        assert_eq!(
            m2.log_writes,
            vec![(
                r"C:\cache\stream\vimp_stream.log".to_string(),
                format!(
                    "00:00:00.000 stream: 0 files (0 KB) in {}\n",
                    empty_root
                )
            )]
        );

        let mut m3 = Mock::new();
        let link_root = r"C:\x\y\z\q";
        m3.add_dir(link_root);
        m3.env
            .insert("VIMP_STREAM_DIR".to_string(), link_root.to_string());
        m3.add_walk(
            link_root,
            WalkEntry {
                full_path: format!("{}\\link.zdr", link_root),
                rel_path: Some("link.zdr".to_string()),
                symlink: true,
                regular: true,
                file_size: Some(1),
            },
        );
        let mut vs3 = VimpStream::new();
        vs3.start(&mut m3);
        assert_eq!(vs3.state(), K_STATE_IDLE);
        assert_eq!(m3.spawn_calls, 0);
        assert_eq!(
            m3.log_writes,
            vec![(
                r"C:\x\vimp_stream.log".to_string(),
                format!(
                    "00:00:00.000 stream: 0 files (0 KB) in {}, 1 links left out\n",
                    link_root
                )
            )]
        );
    }

    #[test]
    fn start_scans_logs_stats_and_spawns_watcher() {
        let root = r"C:\cache\stream\servers\srv\rev";
        let mut m = Mock::new();
        m.time = (9, 5, 7, 42);
        m.env.insert("VIMP_STREAM_DIR".to_string(), root.to_string());
        m.add_dir(root);
        m.add_walk(
            root,
            walk_file(
                r"C:\cache\stream\servers\srv\rev\models\b.ZDR",
                r"models\b.ZDR",
                Some(2048),
            ),
        );
        m.add_walk(
            root,
            walk_file(
                r"C:\cache\stream\servers\srv\rev\models\a.ztyp",
                r"models\a.ztyp",
                Some(1024),
            ),
        );
        let long_rel = format!("{}.zdr", "a".repeat(260));
        let long_full = format!("{}\\{}", root, long_rel);
        m.add_walk(root, walk_file(&long_full, &long_rel, Some(5)));
        m.add_walk(
            root,
            WalkEntry {
                full_path: format!("{}\\link.zdr", root),
                rel_path: Some("link.zdr".to_string()),
                symlink: true,
                regular: true,
                file_size: Some(1),
            },
        );
        let mut vs = VimpStream::new();
        vs.start(&mut m);
        let log_path = r"C:\cache\stream\vimp_stream.log";
        assert_eq!(vs.log_path(), log_path);
        assert_eq!(vs.state(), K_STATE_WAITING);
        assert_eq!(m.spawn_calls, 1);
        assert_eq!(m.walk_calls, vec![root.to_string()]);
        assert!(vs.router.early_addons_armed());
        assert_eq!(vs.index.size(), 2);
        assert_eq!(vs.index.generation(), 1);
        assert_eq!(vs.frames(), 0);
        assert_eq!(
            m.log_writes,
            vec![(
                log_path.to_string(),
                format!(
                    "09:05:07.042 stream: 2 files (3 KB) in {}, 1 with too long a path left out, 1 links left out\n",
                    root
                )
            )]
        );
        let (entries, generation) = vs.index.snapshot_entries();
        assert_eq!(generation, 1);
        assert_eq!(entries[0].local_utf8_path, format!("{}\\models\\a.ztyp", root));
        assert_eq!(entries[0].stem, "a");
        assert_eq!(entries[0].ext, "ztyp");
        assert_eq!(entries[0].file_size, 1024);
        assert_eq!(entries[0].state, StreamEntryState::Pending);
        assert_eq!(entries[1].local_utf8_path, format!("{}\\models\\b.ZDR", root));
        assert_eq!(entries[1].stem, "b");
        assert_eq!(entries[1].ext, "zdr");
        assert_eq!(entries[1].file_size, 2048);
        assert_eq!(vs.status_bytes(), format!("stream: 2 files (3 KB) in {}, 1 with too long a path left out, 1 links left out", root).as_bytes());
    }

    #[test]
    fn watch_installs_already_installed_and_not_waiting() {
        let mut m = Mock::new();
        m.now = 50;
        let mut vs = VimpStream::new();
        vs.watch(&mut m);
        assert_eq!(vs.state(), K_STATE_IDLE);
        assert_eq!(m.now_calls, 1);
        assert_eq!(m.install_calls, 0);
        assert!(m.sleep_calls.is_empty());
        assert!(m.log_writes.is_empty());

        let mut m = Mock::new();
        let mut vs = VimpStream::new();
        vs.log.path = r"C:\a\vimp_stream.log".to_string();
        vs.state = K_STATE_WAITING;
        m.push_install(StreamHookInstallResult::Installed, "patched", 42);
        m.now = 100;
        vs.watch(&mut m);
        assert_eq!(vs.state(), K_STATE_HOOKED);
        assert_eq!(m.install_calls, 1);
        assert!(m.sleep_calls.is_empty());
        assert_eq!(
            m.log_writes,
            vec![(
                r"C:\a\vimp_stream.log".to_string(),
                "00:00:00.000 stream: hooked 42 ms after load: patched\n".to_string()
            )]
        );
        assert_eq!(
            vs.status_bytes(),
            b"stream: hooked 42 ms after load: patched"
        );

        let mut m = Mock::new();
        m.push_install(StreamHookInstallResult::AlreadyInstalled, "already there", 0);
        let mut vs = VimpStream::new();
        vs.state = K_STATE_WAITING;
        vs.watch(&mut m);
        assert_eq!(vs.state(), K_STATE_HOOKED);
        assert_eq!(
            vs.status_bytes(),
            b"stream: hooked 0 ms after load: already there"
        );
        assert!(m.log_writes.is_empty());

        let mut m = Mock::new();
        m.time = (7, 8, 9, 10);
        let mut vs = VimpStream::new();
        vs.state = K_STATE_WAITING;
        m.push_install(
            StreamHookInstallResult::RawStreamerNotReady,
            "not yet",
            10,
        );
        m.push_install(StreamHookInstallResult::Installed, "ok", 7);
        vs.watch(&mut m);
        assert_eq!(vs.state(), K_STATE_HOOKED);
        assert_eq!(m.install_calls, 2);
        assert_eq!(m.sleep_calls, vec![1]);
        assert_eq!(
            vs.status_bytes(),
            b"stream: hooked 18 ms after load: ok"
        );
    }

    #[test]
    fn watch_fatal_results_log_off_immediately() {
        let cases = [
            (
                StreamHookInstallResult::PrologueMismatch,
                "prologue_mismatch",
                "bytes differ",
            ),
            (
                StreamHookInstallResult::TrampolineAllocFailed,
                "trampoline_alloc_failed",
                "",
            ),
            (
                StreamHookInstallResult::ProtectFailed,
                "protect_failed",
                "denied",
            ),
            (
                StreamHookInstallResult::UnsupportedPlatform,
                "unsupported_platform",
                "arm",
            ),
        ];
        for (result, name, detail) in cases {
            let mut m = Mock::new();
            let mut vs = VimpStream::new();
            vs.log.path = r"C:\log.txt".to_string();
            vs.log.log_line(&mut m, "prior");
            m.log_writes.clear();
            vs.state = K_STATE_WAITING;
            m.push_install(result, detail, 0);
            vs.watch(&mut m);
            assert_eq!(vs.state(), K_STATE_OFF);
            assert_eq!(m.install_calls, 1);
            assert!(m.sleep_calls.is_empty());
            let expected = format!(
                "00:00:00.000 stream: off ({}): {}; the server's own models will be missing\n",
                name, detail
            );
            assert_eq!(vs.log.path, r"C:\log.txt");
            assert_eq!(
                m.log_writes,
                vec![(r"C:\log.txt".to_string(), expected)]
            );
            assert_eq!(
                vs.status_lossy(),
                format!(
                    "stream: off ({}): {}; the server's own models will be missing",
                    name, detail
                )
            );
        }
    }

    #[test]
    fn watch_game_image_not_found_grace_boundary() {
        let mut m = Mock::new();
        let mut vs = VimpStream::new();
        vs.state = K_STATE_WAITING;
        m.push_install(
            StreamHookInstallResult::GameImageNotFound,
            "missing",
            K_WATCH_GAME_IMAGE_GRACE_MS,
        );
        m.push_install(
            StreamHookInstallResult::GameImageNotFound,
            "still missing",
            0,
        );
        vs.log.path = r"C:\log.txt".to_string();
        vs.watch(&mut m);
        assert_eq!(vs.state(), K_STATE_OFF);
        assert_eq!(m.install_calls, 2);
        assert_eq!(m.sleep_calls, vec![1]);
        assert_eq!(
            vs.status_bytes(),
            b"stream: off (game_image_not_found): still missing; the server's own models will be missing"
        );
        assert_eq!(m.log_writes.len(), 1);

        let mut m = Mock::new();
        let mut vs = VimpStream::new();
        vs.state = K_STATE_WAITING;
        m.push_install(
            StreamHookInstallResult::GameImageNotFound,
            "waiting",
            K_WATCH_GAME_IMAGE_GRACE_MS,
        );
        m.push_install(StreamHookInstallResult::AlreadyInstalled, "ready", 0);
        vs.watch(&mut m);
        assert_eq!(vs.state(), K_STATE_HOOKED);
        assert_eq!(m.install_calls, 2);
        assert_eq!(m.sleep_calls, vec![1]);
        assert!(m.log_writes.is_empty());
        assert_eq!(
            vs.status_bytes(),
            b"stream: hooked 30001 ms after load: ready"
        );
    }

    #[test]
    fn watch_timeout_boundaries_and_retryable_results() {
        let mut m = Mock::new();
        let mut vs = VimpStream::new();
        vs.state = K_STATE_WAITING;
        m.push_install(
            StreamHookInstallResult::RawStreamerNotReady,
            "",
            K_WATCH_LIMIT_MS,
        );
        m.push_install(StreamHookInstallResult::PatchBusy, "busy", 0);
        vs.log.path = r"C:\log.txt".to_string();
        vs.watch(&mut m);
        assert_eq!(vs.state(), K_STATE_OFF);
        assert_eq!(m.install_calls, 2);
        assert_eq!(m.sleep_calls, vec![1]);
        assert_eq!(m.log_writes.len(), 1);
        assert_eq!(
            vs.status_bytes(),
            b"stream: the game's streamer never came up in 10 minutes: off"
        );

        let mut m = Mock::new();
        let mut vs = VimpStream::new();
        vs.state = K_STATE_WAITING;
        m.push_install(
            StreamHookInstallResult::RawStreamerNotReady,
            "",
            K_WATCH_LIMIT_MS - 1,
        );
        m.push_install(StreamHookInstallResult::RawStreamerNotReady, "", 0);
        m.push_install(StreamHookInstallResult::Installed, "late", 0);
        vs.watch(&mut m);
        assert_eq!(vs.state(), K_STATE_HOOKED);
        assert_eq!(m.install_calls, 3);
        assert_eq!(m.sleep_calls, vec![1, 1]);
        assert!(m.log_writes.is_empty());
        assert_eq!(
            vs.status_bytes(),
            b"stream: hooked 600001 ms after load: late"
        );
    }

    #[test]
    fn sync_state_gates_and_frame_period() {
        let mut m = Mock::new();
        let mut vs = VimpStream::new();
        assert_eq!(vs.sync(&mut m), K_STATE_IDLE);
        assert_eq!(vs.frames(), 0);
        vs.state = K_STATE_WAITING;
        assert_eq!(vs.sync(&mut m), K_STATE_WAITING);
        assert_eq!(vs.frames(), 0);
        vs.state = K_STATE_OFF;
        assert_eq!(vs.sync(&mut m), K_STATE_OFF);
        assert_eq!(vs.frames(), 0);
        assert!(m.bind_calls.is_empty());
        assert!(m.slot_calls.is_empty());
        assert!(m.log_writes.is_empty());

        let mut m = Mock::new();
        let mut vs = VimpStream::new();
        vs.log.path = r"C:\log.txt".to_string();
        vs.state = K_STATE_HOOKED;
        assert_eq!(
            vs.index
                .add_entry(r"C:\s\a.zdr".to_string(), "a", "zdr", 10),
            Some(0)
        );
        m.binds.insert(
            r"C:\s\a.zdr".to_string(),
            (0x11, meta(4, 0xAA, 0, false)),
        );
        assert_eq!(vs.sync(&mut m), K_STATE_HOOKED);
        assert_eq!(vs.frames(), 1);
        assert_eq!(m.bind_calls, vec![r"C:\s\a.zdr".to_string()]);
        assert_eq!(m.slot_calls, vec![(4, 0xAA, 0)]);
        assert_eq!(m.log_writes.len(), 2);
        assert_eq!(
            m.log_writes[0].1,
            "00:00:00.000 stream: bound C:\\s\\a.zdr: bound to RawStreamer collection 0\n"
        );
        assert_eq!(
            m.log_writes[1].1,
            "00:00:00.000 stream: sync: 1 bound, 0 added, 0 replaced late, 0 already loaded (kept the game's), 0 failed\n"
        );
        assert_eq!(
            vs.status_bytes(),
            b"stream: sync: 1 bound, 0 added, 0 replaced late, 0 already loaded (kept the game's), 0 failed"
        );
        for _ in 2..=59 {
            assert_eq!(vs.sync(&mut m), K_STATE_HOOKED);
        }
        assert_eq!(vs.frames(), 59);
        assert_eq!(m.bind_calls.len(), 1);
        assert_eq!(m.slot_calls.len(), 1);
        assert_eq!(m.log_writes.len(), 2);
        assert_eq!(vs.sync(&mut m), K_STATE_HOOKED);
        assert_eq!(vs.frames(), 60);
        assert_eq!(m.bind_calls.len(), 1);
        assert_eq!(m.slot_calls.len(), 2);
        assert_eq!(m.log_writes.len(), 2);
        assert_eq!(
            vs.index.get_entry(0, None).unwrap().state,
            StreamEntryState::BoundToRaw
        );

        let mut m = Mock::new();
        let mut vs = VimpStream::new();
        vs.state = K_STATE_HOOKED;
        assert_eq!(
            vs.index
                .add_entry(r"C:\s\x.zdr".to_string(), "x", "zdr", 1),
            Some(0)
        );
        vs.index
            .mark_entry_state(0, StreamEntryState::RegisteredAddon, 0x99);
        assert_eq!(vs.sync(&mut m), K_STATE_HOOKED);
        assert_eq!(vs.frames(), 1);
        assert!(m.bind_calls.is_empty());
        assert!(m.slot_calls.is_empty());
        assert!(m.log_writes.is_empty());
    }

    #[test]
    fn sync_logs_bind_register_replace_and_failure_summary() {
        let mut m = Mock::new();
        let mut vs = VimpStream::new();
        vs.log.path = r"C:\log.txt".to_string();
        vs.state = K_STATE_HOOKED;
        for name in ["newaddon", "replaceme", "bad"] {
            assert!(vs
                .index
                .add_entry(format!("C:\\s\\{}.zdr", name), name, "zdr", 1)
                .is_some());
        }
        m.binds.insert(
            r"C:\s\newaddon.zdr".to_string(),
            (0x1001, meta(7, 0x111, 0, false)),
        );
        m.binds.insert(
            r"C:\s\replaceme.zdr".to_string(),
            (0x1002, meta(7, 0x222, 0, true)),
        );
        m.slots.insert(
            (7, 0x111, 0),
            (true, K_INVALID_LOCAL_SLOT, K_INVALID_STR_INDEX),
        );
        m.slots.insert((7, 0x222, 0), (true, 9, 0x88));
        m.register_str.insert(0x1001, 0x9001);
        assert_eq!(vs.sync(&mut m), K_STATE_HOOKED);
        assert_eq!(vs.frames(), 1);
        assert_eq!(m.bind_calls.len(), 3);
        assert_eq!(m.slot_calls, vec![(7, 0x111, 0), (7, 0x222, 0)]);
        assert_eq!(m.loaded_calls, vec![0x88]);
        assert_eq!(m.register_calls, vec![(0x1001, K_INVALID_STR_INDEX)]);
        assert_eq!(m.replace_calls, vec![(0x88, 0x1002, true)]);
        let expected_lines = [
            "stream: bound C:\\s\\newaddon.zdr: bound to RawStreamer collection 0",
            "stream: bound C:\\s\\replaceme.zdr: bound to RawStreamer collection 0",
            "stream: bind_failed C:\\s\\bad.zdr: RawStreamer::GetEntryIndex failed",
            "stream: registered_addon C:\\s\\newaddon.zdr: registered brand-new add-on streaming asset",
            "stream: replaced_late C:\\s\\replaceme.zdr: rebound unloaded streaming slot to RawStreamer handle",
            "stream: sync: 2 bound, 1 added, 1 replaced late, 0 already loaded (kept the game's), 1 failed",
        ];
        assert_eq!(m.log_writes.len(), expected_lines.len());
        for (i, line) in expected_lines.iter().enumerate() {
            assert_eq!(
                m.log_writes[i],
                (
                    r"C:\log.txt".to_string(),
                    format!("00:00:00.000 {}\n", line)
                )
            );
        }
        assert_eq!(vs.status_lossy(), expected_lines[5]);
        assert_eq!(vs.last_kept, 0);
        let e0 = vs.index.get_entry(0, None).unwrap();
        assert_eq!(e0.state, StreamEntryState::RegisteredAddon);
        assert_eq!(e0.raw_entry_idx, 0x1001);
        assert_eq!(e0.str_index, 0x9001);
        assert_eq!(e0.file_type_id, 7);
        assert_eq!(e0.hash32, 0x111);
        let e1 = vs.index.get_entry(1, None).unwrap();
        assert_eq!(e1.state, StreamEntryState::ReplacedLate);
        assert_eq!(e1.raw_entry_idx, 0x1002);
        assert_eq!(e1.str_index, 0x88);
        assert!(e1.is_resource);
        let e2 = vs.index.get_entry(2, None).unwrap();
        assert_eq!(e2.state, StreamEntryState::Failed);
        assert_eq!(e2.raw_entry_idx, K_INVALID_RAW_ENTRY_INDEX);
        assert_eq!(e2.str_index, K_INVALID_STR_INDEX);
        let counters = vs.index.counters();
        assert_eq!(counters.bind_failures, 1);
        assert_eq!(counters.addons_registered, 1);
        assert_eq!(counters.late_replacements, 1);
        assert_eq!(counters.skipped_loaded, 0);
        for _ in 2..=60 {
            assert_eq!(vs.sync(&mut m), K_STATE_HOOKED);
        }
        assert_eq!(vs.frames(), 60);
        assert_eq!(m.slot_calls.len(), 2);
        assert_eq!(m.log_writes.len(), expected_lines.len());
    }

    #[test]
    fn sync_kept_loaded_counter_logs_only_when_it_changes() {
        let mut m = Mock::new();
        let mut vs = VimpStream::new();
        vs.log.path = r"C:\log.txt".to_string();
        vs.state = K_STATE_HOOKED;
        assert!(vs
            .index
            .add_entry(r"C:\s\skip.zdr".to_string(), "skip", "zdr", 1)
            .is_some());
        assert!(vs
            .index
            .add_entry(r"C:\s\wait.zdr".to_string(), "wait", "zdr", 1)
            .is_some());
        assert!(vs.index.bind_entry(0, 0x11, 4, 0xAA, 0, false));
        assert!(vs.index.bind_entry(1, 0x22, 4, 0xBB, 0, false));
        m.slots.insert((4, 0xAA, 0), (true, 5, 0x77));
        m.loaded.insert(0x77);
        assert_eq!(vs.sync(&mut m), K_STATE_HOOKED);
        assert_eq!(vs.frames(), 1);
        assert_eq!(vs.last_kept, 1);
        assert_eq!(m.loaded_calls, vec![0x77]);
        assert_eq!(m.slot_calls.len(), 2);
        assert_eq!(m.log_writes.len(), 2);
        assert_eq!(
            m.log_writes[0].1,
            "00:00:00.000 stream: skipped_loaded C:\\s\\skip.zdr: asset already loaded in streaming memory; skipped safely\n"
        );
        assert_eq!(
            m.log_writes[1].1,
            "00:00:00.000 stream: sync: 0 bound, 0 added, 0 replaced late, 1 already loaded (kept the game's), 0 failed\n"
        );
        for _ in 2..=60 {
            assert_eq!(vs.sync(&mut m), K_STATE_HOOKED);
        }
        assert_eq!(vs.frames(), 60);
        assert_eq!(vs.last_kept, 0);
        assert_eq!(m.slot_calls.len(), 3);
        assert_eq!(m.log_writes.len(), 3);
        assert_eq!(
            m.log_writes[2].1,
            "00:00:00.000 stream: sync: 0 bound, 0 added, 0 replaced late, 0 already loaded (kept the game's), 0 failed\n"
        );
        for _ in 61..=120 {
            assert_eq!(vs.sync(&mut m), K_STATE_HOOKED);
        }
        assert_eq!(vs.frames(), 120);
        assert_eq!(m.slot_calls.len(), 4);
        assert_eq!(m.log_writes.len(), 3);
        m.slots.insert((4, 0xBB, 0), (true, 6, 0x88));
        m.loaded.insert(0x88);
        for _ in 121..=180 {
            assert_eq!(vs.sync(&mut m), K_STATE_HOOKED);
        }
        assert_eq!(vs.frames(), 180);
        assert_eq!(vs.last_kept, 1);
        assert_eq!(m.loaded_calls, vec![0x77, 0x88]);
        assert_eq!(m.slot_calls.len(), 5);
        assert_eq!(m.log_writes.len(), 5);
        assert_eq!(
            m.log_writes[3].1,
            "00:00:00.000 stream: skipped_loaded C:\\s\\wait.zdr: asset already loaded in streaming memory; skipped safely\n"
        );
        assert_eq!(
            m.log_writes[4].1,
            "00:00:00.000 stream: sync: 0 bound, 0 added, 0 replaced late, 1 already loaded (kept the game's), 0 failed\n"
        );
        for _ in 181..=240 {
            assert_eq!(vs.sync(&mut m), K_STATE_HOOKED);
        }
        assert_eq!(vs.frames(), 240);
        assert_eq!(m.log_writes.len(), 5);
        assert_eq!(m.slot_calls.len(), 5);
        assert_eq!(vs.index.counters().skipped_loaded, 2);
    }

    #[test]
    fn add_rejects_without_hook_bad_dir_and_read_errors() {
        let root = r"C:\live";
        let mut m = Mock::new();
        m.add_dir(root);
        let mut vs = VimpStream::new();
        let mut buf = [0xAAu8; 8];
        assert_eq!(vs.add(&mut m, Some(root), Some(&mut buf)), -1);
        assert_eq!(buf[0], 0);
        assert_eq!(&buf[1..], &[0xAAu8; 7]);
        assert!(m.is_dir_calls.is_empty());
        assert!(m.live_calls.is_empty());
        assert!(m.log_writes.is_empty());
        assert_eq!(vs.add(&mut m, Some(root), None), -1);
        let mut empty: [u8; 0] = [];
        assert_eq!(vs.add(&mut m, Some(root), Some(&mut empty)), -1);

        vs.state = K_STATE_HOOKED;
        vs.log.path = r"C:\vimp_stream.log".to_string();
        let mut buf = [0xAAu8; 8];
        assert_eq!(vs.add(&mut m, None, Some(&mut buf)), -1);
        assert_eq!(buf[0], 0);
        assert_eq!(&buf[1..], &[0xAAu8; 7]);
        assert!(m.is_dir_calls.is_empty());
        assert!(m.live_calls.is_empty());
        let mut buf = [0xAAu8; 8];
        assert_eq!(
            vs.add(&mut m, Some(r"C:\missing"), Some(&mut buf)),
            -1
        );
        assert_eq!(buf[0], 0);
        assert_eq!(&buf[1..], &[0xAAu8; 7]);
        assert_eq!(m.is_dir_calls, vec![r"C:\missing".to_string()]);
        assert!(m.live_calls.is_empty());
        assert!(m.log_writes.is_empty());

        m.is_dir_calls.clear();
        m.live.insert(root.to_string(), Err(()));
        let mut buf = [0xAAu8; 8];
        assert_eq!(vs.add(&mut m, Some(root), Some(&mut buf)), -1);
        assert_eq!(buf[0], 0);
        assert_eq!(&buf[1..], &[0xAAu8; 7]);
        assert_eq!(m.is_dir_calls, vec![root.to_string()]);
        assert_eq!(m.live_calls, vec![root.to_string()]);
        assert_eq!(
            m.log_writes,
            vec![(
                r"C:\vimp_stream.log".to_string(),
                "00:00:00.000 stream: live change: could not read the new files\n"
                    .to_string()
            )]
        );
        assert_eq!(
            vs.status_bytes(),
            b"stream: live change: could not read the new files"
        );
        assert_eq!(vs.index.size(), 0);
    }

    #[test]
    fn add_live_changes_names_counts_and_output() {
        let root = r"C:\live";
        let mut m = Mock::new();
        m.time = (3, 4, 5, 6);
        m.add_dir(root);
        let mut vs = VimpStream::new();
        vs.log.path = r"C:\log.txt".to_string();
        vs.state = K_STATE_HOOKED;
        let old_entries = [
            (r"C:\old\same.zdr", "same", "zdr", 5),
            (r"C:\old\changed.zdr", "changed", "zdr", 10),
            (r"C:\old\gone1.zdr", "gone1", "zdr", 20),
            (r"C:\old\gone2.ZTyp", "gone2", "ZTyp", 30),
        ];
        for (i, (path, stem, ext, size)) in old_entries.into_iter().enumerate() {
            assert_eq!(vs.index.add_entry(path.to_string(), stem, ext, size), Some(i));
        }
        m.contents.insert(r"C:\old\same.zdr".to_string(), "same".to_string());
        m.contents.insert(format!("{}\\same.ZDR", root), "same".to_string());
        m.contents.insert(r"C:\old\changed.zdr".to_string(), "old".to_string());
        m.contents.insert(
            format!("{}\\changed.zdr", root),
            "new".to_string(),
        );
        let long_name = format!("{}.zdr", "a".repeat(250));
        let long_full = format!("{}\\{}", root, long_name);
        let mut live = vec![
            LiveFile {
                full_path: format!("{}\\same.ZDR", root),
                file_name: "same.ZDR".to_string(),
                regular: true,
                size: 5,
            },
            LiveFile {
                full_path: format!("{}\\dir.zdr", root),
                file_name: "dir.zdr".to_string(),
                regular: false,
                size: 1,
            },
            live_file(root, "notes.txt", 3),
            live_file(root, "README", 4),
            live_file(root, "bad\u{0001}.zdr", 2),
            LiveFile {
                full_path: format!("{}\\changed.zdr", root),
                file_name: "changed.zdr".to_string(),
                regular: true,
                size: 11,
            },
            live_file(root, "NEW.ZDR", 2048),
            live_file(root, "Child.ZTyp", 1024),
            live_file(root, &long_name, 7),
        ];
        assert!(long_full.len() > 250);
        live.truncate(9);
        m.live.insert(root.to_string(), Ok(live));
        let mut buf = [0xAAu8; 256];
        assert_eq!(vs.add(&mut m, Some(root), Some(&mut buf)), 2);
        let expected_out =
            "2\t1\t2\tnew.zdr, child.ztyp\tchanged.zdr, gone1.zdr, gone2.ztyp";
        assert_eq!(&buf[..expected_out.len()], expected_out.as_bytes());
        assert_eq!(buf[expected_out.len()], 0);
        assert_eq!(buf[expected_out.len() + 1], 0xAA);
        assert_eq!(
            m.same_calls,
            vec![
                (r"C:\old\same.zdr".to_string(), format!("{}\\same.ZDR", root)),
                (
                    r"C:\old\changed.zdr".to_string(),
                    format!("{}\\changed.zdr", root)
                ),
            ]
        );
        assert_eq!(m.live_calls, vec![root.to_string()]);
        let expected_line = "stream: live change from C:\\live: 2 new (new.zdr, child.ztyp), 1 changed and 2 gone wait for the next join (changed.zdr, gone1.zdr, gone2.ztyp)";
        assert_eq!(
            m.log_writes,
            vec![(
                r"C:\log.txt".to_string(),
                format!("03:04:05.006 {}\n", expected_line)
            )]
        );
        assert_eq!(vs.status_bytes(), expected_line.as_bytes());
        assert_eq!(vs.index.size(), 6);
        assert_eq!(vs.index.generation(), 0);
        let (entries, _) = vs.index.snapshot_entries();
        assert_eq!(entries[0].local_utf8_path, r"C:\old\same.zdr");
        assert_eq!(entries[1].local_utf8_path, r"C:\old\changed.zdr");
        assert_eq!(entries[2].state, StreamEntryState::Pending);
        assert_eq!(entries[2].local_utf8_path, r"C:\old\gone1.zdr");
        assert_eq!(entries[3].stem, "gone2");
        assert_eq!(entries[3].ext, "ztyp");
        assert_eq!(entries[4].local_utf8_path, r"C:\live\NEW.ZDR");
        assert_eq!(entries[4].stem, "new");
        assert_eq!(entries[4].ext, "zdr");
        assert_eq!(entries[4].file_size, 2048);
        assert_eq!(entries[4].state, StreamEntryState::Pending);
        assert_eq!(entries[5].local_utf8_path, r"C:\live\Child.ZTyp");
        assert_eq!(entries[5].stem, "child");
        assert_eq!(entries[5].ext, "ztyp");
        assert_eq!(entries[5].file_size, 1024);
        assert_eq!(entries[5].state, StreamEntryState::Pending);
    }

    #[test]
    fn add_removals_leave_index_entries_and_empty_change_output() {
        let root = r"C:\live";
        let mut m = Mock::new();
        m.add_dir(root);
        m.live.insert(root.to_string(), Ok(Vec::new()));
        let mut vs = VimpStream::new();
        vs.log.path = r"C:\log.txt".to_string();
        vs.state = K_STATE_HOOKED;
        assert_eq!(
            vs.index
                .add_entry(r"C:\old\a.zdr".to_string(), "a", "zdr", 1),
            Some(0)
        );
        assert_eq!(
            vs.index
                .add_entry(r"C:\old\b.zdr".to_string(), "b", "zdr", 2),
            Some(1)
        );
        let mut buf = [0u8; 64];
        assert_eq!(vs.add(&mut m, Some(root), Some(&mut buf)), 0);
        let expected_removed = b"0\t0\t2\t\ta.zdr, b.zdr";
        assert_eq!(&buf[..expected_removed.len()], expected_removed);
        assert_eq!(buf[expected_removed.len()], 0);
        assert_eq!(
            vs.status_bytes(),
            b"stream: live change from C:\\live: 0 new (), 0 changed and 2 gone wait for the next join (a.zdr, b.zdr)"
        );
        assert_eq!(vs.index.size(), 2);
        let mut buf2 = [0u8; 64];
        assert_eq!(vs.add(&mut m, Some(root), Some(&mut buf2)), 0);
        assert_eq!(&buf2[..expected_removed.len()], expected_removed);
        assert_eq!(buf2[expected_removed.len()], 0);
        assert_eq!(m.log_writes.len(), 2);

        let mut m2 = Mock::new();
        m2.add_dir(root);
        m2.live.insert(root.to_string(), Ok(Vec::new()));
        let mut vs2 = VimpStream::new();
        vs2.log.path = r"C:\log.txt".to_string();
        vs2.state = K_STATE_HOOKED;
        let mut buf = [0xAAu8; 32];
        assert_eq!(vs2.add(&mut m2, Some(root), Some(&mut buf)), 0);
        let expected = "0\t0\t0\t\t";
        assert_eq!(&buf[..expected.len()], expected.as_bytes());
        assert_eq!(buf[expected.len()], 0);
        assert_eq!(
            vs2.status_bytes(),
            b"stream: live change from C:\\live: 0 new (), 0 changed and 0 gone wait for the next join"
        );
        assert!(!vs2.status_bytes().ends_with(b") ("));
        assert_eq!(
            m2.log_writes[0].1,
            "00:00:00.000 stream: live change from C:\\live: 0 new (), 0 changed and 0 gone wait for the next join\n"
        );
    }

    #[test]
    fn add_name_list_cap_allows_past_three_hundred_then_stops_names() {
        let root = r"C:\s";
        let name1 = format!("{}.zdr", "a".repeat(146));
        let name2 = format!("{}.zdr", "b".repeat(144));
        let name3 = "c.zdr".to_string();
        let name4 = "d.zdr".to_string();
        assert_eq!(name1.len(), 150);
        assert_eq!(name2.len(), 148);
        let expected_names = format!("{}, {}, {}", name1, name2, name3);
        assert_eq!(expected_names.len(), 307);
        let live = vec![
            live_file(root, &name1, 1),
            live_file(root, &name2, 2),
            live_file(root, &name3, 3),
            live_file(root, &name4, 4),
        ];
        let mut m = Mock::new();
        m.add_dir(root);
        m.live.insert(root.to_string(), Ok(live.clone()));
        let mut vs = VimpStream::new();
        vs.log.path = r"C:\log.txt".to_string();
        vs.state = K_STATE_HOOKED;
        let mut buf = vec![0u8; 1024];
        assert_eq!(vs.add(&mut m, Some(root), Some(&mut buf)), 4);
        let expected_out = format!("4\t0\t0\t{}\t", expected_names);
        assert_eq!(&buf[..expected_out.len()], expected_out.as_bytes());
        assert_eq!(buf[expected_out.len()], 0);
        assert_eq!(
            vs.status_lossy(),
            format!(
                "stream: live change from C:\\s: 4 new ({}), 0 changed and 0 gone wait for the next join",
                expected_names
            )
        );
        assert_eq!(vs.index.size(), 4);
        assert_eq!(
            vs.index.get_entry(3, None).unwrap().file_size,
            4
        );

        let stems = [
            "a".repeat(146),
            "b".repeat(144),
            "c".to_string(),
            "d".to_string(),
        ];
        let names = [&name1, &name2, &name3, &name4];
        let mut m2 = Mock::new();
        m2.add_dir(root);
        m2.live.insert(root.to_string(), Ok(live));
        let mut vs2 = VimpStream::new();
        vs2.log.path = r"C:\log.txt".to_string();
        vs2.state = K_STATE_HOOKED;
        for (i, name) in names.iter().enumerate() {
            let old_path = format!("C:\\o\\{}", name);
            assert_eq!(
                vs2.index
                    .add_entry(old_path.clone(), &stems[i], "zdr", (i + 20) as u64),
                Some(i)
            );
            m2.contents.insert(old_path, "old".to_string());
            m2.contents
                .insert(format!("{}\\{}", root, name), "new".to_string());
        }
        let mut buf = vec![0u8; 1024];
        assert_eq!(vs2.add(&mut m2, Some(root), Some(&mut buf)), 0);
        let expected_out = format!("0\t4\t0\t\t{}", expected_names);
        assert_eq!(&buf[..expected_out.len()], expected_out.as_bytes());
        assert_eq!(buf[expected_out.len()], 0);
        assert_eq!(
            vs2.status_lossy(),
            format!(
                "stream: live change from C:\\s: 0 new (), 4 changed and 0 gone wait for the next join ({})",
                expected_names
            )
        );
        assert_eq!(m2.same_calls.len(), 4);
        assert_eq!(vs2.index.size(), 4);
        assert_eq!(m2.log_writes.len(), 1);
    }

    #[test]
    fn add_output_buffer_truncates_like_snprintf() {
        let root = r"C:\live";
        let mut m = Mock::new();
        m.add_dir(root);
        m.live.insert(root.to_string(), Ok(Vec::new()));
        let mut vs = VimpStream::new();
        vs.log.path = r"C:\log.txt".to_string();
        vs.state = K_STATE_HOOKED;
        let mut buf = [0xAAu8; 16];
        assert_eq!(vs.add(&mut m, Some(root), Some(&mut buf)), 0);
        assert_eq!(&buf[..7], b"0\t0\t0\t\t");
        assert_eq!(buf[7], 0);
        assert!(buf[8..].iter().all(|b| *b == 0xAA));
        let mut small = [0xAAu8; 5];
        assert_eq!(vs.add(&mut m, Some(root), Some(&mut small)), 0);
        assert_eq!(small, [b'0', b'\t', b'0', b'\t', 0]);
        let mut one = [0xAAu8; 1];
        assert_eq!(vs.add(&mut m, Some(root), Some(&mut one)), 0);
        assert_eq!(one, [0u8]);
        let mut zero: [u8; 0] = [];
        assert_eq!(vs.add(&mut m, Some(root), Some(&mut zero)), 0);
        assert_eq!(m.log_writes.len(), 4);
    }

    #[test]
    fn on_process_attach_runs_start_flow() {
        let root = r"C:\cache\stream\servers\srv\rev";
        let mut m = Mock::new();
        m.time = (12, 34, 56, 789);
        m.env.insert("VIMP_STREAM_DIR".to_string(), root.to_string());
        m.add_dir(root);
        m.add_walk(
            root,
            walk_file(
                r"C:\cache\stream\servers\srv\rev\addon\car.zdr",
                r"addon\car.zdr",
                Some(4096),
            ),
        );
        let mut vs = VimpStream::default();
        vs.on_process_attach(&mut m);
        assert_eq!(vs.state(), K_STATE_WAITING);
        assert_eq!(vs.log_path(), r"C:\cache\stream\vimp_stream.log");
        assert_eq!(m.spawn_calls, 1);
        assert!(vs.router.early_addons_armed());
        assert_eq!(vs.index.size(), 1);
        assert_eq!(
            m.log_writes,
            vec![(
                r"C:\cache\stream\vimp_stream.log".to_string(),
                format!(
                    "12:34:56.789 stream: 1 files (4 KB) in {}\n",
                    root
                )
            )]
        );
        assert_eq!(
            vs.status_lossy(),
            format!("stream: 1 files (4 KB) in {}", root)
        );
    }
}
