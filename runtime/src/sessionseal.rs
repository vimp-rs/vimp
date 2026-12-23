pub use vimp_proto::session::{
    agree, hmac_sha256 as hmac, public_key, unwrap_key, wrap_key, x25519, BASE, WRAPPED_LEN,
};

pub type Bytes32 = [u8; 32];
pub type Key = [u8; 32];

pub const WRAPPED: usize = WRAPPED_LEN;

#[cfg(test)]
mod tests {
    use super::*;
    use vimp_proto::sha256::{from_hex, hex, sha256};

    fn h(s: &str) -> Bytes32 {
        from_hex(s).unwrap()
    }

    #[test]
    fn rfc_7748_section_5_2() {
        assert_eq!(
            hex(&x25519(
                &h("a546e36bf0527c9d3b16154b82465edd62144c0ac1fc5a18506a2244ba449ac4"),
                &h("e6db6867583030db3594c1a424b15f7c726624ec26b3353b10a903a6d0ab1c4c")
            )),
            "c3da55379de9c6908e94ea4df28d084f32eccf03491c71f754b4075577a28552"
        );
        assert_eq!(
            hex(&x25519(
                &h("4b66e9d4d1b4673c5ad22691957d6af5c11b6421e0ea01d42ca4169e7918ba0d"),
                &h("e5210f12786811d3f4b7959d0538ae2c31dbe7106fc03c3efc4cd549c715a493")
            )),
            "95cbde9476e8907d7aade45cb4b873f88b595a68799fa152e6f8f7647aac7957"
        );
    }

    #[test]
    fn rfc_7748_section_5_2_iterated() {
        let (mut k, mut u) = (BASE, BASE);
        for i in 0..1000 {
            let next = x25519(&k, &u);
            u = k;
            k = next;
            if i == 0 {
                assert_eq!(
                    hex(&k),
                    "422c8e7a6227d7bca1350b3e2bb7279f7897b87bb6854b783c60e80311ae3079"
                );
            }
        }
        assert_eq!(
            hex(&k),
            "684cf59ba83309552800ef566f2f4d3c1c3887c49360e3875f2eb94d99532c51"
        );
    }

    #[test]
    fn rfc_7748_section_6_1() {
        let a = h("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a");
        let b = h("5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb");
        assert_eq!(
            hex(&public_key(&a)),
            "8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a"
        );
        assert_eq!(
            hex(&public_key(&b)),
            "de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f"
        );
        let shared = "4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742";
        assert_eq!(hex(&x25519(&a, &public_key(&b))), shared);
        assert_eq!(hex(&x25519(&b, &public_key(&a))), shared);
    }

    #[test]
    fn hmac_rfc_4231_cases_1_and_6() {
        assert_eq!(
            hex(&hmac(&[0x0b; 20], b"Hi There")),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
        assert_eq!(
            hex(&hmac(&[0xaa; 131], b"Test Using Larger Than Block-Size Key - Hash Key First")),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn session_key_and_wrapped_key_match_the_game_fixture() {
        let (cs, ss) = ([1u8; 32], [2u8; 32]);
        let (cp, sp) = (public_key(&cs), public_key(&ss));
        let s = agree(&cs, &sp, &cp, &sp).unwrap();
        assert_eq!(
            hex(&s),
            "725c85585e7e547513b09ad41aeef762c772c6310a7d9cd8ce98de916adc66f6"
        );
        assert_eq!(Some(s), agree(&ss, &cp, &cp, &sp));
        let mut w1 = [0u8; 32];
        w1.copy_from_slice(&h("95cb0f48f848f51cb480fb1c2092f41a6bd71542126e898f97581a7c2351fde5"));
        let tag: [u8; 16] = [
            0xe9, 0x03, 0xe4, 0x4a, 0x8b, 0x4c, 0x74, 0x46, 0x80, 0x5f, 0xf9, 0xba, 0x32, 0x4b,
            0x54, 0xe7,
        ];
        let mut wrapped = [0u8; 48];
        wrapped[..32].copy_from_slice(&w1);
        wrapped[32..].copy_from_slice(&tag);
        assert_eq!(
            hex(&sha256(&wrapped)),
            "90ae0afc5b95dd3084ae132b0be4d9e9954cad0d8890d3ae719d7b965b429c27"
        );
        assert_eq!(unwrap_key(&s, &wrapped), Some([9u8; 32]));
        assert_eq!(unwrap_key(&s, &wrapped[..47]), None);
        wrapped[3] ^= 1;
        assert_eq!(unwrap_key(&s, &wrapped), None);
        wrapped[3] ^= 1;
        let other = agree(&[3u8; 32], &sp, &public_key(&[3u8; 32]), &sp).unwrap();
        assert_ne!(other, s);
        assert_eq!(unwrap_key(&other, &wrapped), None);
        assert_eq!(agree(&cs, &[0u8; 32], &cp, &[0u8; 32]), None);
    }

    #[test]
    fn wrap_and_unwrap_round_trip_and_hide_key_bytes() {
        let (cs, ss) = ([1u8; 32], [2u8; 32]);
        let (cp, sp) = (public_key(&cs), public_key(&ss));
        let s = agree(&cs, &sp, &cp, &sp).unwrap();
        let file_key = [9u8; 32];
        let w = wrap_key(&s, &file_key);
        assert!(!w.windows(4).any(|x| x == [9; 4]));
        assert_eq!(unwrap_key(&s, &w), Some(file_key));
        let mut bad = w;
        bad[5] ^= 1;
        assert_eq!(unwrap_key(&s, &bad), None);
    }
}
