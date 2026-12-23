use crate::frame::{MAGIC as V3_MAGIC, PROTOCOL_VERSION};
use vimp_proto::Msg;

pub const LEGACY_MAGIC: [u8; 2] = vimp_proto::MAGIC;
pub const EXTENSION_MAGIC: [u8; 6] = *b"V3WIRE";
pub const EXTENSION_LEN: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireKind {
    Legacy,
    V3,
}

impl WireKind {
    pub fn classify(datagram: &[u8]) -> Option<Self> {
        if datagram.len() >= 3 && datagram[..2] == LEGACY_MAGIC {
            Some(WireKind::Legacy)
        } else if datagram.len() >= 2 && datagram[..2] == V3_MAGIC {
            Some(WireKind::V3)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extension {
    pub version: u16,
    pub features: u32,
}

pub fn extension_bytes(features: u32) -> [u8; EXTENSION_LEN] {
    let mut out = [0u8; EXTENSION_LEN];
    out[..6].copy_from_slice(&EXTENSION_MAGIC);
    out[6..8].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
    out[8..12].copy_from_slice(&features.to_le_bytes());
    out
}

pub fn append_extension(mut hello: Vec<u8>, features: u32) -> Vec<u8> {
    hello.extend_from_slice(&extension_bytes(features));
    hello
}

pub fn strip_extension(hello: &[u8]) -> Option<Extension> {
    if hello.len() < EXTENSION_LEN {
        return None;
    }
    let tail = &hello[hello.len() - EXTENSION_LEN..];
    if tail[..6] != EXTENSION_MAGIC {
        return None;
    }
    let version = u16::from_le_bytes([tail[6], tail[7]]);
    let features = u32::from_le_bytes([tail[8], tail[9], tail[10], tail[11]]);
    Some(Extension { version, features })
}

pub fn strip_for_legacy(hello: &[u8]) -> &[u8] {
    if strip_extension(hello).is_some() {
        &hello[..hello.len() - EXTENSION_LEN]
    } else {
        hello
    }
}

#[allow(clippy::too_many_arguments)]
pub fn probe_hello(
    name: &str,
    key: &str,
    password: &str,
    session: u64,
    client_version: &str,
    server_key: &str,
    discord_pass: &str,
    features: u32,
) -> Vec<u8> {
    let hello = Msg::hello_with_discord(name, key, password, session, client_version, server_key, discord_pass);
    append_extension(hello, features)
}

pub fn is_compatible_extension(extension: Extension) -> bool {
    extension.version == PROTOCOL_VERSION
}

pub fn negotiate_features(extension: Extension, supported: u32) -> Option<u32> {
    if is_compatible_extension(extension) {
        Some(extension.features & supported & crate::KNOWN_FEATURES)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{Frame, HEADER_LEN};

    #[test]
    fn stock_protocol_still_parses_probe_hello() {
        let key = "install0123456789";
        let server_key = "serverkey0123456789";
        let hello = probe_hello("Ana", key, "pw", 77, "0.4.0", server_key, "", 0b11);
        assert_eq!(Msg::hello_version(&hello), Some(vimp_proto::VERSION));
        assert_eq!(Msg::decode(&hello), Some(Msg::Hello { version: vimp_proto::VERSION, name: "Ana".into() }));
        assert_eq!(Msg::hello_key(&hello).as_deref(), Some(key));
        assert_eq!(Msg::hello_password(&hello).as_deref(), Some("pw"));
        assert_eq!(Msg::hello_session(&hello), Some(77));
        assert_eq!(Msg::hello_client_version(&hello).as_deref(), Some("0.4.0"));
        assert_eq!(Msg::hello_server_key(&hello).as_deref(), Some(server_key));
        assert_eq!(Msg::hello_discord_pass(&hello), None);
        assert_eq!(strip_for_legacy(&hello), &hello[..hello.len() - EXTENSION_LEN]);
        assert_eq!(strip_extension(&hello), Some(Extension { version: PROTOCOL_VERSION, features: 0b11 }));
    }

    #[test]
    fn stock_discord_hello_keeps_pass_and_ignores_extension() {
        let pass = "a".repeat(64);
        let hello = probe_hello("Ana", "", "", 9, "0.4.0", "", &pass, 1);
        assert_eq!(Msg::hello_discord_pass(&hello).as_deref(), Some(pass.as_str()));
        assert_eq!(strip_extension(&hello).unwrap().version, PROTOCOL_VERSION);
    }

    #[test]
    fn plain_legacy_hello_has_no_extension() {
        let hello = Msg::hello_with_version("Ana", "", "", 3, "0.3.7");
        assert_eq!(strip_extension(&hello), None);
        assert_eq!(strip_for_legacy(&hello), &hello[..]);
        assert_eq!(WireKind::classify(&hello), Some(WireKind::Legacy));
    }

    #[test]
    fn corrupt_extension_is_not_accepted() {
        let hello = probe_hello("Ana", "", "", 1, "", "", "", 1);
        let mut corrupted = hello.clone();
        let n = corrupted.len();
        corrupted[n - EXTENSION_LEN] = b'X';
        assert_eq!(strip_extension(&corrupted), None);
        assert_eq!(strip_extension(&hello[..EXTENSION_LEN - 1]), None);
    }

    #[test]
    fn wire_kind_classifies_both_protocols() {
        let mut v3 = Vec::new();
        crate::Ping { client_ms: 5 }.encode(&mut v3).unwrap();
        assert_eq!(WireKind::classify(&v3), Some(WireKind::V3));
        let legacy = Msg::Ping { t: 5 }.encode();
        assert_eq!(WireKind::classify(&legacy), Some(WireKind::Legacy));
        assert_eq!(WireKind::classify(b"XX"), None);
        assert_eq!(WireKind::classify(b"V"), None);
    }

    #[test]
    fn extension_compatibility_is_versioned_and_negotiation_masks_features() {
        let ext = Extension { version: PROTOCOL_VERSION, features: 0b1111_1111 };
        assert!(is_compatible_extension(ext));
        assert_eq!(negotiate_features(ext, 0b10), Some(0b10));
        assert_eq!(negotiate_features(ext, 0), Some(0));
        assert!(!is_compatible_extension(Extension { version: 2, features: 0b11 }));
        assert_eq!(negotiate_features(Extension { version: 4, features: 0b11 }, 0b11), None);
    }

    #[test]
    fn empty_v3_datagram_is_not_enough_for_frame() {
        let mut buf = Vec::new();
        crate::Bye.encode(&mut buf).unwrap();
        assert_eq!(buf.len(), HEADER_LEN);
        let frame = Frame::parse(&buf).unwrap();
        assert_eq!(frame.kind, crate::Kind::Bye);
        assert!(crate::Bye::decode_frame(frame).is_ok());
    }
}
