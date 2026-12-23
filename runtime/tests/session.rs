use std::net::SocketAddr;
use vimp_client::{ClientRuntime, ConnectionState, Protocol, RuntimeConfig, RuntimeEvent};
use vimp_proto::{blob, Item, Moved, Msg, Pose, ENTITY_PLAYER};
use vimp_server::{Config, Core};

fn addr(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}

fn game_pose(x: f32, heading: f32) -> Pose {
    Pose { pos: [x, 2.0, 3.0], heading, vel: [10.0, 0.0, 0.0], flags: 1, rot: [0.1, -0.1], spin: None }
}

#[test]
fn two_runtimes_join_v3_server_interpolate_and_expire_remotes() {
    let mut server = Core::new(Config::default());
    let at_a = addr(43000);
    let at_b = addr(43001);
    let mut a = ClientRuntime::new(RuntimeConfig::new("Ana"));
    let mut b = ClientRuntime::new(RuntimeConfig::new("Ben"));

    for datagram in a.tick(0, None) {
        server.on_datagram(at_a, &datagram, 0);
    }
    for datagram in b.tick(0, None) {
        server.on_datagram(at_b, &datagram, 0);
    }
    server.poll(0);
    let mut ready_a = false;
    let mut ready_b = false;
    for (to, datagram) in server.take_out() {
        if to == at_a {
            assert!(a.on_datagram(&datagram, 5));
            ready_a = true;
        } else if to == at_b {
            assert!(b.on_datagram(&datagram, 5));
            ready_b = true;
        } else {
            panic!("unexpected destination {to}");
        }
    }
    assert!(ready_a && ready_b);
    assert_eq!(a.connection_state(), ConnectionState::Connected(Protocol::V3));
    assert_eq!(b.connection_state(), ConnectionState::Connected(Protocol::V3));
    let id_a = a.player_id().unwrap();
    let id_b = b.player_id().unwrap();
    assert_ne!(id_a, id_b);
    assert!(a.take_events().iter().any(|e| matches!(e, RuntimeEvent::Connected { protocol: Protocol::V3, player_id } if *player_id == id_a)));

    let p1 = game_pose(5.0, 90.0);
    let outgoing = a.tick(5, Some(&p1));
    assert_eq!(a.moves_sent(), 1);
    for datagram in &outgoing {
        server.on_datagram(at_a, datagram, 5);
    }
    for (to, datagram) in server.take_out() {
        assert_eq!(to, at_a);
        assert!(a.on_datagram(&datagram, 7));
    }
    assert!(a.ping_ms().is_some());

    server.step(50);
    let mut got_b = false;
    for (to, datagram) in server.take_out() {
        if to == at_b {
            assert!(b.on_datagram(&datagram, 51));
            got_b = true;
        } else if to == at_a {
            assert!(a.on_datagram(&datagram, 51));
        } else {
            panic!("unexpected destination {to}");
        }
    }
    assert!(got_b);
    assert_eq!(b.world().len(), 1);
    assert!(!b.world().contains(id_b));
    let remote = b.world().get(id_a).unwrap();
    assert_eq!(remote.samples_received, 1);
    assert_eq!(remote.last_entry_time, 0);
    let poses = b.remote_poses(51);
    assert_eq!(poses.len(), 1);
    assert_eq!(poses[0].net, id_a);
    assert!((poses[0].pose.pos[0] - 5.0).abs() < 1e-4);
    assert!((poses[0].pose.heading - 90.0).abs() < 0.02);

    let p2 = game_pose(15.0, 90.0);
    let outgoing = a.tick(55, Some(&p2));
    assert_eq!(a.moves_sent(), 2);
    let move2_time = a.server_now(55).unwrap();
    for datagram in &outgoing {
        server.on_datagram(at_a, datagram, 55);
    }
    let _ = server.take_out();
    server.step(100);
    for (to, datagram) in server.take_out() {
        if to == at_b {
            assert!(b.on_datagram(&datagram, 101));
        } else if to == at_a {
            assert!(a.on_datagram(&datagram, 101));
        } else {
            panic!("unexpected destination {to}");
        }
    }
    assert_eq!(b.world().get(id_a).unwrap().samples_received, 2);
    assert_eq!(b.world().get(id_a).unwrap().last_entry_time, move2_time);
    let render_now = 130;
    let render_time = b.server_now(render_now).unwrap().wrapping_sub(b.config.interpolation_delay_ms);
    let expected_x = 5.0 + 10.0 * (render_time as f32 / move2_time as f32);
    let poses = b.remote_poses(render_now);
    assert_eq!(poses.len(), 1);
    assert!((poses[0].pose.pos[0] - expected_x).abs() < 1e-3, "interpolated x {} expected {}", poses[0].pose.pos[0], expected_x);
    assert!(poses[0].pose.pos[0] > 8.0 && poses[0].pose.pos[0] < 11.0, "interpolated x {}", poses[0].pose.pos[0]);
    assert!((poses[0].pose.heading - 90.0).abs() < 0.02);

    let poses = b.remote_poses(6000);
    assert!(poses.is_empty());
    assert!(b.world().is_empty());
    assert!(b
        .take_events()
        .iter()
        .any(|e| matches!(e, RuntimeEvent::RemotesExpired(nets) if nets == &vec![id_a])));

    let bye = a.bye();
    assert!(!bye.is_empty());
    server.on_datagram(at_a, &bye, 6001);
    assert_eq!(server.player_count(), 1);
    assert_eq!(a.connection_state(), ConnectionState::Closed);
}

#[test]
fn legacy_fallback_plays_back_legacy_remotes_and_sends_moves() {
    let mut runtime = ClientRuntime::new(RuntimeConfig::new("OldSchool"));
    let session = runtime.session();
    let probe = runtime.tick(0, None);
    assert_eq!(probe.len(), 1);
    let Some(Msg::Hello { .. }) = Msg::decode(&probe[0]) else { panic!("probe is not a legacy HELLO") };
    let welcome = Msg::welcome_with_session(5, 20, 5000, session);
    assert!(runtime.on_datagram(&welcome, 5));
    assert_eq!(runtime.connection_state(), ConnectionState::Connected(Protocol::Legacy));
    assert!(runtime
        .take_events()
        .iter()
        .any(|e| matches!(e, RuntimeEvent::Connected { protocol: Protocol::Legacy, player_id: 5 })));

    let rel = Msg::Rel { seq: 1, item: Item::Entity { net: 9, owner: 9, kind: ENTITY_PLAYER, local: 0 } }.encode();
    assert!(runtime.on_datagram(&rel, 6));
    let legacy_pose = Pose { pos: [7.0, 8.0, 9.0], heading: 90.0, vel: [0.0, 0.0, 0.0], flags: 2, rot: [0.0, 0.0], spin: None };
    let snapshot = Msg::snapshot_with_ack(1, &[Moved { net: 9, t: 5000, pose: legacy_pose }], None);
    assert!(runtime.on_datagram(&snapshot, 7));

    let node_identity = Msg::Rel {
        seq: 2,
        item: Item::Node { net: 9, node: vimp_proto::NODE_IDENTITY, version: 1, data: b"Ben".to_vec() },
    }
    .encode();
    assert!(runtime.on_datagram(&node_identity, 7));
    let node_health = Msg::Rel {
        seq: 3,
        item: Item::Node {
            net: 9,
            node: vimp_proto::NODE_HEALTH,
            version: 1,
            data: vimp_proto::health(64, false),
        },
    }
    .encode();
    assert!(runtime.on_datagram(&node_health, 7));
    let node_weapon = Msg::Rel {
        seq: 4,
        item: Item::Node {
            net: 9,
            node: vimp_proto::NODE_WEAPON,
            version: 1,
            data: vimp_proto::weapon(0x1234, true),
        },
    }
    .encode();
    assert!(runtime.on_datagram(&node_weapon, 7));
    let node_typing = Msg::Rel {
        seq: 5,
        item: Item::Node { net: 9, node: vimp_proto::NODE_TYPING, version: 1, data: vec![1] },
    }
    .encode();
    assert!(runtime.on_datagram(&node_typing, 7));
    let event = Msg::Rel {
        seq: 6,
        item: Item::Event { net: 9, t: 5000, event: vimp_proto::EVENT_SHOOT, data: Vec::new() },
    }
    .encode();
    assert!(runtime.on_datagram(&event, 8));

    let poses = runtime.remote_poses(10);
    assert_eq!(poses.len(), 1);
    assert_eq!(poses[0].net, 9);
    assert_eq!(poses[0].pose.pos, [7.0, 8.0, 9.0]);
    assert_eq!(poses[0].pose.heading, 90.0);
    assert_eq!(poses[0].pose.flags, 2);

    let remote = runtime.world().get(9).unwrap();
    assert_eq!(remote.name, "Ben");
    assert!(remote.have_health && !remote.dead);
    assert_eq!(remote.health, 64);
    assert_eq!((remote.weapon, remote.aiming), (0x1234, true));
    assert!(remote.typing_now(7));
    assert!(!remote.typing_now(12_007));
    assert_eq!(remote.last_shot_local_ms, 8);
    assert_eq!(remote.samples_received, 1);
    assert_eq!(runtime.max_health(), 100);

    runtime.set_sent_health(Some(0x0000_0040));
    assert_eq!(runtime.sent_health(), Some(64));
    assert_eq!(runtime.max_health(), 100);
    let poses = runtime.remote_poses(6000);
    assert!(poses.is_empty());
    assert!(runtime.world().is_empty());
    assert!(runtime
        .take_events()
        .iter()
        .any(|e| matches!(e, RuntimeEvent::RemotesExpired(nets) if nets == &vec![9])));

    let outgoing = runtime.tick(10, Some(&legacy_pose));
    assert!(!outgoing.is_empty());
    assert!(outgoing.iter().any(|d| matches!(Msg::decode(d), Some(Msg::Move { net: 5, .. }))));
    assert_eq!(runtime.moves_sent(), 1);
}

#[test]
fn legacy_runtime_applies_resource_blobs_to_join_progress_and_asks_for_file_ref() {
    let mut runtime = ClientRuntime::new(RuntimeConfig::new("OldSchool"));
    let session = runtime.session();
    let _ = runtime.tick(0, None);
    let welcome = Msg::welcome_with_session(5, 20, 5000, session);
    assert!(runtime.on_datagram(&welcome, 5));
    let _ = runtime.take_events();
    assert!(!runtime.join_busy(5));
    assert_eq!(runtime.join_progress(5).resource_count, 0);

    let hello = Msg::Rel {
        seq: 1,
        item: Item::Blob { kind: blob::KIND_HELLO_LATENT, more: false, data: Vec::new() },
    }
    .encode();
    assert!(runtime.on_datagram(&hello, 100));
    let p = runtime.join_progress(100);
    assert!(p.busy);
    assert_eq!(p.log, vec!["Requesting resources...".to_string()]);
    assert!(runtime.join_busy(60_099));
    assert!(!runtime.join_busy(60_100));
    assert!(runtime.resources().latent());

    let file = Msg::Rel {
        seq: 2,
        item: Item::Blob {
            kind: blob::KIND_FILE,
            more: false,
            data: blob::file("car", "a.lua", b"print(1)"),
        },
    }
    .encode();
    assert!(runtime.on_datagram(&file, 200));
    let p = runtime.join_progress(200);
    assert_eq!(p.resource_count, 1);
    assert_eq!(p.file_count, 1);
    assert_eq!(p.bytes, 8);
    assert_eq!(p.current, "car/a.lua");
    assert_eq!(p.log, vec!["Requesting resources...", "Downloading car/a.lua"]);
    assert_eq!(runtime.resources().file("car", "a.lua"), Some(&b"print(1)"[..]));
    assert!(!runtime.join_busy(60_100));

    let start = Msg::Rel {
        seq: 3,
        item: Item::Blob {
            kind: blob::KIND_START,
            more: false,
            data: blob::start("car", &["a.lua".to_string()]),
        },
    }
    .encode();
    assert!(runtime.on_datagram(&start, 300));
    let p = runtime.join_progress(300);
    assert_eq!(p.started_count, 1);
    assert_eq!(p.current, "car");
    assert_eq!(p.log.last().map(String::as_str), Some("Starting car"));
    assert_eq!(runtime.resources().scripts("car"), Some(&["a.lua".to_string()][..]));
    assert!(runtime.join_busy(799));
    assert!(!runtime.join_busy(800));

    let sha = [9u8; 32];
    let wanted = Msg::Rel {
        seq: 4,
        item: Item::Blob {
            kind: blob::KIND_FILE_REF,
            more: false,
            data: blob::file_ref("car", "b.lua", &sha, 4),
        },
    }
    .encode();
    assert!(runtime.on_datagram(&wanted, 1000));
    assert!(runtime.join_busy(1000));
    let outgoing = runtime.tick(1000, None);
    let mut asked = false;
    for datagram in &outgoing {
        if let Some(Msg::Rel { item: Item::Blob { kind, data, .. }, .. }) = Msg::decode(datagram) {
            if kind == blob::KIND_FILE_WANT {
                let got = blob::read_file_want(&data).unwrap();
                assert_eq!(got.0, "car");
                assert_eq!(got.1, "b.lua");
                assert_eq!(got.2, sha);
                asked = true;
            }
        }
    }
    assert!(asked, "FILE_WANT did not reach the wire");

    let arrived = Msg::Rel {
        seq: 5,
        item: Item::Blob {
            kind: blob::KIND_FILE,
            more: false,
            data: blob::file("car", "b.lua", b"bbbb"),
        },
    }
    .encode();
    assert!(runtime.on_datagram(&arrived, 1100));
    let p = runtime.join_progress(1100);
    assert_eq!(p.file_count, 2);
    assert_eq!(p.bytes, 12);
    assert_eq!(p.started_count, 1);
    assert_eq!(p.log.last().map(String::as_str), Some("Downloading car/b.lua"));
    assert!(runtime.join_busy(1599));
    assert!(!runtime.join_busy(1600));

    let stop = Msg::Rel {
        seq: 6,
        item: Item::Blob {
            kind: blob::KIND_STOP,
            more: false,
            data: blob::stop("car"),
        },
    }
    .encode();
    assert!(runtime.on_datagram(&stop, 1700));
    let p = runtime.join_progress(1700);
    assert_eq!(p.resource_count, 0);
    assert_eq!(p.file_count, 0);
    assert_eq!(p.bytes, 0);
    assert_eq!(p.started_count, 1);
    assert!(runtime.resources().files("car").is_none());
    assert!(!runtime.join_busy(200_000));
}
