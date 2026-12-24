use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::script_guard::{normalized_page_path, path_inside, valid_resource_file, valid_resource_name};

pub const MAX_FILES: usize = 256;
pub const MAX_FILE: u64 = 4 << 20;
pub const MAX_TOTAL: u64 = 32 << 20;
pub const MANUAL_MAX_MS: u64 = 180_000;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folder {
    pub res: String,
    pub page: String,
    pub message: String,
    pub manual: bool,
    pub files: BTreeMap<String, Vec<u8>>,
}

fn trim_line(s: &str) -> &str {
    s.trim_end_matches(|c| c == '\r' || c == ' ')
}

pub fn parse_marker(body: &[u8], page: &mut String, manual: &mut bool) -> bool {
    let text = String::from_utf8_lossy(body);
    page.clear();
    *manual = false;
    let mut first = true;
    for raw in text.split('\n') {
        let line = trim_line(raw);
        if first {
            *page = normalized_page_path(line);
        } else if line == "manual" {
            *manual = true;
        }
        first = false;
    }
    valid_resource_file(page)
}

fn read_limited(path: &Path, max: u64) -> Option<Vec<u8>> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > max {
        return None;
    }
    fs::read(path).ok()
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let Ok(link) = fs::symlink_metadata(&path) else {
            continue;
        };
        if link.is_dir() {
            collect_files(&path, out);
        } else if link.is_file() || (link.file_type().is_symlink() && fs::metadata(&path).is_ok_and(|m| m.is_file())) {
            out.push(path);
        }
    }
}

fn relative_slash(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    let mut parts = Vec::new();
    for comp in rel.components() {
        match comp {
            std::path::Component::Normal(s) => parts.push(s.to_string_lossy().into_owned()),
            _ => return None,
        }
    }
    if parts.is_empty() {
        return None;
    }
    Some(parts.join("/"))
}

pub fn read_folder(dir: &Path, out: &mut Folder, why: &mut String) -> bool {
    *out = Folder::default();
    why.clear();
    let Some(head) = read_limited(&dir.join("loadscreen.txt"), 4096) else {
        *why = "no loadscreen.txt".to_string();
        return false;
    };
    let text = String::from_utf8_lossy(&head);
    let mut lines = text.split('\n');
    let res = trim_line(lines.next().unwrap_or("")).to_string();
    let page = normalized_page_path(trim_line(lines.next().unwrap_or("")));
    let mode = trim_line(lines.next().unwrap_or(""));
    out.res = res;
    out.page = page;
    out.manual = mode == "manual";
    if !valid_resource_name(&out.res) || !valid_resource_file(&out.page) {
        *why = "loadscreen.txt names no good resource or page".to_string();
        return false;
    }
    out.message = read_limited(&dir.join("server.json"), 64 * 1024)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    let root = dir.join("files");
    let mut found = Vec::new();
    collect_files(&root, &mut found);
    let mut total: u64 = 0;
    for path in found {
        let Some(rel) = relative_slash(&root, &path) else {
            continue;
        };
        if !valid_resource_file(&rel) || !path_inside(&root, &path) {
            continue;
        }
        if out.files.len() >= MAX_FILES {
            *why = "too many files".to_string();
            return false;
        }
        let Some(body) = read_limited(&path, MAX_FILE) else {
            *why = format!("a file could not be read, or they are too big: {}", rel);
            return false;
        };
        total += body.len() as u64;
        if total > MAX_TOTAL {
            *why = format!("a file could not be read, or they are too big: {}", rel);
            return false;
        }
        out.files.insert(rel, body);
    }
    if !out.files.contains_key(&out.page) {
        *why = "its page is not among its files".to_string();
        return false;
    }
    true
}

pub fn connecting_message(text: &str) -> String {
    let mut out = Vec::with_capacity(text.len() + 64);
    out.extend_from_slice(b"{\"type\":\"vimpConnecting\",\"eventName\":\"vimpConnecting\",\"message\":\"");
    for &c in text.as_bytes() {
        if c == b'"' || c == b'\\' {
            out.push(b'\\');
            out.push(c);
        } else if c < 0x20 {
            out.extend_from_slice(format!("\\u{:04x}", c).as_bytes());
        } else {
            out.push(c);
        }
    }
    out.extend_from_slice(b"\"}");
    String::from_utf8(out).unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Close {
    No,
    Refused,
    In,
    Late,
}

pub fn close_why(c: Close) -> &'static str {
    match c {
        Close::Refused => "the server refused the player, or the connection dropped",
        Close::In => "the player is in",
        Close::Late => "its script never closed it",
        Close::No => "",
    }
}

pub fn decide(manual: bool, refused_or_dropped: bool, in_at: u64, now: u64) -> Close {
    if refused_or_dropped {
        return Close::Refused;
    }
    if in_at == 0 {
        return Close::No;
    }
    if !manual {
        return Close::In;
    }
    if now.saturating_sub(in_at) >= MANUAL_MAX_MS {
        Close::Late
    } else {
        Close::No
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_and_connecting_message_match_the_loader() {
        let mut page = String::new();
        let mut manual = false;
        assert!(parse_marker(b"./ui/index.html \r\nmanual\n", &mut page, &mut manual));
        assert_eq!(page, "ui/index.html");
        assert!(manual);
        assert!(!parse_marker(b"../x.html\nmanual", &mut page, &mut manual));
        assert_eq!(
            connecting_message("a\"b\\c\n\u{00e9}"),
            "{\"type\":\"vimpConnecting\",\"eventName\":\"vimpConnecting\",\"message\":\"a\\\"b\\\\c\\u000a\u{00e9}\"}"
        );
        assert_eq!(decide(false, true, 0, 0), Close::Refused);
        assert_eq!(decide(false, false, 0, 10), Close::No);
        assert_eq!(decide(false, false, 100, 500), Close::In);
        assert_eq!(decide(true, false, 100, 100 + MANUAL_MAX_MS - 1), Close::No);
        assert_eq!(decide(true, false, 100, 100 + MANUAL_MAX_MS), Close::Late);
    }

    #[test]
    fn folder_accepts_page_and_rejects_missing_page_or_escape() {
        let base = std::env::temp_dir().join(format!("vimp-ls-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("files/ui")).unwrap();
        fs::write(base.join("loadscreen.txt"), "res\nui/index.html\nmanual\n").unwrap();
        fs::write(base.join("server.json"), "{\"a\":1}").unwrap();
        fs::write(base.join("files/ui/index.html"), "<html>").unwrap();
        let mut f = Folder::default();
        let mut why = String::new();
        assert!(read_folder(&base, &mut f, &mut why), "{why}");
        assert_eq!(f.res, "res");
        assert_eq!(f.page, "ui/index.html");
        assert!(f.manual);
        assert_eq!(f.message, "{\"a\":1}");
        assert_eq!(f.files.get("ui/index.html").unwrap(), b"<html>");
        fs::remove_file(base.join("files/ui/index.html")).unwrap();
        assert!(!read_folder(&base, &mut f, &mut why));
        assert_eq!(why, "its page is not among its files");
        let _ = fs::remove_dir_all(&base);
    }
}
