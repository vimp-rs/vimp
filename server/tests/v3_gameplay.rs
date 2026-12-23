use std::net::SocketAddr;
use vimp_proto::{blob, Pose as LegacyPose, ENTITY_PLAYER, NODE_HEALTH, VA_MUTED};
use vimp_server::{Config, Core};
use vimp_wire::legacy::WireKind;
use vimp_wire::{
    client_probe, Ack, Frame, GlobalBlips, Item, Kind, Move, ReadyAck, Refuse, Reliable, SnapshotView, Voice, VoiceAck,
    VoiceFrom, VoiceState, FEATURE_GAMEPLAY_V3, FEATURE_SNAPSHOT_V3, KNOWN_FEATURES,
};

fn addr(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}

fn join_v3(server: &mut Core, at: SocketAddr, name: &str, session: u64, now: u64, features: u32) -> ReadyAck {
    let probe = client_probe(name, "install0123456789", "", session, "0.4.0", "", "", features);
    server.on_datagram(at, &probe, now);
    let out = server.take_out();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].0, at);
    assert_eq!(WireKind::classify(&out[0].1), Some(WireKind::V3));
    let frame = Frame::parse(&out[0].1).unwrap();
    assert_eq!(frame.kind, Kind::ReadyAck);
    let ack = ReadyAck::decode_frame(frame).unwrap();
    assert_eq!(ack.session, session);
    ack
}

fn send_reliable(server: &mut Core, at: SocketAddr, now: u64, seq: u32, item: Item) {
    let mut buf = Vec::new();
    Reliable { ack_upto: 0, ack_mask: 0, items: vec![(seq, item)] }.encode(&mut buf).unwrap();
    server.on_datagram(at, &buf, now);
}

fn send_frame<F: FnOnce(&mut Vec<u8>)>(server: &mut Core, at: SocketAddr, now: u64, encode: F) {
    let mut buf = Vec::new();
    encode(&mut buf);
    server.on_datagram(at, &buf, now);
}

fn reliables_to(out: &[(SocketAddr, Vec<u8>)], at: SocketAddr) -> Vec<Reliable> {
    let mut result = Vec::new();
    for (to, datagram) in out {
        if *to != at {
            continue;
        }
        assert_eq!(WireKind::classify(datagram), Some(WireKind::V3));
        let frame = Frame::parse(datagram).unwrap();
        if frame.kind == Kind::Reliable {
            result.push(Reliable::decode_frame(frame).unwrap());
        }
    }
    result
}

fn wire_pose(x: f32) -> vimp_wire::Pose {
    vimp_wire::Pose { pos: [x, 20.0, 30.0], heading: 0.5, vel: [1.0, -2.0, 0.0], flags: 3, rot: [0.1, -0.2] }
}

fn voice(seq: u16, channels: Vec<i32>, players: Vec<u16>, data: Vec<u8>) -> Voice {
    Voice { seq, flags: 0, range: 15.0, channels, players, data }
}

#[test]
fn v3_chat_blobs_flow_reliably_both_ways_with_acks() {
    let mut server = Core::new(Config::default());
    let at_a = addr(45100);
    let at_b = addr(45101);
    let ack_a = join_v3(&mut server, at_a, "Ana", 11, 0, KNOWN_FEATURES);
    let ack_b = join_v3(&mut server, at_b, "Ben", 22, 0, KNOWN_FEATURES);
    assert_ne!(ack_a.player_id, ack_b.player_id);
    assert!(server.take_out().is_empty());

    send_reliable(&mut server, at_a, 100, 1, Item::Blob { kind: blob::KIND_HELLO_CHAT, more: false, data: Vec::new() });
    let out = server.take_out();
    let rel_a = reliables_to(&out, at_a);
    assert_eq!(rel_a.len(), 1);
    assert_eq!(rel_a[0].ack_upto, 1);
    assert_eq!(rel_a[0].ack_mask, 0);
    assert_eq!(rel_a[0].items.len(), 1);
    let (welcome_seq, item) = &rel_a[0].items[0];
    let Item::Blob { kind, more: false, data } = item else { panic!("expected chat blob, got {item:?}") };
    assert_eq!(*kind, blob::KIND_CHAT);
    let (_, _, line) = blob::read_chat(data).expect("welcome chat body");
    assert!(line.contains("Welcome to"), "unexpected line: {line}");
    assert!(reliables_to(&out, at_b).is_empty());

    send_reliable(&mut server, at_b, 110, 1, Item::Blob { kind: blob::KIND_HELLO_CHAT, more: false, data: Vec::new() });
    let out = server.take_out();
    let rel_b = reliables_to(&out, at_b);
    assert_eq!(rel_b.len(), 1);
    assert_eq!(rel_b[0].ack_upto, 1);
    assert_eq!(rel_b[0].items.len(), 1);
    assert!(matches!(&rel_b[0].items[0].1, Item::Blob { kind, .. } if *kind == blob::KIND_CHAT));
    assert!(reliables_to(&out, at_a).is_empty());

    send_reliable(&mut server, at_a, 120, 2, Item::Blob { kind: blob::KIND_CHAT, more: false, data: b"hello world".to_vec() });
    let out = server.take_out();
    for (at, expected_ack) in [(at_a, 2), (at_b, 1)] {
        let rel = reliables_to(&out, at);
        assert_eq!(rel.len(), 1, "one reliable frame to {at}");
        assert_eq!(rel[0].ack_upto, expected_ack);
        let mut found = false;
        for (_, item) in &rel[0].items {
            if let Item::Blob { kind: blob::KIND_CHAT, more: false, data } = item {
                let (from, name, line) = blob::read_chat(data).expect("chat body");
                if from == ack_a.player_id && name == "Ana" && line == "hello world" {
                    found = true;
                }
            }
        }
        assert!(found, "broadcast chat line missing for {at}");
    }
    assert!(out.iter().all(|(_, d)| WireKind::classify(d) == Some(WireKind::V3)));
    assert_eq!(*welcome_seq, 1);
}

#[test]
fn v3_entities_and_nodes_reach_scope_peers() {
    let mut server = Core::new(Config::default());
    let at_a = addr(45110);
    let at_b = addr(45111);
    let ack_a = join_v3(&mut server, at_a, "Ana", 31, 0, KNOWN_FEATURES);
    let _ack_b = join_v3(&mut server, at_b, "Ben", 32, 0, KNOWN_FEATURES);
    assert!(server.take_out().is_empty());

    let mut mv = Vec::new();
    Move { net: ack_a.player_id, seq: 1, time: 100, pose: wire_pose(10.0) }.encode(&mut mv).unwrap();
    server.on_datagram(at_a, &mv, 100);
    assert!(server.take_out().is_empty());

    server.step(150);
    let out = server.take_out();
    let rel_b = reliables_to(&out, at_b);
    assert!(!rel_b.is_empty());
    let mut saw_entity = false;
    let mut saw_identity = false;
    for rel in &rel_b {
        for (_, item) in &rel.items {
            match item {
                Item::Entity { net, owner, kind, local } => {
                    assert_eq!((*net, *owner, *kind, *local), (ack_a.player_id, ack_a.player_id, ENTITY_PLAYER, 0));
                    saw_entity = true;
                }
                Item::Node { net, node, version, data } if *net == ack_a.player_id && *node == vimp_proto::NODE_IDENTITY => {
                    assert_eq!(*version, 1);
                    assert_eq!(data.as_slice(), b"Ana");
                    saw_identity = true;
                }
                _ => {}
            }
        }
    }
    assert!(saw_entity && saw_identity, "entity intro must carry the entity and its nodes");
    for (to, datagram) in &out {
        assert_eq!(WireKind::classify(datagram), Some(WireKind::V3));
        if *to == at_b {
            let frame = Frame::parse(datagram).unwrap();
            assert!(matches!(frame.kind, Kind::Snapshot | Kind::Reliable));
        }
    }

    send_reliable(
        &mut server,
        at_a,
        200,
        1,
        Item::Node { net: ack_a.player_id, node: NODE_HEALTH, version: 1, data: vec![100, 100, 0] },
    );
    let out = server.take_out();
    let acks_a = reliables_to(&out, at_a);
    let acks: Vec<Ack> = out
        .iter()
        .filter(|(to, d)| *to == at_a && Frame::parse(d).unwrap().kind == Kind::Ack)
        .map(|(_, d)| Ack::decode_frame(Frame::parse(d).unwrap()).unwrap())
        .collect();
    assert!(acks_a.is_empty());
    assert_eq!(acks, vec![Ack { upto: 1, mask: 0 }]);
    let rel_b = reliables_to(&out, at_b);
    assert!(!rel_b.is_empty());
    let mut saw_health = false;
    for rel in &rel_b {
        for (_, item) in &rel.items {
            if let Item::Node { net, node, version, data } = item {
                if *net == ack_a.player_id && *node == NODE_HEALTH {
                    assert_eq!(*version, 1);
                    assert_eq!(data, &vec![100, 100, 0]);
                    saw_health = true;
                }
            }
        }
    }
    assert!(saw_health, "scope peer must receive the owner's node");
    assert!(out.iter().all(|(_, d)| WireKind::classify(d) == Some(WireKind::V3)));
}

#[test]
fn v3_reliable_retransmits_until_acked() {
    let mut server = Core::new(Config::default());
    let at = addr(45120);
    let ack = join_v3(&mut server, at, "Ana", 41, 0, KNOWN_FEATURES);
    send_reliable(&mut server, at, 100, 1, Item::Blob { kind: blob::KIND_HELLO_CHAT, more: false, data: Vec::new() });
    let out = server.take_out();
    let rel = reliables_to(&out, at);
    assert_eq!(rel.len(), 1);
    assert_eq!(rel[0].items.len(), 1);
    let srv_seq = rel[0].items[0].0;

    server.step(250);
    let out = server.take_out();
    assert!(reliables_to(&out, at).is_empty());

    server.step(300);
    let out = server.take_out();
    let resent = reliables_to(&out, at);
    assert_eq!(resent.len(), 1);
    assert_eq!(resent[0].items.len(), 1);
    assert_eq!(resent[0].items[0].0, srv_seq);
    assert_eq!(resent[0].items[0].1, rel[0].items[0].1);

    let mut ack_buf = Vec::new();
    Ack { upto: srv_seq, mask: 0 }.encode(&mut ack_buf).unwrap();
    server.on_datagram(at, &ack_buf, 310);
    assert!(server.take_out().is_empty());

    server.step(600);
    let out = server.take_out();
    assert!(out.iter().all(|(to, d)| *to == at && WireKind::classify(d) == Some(WireKind::V3)));
    assert!(reliables_to(&out, at).is_empty(), "acked item must not be resent");
    server.step(900);
    assert!(reliables_to(&server.take_out(), at).is_empty());
    assert!(server.player_count() == 1);
    assert_ne!(ack.player_id, 0);
}

#[test]
fn v3_voice_routes_v3_frames_and_honours_state_and_mute() {
    let mut server = Core::new(Config::default());
    let at_a = addr(45130);
    let at_b = addr(45131);
    let at_c = addr(45132);
    let ack_a = join_v3(&mut server, at_a, "Ana", 51, 0, KNOWN_FEATURES);
    let ack_b = join_v3(&mut server, at_b, "Ben", 52, 0, KNOWN_FEATURES);
    let ack_c = join_v3(&mut server, at_c, "Cid", 53, 0, KNOWN_FEATURES);
    assert!(server.take_out().is_empty());

    send_frame(&mut server, at_a, 100, |buf| {
        VoiceState { channel: 5, listens: vec![7, 0] }.encode(buf).unwrap();
    });
    assert!(server.take_out().is_empty());

    send_frame(&mut server, at_b, 110, |buf| {
        voice(1, vec![5], Vec::new(), vec![0xFC; 20]).encode(buf).unwrap();
    });
    let out = server.take_out();
    assert_eq!(out.len(), 2);
    let mut voice_to_a = None;
    let mut ack_to_b = None;
    for (to, datagram) in &out {
        assert_eq!(WireKind::classify(datagram), Some(WireKind::V3));
        let frame = Frame::parse(datagram).unwrap();
        if *to == at_a && frame.kind == Kind::VoiceFrom {
            voice_to_a = Some(VoiceFrom::decode_frame(frame).unwrap());
        } else if *to == at_b && frame.kind == Kind::VoiceAck {
            ack_to_b = Some(VoiceAck::decode_frame(frame).unwrap());
        } else {
            panic!("unexpected voice delivery to {to}: {}", frame.kind.as_u8());
        }
    }
    let v = voice_to_a.expect("channel member receives voice");
    assert_eq!(v.from, ack_b.player_id);
    assert_eq!(v.seq, 1);
    assert_eq!(v.range, 15.0);
    assert_eq!(v.data, vec![0xFC; 20]);
    assert_eq!(ack_to_b, Some(VoiceAck { seq: 1, heard_by: 1, flags: 0 }));

    send_frame(&mut server, at_c, 120, |buf| {
        voice(1, vec![7], Vec::new(), vec![1, 2, 3]).encode(buf).unwrap();
    });
    let out = server.take_out();
    let delivered = out
        .iter()
        .find_map(|(to, d)| (*to == at_a && Frame::parse(d).unwrap().kind == Kind::VoiceFrom).then(|| VoiceFrom::decode_frame(Frame::parse(d).unwrap()).unwrap()))
        .expect("listener on channel 7 receives voice");
    assert_eq!((delivered.from, delivered.seq, delivered.data.clone()), (ack_c.player_id, 1, vec![1, 2, 3]));
    let acked = out
        .iter()
        .find_map(|(to, d)| (*to == at_c && Frame::parse(d).unwrap().kind == Kind::VoiceAck).then(|| VoiceAck::decode_frame(Frame::parse(d).unwrap()).unwrap()))
        .expect("speaker receives voice ack");
    assert_eq!(acked, VoiceAck { seq: 1, heard_by: 1, flags: 0 });
    assert!(out.iter().all(|(_, d)| WireKind::classify(d) == Some(WireKind::V3)));

    send_frame(&mut server, at_b, 130, |buf| {
        voice(2, Vec::new(), vec![ack_c.player_id], vec![4, 5]).encode(buf).unwrap();
    });
    let out = server.take_out();
    assert!(out.iter().any(|(to, d)| *to == at_c && Frame::parse(d).unwrap().kind == Kind::VoiceFrom && VoiceFrom::decode_frame(Frame::parse(d).unwrap()).unwrap().seq == 2));
    assert!(!out.iter().any(|(to, d)| *to == at_a && Frame::parse(d).unwrap().kind == Kind::VoiceFrom));

    server.set_voice_muted(ack_a.player_id, true);
    send_frame(&mut server, at_a, 140, |buf| {
        voice(3, vec![5], Vec::new(), vec![0xAA]).encode(buf).unwrap();
    });
    let out = server.take_out();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].0, at_a);
    assert_eq!(WireKind::classify(&out[0].1), Some(WireKind::V3));
    let frame = Frame::parse(&out[0].1).unwrap();
    assert_eq!(frame.kind, Kind::VoiceAck);
    assert_eq!(VoiceAck::decode_frame(frame).unwrap(), VoiceAck { seq: 3, heard_by: 0, flags: VA_MUTED });
}

#[test]
fn v3_global_blips_use_the_v3_channel() {
    let mut server = Core::new(Config::default());
    server.set_global_blips(true);
    let at_a = addr(45140);
    let at_b = addr(45141);
    let ack_a = join_v3(&mut server, at_a, "Ana", 61, 0, KNOWN_FEATURES);
    let ack_b = join_v3(&mut server, at_b, "Ben", 62, 0, KNOWN_FEATURES);
    assert!(server.take_out().is_empty());

    send_reliable(&mut server, at_a, 100, 1, Item::Blob { kind: blob::KIND_HELLO_GLOBAL_BLIPS, more: false, data: Vec::new() });
    let out = server.take_out();
    let rel_a = reliables_to(&out, at_a);
    assert_eq!(rel_a.len(), 1);
    assert!(rel_a[0].items.iter().any(|(_, item)| matches!(item, Item::Blob { kind, .. } if *kind == blob::KIND_HELLO_GLOBAL_BLIPS)));
    send_reliable(&mut server, at_b, 110, 1, Item::Blob { kind: blob::KIND_HELLO_GLOBAL_BLIPS, more: false, data: Vec::new() });
    let out = server.take_out();
    let rel_b = reliables_to(&out, at_b);
    assert_eq!(rel_b.len(), 1);
    assert!(rel_b[0].items.iter().any(|(_, item)| matches!(item, Item::Blob { kind, .. } if *kind == blob::KIND_HELLO_GLOBAL_BLIPS)));
    server.take_out();

    let mut mv_a = Vec::new();
    Move { net: ack_a.player_id, seq: 1, time: 200, pose: wire_pose(10.0) }.encode(&mut mv_a).unwrap();
    server.on_datagram(at_a, &mv_a, 200);
    let mut mv_b = Vec::new();
    Move { net: ack_b.player_id, seq: 1, time: 200, pose: wire_pose(20.0) }.encode(&mut mv_b).unwrap();
    server.on_datagram(at_b, &mv_b, 200);
    assert!(server.take_out().is_empty());

    server.poll(1500);
    let out = server.take_out();
    assert!(!out.is_empty());
    let mut to_a = None;
    let mut to_b = None;
    for (to, datagram) in &out {
        assert_eq!(WireKind::classify(datagram), Some(WireKind::V3));
        let frame = Frame::parse(datagram).unwrap();
        assert_eq!(frame.kind, Kind::GlobalBlips);
        let blips = GlobalBlips::decode_frame(frame).unwrap();
        assert!(blips.seq >= 1);
        assert_eq!((blips.part, blips.parts), (0, 1));
        if *to == at_a {
            to_a = Some(blips);
        } else if *to == at_b {
            to_b = Some(blips);
        } else {
            panic!("unexpected blip destination {to}");
        }
    }
    let a = to_a.expect("A gets blips");
    assert_eq!(a.players.len(), 1);
    assert_eq!(a.players[0].0, ack_b.player_id);
    assert_eq!(&a.players[0].1[..1], &[20.0]);
    let b = to_b.expect("B gets blips");
    assert_eq!(b.players.len(), 1);
    assert_eq!(b.players[0].0, ack_a.player_id);
    assert_eq!(&b.players[0].1[..1], &[10.0]);

    server.poll(1600);
    assert!(server.take_out().is_empty());
}

#[test]
fn v3_kick_sends_v3_refuse() {
    let mut server = Core::new(Config::default());
    let at = addr(45150);
    let ack = join_v3(&mut server, at, "Ana", 71, 0, KNOWN_FEATURES);
    assert!(server.take_out().is_empty());
    assert!(server.kick(ack.player_id, "bad behaviour"));
    let out = server.take_out();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].0, at);
    assert_eq!(WireKind::classify(&out[0].1), Some(WireKind::V3));
    let frame = Frame::parse(&out[0].1).unwrap();
    assert_eq!(frame.kind, Kind::Refuse);
    let refuse = Refuse::decode_frame(frame).unwrap();
    assert!(refuse.reason.contains("bad behaviour"), "reason: {}", refuse.reason);
    assert_eq!(server.player_count(), 0);
}

#[test]
fn v3_without_gameplay_feature_stays_on_base_frames() {
    let mut server = Core::new(Config::default());
    let at_a = addr(45160);
    let at_b = addr(45161);
    let ack_a = join_v3(&mut server, at_a, "Ana", 81, 0, FEATURE_SNAPSHOT_V3);
    assert_eq!(ack_a.features, FEATURE_SNAPSHOT_V3);
    assert_eq!(ack_a.features & FEATURE_GAMEPLAY_V3, 0);

    send_reliable(&mut server, at_a, 100, 1, Item::Blob { kind: blob::KIND_HELLO_CHAT, more: false, data: Vec::new() });
    assert!(server.take_out().is_empty());
    send_frame(&mut server, at_a, 110, |buf| {
        voice(1, vec![5], Vec::new(), vec![1, 2, 3]).encode(buf).unwrap();
    });
    assert!(server.take_out().is_empty());

    let mut mv = Vec::new();
    Move { net: ack_a.player_id, seq: 1, time: 120, pose: wire_pose(12.0) }.encode(&mut mv).unwrap();
    server.on_datagram(at_a, &mv, 120);
    assert!(server.take_out().is_empty());

    let _ack_b = join_v3(&mut server, at_b, "Ben", 82, 0, KNOWN_FEATURES);
    send_reliable(&mut server, at_b, 130, 1, Item::Blob { kind: blob::KIND_HELLO_CHAT, more: false, data: Vec::new() });
    let out = server.take_out();
    assert!(!reliables_to(&out, at_b).is_empty());
    assert!(out.iter().all(|(to, d)| *to == at_b && WireKind::classify(d) == Some(WireKind::V3)));

    server.step(200);
    let out = server.take_out();
    let mut snapshots_to_a = 0;
    for (to, datagram) in &out {
        assert_eq!(WireKind::classify(datagram), Some(WireKind::V3));
        let frame = Frame::parse(datagram).unwrap();
        if *to == at_a {
            assert_eq!(frame.kind, Kind::Snapshot, "non-gameplay peer must only get base frames");
            SnapshotView::parse_frame(frame).unwrap();
            snapshots_to_a += 1;
        }
    }
    assert!(snapshots_to_a >= 1);
}

#[test]
fn v3_legacy_paths_still_work_alongside_v3_players() {
    let mut server = Core::new(Config::default());
    let at_v3 = addr(45170);
    let at_old = addr(45171);
    let ack_v3 = join_v3(&mut server, at_v3, "Rusty", 91, 0, KNOWN_FEATURES);
    let hello = vimp_proto::Msg::hello_with_session("Old", "install0123456789", "", 92);
    server.on_datagram(at_old, &hello, 10);
    let out = server.take_out();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].0, at_old);
    assert_eq!(WireKind::classify(&out[0].1), Some(WireKind::Legacy));
    let Some(vimp_proto::Msg::Welcome { id: old_id, .. }) = vimp_proto::Msg::decode(&out[0].1) else { panic!("legacy welcome") };

    let old_pose = LegacyPose { pos: [1.0, 2.0, 3.0], heading: 90.0, vel: [1.0, 0.0, 0.0], flags: 1, rot: [0.0, 0.0], spin: None };
    let old_move = vimp_proto::Msg::Move { net: old_id, seq: 1, t: 50, pose: old_pose }.encode();
    server.on_datagram(at_old, &old_move, 50);
    let _ = server.take_out();
    let mut mv = Vec::new();
    Move { net: ack_v3.player_id, seq: 1, time: 60, pose: wire_pose(30.0) }.encode(&mut mv).unwrap();
    server.on_datagram(at_v3, &mv, 60);
    let _ = server.take_out();

    server.step(100);
    let out = server.take_out();
    let mut old_snapshot = false;
    let mut v3_snapshot = false;
    for (to, datagram) in &out {
        let kind = WireKind::classify(datagram).unwrap();
        if *to == at_old {
            assert_eq!(kind, WireKind::Legacy);
            if let Some(vimp_proto::Msg::Snapshot { moved, .. }) = vimp_proto::Msg::decode(datagram) {
                if moved.iter().any(|m| m.net == ack_v3.player_id) {
                    old_snapshot = true;
                }
            }
        } else if *to == at_v3 {
            assert_eq!(kind, WireKind::V3);
            let frame = Frame::parse(datagram).unwrap();
            assert!(matches!(frame.kind, Kind::Snapshot | Kind::Reliable));
            if frame.kind == Kind::Snapshot {
                let view = SnapshotView::parse_frame(frame).unwrap();
                if view.iter().any(|e| e.net == old_id) {
                    v3_snapshot = true;
                }
            }
        } else {
            panic!("unexpected destination {to}");
        }
    }
    assert!(old_snapshot, "legacy client sees the v3 player's pose in a legacy snapshot");
    assert!(v3_snapshot, "v3 client sees the legacy player's pose in a v3 snapshot");
    let rel = reliables_to(&out, at_v3);
    assert!(rel.iter().any(|r| r.items.iter().any(|(_, item)| matches!(item, Item::Entity { net, .. } if *net == old_id))));
}
