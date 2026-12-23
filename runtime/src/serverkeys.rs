use crate::filecache::{hex, sha256, Hash};

pub fn hmac(key: &[u8], msg: &[u8]) -> Hash {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..32].copy_from_slice(&sha256(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut inner = [0x36u8; 64];
    let mut outer = [0x5cu8; 64];
    for i in 0..64 {
        inner[i] ^= k[i];
        outer[i] ^= k[i];
    }
    let mut inner_msg = Vec::with_capacity(64 + msg.len());
    inner_msg.extend_from_slice(&inner);
    inner_msg.extend_from_slice(msg);
    let ih = sha256(&inner_msg);
    let mut outer_msg = Vec::with_capacity(96);
    outer_msg.extend_from_slice(&outer);
    outer_msg.extend_from_slice(&ih);
    sha256(&outer_msg)
}

pub fn normalize(server: &str) -> String {
    let trimmed = server.trim_matches(|c: char| c.is_ascii_whitespace());
    trimmed.to_ascii_lowercase()
}

pub fn derive(secret: &str, server: &str) -> String {
    let msg = format!("vimp-server-key:{}", normalize(server));
    hex(&hmac(secret.as_bytes(), msg.as_bytes()))[..40].to_string()
}

pub fn listed(text: &str, server: &str) -> bool {
    let want = normalize(server);
    if want.is_empty() {
        return false;
    }
    text.split('\n').any(|line| normalize(line) == want)
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Choice {
    pub key: String,
    pub server_key: String,
    pub install_key: bool,
}

pub fn choose(
    on: bool,
    install_key: &str,
    secret: &str,
    server: &str,
    known: bool,
    given: bool,
) -> Choice {
    let mut c = Choice::default();
    if !on || secret.is_empty() {
        c.key = install_key.to_string();
        c.install_key = !install_key.is_empty();
        return c;
    }
    c.server_key = derive(secret, server);
    if (known || given) && !install_key.is_empty() {
        c.key = install_key.to_string();
        c.install_key = true;
    } else {
        c.key = c.server_key.clone();
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_matches_rfc_4231_cases() {
        assert_eq!(
            hex(&hmac(&[0x0bu8; 20], b"Hi There")),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
        assert_eq!(
            hex(&hmac(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert_eq!(
            hex(&hmac(
                &[0xaau8; 131],
                b"Test Using Larger Than Block-Size Key - Hash Key First"
            )),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn derive_is_stable_per_server_and_secret() {
        let secret = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
        let a = derive(secret, "play.example.com:7788");
        assert_eq!(a.len(), 40);
        assert_eq!(a, derive(secret, "  PLAY.example.com:7788 "));
        assert_ne!(a, derive(secret, "play.example.com:7789"));
        assert_ne!(a, derive(&format!("{secret}0"), "play.example.com:7788"));
    }

    #[test]
    fn listed_normalizes_lines_and_ignores_empty_servers() {
        assert!(listed("a.example:1\nplay.example.com:7788\n", "Play.Example.com:7788"));
        assert!(!listed("a.example:1\n", "play.example.com:7788"));
        assert!(!listed("\n\n", ""));
        assert!(listed("  PLAY.EXAMPLE:7788 \r\n", "play.example:7788"));
    }

    #[test]
    fn choose_keeps_install_key_only_for_known_or_listed_servers() {
        let secret = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
        let install = "0123456789abcdef0123456789abcdef01234567";
        let off = choose(false, install, secret, "s:1", false, false);
        assert!(off.key == install && off.server_key.is_empty() && off.install_key);
        let fresh = choose(true, install, secret, "s:1", false, false);
        assert!(fresh.key == fresh.server_key && fresh.key != install && !fresh.install_key);
        let known = choose(true, install, secret, "s:1", true, false);
        assert!(known.key == install && known.server_key == fresh.server_key && known.install_key);
        let given = choose(true, install, secret, "s:1", false, true);
        assert!(given.key == install && given.install_key);
        let nosecret = choose(true, install, "", "s:1", false, false);
        assert!(nosecret.key == install && nosecret.server_key.is_empty() && nosecret.install_key);
        let noinstall = choose(true, "", secret, "s:1", true, true);
        assert_eq!(noinstall.key, noinstall.server_key);
        assert!(!noinstall.install_key);
    }
}
