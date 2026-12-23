use crate::error::WireError;
use crate::frame::{Frame, Kind, PROTOCOL_VERSION};
use crate::legacy::{negotiate_features, probe_hello, strip_extension, EXTENSION_LEN};
use crate::messages::{ReadyAck, Refuse, KNOWN_FEATURES};
use vimp_proto::Msg;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelloKind {
    Legacy,
    V3(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerHello<'a> {
    pub kind: HelloKind,
    pub legacy_bytes: &'a [u8],
}

pub fn server_inspect_hello<'a>(datagram: &'a [u8], supported_features: u32) -> Option<ServerHello<'a>> {
    if Msg::hello_version(datagram) != Some(vimp_proto::VERSION) {
        return None;
    }
    if let Some(extension) = strip_extension(datagram) {
        let legacy_bytes = &datagram[..datagram.len() - EXTENSION_LEN];
        if let Some(features) = negotiate_features(extension, supported_features & KNOWN_FEATURES) {
            return Some(ServerHello { kind: HelloKind::V3(features), legacy_bytes });
        }
        return Some(ServerHello { kind: HelloKind::Legacy, legacy_bytes });
    }
    Some(ServerHello { kind: HelloKind::Legacy, legacy_bytes: datagram })
}

pub fn encode_accept(
    player_id: u16,
    tick_hz: u16,
    server_ms: u64,
    session: u64,
    kind: HelloKind,
    out: &mut Vec<u8>,
) -> Result<(), WireError> {
    if tick_hz == 0 {
        return Err(WireError::InvalidValue);
    }
    match kind {
        HelloKind::Legacy => {
            out.extend_from_slice(&Msg::welcome_with_session(player_id, tick_hz, server_ms, session));
            Ok(())
        }
        HelloKind::V3(features) => ReadyAck {
            version: PROTOCOL_VERSION,
            player_id,
            tick_hz,
            server_ms,
            session,
            features: features & KNOWN_FEATURES,
        }
        .encode(out),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    V3(ReadyAck),
    Legacy { player_id: u16, tick_hz: u16, server_ms: u64, session: Option<u64> },
    Refused { reason: String, detail: Option<String> },
    Ignore,
}

#[allow(clippy::too_many_arguments)]
pub fn client_probe(
    name: &str,
    key: &str,
    password: &str,
    session: u64,
    client_version: &str,
    server_key: &str,
    discord_pass: &str,
    features: u32,
) -> Vec<u8> {
    probe_hello(name, key, password, session, client_version, server_key, discord_pass, features & KNOWN_FEATURES)
}

pub fn client_handle_reply(datagram: &[u8], sent_session: u64, requested_features: u32) -> Reply {
    if datagram.len() >= 2 && datagram[..2] == crate::frame::MAGIC {
        let Ok(frame) = Frame::parse(datagram) else { return Reply::Ignore };
        match frame.kind {
            Kind::ReadyAck => {
                let Ok(mut ack) = ReadyAck::decode_frame(frame) else { return Reply::Ignore };
                if ack.session != sent_session {
                    return Reply::Ignore;
                }
                ack.features &= requested_features & KNOWN_FEATURES;
                Reply::V3(ack)
            }
            Kind::Refuse => {
                let Ok(refuse) = Refuse::decode_frame(frame) else { return Reply::Ignore };
                Reply::Refused { reason: refuse.reason.to_string(), detail: None }
            }
            _ => Reply::Ignore,
        }
    } else if datagram.len() >= 3 && datagram[..2] == vimp_proto::MAGIC {
        let Some(message) = Msg::decode(datagram) else { return Reply::Ignore };
        match message {
            Msg::Welcome { id, tick_hz, server_ms } => {
                let session = Msg::welcome_session(datagram);
                if session.is_some_and(|echoed| echoed != sent_session) {
                    return Reply::Ignore;
                }
                Reply::Legacy { player_id: id, tick_hz, server_ms, session }
            }
            Msg::Refuse { reason } => Reply::Refused { reason, detail: Msg::refuse_text(datagram) },
            _ => Reply::Ignore,
        }
    } else {
        Reply::Ignore
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::HEADER_LEN;
    use crate::messages::FEATURE_SNAPSHOT_V3;

    fn stock_server_welcome(hello: &[u8], id: u16, tick_hz: u16, server_ms: u64) -> Vec<u8> {
        let Some(Msg::Hello { .. }) = Msg::decode(hello) else { panic!("stock server did not decode HELLO") };
        assert_eq!(Msg::hello_version(hello), Some(vimp_proto::VERSION));
        match Msg::hello_session(hello) {
            Some(session) => Msg::welcome_with_session(id, tick_hz, server_ms, session),
            None => Msg::Welcome { id, tick_hz, server_ms }.encode(),
        }
    }

    #[test]
    fn new_client_and_new_server_negotiate_v3() {
        let session = 0xDEAD_BEEF_1234_5678;
        let probe = client_probe("Ana", "install0123456789", "pw", session, "0.4.0", "serverkey0123456789", "", KNOWN_FEATURES | 0x80);
        let hello = server_inspect_hello(&probe, FEATURE_SNAPSHOT_V3 | 0x40).unwrap();
        assert_eq!(hello.kind, HelloKind::V3(FEATURE_SNAPSHOT_V3));
        assert_eq!(Msg::hello_version(hello.legacy_bytes), Some(vimp_proto::VERSION));
        assert_eq!(Msg::hello_session(hello.legacy_bytes), Some(session));
        assert_eq!(Msg::hello_password(hello.legacy_bytes).as_deref(), Some("pw"));
        let mut out = Vec::new();
        encode_accept(42, 30, 5000, session, hello.kind, &mut out).unwrap();
        assert_eq!(Frame::parse(&out).unwrap().kind, Kind::ReadyAck);
        match client_handle_reply(&out, session, KNOWN_FEATURES) {
            Reply::V3(ack) => {
                assert_eq!(ack.version, PROTOCOL_VERSION);
                assert_eq!(ack.player_id, 42);
                assert_eq!(ack.tick_hz, 30);
                assert_eq!(ack.server_ms, 5000);
                assert_eq!(ack.session, session);
                assert_eq!(ack.features, FEATURE_SNAPSHOT_V3);
            }
            other => panic!("unexpected reply {other:?}"),
        }
    }

    #[test]
    fn new_client_falls_back_to_stock_legacy_server() {
        let session = 99;
        let probe = client_probe("Ana", "key123", "", session, "0.4.0", "", "", KNOWN_FEATURES);
        let welcome = stock_server_welcome(&probe, 7, 20, 123456);
        let reply = client_handle_reply(&welcome, session, KNOWN_FEATURES);
        assert_eq!(reply, Reply::Legacy { player_id: 7, tick_hz: 20, server_ms: 123456, session: Some(session) });
    }

    #[test]
    fn stock_client_gets_legacy_welcome_from_new_server() {
        let hello = Msg::hello_with_session("Bob", "key123", "", 55);
        let inspected = server_inspect_hello(&hello, KNOWN_FEATURES).unwrap();
        assert_eq!(inspected.kind, HelloKind::Legacy);
        assert_eq!(inspected.legacy_bytes, &hello[..]);
        let mut out = Vec::new();
        encode_accept(3, 20, 777, 55, inspected.kind, &mut out).unwrap();
        assert_eq!(Msg::decode(&out), Some(Msg::Welcome { id: 3, tick_hz: 20, server_ms: 777 }));
        assert_eq!(Msg::welcome_session(&out), Some(55));
        assert_eq!(Msg::hello_version(&hello), Some(vimp_proto::VERSION));
    }

    #[test]
    fn v3_probe_with_zero_shared_features_still_uses_v3() {
        let probe = client_probe("Ana", "", "", 1, "", "", "", 0b100);
        let hello = server_inspect_hello(&probe, 0b011).unwrap();
        assert_eq!(hello.kind, HelloKind::V3(0));
        let mut out = Vec::new();
        encode_accept(1, 20, 0, 1, hello.kind, &mut out).unwrap();
        match client_handle_reply(&out, 1, 0b100) {
            Reply::V3(ack) => assert_eq!(ack.features, 0),
            other => panic!("unexpected reply {other:?}"),
        }
    }

    #[test]
    fn unsupported_extension_versions_fall_back_to_legacy() {
        let mut hello = Msg::hello_with_session("Ana", "", "", 5);
        hello.extend_from_slice(b"V3WIRE");
        hello.extend_from_slice(&4u16.to_le_bytes());
        hello.extend_from_slice(&KNOWN_FEATURES.to_le_bytes());
        let inspected = server_inspect_hello(&hello, KNOWN_FEATURES).unwrap();
        assert_eq!(inspected.kind, HelloKind::Legacy);
        assert_eq!(inspected.legacy_bytes, &hello[..hello.len() - EXTENSION_LEN]);
        assert!(Msg::decode(inspected.legacy_bytes).is_some());
    }

    #[test]
    fn stray_session_replies_are_ignored() {
        let mut ack = ReadyAck {
            version: PROTOCOL_VERSION,
            player_id: 1,
            tick_hz: 20,
            server_ms: 1,
            session: 2,
            features: 0,
        };
        let mut buf = Vec::new();
        ack.encode(&mut buf).unwrap();
        assert_eq!(client_handle_reply(&buf, 1, KNOWN_FEATURES), Reply::Ignore);
        ack.session = 1;
        buf.clear();
        ack.encode(&mut buf).unwrap();
        assert!(matches!(client_handle_reply(&buf, 1, KNOWN_FEATURES), Reply::V3(_)));
        let welcome = Msg::welcome_with_session(1, 20, 10, 99);
        assert_eq!(client_handle_reply(&welcome, 1, KNOWN_FEATURES), Reply::Ignore);
        let old_welcome = Msg::Welcome { id: 1, tick_hz: 20, server_ms: 10 }.encode();
        assert!(matches!(client_handle_reply(&old_welcome, 12345, KNOWN_FEATURES), Reply::Legacy { .. }));
    }

    #[test]
    fn refusals_report_reason_and_full_text_both_wire_formats() {
        let legacy = Msg::refuse_with_text("Update VI:MP", "This server needs a newer client.");
        match client_handle_reply(&legacy, 1, KNOWN_FEATURES) {
            Reply::Refused { reason, detail } => {
                assert_eq!(reason, "Update VI:MP");
                assert_eq!(detail.as_deref(), Some("This server needs a newer client."));
            }
            other => panic!("unexpected reply {other:?}"),
        }
        let mut v3 = Vec::new();
        Refuse { reason: "server full" }.encode(&mut v3).unwrap();
        assert_eq!(
            client_handle_reply(&v3, 1, KNOWN_FEATURES),
            Reply::Refused { reason: "server full".into(), detail: None }
        );
    }

    #[test]
    fn unrelated_or_malformed_datagrams_are_ignored() {
        assert_eq!(client_handle_reply(b"", 1, 0), Reply::Ignore);
        assert_eq!(client_handle_reply(b"V3", 1, 0), Reply::Ignore);
        assert_eq!(client_handle_reply(b"V3\x08\0\x01", 1, 0), Reply::Ignore);
        assert_eq!(client_handle_reply(b"VM\x0A", 1, 0), Reply::Ignore);
        let mut pong = Msg::Pong { t: 1, server_ms: 2 }.encode();
        assert_eq!(client_handle_reply(&pong, 1, 0), Reply::Ignore);
        pong[0] = b'X';
        assert_eq!(client_handle_reply(&pong, 1, 0), Reply::Ignore);
        let mut ping = Vec::new();
        crate::Ping { client_ms: 1 }.encode(&mut ping).unwrap();
        assert_eq!(ping.len(), HEADER_LEN + 8);
        assert_eq!(client_handle_reply(&ping, 1, 0), Reply::Ignore);
    }

    #[test]
    fn accept_validates_tick_rate() {
        let mut out = Vec::new();
        assert_eq!(encode_accept(1, 0, 0, 1, HelloKind::V3(0), &mut out), Err(WireError::InvalidValue));
        assert_eq!(encode_accept(1, 0, 0, 1, HelloKind::Legacy, &mut out), Err(WireError::InvalidValue));
        assert!(out.is_empty());
        assert_eq!(encode_accept(1, 20, 0, 1, HelloKind::V3(0), &mut out), Ok(()));
        assert_eq!(out.len(), HEADER_LEN + 26);
    }

    #[test]
    fn incomplete_hidden_waits_for_real_reply() {
        let probe = client_probe("Ana", "", "", 5, "", "", "", KNOWN_FEATURES);
        let welcome = stock_server_welcome(&probe, 1, 20, 30);
        let direct = Msg::Welcome { id: 1, tick_hz: 20, server_ms: 30 }.encode();
        assert_eq!(client_handle_reply(&direct, 5, KNOWN_FEATURES), Reply::Legacy { player_id: 1, tick_hz: 20, server_ms: 30, session: None });
        assert_ne!(client_handle_reply(&welcome, 5, KNOWN_FEATURES), Reply::Ignore);
    }
}
