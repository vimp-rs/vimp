use std::fs;
use std::path::{Path, PathBuf};

use vimp_proto::seal;
pub use vimp_proto::sha256::{hex, sha256};

pub type Hash = [u8; 32];
pub type Key = [u8; 32];

pub fn chacha20(key: &Key, nonce: &[u8; 12], counter: u32, data: &mut [u8]) {
    seal::chacha20(key, nonce, counter, data);
}

pub fn seal_file(key: &Key, plain: &[u8]) -> Vec<u8> {
    seal::seal(key, plain)
}

pub fn open_file(key: &Key, sealed: &[u8]) -> Option<Vec<u8>> {
    seal::open(key, sealed)
}

pub fn path_of(dir: &Path, h: &Hash) -> PathBuf {
    let x = hex(h);
    dir.join(&x[..2]).join(&x)
}

pub fn read(dir: &Path, h: &Hash, size: usize, out: &mut Vec<u8>) -> bool {
    if dir.as_os_str().is_empty() {
        return false;
    }
    let path = path_of(dir, h);
    let Ok(meta) = fs::metadata(&path) else {
        return false;
    };
    if meta.len() != size as u64 {
        let _ = fs::remove_file(&path);
        return false;
    }
    let Ok(bytes) = fs::read(&path) else {
        return false;
    };
    if bytes.len() != size || sha256(&bytes) != *h {
        let _ = fs::remove_file(&path);
        return false;
    }
    *out = bytes;
    true
}

pub fn write(dir: &Path, bytes: &[u8]) -> bool {
    if dir.as_os_str().is_empty() {
        return false;
    }
    let h = sha256(bytes);
    let path = path_of(dir, &h);
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() == bytes.len() as u64 {
            return true;
        }
    }
    let Some(parent) = path.parent() else {
        return false;
    };
    if fs::create_dir_all(parent).is_err() {
        return false;
    }
    let mut tmp_name = path.as_os_str().to_os_string();
    tmp_name.push(".game");
    let tmp = PathBuf::from(tmp_name);
    if fs::write(&tmp, bytes).is_err() {
        let _ = fs::remove_file(&tmp);
        return false;
    }
    if fs::rename(&tmp, &path).is_err() {
        let _ = fs::remove_file(&tmp);
        return path.exists();
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vimp-filecache-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn sha256_matches_fips_vectors() {
        assert_eq!(
            hex(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex(&sha256(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(
            hex(&sha256(&vec![b'a'; 1_000_000])),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn chacha20_matches_rfc_and_seal_round_trips() {
        let key: Key = core::array::from_fn(|i| i as u8);
        let nonce = [0, 0, 0, 0, 0, 0, 0, 0x4a, 0, 0, 0, 0];
        let mut text = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.".to_vec();
        chacha20(&key, &nonce, 1, &mut text);
        assert_eq!((text[0], text[1], text[63], text[64], *text.last().unwrap()), (0x6e, 0x2e, 0xd8, 0x07, 0x4d));
        let k = [7u8; 32];
        let plain = b"RegisterCommand('x', function() end)";
        let sealed = seal_file(&k, plain);
        assert!(!sealed.windows(8).any(|w| w == b"Register"));
        assert_eq!(open_file(&k, &sealed).as_deref(), Some(plain.as_slice()));
        assert_eq!(open_file(&[8u8; 32], &sealed), None);
        assert_eq!(
            hex(&sha256(&seal_file(&k, b"print(1)"))),
            "a1d7b0195eae3ae0978968309ca22da50dcf4ccf71f1b4a32ebbb6cfaaf71713"
        );
    }

    #[test]
    fn cache_layout_read_write_and_bad_file_removal() {
        let dir = temp_dir("rw");
        let body = b"print('hi')";
        let h = sha256(body);
        assert_eq!(path_of(&dir, &h), dir.join(&hex(&h)[..2]).join(hex(&h)));
        let mut out = Vec::new();
        assert!(!read(&dir, &h, body.len(), &mut out));
        assert!(write(&dir, body));
        assert!(read(&dir, &h, body.len(), &mut out));
        assert_eq!(out, body);
        assert!(write(&dir, body));
        let path = path_of(&dir, &h);
        fs::write(&path, b"print('ho')").unwrap();
        out.clear();
        assert!(!read(&dir, &h, body.len(), &mut out));
        assert!(out.is_empty());
        assert!(!path.exists());
        assert!(write(&dir, body));
        assert!(!read(&dir, &h, body.len() + 1, &mut out));
        assert!(!read(Path::new(""), &h, body.len(), &mut out));
        assert!(!write(Path::new(""), body));
        let _ = fs::remove_dir_all(&dir);
    }
}
