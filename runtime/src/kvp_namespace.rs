use std::path::{Component, Path, PathBuf};

use crate::filecache::{hex, sha256};
use crate::resources::valid_resource_name;
use crate::serverkeys::normalize;

fn path_inside(base: &Path, candidate: &Path) -> bool {
    if candidate == base {
        return false;
    }
    let Ok(rel) = candidate.strip_prefix(base) else {
        return false;
    };
    if rel.as_os_str().is_empty() {
        return false;
    }
    rel.components()
        .all(|c| matches!(c, Component::Normal(_)))
}

pub fn file(base: &Path, endpoint: &str, resource: &str) -> Option<PathBuf> {
    if !valid_resource_name(resource) {
        return None;
    }
    let server = normalize(endpoint);
    if server.is_empty() {
        return None;
    }
    let mut label = format!("vimp-client-kvp-v2:{server}");
    label.push('\0');
    label.push_str(resource);
    let candidate = base.join(format!("vimp-kvp-v2-{}.txt", hex(&sha256(label.as_bytes()))));
    path_inside(base, &candidate).then_some(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "vimp-kvp-namespace-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn scopes_are_distinct_and_stable() {
        let dir = temp_dir();
        let a = file(&dir, " alpha.example:7788 ", "garage").unwrap();
        let b = file(&dir, "beta.example:7788", "garage").unwrap();
        let port = file(&dir, "alpha.example:7789", "garage").unwrap();
        let other = file(&dir, "alpha.example:7788", "inventory").unwrap();
        let legacy = dir.join("vimp-kvp-garage.txt");
        assert!(a.parent() == Some(dir.as_path()));
        assert!(b.parent() == Some(dir.as_path()));
        assert_eq!(a, file(&dir, "ALPHA.EXAMPLE:7788", "garage").unwrap());
        assert_ne!(a, b);
        assert_ne!(a, port);
        assert_ne!(a, other);
        assert_ne!(a, legacy);
        assert_eq!(file(&dir, "", "garage"), None);
        assert_eq!(file(&dir, "   ", "garage"), None);
        assert_eq!(file(&dir, "alpha.example:7788", ""), None);
        assert_eq!(file(&dir, "alpha.example:7788", "bad name"), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn writes_stay_within_their_scope_and_legacy_file() {
        let dir = temp_dir();
        let a = file(&dir, "alpha.example:7788", "garage").unwrap();
        let b = file(&dir, "beta.example:7788", "garage").unwrap();
        let legacy = dir.join("vimp-kvp-garage.txt");
        assert!(!a.exists() && !b.exists());
        fs::write(&legacy, b"previous preference").unwrap();
        fs::write(&a, b"red").unwrap();
        assert!(!b.exists());
        fs::write(&b, b"blue").unwrap();
        assert_eq!(
            fs::read(file(&dir, "alpha.example:7788", "garage").unwrap()).unwrap(),
            b"red"
        );
        assert_eq!(fs::read(&b).unwrap(), b"blue");
        assert_eq!(fs::read(&legacy).unwrap(), b"previous preference");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn path_inside_rejects_escapes_and_empty_names() {
        let base = Path::new("C:\\data");
        assert!(!path_inside(base, base));
        assert!(path_inside(base, &base.join("file.txt")));
        assert!(!path_inside(base, Path::new("C:\\data\\..\\other.txt")));
        assert!(!path_inside(base, Path::new("C:\\other\\file.txt")));
    }
}
