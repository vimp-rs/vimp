use crate::script_guard::{
    normalized_page_path, path_inside, valid_resource_file, valid_resource_name,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const K_MAX_FILES: usize = 256;
pub const K_MAX_FILE: u64 = 4 << 20;
pub const K_MAX_TOTAL: u64 = 32 << 20;
pub const K_MANUAL_MAX_MS: u64 = 180000;

fn trim_end(line: &str) -> &str {
    line.trim_end_matches(|c| c == '\r' || c == ' ')
}

pub fn parse_marker(body: &str) -> Option<(String, bool)> {
    let mut page = String::new();
    let mut manual = false;
    let mut first = true;
    for raw in body.split('\n') {
        let line = trim_end(raw);
        if first {
            page = normalized_page_path(line);
            first = false;
        } else if line == "manual" {
            manual = true;
        }
    }
    if valid_resource_file(&page) {
        Some((page, manual))
    } else {
        None
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folder {
    pub res: String,
    pub page: String,
    pub message: String,
    pub manual: bool,
    pub files: BTreeMap<String, Vec<u8>>,
}

fn read_bounded(p: &Path, max: u64) -> Option<Vec<u8>> {
    let meta = fs::metadata(p).ok()?;
    if !meta.is_file() || meta.len() > max {
        return None;
    }
    fs::read(p).ok()
}

fn walk_files(base: &Path, current: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(current) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if meta.is_dir() {
            walk_files(base, &path, out);
        } else if meta.is_file() {
            let Ok(rel) = path.strip_prefix(base) else {
                continue;
            };
            let rel: String = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            out.push((rel, path));
        }
    }
}

pub fn read_folder(dir: &Path) -> Result<Folder, String> {
    let mut out = Folder::default();
    let head = fs::read_to_string(dir.join("loadscreen.txt"))
        .ok()
        .filter(|s| s.len() as u64 <= 4096)
        .ok_or_else(|| "no loadscreen.txt".to_string())?;
    let mut lines = head.split('\n');
    let mut res = trim_end(lines.next().unwrap_or("")).to_string();
    let mut page = trim_end(lines.next().unwrap_or("")).to_string();
    let mode = trim_end(lines.next().unwrap_or("")).to_string();
    res.truncate(res.len());
    page = normalized_page_path(&page);
    out.manual = mode == "manual";
    out.res = res;
    out.page = page;
    if !valid_resource_name(&out.res) || !valid_resource_file(&out.page) {
        return Err("loadscreen.txt names no good resource or page".to_string());
    }
    out.message = read_bounded(&dir.join("server.json"), 64 * 1024)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    let root = dir.join("files");
    let mut found = Vec::new();
    walk_files(&root, &root, &mut found);
    found.sort();
    let mut total = 0u64;
    for (rel, path) in found {
        if !valid_resource_file(&rel) || !path_inside(&root, &path) {
            continue;
        }
        if out.files.len() >= K_MAX_FILES {
            return Err("too many files".to_string());
        }
        let Some(body) = read_bounded(&path, K_MAX_FILE) else {
            return Err(format!("a file could not be read, or they are too big: {}", rel));
        };
        total += body.len() as u64;
        if total > K_MAX_TOTAL {
            return Err(format!("a file could not be read, or they are too big: {}", rel));
        }
        out.files.insert(rel, body);
    }
    if !out.files.contains_key(&out.page) {
        return Err("its page is not among its files".to_string());
    }
    Ok(out)
}

pub fn connecting_message(text: &str) -> String {
    let mut o = String::from("{\"type\":\"vimpConnecting\",\"eventName\":\"vimpConnecting\",\"message\":\"");
    for b in text.bytes() {
        if b == b'"' || b == b'\\' {
            o.push('\\');
            o.push(b as char);
        } else if b < 0x20 {
            o.push_str(&format!("\\u{:04x}", b));
        } else {
            o.push(b as char);
        }
    }
    o.push_str("\"}");
    o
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
    if now.saturating_sub(in_at) >= K_MANUAL_MAX_MS {
        Close::Late
    } else {
        Close::No
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_file(p: &Path, body: &str) {
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(p, body).unwrap();
    }

    #[test]
    fn markers_and_messages() {
        assert_eq!(
            parse_marker("html/index.html"),
            Some(("html/index.html".to_string(), false))
        );
        assert_eq!(
            parse_marker("./html/index.html\r\nmanual\r\n"),
            Some(("html/index.html".to_string(), true))
        );
        assert_eq!(parse_marker("../x.html"), None);
        assert_eq!(parse_marker(""), None);
        assert_eq!(
            connecting_message("Queue: \"3\"\n"),
            "{\"type\":\"vimpConnecting\",\"eventName\":\"vimpConnecting\",\"message\":\"Queue: \\\"3\\\"\\u000a\"}"
        );
        assert_eq!(decide(false, false, 0, 5000), Close::No);
        assert_eq!(decide(false, true, 0, 5000), Close::Refused);
        assert_eq!(decide(false, false, 4000, 5000), Close::In);
        assert_eq!(decide(true, false, 4000, 5000), Close::No);
        assert_eq!(decide(true, false, 4000, 4000 + K_MANUAL_MAX_MS), Close::Late);
        assert_eq!(decide(true, true, 4000, 5000), Close::Refused);
        assert!(close_why(Close::Late).contains("never closed"));
        assert!(close_why(Close::No).is_empty());
    }

    #[test]
    fn folder_reading() {
        let dir = std::env::temp_dir().join(format!("vimp-loadscreen-rs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        write_file(
            &dir.join("loadscreen.txt"),
            "vimp-loadscreen\nhtml/index.html\nmanual\n",
        );
        write_file(&dir.join("server.json"), "{\"type\":\"vimpServer\"}");
        write_file(&dir.join("files/html/index.html"), "<p>hi</p>");
        write_file(&dir.join("files/html/fonts/a.ttf"), "font");
        let f = read_folder(&dir).unwrap();
        assert!(f.res == "vimp-loadscreen" && f.page == "html/index.html" && f.manual);
        assert_eq!(f.message, "{\"type\":\"vimpServer\"}");
        assert_eq!(f.files.len(), 2);
        assert_eq!(f.files["html/fonts/a.ttf"], b"font");

        write_file(
            &dir.join("loadscreen.txt"),
            "vimp-loadscreen\nhtml/missing.html\nauto\n",
        );
        assert_eq!(read_folder(&dir).unwrap_err(), "its page is not among its files");
        write_file(&dir.join("loadscreen.txt"), "bad name!\nhtml/index.html\nauto\n");
        assert!(read_folder(&dir).unwrap_err().contains("no good resource or page"));
        assert_eq!(
            read_folder(&dir.join("nothing")).unwrap_err(),
            "no loadscreen.txt"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
