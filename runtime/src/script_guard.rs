use std::fs;
use std::path::{Component, Path, PathBuf};

pub use crate::resources::{
    accept_blob, is_reserved_device_name, is_script_blob, normalized_page_path, valid_resource_file,
    valid_resource_name, FileBudget, MAX_FILES_BYTES, MAX_FILE_PATH, MAX_RESOURCES, MAX_RESOURCE_FILES,
    MAX_RESOURCE_NAME,
};

pub const LOWEST_ADDRESS: u32 = 0x10000;
pub const STRING_SLACK: usize = 4096;
pub const MAX_NATIVE_STRING: usize = 1 << 20;

fn weakly_canonical(path: &Path) -> Option<PathBuf> {
    let abs = std::path::absolute(path).ok()?;
    let mut current = PathBuf::new();
    for comp in abs.components() {
        match comp {
            Component::Prefix(p) => current.push(p.as_os_str()),
            Component::RootDir => current.push(Component::RootDir.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if current.file_name().is_some() {
                    current.pop();
                }
            }
            Component::Normal(name) => {
                current.push(name);
                if let Ok(c) = fs::canonicalize(&current) {
                    current = c;
                }
            }
        }
    }
    Some(current)
}

pub fn path_inside(base: &Path, candidate: &Path) -> bool {
    let Some(b) = weakly_canonical(base) else {
        return false;
    };
    let Some(c) = weakly_canonical(candidate) else {
        return false;
    };
    if c == b {
        return false;
    }
    let Ok(rel) = c.strip_prefix(&b) else {
        return false;
    };
    if rel.as_os_str().is_empty() {
        return false;
    }
    rel.components()
        .all(|comp| matches!(comp, Component::Normal(_)))
}

pub fn number_names_memory<F: Fn(u32) -> bool>(v: u32, committed: F) -> bool {
    v >= LOWEST_ADDRESS && committed(v)
}

pub fn arena_place(used: usize, cap: usize, n: usize) -> Option<usize> {
    if used > cap {
        return None;
    }
    let at = used.checked_add(15)? & !15usize;
    if n > MAX_NATIVE_STRING || at > cap || cap - at < n.saturating_add(STRING_SLACK) {
        return None;
    }
    Some(at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_base() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let base = std::env::temp_dir().join(format!("vimp-guard-test-{}-{}", std::process::id(), nanos));
        fs::create_dir_all(base.join("sub")).unwrap();
        base
    }

    #[test]
    fn containment_accepts_descendants_and_rejects_escapes() {
        let base = temp_base();
        assert!(path_inside(&base, &base.join("vimp-kvp-hello.txt")));
        assert!(path_inside(&base, &base.join("sub").join("x.txt")));
        assert!(path_inside(&base, &base.join("missing").join("x.txt")));
        assert!(!path_inside(&base, &base.join("vimp-kvp-..\\..\\..\\x.txt")));
        assert!(!path_inside(&base, &base.join("..").join("x.txt")));
        assert!(!path_inside(&base, &base.join("sub").join("..").join("..").join("x.txt")));
        assert!(!path_inside(&base, &base));
        assert!(!path_inside(&base, &Path::new("C:\\Windows\\x.txt")));
        let sibling = PathBuf::from(format!("{}-other", base.display())).join("x.txt");
        assert!(!path_inside(&base, &sibling));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn number_memory_rule_refuses_first_64_kb_and_noncommitted() {
        let all = |_v: u32| true;
        let none = |_v: u32| false;
        assert!(!number_names_memory(0, all));
        assert!(!number_names_memory(1, all));
        assert!(!number_names_memory(0xFFFF, all));
        assert!(number_names_memory(0x10000, all));
        assert!(number_names_memory(0x3F80_0000, all));
        assert!(number_names_memory(0xFFFF_FFFF, all));
        assert!(!number_names_memory(0x10000, none));
        assert!(!number_names_memory(0x7FFE_0000, none));
    }

    #[test]
    fn arena_places_strings_16_aligned_with_trailing_slack() {
        assert_eq!(arena_place(0, 1 << 20, 10), Some(0));
        assert_eq!(arena_place(11, 1 << 20, 10), Some(16));
        assert_eq!(arena_place(0, STRING_SLACK + 10, 10), Some(0));
        assert_eq!(arena_place(0, STRING_SLACK + 9, 10), None);
        assert_eq!(arena_place(1 << 20, 1 << 20, 0), None);
        assert_eq!(arena_place(0, 8 << 20, MAX_NATIVE_STRING + 1), None);
        assert_eq!(arena_place(usize::MAX - 8, 1 << 20, 1), None);
    }

    #[test]
    fn guard_reexports_keep_name_file_gate_and_budget_rules() {
        assert!(valid_resource_name("hello"));
        assert!(!valid_resource_name("CON"));
        assert!(!valid_resource_name("COM\u{00b9}"));
        assert!(valid_resource_file("html/js/app.js"));
        assert!(!valid_resource_file("dir./x"));
        assert_eq!(normalized_page_path("./html\\index.html"), "html/index.html");
        assert!(!valid_resource_file(&normalized_page_path("../index.html")));
        assert!(accept_blob(2, true));
        assert!(!accept_blob(2, false));
        assert!(is_script_blob(61) && !is_script_blob(60));
        let mut b = FileBudget::default();
        assert!(b.fits(4 << 20, 0, true, 0, true, 0));
        b.kept(4 << 20, 0);
        assert!(b.fits(1, 4 << 20, false, 1, false, 1));
        b.kept(1, 4 << 20);
        assert_eq!(b.bytes, 1);
        b.dropped(9);
        assert_eq!(b.bytes, 0);
    }
}
