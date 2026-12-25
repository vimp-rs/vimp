use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub const K_STREAM_MAX_PATH_BYTES: usize = 250;
pub const K_INVALID_RAW_ENTRY_INDEX: u16 = 0xFFFF;
pub const K_INVALID_FILE_TYPE_ID: u32 = 0xFF;
pub const K_INVALID_LOCAL_SLOT: u32 = 0x003F_FFFF;
pub const K_INVALID_STR_INDEX: u32 = 0xFFFF_FFFF;
pub const K_RSC8_MAGIC: u32 = 0x3843_5352;
pub const K_DEFAULT_MAX_FILES: usize = 65536;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StreamEntryState {
    #[default]
    Pending = 0,
    BoundToRaw = 1,
    InterceptedAtMount = 2,
    RegisteredAddon = 3,
    ReplacedLate = 4,
    SkippedLoaded = 5,
    Failed = 6,
}

impl StreamEntryState {
    pub fn name(self) -> &'static str {
        match self {
            StreamEntryState::Pending => "pending",
            StreamEntryState::BoundToRaw => "bound_to_raw",
            StreamEntryState::InterceptedAtMount => "intercepted_at_mount",
            StreamEntryState::RegisteredAddon => "registered_addon",
            StreamEntryState::ReplacedLate => "replaced_late",
            StreamEntryState::SkippedLoaded => "skipped_loaded",
            StreamEntryState::Failed => "failed",
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamEventKind {
    Bound = 0,
    BindFailed = 1,
    InterceptedAtMount = 2,
    RegisteredAddon = 3,
    ReplacedLate = 4,
    SkippedLoaded = 5,
    SyncError = 6,
}

impl StreamEventKind {
    pub fn name(self) -> &'static str {
        match self {
            StreamEventKind::Bound => "bound",
            StreamEventKind::BindFailed => "bind_failed",
            StreamEventKind::InterceptedAtMount => "intercepted_at_mount",
            StreamEventKind::RegisteredAddon => "registered_addon",
            StreamEventKind::ReplacedLate => "replaced_late",
            StreamEventKind::SkippedLoaded => "skipped_loaded",
            StreamEventKind::SyncError => "sync_error",
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StreamSyncAction {
    #[default]
    None = 0,
    RegisterAddon = 1,
    ReplaceLate = 2,
    SkipLoaded = 3,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamEntry {
    pub local_utf8_path: String,
    pub stem: String,
    pub ext: String,
    pub file_size: u64,
    pub file_type_id: u32,
    pub hash32: u32,
    pub hash64: u64,
    pub raw_entry_idx: u16,
    pub str_index: u32,
    pub is_resource: bool,
    pub state: StreamEntryState,
}

impl Default for StreamEntry {
    fn default() -> Self {
        StreamEntry {
            local_utf8_path: String::new(),
            stem: String::new(),
            ext: String::new(),
            file_size: 0,
            file_type_id: K_INVALID_FILE_TYPE_ID,
            hash32: 0,
            hash64: 0,
            raw_entry_idx: K_INVALID_RAW_ENTRY_INDEX,
            str_index: K_INVALID_STR_INDEX,
            is_resource: false,
            state: StreamEntryState::Pending,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StreamScanStats {
    pub file_count: usize,
    pub skipped_ignored: usize,
    pub skipped_symlinks: usize,
    pub skipped_long_paths: usize,
    pub skipped_invalid_paths: usize,
    pub total_bytes: u64,
    pub root_exists: bool,
    pub hit_file_limit: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StreamCounters {
    pub register_calls_seen: u64,
    pub mount_intercepts: u64,
    pub addons_registered: u64,
    pub late_replacements: u64,
    pub skipped_loaded: u64,
    pub bind_failures: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StreamStateCounts {
    pub total: usize,
    pub pending: usize,
    pub bound_to_raw: usize,
    pub intercepted_at_mount: usize,
    pub registered_addon: usize,
    pub replaced_late: usize,
    pub skipped_loaded: usize,
    pub failed: usize,
}

impl StreamStateCounts {
    pub fn active_bound(&self) -> usize {
        self.bound_to_raw
            + self.intercepted_at_mount
            + self.registered_addon
            + self.replaced_late
            + self.skipped_loaded
    }
}

pub fn format_layer2_menu_status(
    st: &StreamScanStats,
    sc: &StreamStateCounts,
    hook_active: bool,
    hook_failed: bool,
    enabled: bool,
) -> String {
    let hook_str = if hook_active {
        "active"
    } else if hook_failed {
        "failed"
    } else {
        "deferred"
    };
    let bound = sc.active_bound();
    let total = if sc.total > 0 { sc.total } else { st.file_count };
    if !enabled {
        format!(
            "L2 Stream: OFF ({}) | {} bound, {} failed",
            hook_str, bound, sc.failed
        )
    } else {
        format!(
            "L2 Stream: {} | {} bound, {} failed ({} files)",
            hook_str, bound, sc.failed, total
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct StreamHash32Key {
    pub file_type_id: u32,
    pub hash32: u32,
}

impl Default for StreamHash32Key {
    fn default() -> Self {
        StreamHash32Key {
            file_type_id: K_INVALID_FILE_TYPE_ID,
            hash32: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct StreamHash64Key {
    pub file_type_id: u32,
    pub hash64: u64,
}

impl Default for StreamHash64Key {
    fn default() -> Self {
        StreamHash64Key {
            file_type_id: K_INVALID_FILE_TYPE_ID,
            hash64: 0,
        }
    }
}

fn splitmix_finish(mut v: u64) -> usize {
    v ^= v >> 30;
    v = v.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    v ^= v >> 27;
    v = v.wrapping_mul(0x94D0_49BB_1331_11EB);
    v ^= v >> 31;
    v as usize
}

pub fn hash32_key(key: &StreamHash32Key) -> usize {
    let v = ((key.file_type_id as u64) << 32) | key.hash32 as u64;
    splitmix_finish(v)
}

pub fn hash64_key(key: &StreamHash64Key) -> usize {
    let v = key.hash64 ^ (key.file_type_id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    splitmix_finish(v)
}

pub fn to_lower_ascii_char(ch: char) -> char {
    if ch.is_ascii_uppercase() {
        ((ch as u8) + (b'a' - b'A')) as char
    } else {
        ch
    }
}

pub fn to_lower_ascii(text: &str) -> String {
    text.chars().map(to_lower_ascii_char).collect()
}

pub fn add_bytes_saturating(total: u64, delta: u64) -> u64 {
    total.saturating_add(delta)
}

pub fn has_control_chars(text: &str) -> bool {
    text.bytes().any(|b| b < 0x20 || b == 0x7F)
}

pub fn has_parent_traversal_segment(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut pos = 0usize;
    while pos < bytes.len() {
        let mut sep = pos;
        while sep < bytes.len() && bytes[sep] != b'/' && bytes[sep] != b'\\' {
            sep += 1;
        }
        if &bytes[pos..sep] == b".." {
            return true;
        }
        pos = if sep < bytes.len() { sep + 1 } else { bytes.len() };
    }
    false
}

pub fn is_ignored_stream_file(stem: &str, ext: &str) -> bool {
    let ext = ext.strip_prefix('.').unwrap_or(ext);
    let ext_lower = to_lower_ascii(ext);
    if ext_lower == "txt" || ext_lower == "md" || ext_lower == "ini" {
        return true;
    }
    let stem_lower = to_lower_ascii(stem);
    stem_lower == "readme" && ext_lower.is_empty()
}

pub fn is_early_addon_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    let Some(leaf) = path.rfind(|c| c == '/' || c == '\\') else {
        return false;
    };
    if leaf == 0 || leaf + 1 >= bytes.len() {
        return false;
    }
    let sep = path[..leaf].rfind(|c| c == '/' || c == '\\');
    let start = match sep {
        Some(i) => i + 1,
        None => 0,
    };
    let parent = &bytes[start..leaf];
    parent.len() == 5
        && parent
            .iter()
            .zip(b"addon")
            .all(|(a, b)| a.to_ascii_lowercase() == *b)
}

pub fn parse_stream_relative_path(
    rel_path: &str,
    out_stem: &mut String,
    out_ext: &mut String,
) -> bool {
    out_stem.clear();
    out_ext.clear();
    let mut leaf = "";
    let bytes = rel_path.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;
    while i <= bytes.len() {
        if i == bytes.len() || bytes[i] == b'/' || bytes[i] == b'\\' {
            let part = &rel_path[start..i];
            if !part.is_empty() && part != "." && part != "/" && part != "\\" {
                if part == ".." || has_control_chars(part) {
                    return false;
                }
                leaf = part;
            }
            start = i + 1;
        }
        i += 1;
    }
    if leaf.is_empty() {
        return false;
    }
    let Some(dot) = leaf.rfind('.') else {
        return false;
    };
    if dot == 0 || dot + 1 >= leaf.len() {
        return false;
    }
    let stem = to_lower_ascii(&leaf[..dot]);
    let ext = to_lower_ascii(&leaf[dot + 1..]);
    if stem.is_empty() || ext.is_empty() {
        return false;
    }
    *out_stem = stem;
    *out_ext = ext;
    true
}

fn file_name_of(path: &str) -> &str {
    match path.rfind(|c| c == '/' || c == '\\') {
        Some(i) => &path[i + 1..],
        None => path,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalkEntry {
    pub full_path: String,
    pub rel_path: Option<String>,
    pub symlink: bool,
    pub regular: bool,
    pub file_size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamSyncPlan {
    pub action: StreamSyncAction,
    pub local_idx: u32,
    pub str_index: u32,
}

impl Default for StreamSyncPlan {
    fn default() -> Self {
        StreamSyncPlan {
            action: StreamSyncAction::None,
            local_idx: K_INVALID_LOCAL_SLOT,
            str_index: K_INVALID_STR_INDEX,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamAssetMeta {
    pub file_type_id: u32,
    pub hash32: u32,
    pub hash64: u64,
    pub is_resource: bool,
}

impl Default for StreamAssetMeta {
    fn default() -> Self {
        StreamAssetMeta {
            file_type_id: K_INVALID_FILE_TYPE_ID,
            hash32: 0,
            hash64: 0,
            is_resource: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StreamSyncSummary {
    pub bound_now: usize,
    pub addons_registered: usize,
    pub late_replacements: usize,
    pub skipped_loaded: usize,
    pub failures: usize,
    pub not_ready: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverrideMatch {
    pub raw_entry_idx: u16,
    pub entry_idx: usize,
    pub local_utf8_path: String,
    pub generation: u64,
}

pub trait Host {
    fn weakly_canonical(&mut self, path: &str) -> Option<String>;
    fn exists(&mut self, path: &str) -> bool;
    fn is_directory(&mut self, path: &str) -> bool;
    fn walk_files(&mut self, root: &str) -> Vec<WalkEntry>;
    fn emit_event(&mut self, kind: StreamEventKind, path: &str, detail: &str);
    fn bind_raw_file(&mut self, local_utf8_path: &str) -> (u16, StreamAssetMeta);
    fn query_collection_asset(&mut self, handle: u32) -> Option<StreamAssetMeta>;
    fn call_register_streaming_file(&mut self, handle: u32, out_str_index: &mut u32) -> bool;
    fn find_existing_slot(
        &mut self,
        file_type_id: u32,
        hash32: u32,
        hash64: u64,
        out_local_idx: &mut u32,
        out_str_index: &mut u32,
    ) -> bool;
    fn is_loaded(&mut self, str_index: u32) -> bool;
    fn replace_object_handle(&mut self, str_index: u32, raw_handle: u32, is_resource: bool);
}

pub fn is_path_within_root<H: Host + ?Sized>(
    host: &mut H,
    candidate: &str,
    canonical_root: &str,
) -> bool {
    if canonical_root.is_empty() {
        return false;
    }
    let Some(canon_cand) = host.weakly_canonical(candidate) else {
        return false;
    };
    let root = Path::new(canonical_root);
    let cand = Path::new(&canon_cand);
    let mut c = cand.components();
    for r in root.components() {
        match c.next() {
            Some(component) if component == r => {}
            _ => return false,
        }
    }
    true
}

pub struct StreamSyncGuard {
    flag: Option<Arc<AtomicBool>>,
}

impl StreamSyncGuard {
    pub fn acquired(&self) -> bool {
        self.flag.is_some()
    }
}

impl Drop for StreamSyncGuard {
    fn drop(&mut self) {
        if let Some(flag) = self.flag.take() {
            flag.store(false, Ordering::Release);
        }
    }
}

pub struct StreamIndex {
    syncing: Arc<AtomicBool>,
    entries: Vec<StreamEntry>,
    hash32_map: BTreeMap<StreamHash32Key, usize>,
    hash64_map: BTreeMap<StreamHash64Key, usize>,
    last_stats: StreamScanStats,
    stream_root: String,
    enabled: bool,
    bound_count: u32,
    generation: u64,
    counters: StreamCounters,
}

impl Default for StreamIndex {
    fn default() -> Self {
        Self::new()
    }
}

impl StreamIndex {
    pub fn new() -> Self {
        StreamIndex {
            syncing: Arc::new(AtomicBool::new(false)),
            entries: Vec::new(),
            hash32_map: BTreeMap::new(),
            hash64_map: BTreeMap::new(),
            last_stats: StreamScanStats::default(),
            stream_root: String::new(),
            enabled: true,
            bound_count: 0,
            generation: 0,
            counters: StreamCounters::default(),
        }
    }

    pub fn try_sync(&self) -> StreamSyncGuard {
        let acquired = self
            .syncing
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_ok();
        StreamSyncGuard {
            flag: if acquired {
                Some(self.syncing.clone())
            } else {
                None
            },
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn has_bound_entries(&self) -> bool {
        self.bound_count > 0
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn scan<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        stream_root: &str,
    ) -> StreamScanStats {
        self.scan_limit(host, stream_root, K_DEFAULT_MAX_FILES)
    }

    pub fn scan_limit<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        stream_root: &str,
        max_files: usize,
    ) -> StreamScanStats {
        let mut stats = StreamScanStats::default();
        let mut next_entries = Vec::new();
        let scan_root = host
            .weakly_canonical(stream_root)
            .unwrap_or_else(|| stream_root.to_string());
        let exists = host.exists(&scan_root);
        if !exists || !host.is_directory(&scan_root) {
            self.entries.clear();
            self.hash32_map.clear();
            self.hash64_map.clear();
            self.bound_count = 0;
            self.generation = self.generation.wrapping_add(1);
            self.last_stats = stats.clone();
            self.stream_root = scan_root;
            return stats;
        }
        stats.root_exists = true;
        let walked = host.walk_files(&scan_root);
        for item in walked {
            if item.symlink {
                stats.skipped_symlinks += 1;
                continue;
            }
            if item.regular {
                if next_entries.len() >= max_files {
                    stats.hit_file_limit = true;
                    break;
                }
                if !is_path_within_root(host, &item.full_path, &scan_root) {
                    stats.skipped_symlinks += 1;
                    continue;
                }
                let rel = match item.rel_path.as_deref() {
                    Some(r) if !r.is_empty() => r,
                    _ => {
                        stats.skipped_invalid_paths += 1;
                        continue;
                    }
                };
                let mut stem = String::new();
                let mut ext = String::new();
                if !parse_stream_relative_path(rel, &mut stem, &mut ext) {
                    let leaf_name = file_name_of(&item.full_path);
                    if is_ignored_stream_file(leaf_name, "") {
                        stats.skipped_ignored += 1;
                    } else {
                        stats.skipped_invalid_paths += 1;
                    }
                    continue;
                }
                if is_ignored_stream_file(&stem, &ext) {
                    stats.skipped_ignored += 1;
                    continue;
                }
                let utf8_local = item.full_path;
                if utf8_local.is_empty()
                    || has_control_chars(&utf8_local)
                    || has_parent_traversal_segment(&utf8_local)
                {
                    stats.skipped_invalid_paths += 1;
                    continue;
                }
                if utf8_local.len() > K_STREAM_MAX_PATH_BYTES {
                    stats.skipped_long_paths += 1;
                    continue;
                }
                let valid_size = item.file_size.unwrap_or(0);
                stats.total_bytes = add_bytes_saturating(stats.total_bytes, valid_size);
                next_entries.push(StreamEntry {
                    local_utf8_path: utf8_local,
                    stem,
                    ext,
                    file_size: valid_size,
                    state: StreamEntryState::Pending,
                    ..Default::default()
                });
            }
        }
        next_entries.sort_by(|a, b| a.local_utf8_path.cmp(&b.local_utf8_path));
        stats.file_count = next_entries.len();
        self.entries = next_entries;
        self.hash32_map.clear();
        self.hash64_map.clear();
        self.bound_count = 0;
        self.generation = self.generation.wrapping_add(1);
        self.last_stats = stats.clone();
        self.stream_root = scan_root;
        stats
    }

    pub fn add_entry(
        &mut self,
        local_utf8_path: String,
        stem: &str,
        ext: &str,
        file_size: u64,
    ) -> Option<usize> {
        if local_utf8_path.is_empty()
            || local_utf8_path.len() > K_STREAM_MAX_PATH_BYTES
            || has_control_chars(&local_utf8_path)
            || has_parent_traversal_segment(&local_utf8_path)
        {
            return None;
        }
        let ext = ext.strip_prefix('.').unwrap_or(ext);
        if stem.is_empty()
            || ext.is_empty()
            || stem.contains('/')
            || stem.contains('\\')
            || ext.contains('/')
            || ext.contains('\\')
            || ext.contains('.')
            || has_control_chars(stem)
            || has_control_chars(ext)
            || is_ignored_stream_file(stem, ext)
        {
            return None;
        }
        let item = StreamEntry {
            local_utf8_path,
            stem: to_lower_ascii(stem),
            ext: to_lower_ascii(ext),
            file_size,
            state: StreamEntryState::Pending,
            ..Default::default()
        };
        let idx = self.entries.len();
        self.entries.push(item);
        self.last_stats.file_count = self.entries.len();
        self.last_stats.total_bytes =
            add_bytes_saturating(self.last_stats.total_bytes, file_size);
        Some(idx)
    }

    pub fn bind_entry(
        &mut self,
        entry_idx: usize,
        raw_entry_idx: u16,
        file_type_id: u32,
        hash32: u32,
        hash64: u64,
        is_resource: bool,
    ) -> bool {
        if raw_entry_idx == K_INVALID_RAW_ENTRY_INDEX || file_type_id >= K_INVALID_FILE_TYPE_ID {
            return false;
        }
        self.bind_entry_locked(
            entry_idx,
            raw_entry_idx,
            file_type_id,
            hash32,
            hash64,
            is_resource,
        )
    }

    pub fn bind_entry_if_generation(
        &mut self,
        expected_generation: u64,
        entry_idx: usize,
        raw_entry_idx: u16,
        file_type_id: u32,
        hash32: u32,
        hash64: u64,
        is_resource: bool,
    ) -> bool {
        if raw_entry_idx == K_INVALID_RAW_ENTRY_INDEX || file_type_id >= K_INVALID_FILE_TYPE_ID {
            return false;
        }
        if self.generation != expected_generation {
            return false;
        }
        self.bind_entry_locked(
            entry_idx,
            raw_entry_idx,
            file_type_id,
            hash32,
            hash64,
            is_resource,
        )
    }

    pub fn mark_entry_state(
        &mut self,
        entry_idx: usize,
        state: StreamEntryState,
        str_index: u32,
    ) {
        if entry_idx >= self.entries.len() {
            return;
        }
        self.entries[entry_idx].state = state;
        if str_index != K_INVALID_STR_INDEX {
            self.entries[entry_idx].str_index = str_index;
        }
    }

    pub fn mark_entry_state_if_generation(
        &mut self,
        expected_generation: u64,
        entry_idx: usize,
        state: StreamEntryState,
        str_index: u32,
    ) {
        if self.generation != expected_generation || entry_idx >= self.entries.len() {
            return;
        }
        self.entries[entry_idx].state = state;
        if str_index != K_INVALID_STR_INDEX {
            self.entries[entry_idx].str_index = str_index;
        }
    }

    pub fn lookup_by_hash32(&self, file_type_id: u32, hash32: u32) -> Option<(u16, usize)> {
        if !self.enabled || file_type_id >= K_INVALID_FILE_TYPE_ID || hash32 == 0 {
            return None;
        }
        let idx = *self.hash32_map.get(&StreamHash32Key { file_type_id, hash32 })?;
        if idx >= self.entries.len() {
            return None;
        }
        let entry = &self.entries[idx];
        if entry.raw_entry_idx == K_INVALID_RAW_ENTRY_INDEX {
            return None;
        }
        Some((entry.raw_entry_idx, idx))
    }

    pub fn lookup_by_hash64(&self, file_type_id: u32, hash64: u64) -> Option<(u16, usize)> {
        if !self.enabled || file_type_id >= K_INVALID_FILE_TYPE_ID || hash64 == 0 {
            return None;
        }
        let idx = *self.hash64_map.get(&StreamHash64Key { file_type_id, hash64 })?;
        if idx >= self.entries.len() {
            return None;
        }
        let entry = &self.entries[idx];
        if entry.raw_entry_idx == K_INVALID_RAW_ENTRY_INDEX {
            return None;
        }
        Some((entry.raw_entry_idx, idx))
    }

    pub fn lookup_override(
        &self,
        file_type_id: u32,
        hash32: u32,
        hash64: u64,
    ) -> Option<OverrideMatch> {
        if !self.enabled || file_type_id >= K_INVALID_FILE_TYPE_ID || self.bound_count == 0 {
            return None;
        }
        let mut matched_idx = self.entries.len();
        if hash64 != 0 {
            if let Some(&idx) = self.hash64_map.get(&StreamHash64Key { file_type_id, hash64 }) {
                matched_idx = idx;
            }
        }
        if matched_idx >= self.entries.len() && hash32 != 0 {
            if let Some(&idx) = self.hash32_map.get(&StreamHash32Key { file_type_id, hash32 }) {
                matched_idx = idx;
            }
        }
        if matched_idx >= self.entries.len() {
            return None;
        }
        let entry = &self.entries[matched_idx];
        if entry.raw_entry_idx == K_INVALID_RAW_ENTRY_INDEX {
            return None;
        }
        Some(OverrideMatch {
            raw_entry_idx: entry.raw_entry_idx,
            entry_idx: matched_idx,
            local_utf8_path: entry.local_utf8_path.clone(),
            generation: self.generation,
        })
    }

    pub fn snapshot_entries(&self) -> (Vec<StreamEntry>, u64) {
        (self.entries.clone(), self.generation)
    }

    pub fn get_entry(&self, entry_idx: usize, expected_generation: Option<u64>) -> Option<StreamEntry> {
        if entry_idx >= self.entries.len() {
            return None;
        }
        if let Some(generation) = expected_generation {
            if self.generation != generation {
                return None;
            }
        }
        Some(self.entries[entry_idx].clone())
    }

    pub fn size(&self) -> usize {
        self.entries.len()
    }

    pub fn stats(&self) -> StreamScanStats {
        self.last_stats.clone()
    }

    pub fn stream_root(&self) -> String {
        self.stream_root.clone()
    }

    pub fn state_counts(&self) -> StreamStateCounts {
        let mut out = StreamStateCounts {
            total: self.entries.len(),
            ..Default::default()
        };
        for entry in &self.entries {
            match entry.state {
                StreamEntryState::Pending => out.pending += 1,
                StreamEntryState::BoundToRaw => out.bound_to_raw += 1,
                StreamEntryState::InterceptedAtMount => out.intercepted_at_mount += 1,
                StreamEntryState::RegisteredAddon => out.registered_addon += 1,
                StreamEntryState::ReplacedLate => out.replaced_late += 1,
                StreamEntryState::SkippedLoaded => out.skipped_loaded += 1,
                StreamEntryState::Failed => out.failed += 1,
            }
        }
        out
    }

    pub fn counters(&self) -> StreamCounters {
        self.counters
    }

    pub fn record_register_call(&mut self) {
        self.counters.register_calls_seen = self.counters.register_calls_seen.wrapping_add(1);
    }

    pub fn record_mount_intercept(&mut self) {
        self.counters.mount_intercepts = self.counters.mount_intercepts.wrapping_add(1);
    }

    pub fn record_addon_registered(&mut self) {
        self.counters.addons_registered = self.counters.addons_registered.wrapping_add(1);
    }

    pub fn record_late_replacement(&mut self) {
        self.counters.late_replacements = self.counters.late_replacements.wrapping_add(1);
    }

    pub fn record_skipped_loaded(&mut self) {
        self.counters.skipped_loaded = self.counters.skipped_loaded.wrapping_add(1);
    }

    pub fn record_bind_failure(&mut self) {
        self.counters.bind_failures = self.counters.bind_failures.wrapping_add(1);
    }

    pub fn reset_counters(&mut self) {
        self.counters = StreamCounters::default();
    }

    fn bind_entry_locked(
        &mut self,
        entry_idx: usize,
        raw_entry_idx: u16,
        file_type_id: u32,
        hash32: u32,
        hash64: u64,
        is_resource: bool,
    ) -> bool {
        if entry_idx >= self.entries.len() || (hash32 == 0 && hash64 == 0) {
            return false;
        }
        let (was_bound, old_type, old_hash32, old_hash64) = {
            let entry = &self.entries[entry_idx];
            (
                entry.raw_entry_idx != K_INVALID_RAW_ENTRY_INDEX,
                entry.file_type_id,
                entry.hash32,
                entry.hash64,
            )
        };
        if was_bound {
            if old_hash32 != 0 {
                let key = StreamHash32Key {
                    file_type_id: old_type,
                    hash32: old_hash32,
                };
                if self.hash32_map.get(&key) == Some(&entry_idx) {
                    self.hash32_map.remove(&key);
                }
            }
            if old_hash64 != 0 {
                let key = StreamHash64Key {
                    file_type_id: old_type,
                    hash64: old_hash64,
                };
                if self.hash64_map.get(&key) == Some(&entry_idx) {
                    self.hash64_map.remove(&key);
                }
            }
        }
        {
            let entry = &mut self.entries[entry_idx];
            entry.raw_entry_idx = raw_entry_idx;
            entry.file_type_id = file_type_id;
            entry.hash32 = hash32;
            entry.hash64 = hash64;
            entry.is_resource = is_resource;
            if entry.state == StreamEntryState::Pending || entry.state == StreamEntryState::Failed
            {
                entry.state = StreamEntryState::BoundToRaw;
            }
        }
        if hash32 != 0 {
            self.hash32_map
                .insert(StreamHash32Key { file_type_id, hash32 }, entry_idx);
        }
        if hash64 != 0 {
            self.hash64_map
                .insert(StreamHash64Key { file_type_id, hash64 }, entry_idx);
        }
        if !was_bound {
            self.bound_count = self.bound_count.wrapping_add(1);
        }
        true
    }
}

pub fn plan_stream_sync(local_idx: u32, str_index: u32, is_loaded: bool) -> StreamSyncPlan {
    let action = if local_idx == K_INVALID_LOCAL_SLOT {
        StreamSyncAction::RegisterAddon
    } else if str_index == K_INVALID_STR_INDEX {
        StreamSyncAction::None
    } else if !is_loaded {
        StreamSyncAction::ReplaceLate
    } else {
        StreamSyncAction::SkipLoaded
    };
    StreamSyncPlan {
        action,
        local_idx,
        str_index,
    }
}

#[derive(Debug, Default)]
pub struct EarlyAddonRetry {
    generation: u64,
    pending: Vec<usize>,
    prepared: bool,
}

impl EarlyAddonRetry {
    pub fn prepared(&self, index: &StreamIndex) -> bool {
        self.prepared && self.generation == index.generation()
    }

    pub fn reconcile<F>(&mut self, index: &mut StreamIndex, mut reconcile_entry: F)
    where
        F: FnMut(&mut StreamIndex, u64, usize, &StreamEntry) -> bool,
    {
        if !self.prepared(index) {
            self.pending.clear();
            let (snapshot, generation) = index.snapshot_entries();
            self.generation = generation;
            for (i, entry) in snapshot.iter().enumerate() {
                if is_early_addon_path(&entry.local_utf8_path)
                    && reconcile_entry(index, self.generation, i, entry)
                {
                    self.pending.push(i);
                }
            }
            self.prepared = true;
            return;
        }
        let generation = self.generation;
        let old = std::mem::take(&mut self.pending);
        let mut kept = Vec::with_capacity(old.len());
        for i in old {
            let Some(entry) = index.get_entry(i, Some(generation)) else {
                continue;
            };
            if reconcile_entry(index, generation, i, &entry) {
                kept.push(i);
            }
        }
        self.pending = kept;
    }
}

#[derive(Debug, Default)]
pub struct StreamRouter {
    early_addons: bool,
    early_addon_retry: EarlyAddonRetry,
}

impl StreamRouter {
    pub fn new() -> Self {
        StreamRouter {
            early_addons: false,
            early_addon_retry: EarlyAddonRetry::default(),
        }
    }

    pub fn bind_pending<H: Host + ?Sized>(
        &mut self,
        index: &mut StreamIndex,
        host: &mut H,
        mut out_failures: Option<&mut usize>,
    ) -> usize {
        if let Some(failures) = out_failures.as_deref_mut() {
            *failures = 0;
        }
        let (snapshot, generation) = index.snapshot_entries();
        let mut bound = 0usize;
        let mut failed = 0usize;
        for (i, entry) in snapshot.iter().enumerate() {
            if entry.state != StreamEntryState::Pending {
                continue;
            }
            let (raw_idx, meta) = host.bind_raw_file(&entry.local_utf8_path);
            if raw_idx == K_INVALID_RAW_ENTRY_INDEX
                || meta.file_type_id >= K_INVALID_FILE_TYPE_ID
                || (meta.hash32 == 0 && meta.hash64 == 0)
            {
                index.mark_entry_state_if_generation(
                    generation,
                    i,
                    StreamEntryState::Failed,
                    K_INVALID_STR_INDEX,
                );
                index.record_bind_failure();
                failed += 1;
                let reason = if raw_idx == K_INVALID_RAW_ENTRY_INDEX {
                    "RawStreamer::GetEntryIndex failed"
                } else if meta.file_type_id >= K_INVALID_FILE_TYPE_ID {
                    "unknown streaming file type ID"
                } else {
                    "asset has zero hash32 and hash64"
                };
                host.emit_event(StreamEventKind::BindFailed, &entry.local_utf8_path, reason);
                continue;
            }
            if index.bind_entry_if_generation(
                generation,
                i,
                raw_idx,
                meta.file_type_id,
                meta.hash32,
                meta.hash64,
                meta.is_resource,
            ) {
                bound += 1;
                host.emit_event(
                    StreamEventKind::Bound,
                    &entry.local_utf8_path,
                    "bound to RawStreamer collection 0",
                );
            }
        }
        if let Some(failures) = out_failures {
            *failures = failed;
        }
        bound
    }

    pub fn register_addons_at_next_mount(&mut self) {
        self.early_addons = true;
    }

    pub fn early_addons_armed(&self) -> bool {
        self.early_addons
    }

    pub fn on_register_streaming_file<H: Host + ?Sized>(
        &mut self,
        index: &mut StreamIndex,
        host: &mut H,
        handle: u32,
        out_str_index: &mut u32,
    ) -> bool {
        *out_str_index = K_INVALID_STR_INDEX;
        if (handle >> 16) != 0 && index.enabled() && self.early_addons {
            self.early_addons = false;
            let sync = self.sync_pending(index, host, true);
            if sync.not_ready > 0 {
                self.early_addons = true;
            }
        }
        let mut effective_handle = handle;
        let mut intercepted = false;
        let mut matched_entry_idx = 0usize;
        let mut matched_generation = 0u64;
        let mut matched_path = String::new();
        if index.enabled() {
            index.record_register_call();
            if (handle >> 16) != 0 && index.has_bound_entries() {
                if let Some(meta) = host.query_collection_asset(handle) {
                    if meta.file_type_id < K_INVALID_FILE_TYPE_ID {
                        if let Some(hit) = index.lookup_override(
                            meta.file_type_id,
                            meta.hash32,
                            meta.hash64,
                        ) {
                            effective_handle = hit.raw_entry_idx as u32;
                            intercepted = true;
                            matched_entry_idx = hit.entry_idx;
                            matched_generation = hit.generation;
                            matched_path = hit.local_utf8_path;
                        }
                    }
                }
            }
        }
        let ok = host.call_register_streaming_file(effective_handle, &mut *out_str_index);
        if intercepted {
            if ok {
                index.mark_entry_state_if_generation(
                    matched_generation,
                    matched_entry_idx,
                    StreamEntryState::InterceptedAtMount,
                    *out_str_index,
                );
                index.record_mount_intercept();
                host.emit_event(
                    StreamEventKind::InterceptedAtMount,
                    &matched_path,
                    "swapped packfile handle to RawStreamer collection 0 at mount",
                );
            } else {
                index.mark_entry_state_if_generation(
                    matched_generation,
                    matched_entry_idx,
                    StreamEntryState::Failed,
                    K_INVALID_STR_INDEX,
                );
                host.emit_event(
                    StreamEventKind::SyncError,
                    &matched_path,
                    "RegisterStreamingFile failed for mount-intercepted override",
                );
            }
        }
        ok
    }

    pub fn sync_pending<H: Host + ?Sized>(
        &mut self,
        index: &mut StreamIndex,
        host: &mut H,
        early_addons_only: bool,
    ) -> StreamSyncSummary {
        let mut summary = StreamSyncSummary::default();
        if !index.enabled() {
            return summary;
        }
        let sync = index.try_sync();
        if !sync.acquired() {
            summary.not_ready = if early_addons_only { 1 } else { 0 };
            return summary;
        }
        if !early_addons_only || !self.early_addon_retry.prepared(index) {
            let mut failures = summary.failures;
            summary.bound_now = self.bind_pending(index, host, Some(&mut failures));
            summary.failures = failures;
        }
        let mut reconcile = |index: &mut StreamIndex,
                             generation: u64,
                             i: usize,
                             entry: &StreamEntry|
         -> bool {
            if entry.state != StreamEntryState::BoundToRaw
                || entry.raw_entry_idx == K_INVALID_RAW_ENTRY_INDEX
                || entry.file_type_id >= K_INVALID_FILE_TYPE_ID
            {
                return false;
            }
            let mut local_idx = K_INVALID_LOCAL_SLOT;
            let mut str_index = K_INVALID_STR_INDEX;
            if !host.find_existing_slot(
                entry.file_type_id,
                entry.hash32,
                entry.hash64,
                &mut local_idx,
                &mut str_index,
            ) {
                summary.not_ready += 1;
                return true;
            }
            let loaded = if local_idx != K_INVALID_LOCAL_SLOT && str_index != K_INVALID_STR_INDEX {
                host.is_loaded(str_index)
            } else {
                false
            };
            let plan = plan_stream_sync(local_idx, str_index, loaded);
            if early_addons_only && plan.action != StreamSyncAction::RegisterAddon {
                return false;
            }
            match plan.action {
                StreamSyncAction::RegisterAddon => {
                    let mut new_str_index = K_INVALID_STR_INDEX;
                    if host.call_register_streaming_file(
                        entry.raw_entry_idx as u32,
                        &mut new_str_index,
                    ) {
                        index.mark_entry_state_if_generation(
                            generation,
                            i,
                            StreamEntryState::RegisteredAddon,
                            new_str_index,
                        );
                        index.record_addon_registered();
                        summary.addons_registered += 1;
                        host.emit_event(
                            StreamEventKind::RegisteredAddon,
                            &entry.local_utf8_path,
                            "registered brand-new add-on streaming asset",
                        );
                    } else {
                        index.mark_entry_state_if_generation(
                            generation,
                            i,
                            StreamEntryState::Failed,
                            K_INVALID_STR_INDEX,
                        );
                        summary.failures += 1;
                        host.emit_event(
                            StreamEventKind::SyncError,
                            &entry.local_utf8_path,
                            "RegisterStreamingFile failed for add-on asset",
                        );
                    }
                }
                StreamSyncAction::ReplaceLate => {
                    host.replace_object_handle(
                        plan.str_index,
                        entry.raw_entry_idx as u32,
                        entry.is_resource,
                    );
                    index.mark_entry_state_if_generation(
                        generation,
                        i,
                        StreamEntryState::ReplacedLate,
                        plan.str_index,
                    );
                    index.record_late_replacement();
                    summary.late_replacements += 1;
                    host.emit_event(
                        StreamEventKind::ReplacedLate,
                        &entry.local_utf8_path,
                        "rebound unloaded streaming slot to RawStreamer handle",
                    );
                }
                StreamSyncAction::SkipLoaded => {
                    index.mark_entry_state_if_generation(
                        generation,
                        i,
                        StreamEntryState::SkippedLoaded,
                        plan.str_index,
                    );
                    index.record_skipped_loaded();
                    summary.skipped_loaded += 1;
                    host.emit_event(
                        StreamEventKind::SkippedLoaded,
                        &entry.local_utf8_path,
                        "asset already loaded in streaming memory; skipped safely",
                    );
                }
                StreamSyncAction::None => {}
            }
            false
        };
        if early_addons_only {
            self.early_addon_retry.reconcile(index, &mut reconcile);
        } else {
            let (snapshot, generation) = index.snapshot_entries();
            for (i, entry) in snapshot.iter().enumerate() {
                reconcile(index, generation, i, entry);
            }
        }
        summary
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    struct Mock {
        canon: BTreeMap<String, String>,
        canon_fail: BTreeSet<String>,
        exists: BTreeSet<String>,
        dirs: BTreeSet<String>,
        walk: BTreeMap<String, Vec<WalkEntry>>,
        walk_calls: Vec<String>,
        events: Vec<(StreamEventKind, String, String)>,
        binds: BTreeMap<String, (u16, StreamAssetMeta)>,
        bind_calls: Vec<String>,
        collection: BTreeMap<u32, StreamAssetMeta>,
        collection_calls: Vec<u32>,
        register_fail: BTreeSet<u32>,
        register_str: BTreeMap<u32, u32>,
        register_calls: Vec<(u32, u32)>,
        slots: BTreeMap<(u32, u32, u64), (bool, u32, u32)>,
        slot_calls: Vec<(u32, u32, u64)>,
        loaded: BTreeSet<u32>,
        loaded_calls: Vec<u32>,
        replace_calls: Vec<(u32, u32, bool)>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                canon: BTreeMap::new(),
                canon_fail: BTreeSet::new(),
                exists: BTreeSet::new(),
                dirs: BTreeSet::new(),
                walk: BTreeMap::new(),
                walk_calls: Vec::new(),
                events: Vec::new(),
                binds: BTreeMap::new(),
                bind_calls: Vec::new(),
                collection: BTreeMap::new(),
                collection_calls: Vec::new(),
                register_fail: BTreeSet::new(),
                register_str: BTreeMap::new(),
                register_calls: Vec::new(),
                slots: BTreeMap::new(),
                slot_calls: Vec::new(),
                loaded: BTreeSet::new(),
                loaded_calls: Vec::new(),
                replace_calls: Vec::new(),
            }
        }

        fn add_dir(&mut self, path: &str) {
            self.exists.insert(path.to_string());
            self.dirs.insert(path.to_string());
        }

        fn add_walk(&mut self, root: &str, entry: WalkEntry) {
            self.walk.entry(root.to_string()).or_default().push(entry);
        }

        fn set_bind(&mut self, path: &str, raw: u16, meta: StreamAssetMeta) {
            self.binds.insert(path.to_string(), (raw, meta));
        }

        fn set_collection(&mut self, handle: u32, meta: StreamAssetMeta) {
            self.collection.insert(handle, meta);
        }

        fn fail_register(&mut self, handle: u32) {
            self.register_fail.insert(handle);
        }

        fn set_register_str(&mut self, handle: u32, str_index: u32) {
            self.register_str.insert(handle, str_index);
        }

        fn slot(
            &mut self,
            file_type_id: u32,
            hash32: u32,
            hash64: u64,
            ready: bool,
            local_idx: u32,
            str_index: u32,
        ) {
            self.slots.insert(
                (file_type_id, hash32, hash64),
                (ready, local_idx, str_index),
            );
        }

        fn set_loaded(&mut self, str_index: u32) {
            self.loaded.insert(str_index);
        }
    }

    impl Host for Mock {
        fn weakly_canonical(&mut self, path: &str) -> Option<String> {
            if let Some(canon) = self.canon.get(path) {
                return Some(canon.clone());
            }
            if self.canon_fail.contains(path) {
                None
            } else {
                Some(path.to_string())
            }
        }

        fn exists(&mut self, path: &str) -> bool {
            self.exists.contains(path)
        }

        fn is_directory(&mut self, path: &str) -> bool {
            self.dirs.contains(path)
        }

        fn walk_files(&mut self, root: &str) -> Vec<WalkEntry> {
            self.walk_calls.push(root.to_string());
            self.walk.get(root).cloned().unwrap_or_default()
        }

        fn emit_event(&mut self, kind: StreamEventKind, path: &str, detail: &str) {
            self.events
                .push((kind, path.to_string(), detail.to_string()));
        }

        fn bind_raw_file(&mut self, local_utf8_path: &str) -> (u16, StreamAssetMeta) {
            self.bind_calls.push(local_utf8_path.to_string());
            self.binds
                .get(local_utf8_path)
                .copied()
                .unwrap_or((K_INVALID_RAW_ENTRY_INDEX, StreamAssetMeta::default()))
        }

        fn query_collection_asset(&mut self, handle: u32) -> Option<StreamAssetMeta> {
            self.collection_calls.push(handle);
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
                .unwrap_or(0x1000u32.wrapping_add(handle));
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
            match self.slots.get(&(file_type_id, hash32, hash64)).copied() {
                Some((true, local_idx, str_index)) => {
                    *out_local_idx = local_idx;
                    *out_str_index = str_index;
                    true
                }
                _ => false,
            }
        }

        fn is_loaded(&mut self, str_index: u32) -> bool {
            self.loaded_calls.push(str_index);
            self.loaded.contains(&str_index)
        }

        fn replace_object_handle(&mut self, str_index: u32, raw_handle: u32, is_resource: bool) {
            self.replace_calls.push((str_index, raw_handle, is_resource));
        }
    }

    fn meta(file_type_id: u32, hash32: u32, hash64: u64, is_resource: bool) -> StreamAssetMeta {
        StreamAssetMeta {
            file_type_id,
            hash32,
            hash64,
            is_resource,
        }
    }

    fn file(full: &str, rel: &str, size: Option<u64>) -> WalkEntry {
        WalkEntry {
            full_path: full.to_string(),
            rel_path: Some(rel.to_string()),
            symlink: false,
            regular: true,
            file_size: size,
        }
    }

    fn link(full: &str, rel: &str) -> WalkEntry {
        WalkEntry {
            full_path: full.to_string(),
            rel_path: Some(rel.to_string()),
            symlink: true,
            regular: false,
            file_size: None,
        }
    }

    fn event(kind: StreamEventKind, path: &str, detail: &str) -> (StreamEventKind, String, String) {
        (kind, path.to_string(), detail.to_string())
    }

    #[test]
    fn constants_names_hashes_and_defaults_match_header() {
        assert_eq!(K_STREAM_MAX_PATH_BYTES, 250);
        assert_eq!(K_INVALID_RAW_ENTRY_INDEX, 0xFFFF);
        assert_eq!(K_INVALID_FILE_TYPE_ID, 0xFF);
        assert_eq!(K_INVALID_LOCAL_SLOT, 0x3FFFFF);
        assert_eq!(K_INVALID_STR_INDEX, 0xFFFF_FFFF);
        assert_eq!(K_RSC8_MAGIC, 0x3843_5352);
        assert_eq!(K_DEFAULT_MAX_FILES, 65536);
        let states = [
            (StreamEntryState::Pending, 0u8, "pending"),
            (StreamEntryState::BoundToRaw, 1, "bound_to_raw"),
            (StreamEntryState::InterceptedAtMount, 2, "intercepted_at_mount"),
            (StreamEntryState::RegisteredAddon, 3, "registered_addon"),
            (StreamEntryState::ReplacedLate, 4, "replaced_late"),
            (StreamEntryState::SkippedLoaded, 5, "skipped_loaded"),
            (StreamEntryState::Failed, 6, "failed"),
        ];
        for (state, raw, name) in states {
            assert_eq!(state as u8, raw);
            assert_eq!(state.name(), name);
        }
        assert_eq!(StreamEntryState::default(), StreamEntryState::Pending);
        let events = [
            (StreamEventKind::Bound, 0u8, "bound"),
            (StreamEventKind::BindFailed, 1, "bind_failed"),
            (StreamEventKind::InterceptedAtMount, 2, "intercepted_at_mount"),
            (StreamEventKind::RegisteredAddon, 3, "registered_addon"),
            (StreamEventKind::ReplacedLate, 4, "replaced_late"),
            (StreamEventKind::SkippedLoaded, 5, "skipped_loaded"),
            (StreamEventKind::SyncError, 6, "sync_error"),
        ];
        for (kind, raw, name) in events {
            assert_eq!(kind as u8, raw);
            assert_eq!(kind.name(), name);
        }
        assert_eq!(StreamSyncAction::None as u8, 0);
        assert_eq!(StreamSyncAction::RegisterAddon as u8, 1);
        assert_eq!(StreamSyncAction::ReplaceLate as u8, 2);
        assert_eq!(StreamSyncAction::SkipLoaded as u8, 3);
        assert_eq!(
            hash32_key(&StreamHash32Key {
                file_type_id: 3,
                hash32: 0x1234_5678,
            }),
            6_688_000_818_037_762_164usize
        );
        assert_eq!(
            hash64_key(&StreamHash64Key {
                file_type_id: 5,
                hash64: 0x0123_4567_89AB_CDEF,
            }),
            12_411_157_127_847_500_985usize
        );
        assert_eq!(
            StreamHash32Key::default(),
            StreamHash32Key {
                file_type_id: K_INVALID_FILE_TYPE_ID,
                hash32: 0
            }
        );
        assert_eq!(
            StreamHash64Key::default(),
            StreamHash64Key {
                file_type_id: K_INVALID_FILE_TYPE_ID,
                hash64: 0
            }
        );
        let entry = StreamEntry::default();
        assert!(entry.local_utf8_path.is_empty());
        assert!(entry.stem.is_empty());
        assert!(entry.ext.is_empty());
        assert_eq!(entry.file_size, 0);
        assert_eq!(entry.file_type_id, K_INVALID_FILE_TYPE_ID);
        assert_eq!(entry.hash32, 0);
        assert_eq!(entry.hash64, 0);
        assert_eq!(entry.raw_entry_idx, K_INVALID_RAW_ENTRY_INDEX);
        assert_eq!(entry.str_index, K_INVALID_STR_INDEX);
        assert!(!entry.is_resource);
        assert_eq!(entry.state, StreamEntryState::Pending);
        let asset = StreamAssetMeta::default();
        assert_eq!(asset.file_type_id, K_INVALID_FILE_TYPE_ID);
        assert_eq!(asset.hash32, 0);
        assert_eq!(asset.hash64, 0);
        assert!(!asset.is_resource);
        let plan = StreamSyncPlan::default();
        assert_eq!(plan.action, StreamSyncAction::None);
        assert_eq!(plan.local_idx, K_INVALID_LOCAL_SLOT);
        assert_eq!(plan.str_index, K_INVALID_STR_INDEX);
        let stats = StreamScanStats::default();
        assert_eq!(stats.file_count, 0);
        assert_eq!(stats.total_bytes, 0);
        assert!(!stats.root_exists);
        assert!(!stats.hit_file_limit);
        assert_eq!(StreamStateCounts::default().active_bound(), 0);
    }

    #[test]
    fn format_layer2_menu_status_exact_variants() {
        let sc = StreamStateCounts {
            total: 4,
            pending: 2,
            bound_to_raw: 1,
            intercepted_at_mount: 1,
            registered_addon: 1,
            replaced_late: 1,
            skipped_loaded: 1,
            failed: 3,
        };
        let st = StreamScanStats {
            file_count: 99,
            ..Default::default()
        };
        assert_eq!(sc.active_bound(), 5);
        assert_eq!(
            format_layer2_menu_status(&st, &sc, true, true, true),
            "L2 Stream: active | 5 bound, 3 failed (4 files)"
        );
        assert_eq!(
            format_layer2_menu_status(&st, &sc, false, true, true),
            "L2 Stream: failed | 5 bound, 3 failed (4 files)"
        );
        assert_eq!(
            format_layer2_menu_status(&st, &sc, false, false, true),
            "L2 Stream: deferred | 5 bound, 3 failed (4 files)"
        );
        let sc0 = StreamStateCounts {
            total: 0,
            failed: 2,
            bound_to_raw: 1,
            ..Default::default()
        };
        let st9 = StreamScanStats {
            file_count: 9,
            ..Default::default()
        };
        assert_eq!(
            format_layer2_menu_status(&st9, &sc0, false, false, false),
            "L2 Stream: OFF (deferred) | 1 bound, 2 failed"
        );
        assert_eq!(
            format_layer2_menu_status(&st9, &sc0, true, false, true),
            "L2 Stream: active | 1 bound, 2 failed (9 files)"
        );
        assert_eq!(
            format_layer2_menu_status(&st9, &sc0, false, true, false),
            "L2 Stream: OFF (failed) | 1 bound, 2 failed"
        );
    }

    #[test]
    fn text_helpers_boundaries() {
        assert_eq!(to_lower_ascii_char('A'), 'a');
        assert_eq!(to_lower_ascii_char('Z'), 'z');
        assert_eq!(to_lower_ascii_char('a'), 'a');
        assert_eq!(to_lower_ascii_char('['), '[');
        assert_eq!(to_lower_ascii_char('@'), '@');
        assert_eq!(to_lower_ascii("AZaz09"), "azaz09");
        assert_eq!(to_lower_ascii(r"a/b\c_Z"), r"a/b\c_z");
        assert_eq!(to_lower_ascii("\u{00c9}"), "\u{00c9}");
        assert_eq!(add_bytes_saturating(0, 5), 5);
        assert_eq!(add_bytes_saturating(10, 0), 10);
        assert_eq!(add_bytes_saturating(u64::MAX - 4, 5), u64::MAX);
        assert_eq!(add_bytes_saturating(u64::MAX, 7), u64::MAX);
        assert!(!has_control_chars(""));
        assert!(!has_control_chars("abc ~"));
        assert!(!has_control_chars("\u{0080}"));
        assert!(has_control_chars("\u{0000}"));
        assert!(has_control_chars("\u{001f}"));
        assert!(has_control_chars("\n"));
        assert!(has_control_chars("\u{007f}"));
        for path in ["..", "a/../b", r"a\..\b", "/..", "a/..", r"a\..", "../x", "x/.."] {
            assert!(has_parent_traversal_segment(path), "{path}");
        }
        for path in ["", "a", "...", "a/..b", "a/.", "a/..x/b", "a..", "..a/b", "a/b..c"] {
            assert!(!has_parent_traversal_segment(path), "{path}");
        }
    }

    #[test]
    fn ignored_and_addon_path_rules() {
        for (stem, ext) in [
            ("readme", ""),
            ("README", ""),
            ("ReadMe", "."),
            ("readme", "txt"),
            ("notes", "TXT"),
            ("a", ".md"),
            ("b", "ini"),
            ("b", ".INI"),
            ("anything", ".txt"),
            ("", "txt"),
        ] {
            assert!(is_ignored_stream_file(stem, ext), "{stem}.{ext}");
        }
        for (stem, ext) in [
            ("readme", "bin"),
            ("README", ".zdr"),
            ("other", ""),
            ("readme2", ""),
            ("readme", "..txt"),
            ("readme", "zdr"),
            ("notes", ".text"),
            ("anything", "..md"),
            ("notes", "..md"),
        ] {
            assert!(!is_ignored_stream_file(stem, ext), "{stem}.{ext}");
        }
        assert!(is_ignored_stream_file("readme", "."));
        for path in [
            "addon/a.zdr",
            "x/addon/a.zdr",
            "/addon/a",
            r"ADDON\x",
            "a/AdDoN/x",
            "addon/sub",
        ] {
            assert!(is_early_addon_path(path), "{path}");
        }
        for path in [
            "",
            "addon",
            "addon/",
            "/addon/",
            "x/addon",
            "addonx/a",
            "x/addon2/a",
            "x/addon/y/z",
            "/a",
        ] {
            assert!(!is_early_addon_path(path), "{path}");
        }
    }

    #[test]
    fn relative_path_parse_rules() {
        fn parsed(rel: &str) -> (bool, String, String) {
            let mut stem = "old".to_string();
            let mut ext = "old".to_string();
            let ok = parse_stream_relative_path(rel, &mut stem, &mut ext);
            (ok, stem, ext)
        }
        for (rel, stem, ext) in [
            ("cars/a.ZDR", "a", "zdr"),
            ("cars/vans/B.ZTyp", "b", "ztyp"),
            ("a.b.c", "a.b", "c"),
            ("./a/./b.zdr", "b", "zdr"),
            (concat!("a/", "/b.zdr"), "b", "zdr"),
            (r"a\b.zdr", "b", "zdr"),
            ("dir./a.zdr", "a", "zdr"),
            (".hidden.zdr", ".hidden", "zdr"),
            ("a/b.c.d", "b.c", "d"),
            ("a/b.zdr/", "b", "zdr"),
            (r"C:\streams\b.zdr", "b", "zdr"),
        ] {
            assert_eq!(parsed(rel), (true, stem.to_string(), ext.to_string()), "{rel}");
        }
        for rel in [
            "",
            "/",
            r"\",
            ".",
            "..",
            "../a.zdr",
            "a/../b.zdr",
            "a/..",
            "a",
            "a/.",
            "a/b.",
            "a/.zdr",
            "a/b",
            "a/...",
            "a/\u{0001}/b.zdr",
            "a/b\u{007f}.zdr",
            "a/b.zdr\u{0001}",
            r"a\..\b.zdr",
            "a/b..",
            ".zdr",
            "a/.b",
        ] {
            assert_eq!(parsed(rel), (false, String::new(), String::new()), "{rel}");
        }
    }

    #[test]
    fn add_entry_validation_and_saturation() {
        let mut index = StreamIndex::new();
        assert_eq!(
            index.add_entry(r"C:\streams\models\Car.ZDR".to_string(), "Car", ".ZDR", 100),
            Some(0)
        );
        assert_eq!(
            index.add_entry(r"C:\streams\models\Bike.ZTyp".to_string(), "Bike", "ZTyp", 20),
            Some(1)
        );
        assert_eq!(index.size(), 2);
        assert_eq!(index.generation(), 0);
        let (entries, generation) = index.snapshot_entries();
        assert_eq!(generation, 0);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].local_utf8_path, r"C:\streams\models\Car.ZDR");
        assert_eq!(entries[0].stem, "car");
        assert_eq!(entries[0].ext, "zdr");
        assert_eq!(entries[0].file_size, 100);
        assert_eq!(entries[0].state, StreamEntryState::Pending);
        assert_eq!(entries[0].file_type_id, K_INVALID_FILE_TYPE_ID);
        assert_eq!(entries[0].raw_entry_idx, K_INVALID_RAW_ENTRY_INDEX);
        assert_eq!(entries[0].str_index, K_INVALID_STR_INDEX);
        assert_eq!(entries[1].stem, "bike");
        assert_eq!(entries[1].ext, "ztyp");
        assert_eq!(entries[1].file_size, 20);
        let stats = index.stats();
        assert_eq!(stats.file_count, 2);
        assert_eq!(stats.total_bytes, 120);
        assert!(!stats.root_exists);

        let mut sat = StreamIndex::new();
        assert_eq!(
            sat.add_entry(r"C:\a.zdr".to_string(), "A", "Zdr", u64::MAX),
            Some(0)
        );
        assert_eq!(
            sat.add_entry(r"C:\b.zdr".to_string(), "B", "zdr", 10),
            Some(1)
        );
        assert_eq!(sat.stats().file_count, 2);
        assert_eq!(sat.stats().total_bytes, u64::MAX);

        let p250 = format!("C:\\{}", "a".repeat(247));
        assert_eq!(p250.len(), 250);
        let mut boundary = StreamIndex::new();
        assert_eq!(boundary.add_entry(p250, "a", "zdr", 1), Some(0));
        let p251 = format!("C:\\{}", "a".repeat(248));
        assert_eq!(p251.len(), 251);
        assert_eq!(boundary.add_entry(p251, "a", "zdr", 1), None);
        assert_eq!(boundary.size(), 1);

        assert_eq!(index.add_entry(String::new(), "a", "zdr", 1), None);
        assert_eq!(
            index.add_entry("a".repeat(251), "a", "zdr", 1),
            None
        );
        assert_eq!(
            index.add_entry("C:\\streams\\bad\u{0001}.zdr".to_string(), "a", "zdr", 1),
            None
        );
        assert_eq!(
            index.add_entry(r"C:\streams\..\a.zdr".to_string(), "a", "zdr", 1),
            None
        );
        for (stem, ext) in [
            ("", "zdr"),
            ("a", ""),
            ("a", "."),
            ("a", "..zdr"),
            ("a/b", "zdr"),
            (r"a\b", "zdr"),
            ("a", "z/dr"),
            ("a", r"z\dr"),
            ("a", "z.dr"),
            ("a\u{0001}", "zdr"),
            ("a", "z\u{0001}dr"),
            ("README", "txt"),
            ("notes", ".MD"),
            ("cfg", "ini"),
        ] {
            assert_eq!(
                index.add_entry(r"C:\streams\ok.zdr".to_string(), stem, ext, 1),
                None,
                "{stem}.{ext}"
            );
        }
        assert_eq!(index.size(), 2);
        let stats = index.stats();
        assert_eq!(stats.file_count, 2);
        assert_eq!(stats.total_bytes, 120);
    }

    #[test]
    fn is_path_within_root_cases() {
        let mut m = Mock::new();
        m.canon.insert(
            r"C:\link\a.zdr".to_string(),
            r"C:\streams\a.zdr".to_string(),
        );
        m.canon.insert(
            r"C:\evil\a.zdr".to_string(),
            r"C:\streams_evil\a.zdr".to_string(),
        );
        m.canon_fail.insert(r"C:\bad.zdr".to_string());
        assert!(!is_path_within_root(&mut m, r"C:\streams\a.zdr", ""));
        assert!(!is_path_within_root(
            &mut m,
            r"C:\bad.zdr",
            r"C:\streams"
        ));
        assert!(is_path_within_root(
            &mut m,
            r"C:\streams\a\b.zdr",
            r"C:\streams"
        ));
        assert!(is_path_within_root(&mut m, r"C:\streams", r"C:\streams"));
        assert!(!is_path_within_root(
            &mut m,
            r"C:\streams2\a.zdr",
            r"C:\streams"
        ));
        assert!(!is_path_within_root(
            &mut m,
            r"C:\other\a.zdr",
            r"C:\streams"
        ));
        assert!(!is_path_within_root(&mut m, r"C:\", r"C:\streams"));
        assert!(is_path_within_root(
            &mut m,
            r"C:\streams\a.zdr",
            r"C:\streams\"
        ));
        assert!(is_path_within_root(
            &mut m,
            r"C:\link\a.zdr",
            r"C:\streams"
        ));
        assert!(!is_path_within_root(
            &mut m,
            r"C:\evil\a.zdr",
            r"C:\streams"
        ));
    }

    #[test]
    fn scan_missing_root_and_fallback_roots() {
        let mut m = Mock::new();
        let mut index = StreamIndex::new();
        assert_eq!(
            index.add_entry(r"C:\s\a.zdr".to_string(), "a", "zdr", 10),
            Some(0)
        );
        assert!(index.bind_entry(0, 0x1111, 2, 0xAA, 0, false));
        index.record_register_call();
        assert!(index.has_bound_entries());
        let stats = index.scan(&mut m, r"C:\gone");
        assert_eq!(stats, StreamScanStats::default());
        assert!(!stats.root_exists);
        assert_eq!(index.size(), 0);
        assert!(!index.has_bound_entries());
        assert_eq!(index.generation(), 1);
        assert_eq!(index.stats(), StreamScanStats::default());
        assert_eq!(index.stream_root(), r"C:\gone");
        assert_eq!(index.lookup_by_hash32(2, 0xAA), None);
        assert!(m.walk_calls.is_empty());
        assert_eq!(index.counters().register_calls_seen, 1);

        m.exists.insert(r"C:\file".to_string());
        let stats = index.scan(&mut m, r"C:\file");
        assert_eq!(stats, StreamScanStats::default());
        assert_eq!(index.generation(), 2);
        assert_eq!(index.stream_root(), r"C:\file");
        assert!(m.walk_calls.is_empty());

        m.canon_fail.insert(r"C:\bad".to_string());
        m.add_dir(r"C:\bad");
        let stats = index.scan(&mut m, r"C:\bad");
        assert!(stats.root_exists);
        assert_eq!(stats.file_count, 0);
        assert_eq!(index.generation(), 3);
        assert_eq!(index.stream_root(), r"C:\bad");
        assert_eq!(m.walk_calls, vec![r"C:\bad".to_string()]);

        m.canon
            .insert(r"C:\alias".to_string(), r"C:\real".to_string());
        m.add_dir(r"C:\real");
        m.add_walk(r"C:\real", file(r"C:\real\a.ZDR", "a.ZDR", Some(7)));
        let stats = index.scan(&mut m, r"C:\alias");
        assert!(stats.root_exists);
        assert_eq!(stats.file_count, 1);
        assert_eq!(stats.total_bytes, 7);
        assert_eq!(index.generation(), 4);
        assert_eq!(index.stream_root(), r"C:\real");
        assert_eq!(
            m.walk_calls,
            vec![r"C:\bad".to_string(), r"C:\real".to_string()]
        );
        let (entries, generation) = index.snapshot_entries();
        assert_eq!(generation, 4);
        assert_eq!(entries[0].local_utf8_path, r"C:\real\a.ZDR");
        assert_eq!(entries[0].stem, "a");
        assert_eq!(entries[0].ext, "zdr");
        assert_eq!(index.counters().register_calls_seen, 1);
    }

    #[test]
    fn scan_walks_filters_sorts_and_saturates() {
        let root = r"C:\streams";
        let mut m = Mock::new();
        m.add_dir(root);
        m.add_walk(root, link(r"C:\streams\link.zdr", "link.zdr"));
        m.add_walk(root, file(r"C:\streams\README", "README", Some(1)));
        m.add_walk(root, file(r"C:\streams\notes.txt", "notes.txt", Some(5)));
        m.add_walk(root, file(r"C:\other\x.zdr", "x.zdr", Some(9)));
        m.add_walk(
            root,
            WalkEntry {
                full_path: r"C:\streams\bad.zdr".to_string(),
                rel_path: None,
                symlink: false,
                regular: true,
                file_size: Some(2),
            },
        );
        m.add_walk(
            root,
            WalkEntry {
                full_path: r"C:\streams\emptyrel.zdr".to_string(),
                rel_path: Some(String::new()),
                symlink: false,
                regular: true,
                file_size: Some(3),
            },
        );
        m.add_walk(root, file(r"C:\streams\data", "data", Some(1)));
        m.add_walk(root, file(r"C:\streams\.zdr", ".zdr", Some(1)));
        m.add_walk(
            root,
            file("C:\\streams\\bad\u{0001}.zdr", "good.zdr", Some(1)),
        );
        m.add_walk(
            root,
            file(r"C:\streams\a\..\b.zdr", "b.zdr", Some(1)),
        );
        let long_full = format!("C:\\streams\\{}.zdr", "a".repeat(240));
        assert!(long_full.len() > K_STREAM_MAX_PATH_BYTES);
        m.add_walk(root, file(&long_full, "long.zdr", Some(1)));
        m.add_walk(root, file(r"C:\streams\b.zdr", "b.zdr", Some(30)));
        m.add_walk(root, file(r"C:\streams\a.zdr", "a.zdr", Some(20)));
        m.add_walk(root, file(r"C:\streams\c.zdr", "c.zdr", None));
        m.add_walk(
            root,
            file(r"C:\streams\d.zdr", "d.zdr", Some(u64::MAX)),
        );
        m.add_walk(root, file(r"C:\streams\e.zdr", "e.zdr", Some(5)));

        let mut index = StreamIndex::new();
        assert_eq!(
            index.add_entry(r"C:\old\x.zdr".to_string(), "x", "zdr", 1),
            Some(0)
        );
        assert!(index.bind_entry(0, 0x2222, 1, 0xBB, 0, false));
        let stats = index.scan_limit(&mut m, root, 100);
        let expected = StreamScanStats {
            file_count: 5,
            skipped_ignored: 2,
            skipped_symlinks: 2,
            skipped_long_paths: 1,
            skipped_invalid_paths: 6,
            total_bytes: u64::MAX,
            root_exists: true,
            hit_file_limit: false,
        };
        assert_eq!(stats, expected);
        assert_eq!(index.stats(), expected);
        assert_eq!(index.size(), 5);
        assert_eq!(index.generation(), 1);
        assert!(!index.has_bound_entries());
        assert_eq!(index.lookup_by_hash32(1, 0xBB), None);
        assert_eq!(index.stream_root(), root);
        assert_eq!(m.walk_calls, vec![root.to_string()]);
        let (entries, generation) = index.snapshot_entries();
        assert_eq!(generation, 1);
        let names = ["a", "b", "c", "d", "e"];
        for (i, name) in names.iter().enumerate() {
            assert_eq!(
                entries[i].local_utf8_path,
                format!("C:\\streams\\{}.zdr", name)
            );
            assert_eq!(entries[i].stem, *name);
            assert_eq!(entries[i].ext, "zdr");
            assert_eq!(entries[i].state, StreamEntryState::Pending);
            assert_eq!(entries[i].file_type_id, K_INVALID_FILE_TYPE_ID);
            assert_eq!(entries[i].raw_entry_idx, K_INVALID_RAW_ENTRY_INDEX);
            assert_eq!(entries[i].str_index, K_INVALID_STR_INDEX);
            assert_eq!(entries[i].hash32, 0);
            assert_eq!(entries[i].hash64, 0);
            assert!(!entries[i].is_resource);
        }
        assert_eq!(entries[0].file_size, 20);
        assert_eq!(entries[1].file_size, 30);
        assert_eq!(entries[2].file_size, 0);
        assert_eq!(entries[3].file_size, u64::MAX);
        assert_eq!(entries[4].file_size, 5);
    }

    #[test]
    fn scan_file_limit_stops_processing_extra_entries() {
        let root = r"C:\s";
        let mut m = Mock::new();
        m.add_dir(root);
        m.add_walk(root, link(r"C:\s\l.zdr", "l.zdr"));
        m.add_walk(root, file(r"C:\s\a.zdr", "a.zdr", Some(2)));
        m.add_walk(root, file(r"C:\s\b.zdr", "b.zdr", Some(3)));
        m.add_walk(
            root,
            file(r"C:\outside\c.zdr", "c.zdr", Some(999)),
        );
        m.add_walk(root, file(r"C:\s\d.zdr", "d.zdr", Some(4)));
        let mut index = StreamIndex::new();
        let stats = index.scan_limit(&mut m, root, 2);
        let expected = StreamScanStats {
            file_count: 2,
            skipped_ignored: 0,
            skipped_symlinks: 1,
            skipped_long_paths: 0,
            skipped_invalid_paths: 0,
            total_bytes: 5,
            root_exists: true,
            hit_file_limit: true,
        };
        assert_eq!(stats, expected);
        assert_eq!(index.stats(), expected);
        assert_eq!(index.size(), 2);
        assert_eq!(index.generation(), 1);
        let (entries, _) = index.snapshot_entries();
        assert_eq!(entries[0].local_utf8_path, r"C:\s\a.zdr");
        assert_eq!(entries[1].local_utf8_path, r"C:\s\b.zdr");

        let mut m2 = Mock::new();
        m2.add_dir(r"C:\z");
        m2.add_walk(r"C:\z", file(r"C:\z\a.zdr", "a.zdr", Some(4)));
        let mut index2 = StreamIndex::new();
        let stats = index2.scan_limit(&mut m2, r"C:\z", 0);
        assert_eq!(stats.file_count, 0);
        assert!(stats.hit_file_limit);
        assert!(stats.root_exists);
        assert_eq!(stats.total_bytes, 0);
        assert_eq!(index2.size(), 0);
        assert_eq!(index2.generation(), 1);
    }

    #[test]
    fn bind_entry_lookup_override_and_rebind_rules() {
        let mut index = StreamIndex::new();
        for name in ["a", "b", "c"] {
            index.add_entry(format!("C:\\s\\{name}.zdr"), name, "zdr", 1);
        }
        assert!(!index.has_bound_entries());
        assert_eq!(index.bound_count, 0);
        assert!(!index.bind_entry(0, K_INVALID_RAW_ENTRY_INDEX, 4, 0x1111, 0, false));
        assert!(!index.bind_entry(0, 0x1234, K_INVALID_FILE_TYPE_ID, 0x1111, 0, false));
        assert!(!index.bind_entry(0, 0x1234, 0x100, 0x1111, 0, false));
        assert!(!index.bind_entry(3, 0x1234, 4, 0x1111, 0, false));
        assert!(!index.bind_entry(0, 0x1234, 4, 0, 0, false));
        assert!(!index.has_bound_entries());
        assert!(index.bind_entry(0, 0x1234, 4, 0x1111, 0, true));
        assert!(index.bind_entry(
            1,
            0x2345,
            4,
            0,
            0x2222_3333_4444_5555,
            false
        ));
        assert_eq!(index.bound_count, 2);
        assert!(index.has_bound_entries());
        let e0 = index.get_entry(0, None).unwrap();
        assert_eq!(e0.state, StreamEntryState::BoundToRaw);
        assert_eq!(e0.raw_entry_idx, 0x1234);
        assert_eq!(e0.file_type_id, 4);
        assert_eq!(e0.hash32, 0x1111);
        assert_eq!(e0.hash64, 0);
        assert!(e0.is_resource);
        assert_eq!(e0.str_index, K_INVALID_STR_INDEX);
        assert_eq!(index.lookup_by_hash32(4, 0x1111), Some((0x1234, 0)));
        assert_eq!(
            index.lookup_by_hash64(4, 0x2222_3333_4444_5555),
            Some((0x2345, 1))
        );
        assert_eq!(index.lookup_by_hash32(4, 0), None);
        assert_eq!(index.lookup_by_hash64(4, 0), None);
        assert_eq!(index.lookup_by_hash32(5, 0x1111), None);
        assert_eq!(
            index.lookup_by_hash32(K_INVALID_FILE_TYPE_ID, 0x1111),
            None
        );
        assert_eq!(index.lookup_by_hash32(4, 0x9999), None);
        assert_eq!(
            index.lookup_override(4, 0x1111, 0),
            Some(OverrideMatch {
                raw_entry_idx: 0x1234,
                entry_idx: 0,
                local_utf8_path: r"C:\s\a.zdr".to_string(),
                generation: 0,
            })
        );
        assert_eq!(
            index
                .lookup_override(4, 0, 0x2222_3333_4444_5555)
                .unwrap()
                .entry_idx,
            1
        );
        assert_eq!(
            index
                .lookup_override(4, 0x1111, 0x2222_3333_4444_5555)
                .unwrap()
                .entry_idx,
            1
        );
        assert_eq!(
            index.lookup_override(4, 0x1111, 0x9999).unwrap().entry_idx,
            0
        );
        assert_eq!(index.lookup_override(4, 0, 0), None);
        assert_eq!(
            index.lookup_override(K_INVALID_FILE_TYPE_ID, 0x1111, 0),
            None
        );
        index.set_enabled(false);
        assert!(!index.enabled());
        assert_eq!(index.lookup_by_hash32(4, 0x1111), None);
        assert_eq!(
            index.lookup_by_hash64(4, 0x2222_3333_4444_5555),
            None
        );
        assert_eq!(index.lookup_override(4, 0x1111, 0), None);
        index.set_enabled(true);
        assert_eq!(index.lookup_by_hash32(4, 0x1111), Some((0x1234, 0)));

        assert!(index.bind_entry(0, 0x3456, 5, 0x7777, 0x8888_9999_AAAA_BBBB, false));
        assert_eq!(index.bound_count, 2);
        assert_eq!(index.lookup_by_hash32(4, 0x1111), None);
        assert_eq!(index.lookup_by_hash32(5, 0x7777), Some((0x3456, 0)));
        assert_eq!(
            index.lookup_by_hash64(5, 0x8888_9999_AAAA_BBBB),
            Some((0x3456, 0))
        );
        let e0 = index.get_entry(0, None).unwrap();
        assert_eq!(e0.state, StreamEntryState::BoundToRaw);
        assert_eq!(e0.raw_entry_idx, 0x3456);
        assert_eq!(e0.file_type_id, 5);
        assert_eq!(e0.str_index, K_INVALID_STR_INDEX);
        assert!(!e0.is_resource);

        index.mark_entry_state(1, StreamEntryState::ReplacedLate, 0x55);
        assert!(index.bind_entry(1, 0x4567, 7, 0xAAAA, 0, true));
        let e1 = index.get_entry(1, None).unwrap();
        assert_eq!(e1.state, StreamEntryState::ReplacedLate);
        assert_eq!(e1.str_index, 0x55);
        assert_eq!(e1.raw_entry_idx, 0x4567);
        assert_eq!(e1.file_type_id, 7);
        assert_eq!(e1.hash32, 0xAAAA);
        assert_eq!(e1.hash64, 0);
        assert!(e1.is_resource);
        assert_eq!(
            index.lookup_by_hash64(4, 0x2222_3333_4444_5555),
            None
        );
        assert_eq!(index.lookup_by_hash32(7, 0xAAAA), Some((0x4567, 1)));
        assert_eq!(index.bound_count, 2);

        index.mark_entry_state(0, StreamEntryState::Failed, K_INVALID_STR_INDEX);
        assert!(index.bind_entry(0, 0x5678, 7, 0xBBBB, 0, false));
        assert_eq!(
            index.get_entry(0, None).unwrap().state,
            StreamEntryState::BoundToRaw
        );
        assert_eq!(index.lookup_by_hash32(5, 0x7777), None);
        assert_eq!(index.lookup_by_hash64(5, 0x8888_9999_AAAA_BBBB), None);

        let mut c = StreamIndex::new();
        for name in ["a", "b", "c"] {
            c.add_entry(format!("C:\\s\\{name}.zdr"), name, "zdr", 1);
        }
        assert!(c.bind_entry(0, 1, 1, 0xAA, 0, false));
        assert!(c.bind_entry(1, 2, 1, 0xAA, 0, false));
        assert_eq!(c.bound_count, 2);
        assert_eq!(c.lookup_by_hash32(1, 0xAA), Some((2, 1)));
        assert!(c.bind_entry(0, 3, 1, 0xBB, 0, false));
        assert_eq!(c.bound_count, 2);
        assert_eq!(c.lookup_by_hash32(1, 0xAA), Some((2, 1)));
        assert_eq!(c.lookup_by_hash32(1, 0xBB), Some((3, 0)));
        assert!(!c.bind_entry(0, K_INVALID_RAW_ENTRY_INDEX, 1, 0xDD, 0, false));
        assert_eq!(c.lookup_by_hash32(1, 0xBB), Some((3, 0)));
        assert!(c.bind_entry(1, 4, 1, 0xCC, 0, false));
        assert_eq!(c.lookup_by_hash32(1, 0xAA), None);
        assert_eq!(c.lookup_by_hash32(1, 0xCC), Some((4, 1)));

        let mut h = StreamIndex::new();
        for name in ["a", "b"] {
            h.add_entry(format!("C:\\s\\{name}.zdr"), name, "zdr", 1);
        }
        assert!(h.bind_entry(0, 1, 2, 0, 0xA1, false));
        assert!(h.bind_entry(1, 2, 2, 0, 0xA1, false));
        assert!(h.bind_entry(0, 3, 2, 0, 0xB1, false));
        assert_eq!(h.lookup_by_hash64(2, 0xA1), Some((2, 1)));
        assert_eq!(h.lookup_by_hash64(2, 0xB1), Some((3, 0)));
        assert!(h.bind_entry(1, 4, 2, 0, 0xC1, false));
        assert_eq!(h.lookup_by_hash64(2, 0xA1), None);
        assert_eq!(h.lookup_by_hash64(2, 0xC1), Some((4, 1)));
    }

    #[test]
    fn bind_generation_state_mark_and_get_entry_rules() {
        let mut m = Mock::new();
        let mut index = StreamIndex::new();
        for name in ["a", "b", "c"] {
            index.add_entry(format!("C:\\s\\{name}.zdr"), name, "zdr", 1);
        }
        assert!(!index.bind_entry_if_generation(1, 0, 0x10, 2, 0xAA, 0, false));
        assert_eq!(
            index.get_entry(0, None).unwrap().state,
            StreamEntryState::Pending
        );
        assert!(!index.bind_entry_if_generation(0, 0, K_INVALID_RAW_ENTRY_INDEX, 2, 0xAA, 0, false));
        assert!(!index.bind_entry_if_generation(0, 0, 0x10, K_INVALID_FILE_TYPE_ID, 0xAA, 0, false));
        assert!(!index.bind_entry_if_generation(0, 9, 0x10, 2, 0xAA, 0, false));
        assert!(!index.bind_entry_if_generation(0, 0, 0x10, 2, 0, 0, false));
        assert!(index.bind_entry_if_generation(0, 0, 0x10, 2, 0xAA, 0, false));
        assert_eq!(
            index.get_entry(0, None).unwrap().state,
            StreamEntryState::BoundToRaw
        );

        index.mark_entry_state(1, StreamEntryState::BoundToRaw, K_INVALID_STR_INDEX);
        let e1 = index.get_entry(1, None).unwrap();
        assert_eq!(e1.state, StreamEntryState::BoundToRaw);
        assert_eq!(e1.str_index, K_INVALID_STR_INDEX);
        index.mark_entry_state(1, StreamEntryState::RegisteredAddon, 0x99);
        let e1 = index.get_entry(1, None).unwrap();
        assert_eq!(e1.state, StreamEntryState::RegisteredAddon);
        assert_eq!(e1.str_index, 0x99);
        index.mark_entry_state(1, StreamEntryState::SkippedLoaded, K_INVALID_STR_INDEX);
        let e1 = index.get_entry(1, None).unwrap();
        assert_eq!(e1.state, StreamEntryState::SkippedLoaded);
        assert_eq!(e1.str_index, 0x99);
        index.mark_entry_state(9, StreamEntryState::Failed, 0x123);
        index.mark_entry_state_if_generation(5, 1, StreamEntryState::Failed, 0x123);
        assert_eq!(
            index.get_entry(1, None).unwrap().state,
            StreamEntryState::SkippedLoaded
        );
        index.mark_entry_state_if_generation(0, 1, StreamEntryState::Failed, K_INVALID_STR_INDEX);
        let e1 = index.get_entry(1, None).unwrap();
        assert_eq!(e1.state, StreamEntryState::Failed);
        assert_eq!(e1.str_index, 0x99);
        index.mark_entry_state_if_generation(0, 1, StreamEntryState::ReplacedLate, 0x100);
        let e1 = index.get_entry(1, None).unwrap();
        assert_eq!(e1.state, StreamEntryState::ReplacedLate);
        assert_eq!(e1.str_index, 0x100);
        index.mark_entry_state_if_generation(0, 9, StreamEntryState::Failed, 0x1);
        index.mark_entry_state_if_generation(
            0,
            2,
            StreamEntryState::InterceptedAtMount,
            K_INVALID_STR_INDEX,
        );
        let e2 = index.get_entry(2, None).unwrap();
        assert_eq!(e2.state, StreamEntryState::InterceptedAtMount);
        assert_eq!(e2.str_index, K_INVALID_STR_INDEX);

        assert!(index.get_entry(3, None).is_none());
        assert!(index.get_entry(0, Some(0)).is_some());
        assert!(index.get_entry(0, Some(1)).is_none());
        let (snapshot, generation) = index.snapshot_entries();
        assert_eq!(generation, 0);
        assert_eq!(snapshot.len(), 3);

        index.scan(&mut m, r"C:\missing");
        assert_eq!(index.generation(), 1);
        assert!(index.get_entry(0, None).is_none());
        assert_eq!(index.snapshot_entries().0.len(), 0);
        index.add_entry(r"C:\n\new.zdr".to_string(), "new", "zdr", 1);
        assert!(index.get_entry(0, None).is_some());
        assert!(index.get_entry(0, Some(0)).is_none());
        assert!(index.get_entry(0, Some(1)).is_some());
        assert!(!index.bind_entry_if_generation(0, 0, 0x55, 3, 0xCC, 0, false));
        assert!(index.bind_entry_if_generation(1, 0, 0x55, 3, 0xCC, 0, false));
        let (mut snap, generation) = index.snapshot_entries();
        assert_eq!(generation, 1);
        snap[0].state = StreamEntryState::Failed;
        assert_eq!(
            index.get_entry(0, None).unwrap().state,
            StreamEntryState::BoundToRaw
        );
    }

    #[test]
    fn state_counts_counters_and_reset() {
        let mut index = StreamIndex::new();
        for i in 0..8 {
            assert_eq!(
                index.add_entry(format!("C:\\s\\{i}.zdr"), "s", "zdr", 1),
                Some(i)
            );
        }
        let states = [
            StreamEntryState::Pending,
            StreamEntryState::BoundToRaw,
            StreamEntryState::InterceptedAtMount,
            StreamEntryState::RegisteredAddon,
            StreamEntryState::ReplacedLate,
            StreamEntryState::SkippedLoaded,
            StreamEntryState::Failed,
            StreamEntryState::Failed,
        ];
        for (i, state) in states.into_iter().enumerate() {
            index.mark_entry_state(i, state, K_INVALID_STR_INDEX);
        }
        let sc = index.state_counts();
        assert_eq!(sc.total, 8);
        assert_eq!(sc.pending, 1);
        assert_eq!(sc.bound_to_raw, 1);
        assert_eq!(sc.intercepted_at_mount, 1);
        assert_eq!(sc.registered_addon, 1);
        assert_eq!(sc.replaced_late, 1);
        assert_eq!(sc.skipped_loaded, 1);
        assert_eq!(sc.failed, 2);
        assert_eq!(sc.active_bound(), 5);
        let st = StreamScanStats {
            file_count: 8,
            ..Default::default()
        };
        assert_eq!(
            format_layer2_menu_status(&st, &sc, false, true, true),
            "L2 Stream: failed | 5 bound, 2 failed (8 files)"
        );
        assert_eq!(index.counters(), StreamCounters::default());
        index.record_register_call();
        index.record_register_call();
        index.record_mount_intercept();
        for _ in 0..3 {
            index.record_addon_registered();
        }
        for _ in 0..4 {
            index.record_late_replacement();
        }
        for _ in 0..5 {
            index.record_skipped_loaded();
        }
        for _ in 0..6 {
            index.record_bind_failure();
        }
        let counters = index.counters();
        assert_eq!(counters.register_calls_seen, 2);
        assert_eq!(counters.mount_intercepts, 1);
        assert_eq!(counters.addons_registered, 3);
        assert_eq!(counters.late_replacements, 4);
        assert_eq!(counters.skipped_loaded, 5);
        assert_eq!(counters.bind_failures, 6);
        index.reset_counters();
        assert_eq!(index.counters(), StreamCounters::default());
    }

    #[test]
    fn plan_stream_sync_and_early_addon_retry() {
        let plan = plan_stream_sync(K_INVALID_LOCAL_SLOT, 123, true);
        assert_eq!(plan.action, StreamSyncAction::RegisterAddon);
        assert_eq!(plan.local_idx, K_INVALID_LOCAL_SLOT);
        assert_eq!(plan.str_index, 123);
        assert_eq!(
            plan_stream_sync(K_INVALID_LOCAL_SLOT, K_INVALID_STR_INDEX, false).action,
            StreamSyncAction::RegisterAddon
        );
        let plan = plan_stream_sync(5, K_INVALID_STR_INDEX, false);
        assert_eq!(plan.action, StreamSyncAction::None);
        assert_eq!(plan.local_idx, 5);
        assert_eq!(plan.str_index, K_INVALID_STR_INDEX);
        let plan = plan_stream_sync(7, 42, false);
        assert_eq!(plan.action, StreamSyncAction::ReplaceLate);
        assert_eq!(plan.local_idx, 7);
        assert_eq!(plan.str_index, 42);
        assert_eq!(
            plan_stream_sync(7, 42, true).action,
            StreamSyncAction::SkipLoaded
        );

        let mut m = Mock::new();
        let mut index = StreamIndex::new();
        index.add_entry(r"C:\s\addon\a.zdr".to_string(), "a", "zdr", 1);
        index.add_entry(r"C:\s\b.zdr".to_string(), "b", "zdr", 1);
        index.add_entry(r"C:\s\addon\c.zdr".to_string(), "c", "zdr", 1);
        let mut retry = EarlyAddonRetry::default();
        assert!(!retry.prepared(&index));
        let mut calls: Vec<(u64, usize, String)> = Vec::new();
        retry.reconcile(&mut index, |_idx, generation, i, entry| {
            calls.push((generation, i, entry.local_utf8_path.clone()));
            i != 2
        });
        assert_eq!(
            calls,
            vec![
                (0, 0, r"C:\s\addon\a.zdr".to_string()),
                (0, 2, r"C:\s\addon\c.zdr".to_string()),
            ]
        );
        assert!(retry.prepared(&index));
        assert_eq!(retry.pending, vec![0]);
        calls.clear();
        retry.reconcile(&mut index, |_idx, generation, i, entry| {
            calls.push((generation, i, entry.local_utf8_path.clone()));
            false
        });
        assert_eq!(calls, vec![(0, 0, r"C:\s\addon\a.zdr".to_string())]);
        assert!(retry.pending.is_empty());
        index.add_entry(r"C:\s\addon\d.zdr".to_string(), "d", "zdr", 1);
        calls.clear();
        retry.reconcile(&mut index, |_idx, generation, i, entry| {
            calls.push((generation, i, entry.local_utf8_path.clone()));
            true
        });
        assert!(calls.is_empty());
        assert!(retry.pending.is_empty());
        index.scan(&mut m, r"C:\missing");
        assert_eq!(index.generation(), 1);
        assert!(!retry.prepared(&index));
        index.add_entry(r"C:\s\addon\x.zdr".to_string(), "x", "zdr", 1);
        index.add_entry(r"C:\s\plain.zdr".to_string(), "plain", "zdr", 1);
        index.add_entry(r"C:\s\addon\y.zdr".to_string(), "y", "zdr", 1);
        calls.clear();
        retry.reconcile(&mut index, |_idx, generation, i, entry| {
            calls.push((generation, i, entry.local_utf8_path.clone()));
            true
        });
        assert_eq!(
            calls,
            vec![
                (1, 0, r"C:\s\addon\x.zdr".to_string()),
                (1, 2, r"C:\s\addon\y.zdr".to_string()),
            ]
        );
        assert!(retry.prepared(&index));
        assert_eq!(retry.pending, vec![0, 2]);
        retry.reconcile(&mut index, |idx, generation, i, _entry| {
            idx.mark_entry_state_if_generation(
                generation,
                i,
                StreamEntryState::Failed,
                K_INVALID_STR_INDEX,
            );
            false
        });
        assert!(retry.pending.is_empty());
        assert_eq!(
            index.get_entry(0, None).unwrap().state,
            StreamEntryState::Failed
        );
        assert_eq!(
            index.get_entry(2, None).unwrap().state,
            StreamEntryState::Failed
        );
    }

    #[test]
    fn router_bind_pending_successes_and_failures() {
        let mut m = Mock::new();
        let mut index = StreamIndex::new();
        let names = ["ok", "rawbad", "typebad", "hashbad", "hash64", "done"];
        for name in names {
            assert!(index
                .add_entry(format!("C:\\s\\{name}.zdr"), name, "zdr", 1)
                .is_some());
        }
        m.set_bind(r"C:\s\ok.zdr", 0x1111, meta(3, 0xAA, 0xBB, true));
        m.set_bind(
            r"C:\s\rawbad.zdr",
            K_INVALID_RAW_ENTRY_INDEX,
            meta(4, 1, 2, false),
        );
        m.set_bind(
            r"C:\s\typebad.zdr",
            0x2222,
            meta(K_INVALID_FILE_TYPE_ID, 0, 0, false),
        );
        m.set_bind(r"C:\s\hashbad.zdr", 0x3333, meta(5, 0, 0, true));
        m.set_bind(r"C:\s\hash64.zdr", 0x4444, meta(6, 0, 0xCCCC, false));
        index.mark_entry_state(5, StreamEntryState::ReplacedLate, 0x77);
        let mut router = StreamRouter::new();
        assert!(!router.early_addons_armed());
        let mut failures = 9usize;
        let bound = router.bind_pending(&mut index, &mut m, Some(&mut failures));
        assert_eq!(bound, 2);
        assert_eq!(failures, 3);
        assert_eq!(
            m.bind_calls,
            vec![
                r"C:\s\ok.zdr".to_string(),
                r"C:\s\rawbad.zdr".to_string(),
                r"C:\s\typebad.zdr".to_string(),
                r"C:\s\hashbad.zdr".to_string(),
                r"C:\s\hash64.zdr".to_string(),
            ]
        );
        assert_eq!(
            m.events,
            vec![
                event(
                    StreamEventKind::Bound,
                    r"C:\s\ok.zdr",
                    "bound to RawStreamer collection 0"
                ),
                event(
                    StreamEventKind::BindFailed,
                    r"C:\s\rawbad.zdr",
                    "RawStreamer::GetEntryIndex failed"
                ),
                event(
                    StreamEventKind::BindFailed,
                    r"C:\s\typebad.zdr",
                    "unknown streaming file type ID"
                ),
                event(
                    StreamEventKind::BindFailed,
                    r"C:\s\hashbad.zdr",
                    "asset has zero hash32 and hash64"
                ),
                event(
                    StreamEventKind::Bound,
                    r"C:\s\hash64.zdr",
                    "bound to RawStreamer collection 0"
                ),
            ]
        );
        let e0 = index.get_entry(0, None).unwrap();
        assert_eq!(e0.state, StreamEntryState::BoundToRaw);
        assert_eq!(e0.raw_entry_idx, 0x1111);
        assert_eq!(e0.file_type_id, 3);
        assert_eq!(e0.hash32, 0xAA);
        assert_eq!(e0.hash64, 0xBB);
        assert!(e0.is_resource);
        assert_eq!(e0.str_index, K_INVALID_STR_INDEX);
        for i in 1..4 {
            let failed = index.get_entry(i, None).unwrap();
            assert_eq!(failed.state, StreamEntryState::Failed);
            assert_eq!(failed.raw_entry_idx, K_INVALID_RAW_ENTRY_INDEX);
            assert_eq!(failed.file_type_id, K_INVALID_FILE_TYPE_ID);
        }
        let e4 = index.get_entry(4, None).unwrap();
        assert_eq!(e4.state, StreamEntryState::BoundToRaw);
        assert_eq!(e4.raw_entry_idx, 0x4444);
        assert_eq!(e4.file_type_id, 6);
        assert_eq!(e4.hash32, 0);
        assert_eq!(e4.hash64, 0xCCCC);
        assert!(!e4.is_resource);
        let e5 = index.get_entry(5, None).unwrap();
        assert_eq!(e5.state, StreamEntryState::ReplacedLate);
        assert_eq!(e5.str_index, 0x77);
        assert_eq!(e5.raw_entry_idx, K_INVALID_RAW_ENTRY_INDEX);
        assert_eq!(index.bound_count, 2);
        let counters = index.counters();
        assert_eq!(counters.bind_failures, 3);
        assert_eq!(counters.register_calls_seen, 0);
        assert_eq!(index.lookup_by_hash32(3, 0xAA), Some((0x1111, 0)));
        assert_eq!(index.lookup_by_hash64(3, 0xBB), Some((0x1111, 0)));
        assert_eq!(index.lookup_by_hash64(6, 0xCCCC), Some((0x4444, 4)));
        assert_eq!(index.lookup_by_hash32(4, 1), None);

        m.bind_calls.clear();
        m.events.clear();
        let mut failures = 5usize;
        assert_eq!(
            router.bind_pending(&mut index, &mut m, Some(&mut failures)),
            0
        );
        assert_eq!(failures, 0);
        assert!(m.bind_calls.is_empty());
        assert!(m.events.is_empty());
        assert_eq!(index.bound_count, 2);
        assert_eq!(router.bind_pending(&mut index, &mut m, None), 0);
    }

    #[test]
    fn router_on_register_early_addons_flow() {
        let mut m = Mock::new();
        let mut index = StreamIndex::new();
        assert_eq!(
            index.add_entry(r"C:\s\addon\new.zdr".to_string(), "new", "zdr", 1),
            Some(0)
        );
        assert_eq!(
            index.add_entry(r"C:\s\stock.zdr".to_string(), "stock", "zdr", 1),
            Some(1)
        );
        m.set_bind(r"C:\s\addon\new.zdr", 0x1001, meta(7, 0x11, 0, false));
        m.set_bind(r"C:\s\stock.zdr", 0x1002, meta(7, 0x22, 0, false));
        m.set_register_str(0x0002_0000, 0x9001);
        m.set_register_str(0x0000_0042, 0x9004);
        m.set_register_str(0x0009_0000, 0x9005);
        let mut router = StreamRouter::new();
        router.register_addons_at_next_mount();
        let mut out_str = 123u32;
        assert!(router.on_register_streaming_file(
            &mut index,
            &mut m,
            0x0002_0000,
            &mut out_str
        ));
        assert_eq!(out_str, 0x9001);
        assert!(router.early_addons_armed());
        assert_eq!(
            m.bind_calls,
            vec![r"C:\s\addon\new.zdr".to_string(), r"C:\s\stock.zdr".to_string()]
        );
        assert_eq!(m.slot_calls, vec![(7, 0x11, 0)]);
        assert_eq!(
            m.register_calls,
            vec![(0x0002_0000, K_INVALID_STR_INDEX)]
        );
        assert_eq!(m.collection_calls, vec![0x0002_0000]);
        assert_eq!(
            m.events,
            vec![
                event(
                    StreamEventKind::Bound,
                    r"C:\s\addon\new.zdr",
                    "bound to RawStreamer collection 0"
                ),
                event(
                    StreamEventKind::Bound,
                    r"C:\s\stock.zdr",
                    "bound to RawStreamer collection 0"
                ),
            ]
        );
        assert_eq!(
            index.get_entry(0, None).unwrap().state,
            StreamEntryState::BoundToRaw
        );
        assert_eq!(
            index.get_entry(1, None).unwrap().state,
            StreamEntryState::BoundToRaw
        );
        assert_eq!(index.counters().register_calls_seen, 1);
        assert_eq!(index.counters().addons_registered, 0);
        assert_eq!(index.bound_count, 2);

        m.slot(7, 0x11, 0, true, K_INVALID_LOCAL_SLOT, K_INVALID_STR_INDEX);
        m.set_register_str(0x1001, 0x9002);
        m.set_register_str(0x0003_0000, 0x9003);
        let mut out_str = 123u32;
        assert!(router.on_register_streaming_file(
            &mut index,
            &mut m,
            0x0003_0000,
            &mut out_str
        ));
        assert_eq!(out_str, 0x9003);
        assert!(!router.early_addons_armed());
        assert_eq!(m.bind_calls.len(), 2);
        assert_eq!(m.slot_calls, vec![(7, 0x11, 0), (7, 0x11, 0)]);
        assert_eq!(
            m.register_calls,
            vec![
                (0x0002_0000, K_INVALID_STR_INDEX),
                (0x1001, K_INVALID_STR_INDEX),
                (0x0003_0000, K_INVALID_STR_INDEX),
            ]
        );
        assert_eq!(m.collection_calls, vec![0x0002_0000, 0x0003_0000]);
        assert_eq!(
            m.events[2..],
            [
                event(
                    StreamEventKind::RegisteredAddon,
                    r"C:\s\addon\new.zdr",
                    "registered brand-new add-on streaming asset"
                ),
            ]
        );
        let e0 = index.get_entry(0, None).unwrap();
        assert_eq!(e0.state, StreamEntryState::RegisteredAddon);
        assert_eq!(e0.str_index, 0x9002);
        assert_eq!(e0.raw_entry_idx, 0x1001);
        let e1 = index.get_entry(1, None).unwrap();
        assert_eq!(e1.state, StreamEntryState::BoundToRaw);
        assert_eq!(e1.raw_entry_idx, 0x1002);
        assert_eq!(index.counters().register_calls_seen, 2);
        assert_eq!(index.counters().addons_registered, 1);
        assert_eq!(index.bound_count, 2);
        assert!(m.replace_calls.is_empty());
        assert!(m.loaded_calls.is_empty());

        router.register_addons_at_next_mount();
        assert!(router.early_addons_armed());
        m.set_register_str(0x42, 0x9004);
        let mut out = 0u32;
        assert!(router.on_register_streaming_file(&mut index, &mut m, 0x42, &mut out));
        assert_eq!(out, 0x9004);
        assert!(router.early_addons_armed());
        assert_eq!(m.bind_calls.len(), 2);
        assert_eq!(m.register_calls.last().unwrap(), &(0x42, K_INVALID_STR_INDEX));
        assert_eq!(index.counters().register_calls_seen, 3);

        let seen_before = index.counters().register_calls_seen;
        let collection_before = m.collection_calls.len();
        index.set_enabled(false);
        m.set_register_str(0x0009_0000, 0x9005);
        let mut out = 0u32;
        assert!(router.on_register_streaming_file(
            &mut index,
            &mut m,
            0x0009_0000,
            &mut out
        ));
        assert_eq!(out, 0x9005);
        assert!(router.early_addons_armed());
        assert_eq!(index.counters().register_calls_seen, seen_before);
        assert_eq!(m.collection_calls.len(), collection_before);
        assert_eq!(
            m.register_calls.last().unwrap(),
            &(0x0009_0000, K_INVALID_STR_INDEX)
        );
    }

    #[test]
    fn early_retry_prepared_skips_new_pending_until_full_sync() {
        let mut m = Mock::new();
        let mut index = StreamIndex::new();
        index.add_entry(r"C:\s\addon\a.zdr".to_string(), "a", "zdr", 1);
        m.set_bind(r"C:\s\addon\a.zdr", 0x5001, meta(9, 0x1, 0, false));
        m.set_register_str(0x5001, 0x7501);
        m.set_register_str(0x0001_0000, 0x7001);
        m.set_register_str(0x0002_0000, 0x7002);
        let mut router = StreamRouter::new();
        router.register_addons_at_next_mount();
        let mut out = 0u32;
        assert!(router.on_register_streaming_file(
            &mut index,
            &mut m,
            0x0001_0000,
            &mut out
        ));
        assert_eq!(out, 0x7001);
        assert!(router.early_addons_armed());
        assert_eq!(m.bind_calls, vec![r"C:\s\addon\a.zdr".to_string()]);
        assert_eq!(
            m.register_calls,
            vec![(0x0001_0000, K_INVALID_STR_INDEX)]
        );
        assert_eq!(
            index.get_entry(0, None).unwrap().state,
            StreamEntryState::BoundToRaw
        );
        assert_eq!(index.counters().addons_registered, 0);

        assert_eq!(
            index.add_entry(r"C:\s\addon\b.zdr".to_string(), "b", "zdr", 1),
            Some(1)
        );
        m.set_bind(r"C:\s\addon\b.zdr", 0x5002, meta(9, 0x2, 0, false));
        m.slot(9, 0x1, 0, true, K_INVALID_LOCAL_SLOT, K_INVALID_STR_INDEX);
        let mut out = 0u32;
        assert!(router.on_register_streaming_file(
            &mut index,
            &mut m,
            0x0002_0000,
            &mut out
        ));
        assert_eq!(out, 0x7002);
        assert!(!router.early_addons_armed());
        assert_eq!(m.bind_calls, vec![r"C:\s\addon\a.zdr".to_string()]);
        let e0 = index.get_entry(0, None).unwrap();
        assert_eq!(e0.state, StreamEntryState::RegisteredAddon);
        assert_eq!(e0.str_index, 0x7501);
        let e1 = index.get_entry(1, None).unwrap();
        assert_eq!(e1.state, StreamEntryState::Pending);
        assert_eq!(
            m.register_calls,
            vec![
                (0x0001_0000, K_INVALID_STR_INDEX),
                (0x5001, K_INVALID_STR_INDEX),
                (0x0002_0000, K_INVALID_STR_INDEX),
            ]
        );
        assert_eq!(index.counters().addons_registered, 1);
        assert_eq!(index.counters().register_calls_seen, 2);

        let summary = router.sync_pending(&mut index, &mut m, false);
        assert_eq!(summary.bound_now, 1);
        assert_eq!(summary.not_ready, 1);
        assert_eq!(summary.addons_registered, 0);
        assert_eq!(summary.failures, 0);
        assert_eq!(
            m.bind_calls,
            vec![
                r"C:\s\addon\a.zdr".to_string(),
                r"C:\s\addon\b.zdr".to_string()
            ]
        );
        assert_eq!(
            index.get_entry(1, None).unwrap().state,
            StreamEntryState::BoundToRaw
        );
        assert_eq!(index.get_entry(1, None).unwrap().raw_entry_idx, 0x5002);
        assert_eq!(index.bound_count, 2);
        assert_eq!(m.register_calls.len(), 3);
    }

    #[test]
    fn router_early_filter_then_full_sync_actions() {
        let mut m = Mock::new();
        let mut index = StreamIndex::new();
        for (i, name) in ["plain", "replace", "skip", "fail", "ok"].iter().enumerate() {
            let path = format!("C:\\s\\addon\\{name}.zdr");
            assert_eq!(index.add_entry(path.clone(), name, "zdr", 1), Some(i));
        }
        m.set_bind(r"C:\s\addon\plain.zdr", 0x2000, meta(8, 0x100, 0, false));
        m.set_bind(r"C:\s\addon\replace.zdr", 0x2001, meta(8, 0x101, 0, true));
        m.set_bind(r"C:\s\addon\skip.zdr", 0x2002, meta(8, 0x102, 0, false));
        m.set_bind(r"C:\s\addon\fail.zdr", 0x2003, meta(8, 0x103, 0, false));
        m.set_bind(r"C:\s\addon\ok.zdr", 0x2004, meta(8, 0x104, 0, false));
        m.slot(8, 0x100, 0, true, 5, K_INVALID_STR_INDEX);
        m.slot(8, 0x101, 0, true, 5, 0x77);
        m.slot(8, 0x102, 0, true, 5, 0x88);
        m.slot(8, 0x103, 0, true, K_INVALID_LOCAL_SLOT, K_INVALID_STR_INDEX);
        m.slot(8, 0x104, 0, true, K_INVALID_LOCAL_SLOT, K_INVALID_STR_INDEX);
        m.set_loaded(0x88);
        m.fail_register(0x2003);
        m.set_register_str(0x2004, 0x9100);
        m.set_register_str(0x0004_0000, 0x9200);
        let mut router = StreamRouter::new();
        router.register_addons_at_next_mount();
        let mut out = 0u32;
        assert!(router.on_register_streaming_file(
            &mut index,
            &mut m,
            0x0004_0000,
            &mut out
        ));
        assert_eq!(out, 0x9200);
        assert!(!router.early_addons_armed());
        assert_eq!(m.bind_calls.len(), 5);
        assert_eq!(
            m.slot_calls,
            vec![
                (8, 0x100, 0),
                (8, 0x101, 0),
                (8, 0x102, 0),
                (8, 0x103, 0),
                (8, 0x104, 0),
            ]
        );
        assert_eq!(m.loaded_calls, vec![0x77, 0x88]);
        assert!(m.replace_calls.is_empty());
        assert_eq!(
            m.register_calls,
            vec![
                (0x2003, K_INVALID_STR_INDEX),
                (0x2004, K_INVALID_STR_INDEX),
                (0x0004_0000, K_INVALID_STR_INDEX),
            ]
        );
        assert_eq!(
            m.events,
            vec![
                event(
                    StreamEventKind::Bound,
                    r"C:\s\addon\plain.zdr",
                    "bound to RawStreamer collection 0"
                ),
                event(
                    StreamEventKind::Bound,
                    r"C:\s\addon\replace.zdr",
                    "bound to RawStreamer collection 0"
                ),
                event(
                    StreamEventKind::Bound,
                    r"C:\s\addon\skip.zdr",
                    "bound to RawStreamer collection 0"
                ),
                event(
                    StreamEventKind::Bound,
                    r"C:\s\addon\fail.zdr",
                    "bound to RawStreamer collection 0"
                ),
                event(
                    StreamEventKind::Bound,
                    r"C:\s\addon\ok.zdr",
                    "bound to RawStreamer collection 0"
                ),
                event(
                    StreamEventKind::SyncError,
                    r"C:\s\addon\fail.zdr",
                    "RegisterStreamingFile failed for add-on asset"
                ),
                event(
                    StreamEventKind::RegisteredAddon,
                    r"C:\s\addon\ok.zdr",
                    "registered brand-new add-on streaming asset"
                ),
            ]
        );
        for i in 0..3 {
            assert_eq!(
                index.get_entry(i, None).unwrap().state,
                StreamEntryState::BoundToRaw
            );
        }
        let failed = index.get_entry(3, None).unwrap();
        assert_eq!(failed.state, StreamEntryState::Failed);
        assert_eq!(failed.raw_entry_idx, 0x2003);
        let ok = index.get_entry(4, None).unwrap();
        assert_eq!(ok.state, StreamEntryState::RegisteredAddon);
        assert_eq!(ok.str_index, 0x9100);
        let counters = index.counters();
        assert_eq!(counters.bind_failures, 0);
        assert_eq!(counters.addons_registered, 1);
        assert_eq!(counters.late_replacements, 0);
        assert_eq!(counters.skipped_loaded, 0);
        assert_eq!(counters.register_calls_seen, 1);
        assert_eq!(counters.mount_intercepts, 0);

        m.events.clear();
        m.slot_calls.clear();
        m.loaded_calls.clear();
        m.replace_calls.clear();
        m.register_calls.clear();
        let summary = router.sync_pending(&mut index, &mut m, false);
        assert_eq!(
            summary,
            StreamSyncSummary {
                bound_now: 0,
                addons_registered: 0,
                late_replacements: 1,
                skipped_loaded: 1,
                failures: 0,
                not_ready: 0,
            }
        );
        assert_eq!(
            m.slot_calls,
            vec![(8, 0x100, 0), (8, 0x101, 0), (8, 0x102, 0)]
        );
        assert_eq!(m.loaded_calls, vec![0x77, 0x88]);
        assert_eq!(m.replace_calls, vec![(0x77, 0x2001, true)]);
        assert!(m.register_calls.is_empty());
        assert_eq!(
            m.events,
            vec![
                event(
                    StreamEventKind::ReplacedLate,
                    r"C:\s\addon\replace.zdr",
                    "rebound unloaded streaming slot to RawStreamer handle"
                ),
                event(
                    StreamEventKind::SkippedLoaded,
                    r"C:\s\addon\skip.zdr",
                    "asset already loaded in streaming memory; skipped safely"
                ),
            ]
        );
        assert_eq!(
            index.get_entry(0, None).unwrap().state,
            StreamEntryState::BoundToRaw
        );
        let replaced = index.get_entry(1, None).unwrap();
        assert_eq!(replaced.state, StreamEntryState::ReplacedLate);
        assert_eq!(replaced.str_index, 0x77);
        let skipped = index.get_entry(2, None).unwrap();
        assert_eq!(skipped.state, StreamEntryState::SkippedLoaded);
        assert_eq!(skipped.str_index, 0x88);
        let counters = index.counters();
        assert_eq!(counters.addons_registered, 1);
        assert_eq!(counters.late_replacements, 1);
        assert_eq!(counters.skipped_loaded, 1);
        assert_eq!(counters.register_calls_seen, 1);
    }

    #[test]
    fn router_sync_guard_disabled_and_full_actions() {
        let mut m = Mock::new();
        let mut index = StreamIndex::new();
        let mut router = StreamRouter::new();
        let guard1 = index.try_sync();
        assert!(guard1.acquired());
        let guard2 = index.try_sync();
        assert!(!guard2.acquired());
        drop(guard2);
        assert!(guard1.acquired());
        assert_eq!(
            router.sync_pending(&mut index, &mut m, false),
            StreamSyncSummary::default()
        );
        let summary = router.sync_pending(&mut index, &mut m, true);
        assert_eq!(summary.not_ready, 1);
        assert_eq!(summary.bound_now, 0);
        assert!(m.bind_calls.is_empty());
        assert!(m.slot_calls.is_empty());
        assert!(m.register_calls.is_empty());
        assert!(m.events.is_empty());
        drop(guard1);
        let guard3 = index.try_sync();
        assert!(guard3.acquired());
        drop(guard3);

        let mut dm = Mock::new();
        let mut di = StreamIndex::new();
        di.add_entry(r"C:\s\d.zdr".to_string(), "d", "zdr", 1);
        di.set_enabled(false);
        let mut dr = StreamRouter::new();
        assert_eq!(
            dr.sync_pending(&mut di, &mut dm, false),
            StreamSyncSummary::default()
        );
        assert_eq!(
            dr.sync_pending(&mut di, &mut dm, true),
            StreamSyncSummary::default()
        );
        assert!(dm.bind_calls.is_empty());
        assert!(dm.slot_calls.is_empty());
        assert!(dm.events.is_empty());

        let mut m = Mock::new();
        let mut index = StreamIndex::new();
        let mut router = StreamRouter::new();
        let names = [
            "pending_addon",
            "notready",
            "replace",
            "skip",
            "nostr",
            "nolocal",
            "addonfail",
            "pendingfail",
        ];
        for (i, name) in names.iter().enumerate() {
            assert_eq!(
                index.add_entry(format!("C:\\s\\{name}.zdr"), name, "zdr", 1),
                Some(i)
            );
        }
        let path = |name: &str| format!("C:\\s\\{name}.zdr");
        m.set_bind(
            &path("pending_addon"),
            0x3001,
            meta(10, 0x101, 0, true),
        );
        m.slot(10, 0x101, 0, true, K_INVALID_LOCAL_SLOT, K_INVALID_STR_INDEX);
        m.set_register_str(0x3001, 0x7101);
        assert!(index.bind_entry(1, 0x3002, 10, 0x102, 0, false));
        assert!(index.bind_entry(2, 0x3003, 10, 0x103, 0, true));
        m.slot(10, 0x103, 0, true, 0x22, 0x300);
        assert!(index.bind_entry(3, 0x3004, 10, 0x104, 0, false));
        m.slot(10, 0x104, 0, true, 0x23, 0x301);
        m.set_loaded(0x301);
        assert!(index.bind_entry(4, 0x3005, 10, 0x105, 0, false));
        m.slot(10, 0x105, 0, true, 0x24, K_INVALID_STR_INDEX);
        assert!(index.bind_entry(5, 0x3006, 10, 0x106, 0, false));
        m.slot(10, 0x106, 0, true, K_INVALID_LOCAL_SLOT, 0x302);
        m.set_register_str(0x3006, 0x7106);
        assert!(index.bind_entry(6, 0x3007, 10, 0x107, 0, false));
        m.slot(10, 0x107, 0, true, K_INVALID_LOCAL_SLOT, K_INVALID_STR_INDEX);
        m.fail_register(0x3007);
        let summary = router.sync_pending(&mut index, &mut m, false);
        assert_eq!(
            summary,
            StreamSyncSummary {
                bound_now: 1,
                addons_registered: 2,
                late_replacements: 1,
                skipped_loaded: 1,
                failures: 2,
                not_ready: 1,
            }
        );
        assert_eq!(
            m.bind_calls,
            vec![path("pending_addon"), path("pendingfail")]
        );
        assert_eq!(
            m.slot_calls,
            vec![
                (10, 0x101, 0),
                (10, 0x102, 0),
                (10, 0x103, 0),
                (10, 0x104, 0),
                (10, 0x105, 0),
                (10, 0x106, 0),
                (10, 0x107, 0),
            ]
        );
        assert_eq!(m.loaded_calls, vec![0x300, 0x301]);
        assert_eq!(m.replace_calls, vec![(0x300, 0x3003, true)]);
        assert_eq!(
            m.register_calls,
            vec![
                (0x3001, K_INVALID_STR_INDEX),
                (0x3006, K_INVALID_STR_INDEX),
                (0x3007, K_INVALID_STR_INDEX),
            ]
        );
        assert_eq!(
            m.events,
            vec![
                event(
                    StreamEventKind::Bound,
                    &path("pending_addon"),
                    "bound to RawStreamer collection 0"
                ),
                event(
                    StreamEventKind::BindFailed,
                    &path("pendingfail"),
                    "RawStreamer::GetEntryIndex failed"
                ),
                event(
                    StreamEventKind::RegisteredAddon,
                    &path("pending_addon"),
                    "registered brand-new add-on streaming asset"
                ),
                event(
                    StreamEventKind::ReplacedLate,
                    &path("replace"),
                    "rebound unloaded streaming slot to RawStreamer handle"
                ),
                event(
                    StreamEventKind::SkippedLoaded,
                    &path("skip"),
                    "asset already loaded in streaming memory; skipped safely"
                ),
                event(
                    StreamEventKind::RegisteredAddon,
                    &path("nolocal"),
                    "registered brand-new add-on streaming asset"
                ),
                event(
                    StreamEventKind::SyncError,
                    &path("addonfail"),
                    "RegisterStreamingFile failed for add-on asset"
                ),
            ]
        );
        let states = [
            StreamEntryState::RegisteredAddon,
            StreamEntryState::BoundToRaw,
            StreamEntryState::ReplacedLate,
            StreamEntryState::SkippedLoaded,
            StreamEntryState::BoundToRaw,
            StreamEntryState::RegisteredAddon,
            StreamEntryState::Failed,
            StreamEntryState::Failed,
        ];
        for (i, state) in states.into_iter().enumerate() {
            assert_eq!(index.get_entry(i, None).unwrap().state, state, "{i}");
        }
        let e0 = index.get_entry(0, None).unwrap();
        assert_eq!(e0.raw_entry_idx, 0x3001);
        assert_eq!(e0.str_index, 0x7101);
        assert!(e0.is_resource);
        let e1 = index.get_entry(1, None).unwrap();
        assert_eq!(e1.raw_entry_idx, 0x3002);
        assert_eq!(e1.str_index, K_INVALID_STR_INDEX);
        let e2 = index.get_entry(2, None).unwrap();
        assert_eq!(e2.str_index, 0x300);
        let e3 = index.get_entry(3, None).unwrap();
        assert_eq!(e3.str_index, 0x301);
        let e4 = index.get_entry(4, None).unwrap();
        assert_eq!(e4.raw_entry_idx, 0x3005);
        assert_eq!(e4.str_index, K_INVALID_STR_INDEX);
        let e5 = index.get_entry(5, None).unwrap();
        assert_eq!(e5.str_index, 0x7106);
        let e6 = index.get_entry(6, None).unwrap();
        assert_eq!(e6.raw_entry_idx, 0x3007);
        assert_eq!(e6.str_index, K_INVALID_STR_INDEX);
        let e7 = index.get_entry(7, None).unwrap();
        assert_eq!(e7.raw_entry_idx, K_INVALID_RAW_ENTRY_INDEX);
        assert_eq!(index.bound_count, 7);
        let counters = index.counters();
        assert_eq!(counters.bind_failures, 1);
        assert_eq!(counters.addons_registered, 2);
        assert_eq!(counters.late_replacements, 1);
        assert_eq!(counters.skipped_loaded, 1);
        assert_eq!(counters.register_calls_seen, 0);
        assert_eq!(counters.mount_intercepts, 0);
        assert_eq!(index.lookup_by_hash32(10, 0x101), Some((0x3001, 0)));
        assert_eq!(index.lookup_by_hash32(10, 0x106), Some((0x3006, 5)));
        assert_eq!(index.lookup_by_hash32(10, 0x107), Some((0x3007, 6)));
        assert_eq!(index.lookup_by_hash32(10, 0x108), None);
    }

    #[test]
    fn router_on_register_mount_interception_and_guards() {
        let mut m = Mock::new();
        let mut index = StreamIndex::new();
        index.add_entry(r"C:\s\stock.zdr".to_string(), "stock", "zdr", 1);
        index.add_entry(r"C:\s\other.zdr".to_string(), "other", "zdr", 1);
        assert!(index.bind_entry(0, 0x4001, 3, 0xAAA, 0xBBBB_BBBB, true));
        assert!(index.bind_entry(1, 0x4002, 3, 0xCCC, 0, false));
        let mut router = StreamRouter::new();
        m.set_collection(0x0010_0000, meta(3, 0xAAA, 0, false));
        m.set_register_str(0x4001, 0x8801);
        let mut out = 123u32;
        assert!(router.on_register_streaming_file(
            &mut index,
            &mut m,
            0x0010_0000,
            &mut out
        ));
        assert_eq!(out, 0x8801);
        assert_eq!(m.collection_calls, vec![0x0010_0000]);
        assert_eq!(m.register_calls, vec![(0x4001, K_INVALID_STR_INDEX)]);
        assert_eq!(
            m.events,
            vec![event(
                StreamEventKind::InterceptedAtMount,
                r"C:\s\stock.zdr",
                "swapped packfile handle to RawStreamer collection 0 at mount"
            )]
        );
        let e0 = index.get_entry(0, None).unwrap();
        assert_eq!(e0.state, StreamEntryState::InterceptedAtMount);
        assert_eq!(e0.str_index, 0x8801);
        assert_eq!(e0.raw_entry_idx, 0x4001);
        let counters = index.counters();
        assert_eq!(counters.register_calls_seen, 1);
        assert_eq!(counters.mount_intercepts, 1);
        assert_eq!(counters.addons_registered, 0);
        assert_eq!(counters.late_replacements, 0);
        assert_eq!(counters.skipped_loaded, 0);
        assert_eq!(counters.bind_failures, 0);

        m.set_collection(0x0020_0000, meta(3, 0xCCC, 0, false));
        m.fail_register(0x4002);
        let mut out = 123u32;
        assert!(!router.on_register_streaming_file(
            &mut index,
            &mut m,
            0x0020_0000,
            &mut out
        ));
        assert_eq!(out, K_INVALID_STR_INDEX);
        assert_eq!(m.collection_calls, vec![0x0010_0000, 0x0020_0000]);
        assert_eq!(
            m.register_calls,
            vec![
                (0x4001, K_INVALID_STR_INDEX),
                (0x4002, K_INVALID_STR_INDEX),
            ]
        );
        let e1 = index.get_entry(1, None).unwrap();
        assert_eq!(e1.state, StreamEntryState::Failed);
        assert_eq!(e1.str_index, K_INVALID_STR_INDEX);
        assert_eq!(e1.raw_entry_idx, 0x4002);
        assert_eq!(
            m.events[1],
            event(
                StreamEventKind::SyncError,
                r"C:\s\other.zdr",
                "RegisterStreamingFile failed for mount-intercepted override"
            )
        );
        assert_eq!(index.counters().register_calls_seen, 2);
        assert_eq!(index.counters().mount_intercepts, 1);

        m.set_collection(0x0030_0000, meta(3, 0xCCC, 0xBBBB_BBBB, false));
        let mut out = 123u32;
        assert!(router.on_register_streaming_file(
            &mut index,
            &mut m,
            0x0030_0000,
            &mut out
        ));
        assert_eq!(out, 0x8801);
        assert_eq!(
            m.register_calls.last().unwrap(),
            &(0x4001, K_INVALID_STR_INDEX)
        );
        assert_eq!(
            m.events.last().unwrap(),
            &event(
                StreamEventKind::InterceptedAtMount,
                r"C:\s\stock.zdr",
                "swapped packfile handle to RawStreamer collection 0 at mount"
            )
        );
        assert_eq!(
            index.get_entry(0, None).unwrap().state,
            StreamEntryState::InterceptedAtMount
        );
        assert_eq!(index.counters().register_calls_seen, 3);
        assert_eq!(index.counters().mount_intercepts, 2);

        let collection_before = m.collection_calls.len();
        m.set_register_str(0x77, 0x8877);
        let mut out = 0u32;
        assert!(router.on_register_streaming_file(&mut index, &mut m, 0x77, &mut out));
        assert_eq!(out, 0x8877);
        assert_eq!(m.collection_calls.len(), collection_before);
        assert_eq!(
            m.register_calls.last().unwrap(),
            &(0x77, K_INVALID_STR_INDEX)
        );
        assert_eq!(index.counters().register_calls_seen, 4);
        assert_eq!(index.counters().mount_intercepts, 2);

        m.set_collection(0x0040_0000, meta(K_INVALID_FILE_TYPE_ID, 0xAAA, 0, false));
        m.set_register_str(0x0040_0000, 0x8840);
        let mut out = 0u32;
        assert!(router.on_register_streaming_file(
            &mut index,
            &mut m,
            0x0040_0000,
            &mut out
        ));
        assert_eq!(out, 0x8840);
        assert_eq!(m.collection_calls.last().unwrap(), &0x0040_0000);
        assert_eq!(
            m.register_calls.last().unwrap(),
            &(0x0040_0000, K_INVALID_STR_INDEX)
        );
        assert_eq!(index.counters().register_calls_seen, 5);
        assert_eq!(index.counters().mount_intercepts, 2);

        m.set_register_str(0x0050_0000, 0x8850);
        let mut out = 0u32;
        assert!(router.on_register_streaming_file(
            &mut index,
            &mut m,
            0x0050_0000,
            &mut out
        ));
        assert_eq!(out, 0x8850);
        assert_eq!(m.collection_calls.last().unwrap(), &0x0050_0000);
        assert_eq!(
            m.register_calls.last().unwrap(),
            &(0x0050_0000, K_INVALID_STR_INDEX)
        );
        assert_eq!(index.counters().register_calls_seen, 6);

        m.set_collection(0x0060_0000, meta(3, 0x999, 0, false));
        m.set_register_str(0x0060_0000, 0x8860);
        let mut out = 0u32;
        assert!(router.on_register_streaming_file(
            &mut index,
            &mut m,
            0x0060_0000,
            &mut out
        ));
        assert_eq!(out, 0x8860);
        assert_eq!(m.collection_calls.last().unwrap(), &0x0060_0000);
        assert_eq!(
            m.register_calls.last().unwrap(),
            &(0x0060_0000, K_INVALID_STR_INDEX)
        );
        assert_eq!(index.counters().register_calls_seen, 7);
        assert_eq!(index.counters().mount_intercepts, 2);

        index.set_enabled(false);
        let collection_before = m.collection_calls.len();
        let register_seen = index.counters().register_calls_seen;
        m.set_collection(0x0070_0000, meta(3, 0xAAA, 0, false));
        m.set_register_str(0x0070_0000, 0x8870);
        let mut out = 0u32;
        assert!(router.on_register_streaming_file(
            &mut index,
            &mut m,
            0x0070_0000,
            &mut out
        ));
        assert_eq!(out, 0x8870);
        assert_eq!(m.collection_calls.len(), collection_before);
        assert_eq!(index.counters().register_calls_seen, register_seen);
        assert_eq!(
            m.register_calls.last().unwrap(),
            &(0x0070_0000, K_INVALID_STR_INDEX)
        );
        assert_eq!(index.counters().mount_intercepts, 2);
        assert_eq!(
            m.events,
            vec![
                event(
                    StreamEventKind::InterceptedAtMount,
                    r"C:\s\stock.zdr",
                    "swapped packfile handle to RawStreamer collection 0 at mount"
                ),
                event(
                    StreamEventKind::SyncError,
                    r"C:\s\other.zdr",
                    "RegisterStreamingFile failed for mount-intercepted override"
                ),
                event(
                    StreamEventKind::InterceptedAtMount,
                    r"C:\s\stock.zdr",
                    "swapped packfile handle to RawStreamer collection 0 at mount"
                ),
            ]
        );
    }
}
