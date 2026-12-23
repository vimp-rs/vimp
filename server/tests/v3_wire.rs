use std::net::SocketAddr;
use vimp_proto::{Msg, Pose as LegacyPose};
use vimp_server::{Config, Core};
use vimp_wire::legacy::WireKind;
use vimp_wire::{
    client_probe, Ack, Bye, Frame, Info, InfoReply, Kind, Move, Ping, Pong, Pose, ReadyAck, SnapshotView,
    FEATURE_SNAPSHOT_V3, KNOWN_FEATURES, PROTOCOL_VERSION,
};

fn addr(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}

fn join_v3(server: &mut Core, at: SocketAddr, name: &str, session: u64, now: u64) -> ReadyAck {
    let probe = client_probe(name, "install0123456789", "", session, "0.4.0", "", "", KNOWN_FEATURES);
    server.on_datagram(at, &probe, now);
    let out = server.take_out();
    assert_eq!(out.len(), 1, "expected only ReadyAck, got {}", out.len());
    assert_eq!(out[0].0, at);
    assert_eq!(WireKind::classify(&out[0].1), Some(WireKind::V3));
    let frame = Frame::parse(&out[0].1).unwrap();
    assert_eq!(frame.kind, Kind::ReadyAck);
    let ack = ReadyAck::decode_frame(frame).unwrap();
    assert_eq!(ack.version, PROTOCOL_VERSION);
    assert_eq!(ack.session, session);
    ack
}

fn wire_pose(x: f32) -> Pose {
    Pose { pos: [x, 20.0, 30.0], heading: 0.5, vel: [1.0, -2.0, 0.0], flags: 3, rot: [0.1, -0.2] }
}

#[test]
fn v3_probe_gets_ready_ack_ping_pong_and_bye() {
    let cfg = Config::default();
    let expected_hz = cfg.tick_hz;
    let mut server = Core::new(cfg);
    let at = addr(45000);
    let session = 0xDEAD_BEEF_1234_5678;
    let probe = client_probe("Rusty", "install0123456789", "pw", session, "0.4.0", "serverkey", "", KNOWN_FEATURES);

    server.on_datagram(at, &probe, 100);
    let out = server.take_out();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].0, at);
    assert_eq!(WireKind::classify(&out[0].1), Some(WireKind::V3));
    let ack = ReadyAck::decode_frame(Frame::parse(&out[0].1).unwrap()).unwrap();
    assert_eq!(ack.version, PROTOCOL_VERSION);
    assert_ne!(ack.player_id, 0);
    assert_eq!(ack.tick_hz, expected_hz);
    assert_eq!(ack.server_ms, 100);
    assert_eq!(ack.session, session);
    assert_eq!(ack.features, KNOWN_FEATURES);

    let mut ping = Vec::new();
    Ping { client_ms: 777 }.encode(&mut ping).unwrap();
    server.on_datagram(at, &ping, 250);
    let out = server.take_out();
    assert_eq!(out.len(), 1);
    let pong = Pong::decode_frame(Frame::parse(&out[0].1).unwrap()).unwrap();
    assert_eq!(pong.client_ms, 777);
    assert_eq!(pong.server_ms, 250);

    let mut info = Vec::new();
    Info { client_ms: 42 }.encode(&mut info).unwrap();
    server.on_datagram(at, &info, 300);
    let out = server.take_out();
    assert_eq!(out.len(), 1);
    let reply = InfoReply::decode_frame(Frame::parse(&out[0].1).unwrap()).unwrap();
    assert_eq!(reply.client_ms, 42);
    assert_eq!(reply.players, 1);
    assert_eq!(reply.version, PROTOCOL_VERSION);

    let mut ack_msg = Vec::new();
    Ack { upto: 1, mask: 0 }.encode(&mut ack_msg).unwrap();
    server.on_datagram(at, &ack_msg, 310);
    assert!(server.take_out().is_empty());

    server.on_datagram(at, &probe, 320);
    let out = server.take_out();
    assert_eq!(out.len(), 1);
    let repeat = ReadyAck::decode_frame(Frame::parse(&out[0].1).unwrap()).unwrap();
    assert_eq!(repeat.player_id, ack.player_id);
    assert_eq!(repeat.session, session);
    assert_eq!(server.player_count(), 1);

    let mut bye = Vec::new();
    Bye.encode(&mut bye).unwrap();
    server.on_datagram(at, &bye, 400);
    assert_eq!(server.player_count(), 0);
    assert!(server.take_out().is_empty());
}

#[test]
fn stock_client_stays_on_legacy_protocol() {
    let mut server = Core::new(Config::default());
    let at = addr(45001);
    let hello = Msg::hello_with_session("Bob", "install0123456789", "", 55);
    assert_eq!(WireKind::classify(&hello), Some(WireKind::Legacy));
    server.on_datagram(at, &hello, 10);
    let out = server.take_out();
    assert_eq!(out.len(), 1);
    assert_eq!(WireKind::classify(&out[0].1), Some(WireKind::Legacy));
    assert_eq!(Msg::welcome_session(&out[0].1), Some(55));
    let Some(Msg::Welcome { id, tick_hz, server_ms }) = Msg::decode(&out[0].1) else { panic!("no legacy WELCOME") };
    assert_eq!(server_ms, 10);
    assert_eq!(tick_hz, Config::default().tick_hz);

    let pose = LegacyPose { pos: [1.0, 2.0, 3.0], heading: 0.5, vel: [1.0, 0.0, 0.0], flags: 1, rot: [0.0, 0.0], spin: None };
    let move_msg = Msg::Move { net: id, seq: 1, t: 20, pose }.encode();
    server.on_datagram(at, &move_msg, 20);
    let _ = server.take_out();
    server.step(30);
    let out = server.take_out();
    assert!(!out.is_empty());
    let mut saw_snapshot = false;
    for (to, datagram) in &out {
        assert_eq!(*to, at);
        assert_eq!(WireKind::classify(datagram), Some(WireKind::Legacy));
        if let Some(Msg::Snapshot { .. }) = Msg::decode(datagram) {
            saw_snapshot = true;
        }
    }
    assert!(saw_snapshot, "legacy player must still get legacy snapshots");
}

#[test]
fn v3_move_reaches_other_v3_player_in_v3_snapshot() {
    let mut server = Core::new(Config::default());
    let at_a = addr(45010);
    let at_b = addr(45011);
    let ack_a = join_v3(&mut server, at_a, "Ana", 11, 0);
    let ack_b = join_v3(&mut server, at_b, "Ben", 22, 0);
    assert_ne!(ack_a.player_id, ack_b.player_id);

    let mut mv = Vec::new();
    Move { net: ack_a.player_id, seq: 1, time: 100, pose: wire_pose(10.0) }.encode(&mut mv).unwrap();
    server.on_datagram(at_a, &mv, 1000);
    assert!(server.take_out().is_empty(), "no legacy relay datagram may go to v3 players");

    server.step(1050);
    let out = server.take_out();
    assert!(!out.is_empty());
    let mut found = None;
    for (to, datagram) in &out {
        assert_eq!(WireKind::classify(datagram), Some(WireKind::V3));
        let frame = Frame::parse(datagram).unwrap();
        match frame.kind {
            Kind::Snapshot => {
                let view = SnapshotView::parse_frame(frame).unwrap();
                for entry in view.iter() {
                    if *to == at_b && entry.net == ack_a.player_id {
                        found = Some(entry);
                    }
                }
            }
            Kind::Reliable => {}
            other => panic!("unexpected v3 frame to {to}: {other:?}"),
        }
    }
    let entry = found.expect("B must see A's pose in a v3 snapshot");
    assert_eq!(entry.time, 100);
    assert_eq!(entry.pose.pos, [10.0, 20.0, 30.0]);
    assert_eq!(entry.pose.flags, 3);
    assert!((entry.pose.heading - 0.5).abs() < 0.001, "heading {}", entry.pose.heading);

    let mut stale = Vec::new();
    Move { net: ack_a.player_id, seq: 1, time: 101, pose: wire_pose(99.0) }.encode(&mut stale).unwrap();
    server.on_datagram(at_a, &stale, 1060);
    let _ = server.take_out();
    server.step(1070);
    for (to, datagram) in server.take_out() {
        if to != at_b {
            continue;
        }
        let frame = Frame::parse(&datagram).unwrap();
        if frame.kind != Kind::Snapshot {
            continue;
        }
        let view = SnapshotView::parse_frame(frame).unwrap();
        for entry in view.iter() {
            if entry.net == ack_a.player_id {
                assert_ne!(entry.pose.pos[0], 99.0, "stale sequence must not overwrite the pose");
            }
        }
    }
}

#[test]
fn v3_zero_shared_features_and_unsupported_extension_version() {
    let mut server = Core::new(Config::default());
    let at = addr(45020);
    let probe = client_probe("Zero", "", "", 7, "0.4.0", "", "", 0);
    server.on_datagram(at, &probe, 0);
    let out = server.take_out();
    assert_eq!(out.len(), 1);
    let ack = ReadyAck::decode_frame(Frame::parse(&out[0].1).unwrap()).unwrap();
    assert_eq!(ack.features, 0);
    assert_eq!(ack.session, 7);
    drop(out);

    let mut hello = Msg::hello_with_session("OldProbe", "", "", 5);
    hello.extend_from_slice(b"V3WIRE");
    hello.extend_from_slice(&4u16.to_le_bytes());
    hello.extend_from_slice(&KNOWN_FEATURES.to_le_bytes());
    let at2 = addr(45021);
    server.on_datagram(at2, &hello, 10);
    let out = server.take_out();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].0, at2);
    assert_eq!(WireKind::classify(&out[0].1), Some(WireKind::Legacy));
    assert_eq!(Msg::welcome_session(&out[0].1), Some(5));
    let ping = Msg::Ping { t: 77 }.encode();
    server.on_datagram(at2, &ping, 20);
    let out = server.take_out();
    assert_eq!(out.len(), 1);
    assert_eq!(Msg::decode(&out[0].1), Some(Msg::Pong { t: 77, server_ms: 20 }));
}

#[test]
fn v3_password_refusal_uses_legacy_refuse_that_new_clients_understand() {
    let cfg = Config { password: Some("open".into()), ..Config::default() };
    let mut server = Core::new(cfg);
    let at = addr(45030);
    let probe = client_probe("Intruder", "", "wrong", 31, "0.4.0", "", "", FEATURE_SNAPSHOT_V3);
    server.on_datagram(at, &probe, 0);
    let out = server.take_out();
    assert_eq!(out.len(), 1);
    assert_eq!(WireKind::classify(&out[0].1), Some(WireKind::Legacy));
    assert_eq!(Msg::decode(&out[0].1), Some(Msg::Refuse { reason: "wrong password".into() }));
    assert_eq!(server.player_count(), 0);
}
