use vimp_proto::blob;

pub const K_KIND_HELLO_KEYS: u8 = 49;
pub const K_KIND_HELLO_NET: u8 = 41;
pub const K_KIND_HELLO_INTEGRITY: u8 = blob::KIND_HELLO_INTEGRITY;
pub const K_KIND_CHAT: u8 = blob::KIND_CHAT;
pub const K_KIND_RESMON: u8 = blob::KIND_RESMON;
pub const K_KIND_STREAM_CHANGED: u8 = blob::KIND_STREAM_CHANGED;
pub const K_KIND_DEVTOOLS: u8 = blob::KIND_DEVTOOLS;
pub const K_KIND_CONVAR: u8 = blob::KIND_CONVAR;
pub const K_SERVER_KEY_WORDS: [&str; 3] = [
    "a license of its own on this server",
    "the license from before, linked to this server's key now",
    "the license from before, by this server's key",
];
pub const K_INTEGRITY_LINE: &str = "integrity: this server checks its players' game files: the programs in mods and the modules loaded into the game are reported (names and SHA-256, no paths)";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlobAssembler {
    pub blob: Vec<u8>,
    pub kind: u8,
}

impl BlobAssembler {
    pub fn push(&mut self, blob_kind: u8, data: &[u8], more: bool) -> Option<(u8, Vec<u8>)> {
        if self.kind != blob_kind {
            self.blob.clear();
            self.kind = blob_kind;
        }
        let limited = blob_kind == crate::wire::KIND_DEFORMATION
            || blob_kind == crate::wire::KIND_HELLO_DEFORMATION
            || blob_kind == crate::wire::KIND_TUNING
            || blob_kind == crate::wire::KIND_HELLO_TUNING
            || blob_kind == crate::wire::KIND_TUNING_ASK;
        if limited {
            let limit = if blob_kind == crate::wire::KIND_DEFORMATION {
                crate::wire::K_MAX_DEFORMATION
            } else if blob_kind == crate::wire::KIND_TUNING {
                crate::wire::K_MAX_TUNING
            } else if blob_kind == crate::wire::KIND_TUNING_ASK {
                crate::wire::K_MAX_TUNING_ASK
            } else {
                0
            };
            if self.blob.len() <= limit {
                let take = data.len().min(limit + 1 - self.blob.len());
                self.blob.extend_from_slice(&data[..take]);
            }
        } else {
            self.blob.extend_from_slice(data);
        }
        if !more {
            let body = std::mem::take(&mut self.blob);
            self.kind = 0;
            return Some((blob_kind, body));
        }
        None
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HelloNet {
    pub caps: Option<u8>,
    pub token: Option<u32>,
    pub line: Option<String>,
}

pub fn hello_net(body: &[u8], net_want: u8, current_token: u32) -> HelloNet {
    let mut out = HelloNet::default();
    if body.is_empty() {
        return out;
    }
    let agreed = body[0] & net_want;
    let mut tok = 0u32;
    if body.len() >= 5 {
        tok = u32::from_le_bytes([body[1], body[2], body[3], body[4]]);
    }
    out.caps = Some(agreed);
    if (agreed & crate::wire::NET_TOKEN) != 0 && tok != 0 {
        out.token = Some(tok);
    } else {
        out.token = Some(current_token);
    }
    if agreed != 0 {
        let bit = |m: u8| if (agreed & m) != 0 { 1 } else { 0 };
        out.line = Some(format!(
            "net: Phase 0 caps negotiated (batch={} quant={} delta={} token={} player_baseline={})",
            bit(crate::wire::NET_BATCH),
            bit(crate::wire::NET_QUANT),
            bit(crate::wire::NET_DELTA),
            bit(crate::wire::NET_TOKEN),
            bit(crate::wire::NET_PLAYER_BASELINE),
        ));
    }
    out
}

pub fn server_keys_line(body: &[u8]) -> Option<String> {
    if body.is_empty() || body[0] >= 3 {
        return None;
    }
    Some(format!(
        "server keys: the server knows us: {}",
        K_SERVER_KEY_WORDS[body[0] as usize]
    ))
}

pub fn integrity_hello_line() -> &'static str {
    K_INTEGRITY_LINE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire;

    #[test]
    fn assembler_collects_ordered_parts_and_resets_after_final() {
        let mut a = BlobAssembler::default();
        assert_eq!(a.push(8, b"he", true), None);
        assert_eq!(a.kind, 8);
        assert_eq!(a.push(8, b"llo", false), Some((8, b"hello".to_vec())));
        assert_eq!(a.kind, 0);
        assert!(a.blob.is_empty());
        assert_eq!(a.push(8, b"", true), None);
        assert_eq!(a.push(8, b"", false), Some((8, Vec::new())));
    }

    #[test]
    fn assembler_switches_kind_and_clears_stale_parts() {
        let mut a = BlobAssembler::default();
        assert_eq!(a.push(8, b"old", true), None);
        assert_eq!(a.push(9, b"new", true), None);
        assert_eq!(a.blob, b"new");
        assert_eq!(a.kind, 9);
        assert_eq!(a.push(9, b"er", false), Some((9, b"newer".to_vec())));
        assert_eq!(a.kind, 0);
    }

    #[test]
    fn assembler_caps_tuning_ask_and_keeps_one_overflow_byte() {
        let mut a = BlobAssembler::default();
        let limit = wire::K_MAX_TUNING_ASK;
        assert_eq!(a.push(wire::KIND_TUNING_ASK, &vec![1u8; limit], true), None);
        assert_eq!(a.blob.len(), limit);
        assert_eq!(a.push(wire::KIND_TUNING_ASK, &[2u8; 10], true), None);
        assert_eq!(a.blob.len(), limit + 1);
        assert_eq!(*a.blob.last().unwrap(), 2);
        assert_eq!(a.push(wire::KIND_TUNING_ASK, &[3u8; 10], true), None);
        assert_eq!(a.blob.len(), limit + 1);
        assert_eq!(*a.blob.last().unwrap(), 2);
        let (kind, body) = a.push(wire::KIND_TUNING_ASK, &[4u8; 5], false).unwrap();
        assert_eq!(kind, wire::KIND_TUNING_ASK);
        assert_eq!(body.len(), limit + 1);
        assert_eq!(body[limit - 1], 1);
        assert_eq!(body[limit], 2);
    }

    #[test]
    fn assembler_caps_hello_limits_to_one_byte() {
        for kind in [wire::KIND_HELLO_TUNING, wire::KIND_HELLO_DEFORMATION] {
            let mut a = BlobAssembler::default();
            assert_eq!(a.push(kind, &[1, 2, 3, 4], true), None);
            assert_eq!(a.blob, vec![1]);
            assert_eq!(a.push(kind, &[9, 9, 9], true), None);
            assert_eq!(a.blob, vec![1]);
            assert_eq!(a.push(kind, &[7], false), Some((kind, vec![1])));
        }
    }

    #[test]
    fn assembler_caps_tuning_and_its_hello_zero_limit() {
        let mut a = BlobAssembler::default();
        let limit = wire::K_MAX_TUNING;
        let mut chunk = vec![5u8; limit];
        chunk.extend_from_slice(&[6u8; 4]);
        assert_eq!(a.push(wire::KIND_TUNING, &chunk, true), None);
        assert_eq!(a.blob.len(), limit + 1);
        let (_, body) = a.push(wire::KIND_TUNING, &[], false).unwrap();
        assert_eq!(body.len(), limit + 1);
        assert_eq!(*body.last().unwrap(), 6);

        let mut h = BlobAssembler::default();
        assert_eq!(h.push(wire::KIND_HELLO_TUNING, &[8, 8], false), Some((wire::KIND_HELLO_TUNING, vec![8])));
    }

    #[test]
    fn assembler_deformation_limit_matches_wire_constant() {
        let mut a = BlobAssembler::default();
        let limit = wire::K_MAX_DEFORMATION;
        let data = vec![1u8; limit + 50];
        assert_eq!(a.push(wire::KIND_DEFORMATION, &data, false), Some((wire::KIND_DEFORMATION, vec![1u8; limit + 1])));
    }

    #[test]
    fn hello_net_negotiates_bits_token_and_log() {
        assert_eq!(hello_net(&[], 0xFF, 77), HelloNet::default());

        let want = wire::NET_BATCH | wire::NET_QUANT | wire::NET_TOKEN | wire::NET_PLAYER_BASELINE;
        let body = [want | 0xC0, 0x78, 0x56, 0x34, 0x12];
        let h = hello_net(&body, want, 77);
        assert_eq!(h.caps, Some(want));
        assert_eq!(h.token, Some(0x12345678));
        assert_eq!(
            h.line.unwrap(),
            "net: Phase 0 caps negotiated (batch=1 quant=1 delta=0 token=1 player_baseline=1)"
        );

        let short = [wire::NET_BATCH | wire::NET_TOKEN];
        let h = hello_net(&short, 0xFF, 77);
        assert_eq!(h.caps, Some(wire::NET_BATCH | wire::NET_TOKEN));
        assert_eq!(h.token, Some(77));
        assert_eq!(
            h.line.unwrap(),
            "net: Phase 0 caps negotiated (batch=1 quant=0 delta=0 token=1 player_baseline=0)"
        );

        let zero_tok = [wire::NET_TOKEN, 0, 0, 0, 0];
        let h = hello_net(&zero_tok, want, 77);
        assert_eq!(h.caps, Some(wire::NET_TOKEN));
        assert_eq!(h.token, Some(77));
        assert!(h.line.is_some());

        let none = [0xFF];
        let h = hello_net(&none, 0, 77);
        assert_eq!(h.caps, Some(0));
        assert_eq!(h.token, Some(77));
        assert_eq!(h.line, None);

        let no_token_bit = [wire::NET_DELTA, 1, 2, 3, 4];
        let h = hello_net(&no_token_bit, want, 77);
        assert_eq!(h.caps, Some(0));
        assert_eq!(h.token, Some(77));
        assert_eq!(h.line, None);

        let delta_only = [wire::NET_DELTA, 1, 2, 3, 4];
        let h = hello_net(&delta_only, 0xFF, 77);
        assert_eq!(h.caps, Some(wire::NET_DELTA));
        assert_eq!(h.token, Some(77));
        assert_eq!(
            h.line.unwrap(),
            "net: Phase 0 caps negotiated (batch=0 quant=0 delta=1 token=0 player_baseline=0)"
        );
    }

    #[test]
    fn server_key_and_integrity_lines() {
        assert_eq!(server_keys_line(&[]), None);
        assert_eq!(server_keys_line(&[3]), None);
        assert_eq!(
            server_keys_line(&[0]),
            Some("server keys: the server knows us: a license of its own on this server".to_string())
        );
        assert_eq!(
            server_keys_line(&[1]),
            Some(
                "server keys: the server knows us: the license from before, linked to this server's key now"
                    .to_string()
            )
        );
        assert_eq!(
            server_keys_line(&[2, 99]),
            Some("server keys: the server knows us: the license from before, by this server's key".to_string())
        );
        assert_eq!(
            integrity_hello_line(),
            "integrity: this server checks its players' game files: the programs in mods and the modules loaded into the game are reported (names and SHA-256, no paths)"
        );
        assert_eq!(K_KIND_HELLO_KEYS, 49);
        assert_eq!(K_KIND_HELLO_NET, 41);
        assert_eq!(K_KIND_HELLO_INTEGRITY, 53);
        assert_eq!(K_KIND_CHAT, 8);
        assert_eq!(K_KIND_RESMON, 37);
        assert_eq!(K_KIND_STREAM_CHANGED, 57);
        assert_eq!(K_KIND_DEVTOOLS, 59);
        assert_eq!(K_KIND_CONVAR, 7);
    }
}
