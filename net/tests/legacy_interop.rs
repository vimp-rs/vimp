use std::net::SocketAddr;
use vimp_net::{ClientConfig, ClientCore, Phase};
use vimp_proto::{Msg, Pose};
use vimp_server::{Config, Core};

fn addr(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}

fn sample_pose(x: f32) -> Pose {
    Pose { pos: [x, 2.0, 3.0], heading: 0.5, vel: [1.0, 0.0, 0.0], flags: 1, rot: [0.1, -0.1], spin: None }
}

#[test]
fn new_client_falls_back_to_legacy_on_stock_welcome() {
    let mut client = ClientCore::new(ClientConfig::new("Rusty"));
    let session = client.session();
    assert_eq!(client.phase(), Phase::Probing);
    let probe = client.tick(0);
    assert_eq!(probe.len(), 1);

    let Some(Msg::Hello { .. }) = Msg::decode(&probe[0]) else { panic!("stock parser must read the extended HELLO") };
    assert_eq!(Msg::hello_session(&probe[0]), Some(session));
    let welcome = Msg::welcome_with_session(5, 20, 5000, session);
    assert_eq!(vimp_wire::legacy::WireKind::classify(&welcome), Some(vimp_wire::legacy::WireKind::Legacy));
    assert!(client.on_datagram(&welcome, 5));
    assert_eq!(client.phase(), Phase::Legacy);
    assert_eq!(client.player_id(), Some(5));
    let legacy = client.legacy().unwrap();
    assert_eq!(legacy.session, session);
    assert_eq!(legacy.clock.offset, Some(5000 - 5));
    assert_eq!(legacy.server_now(5), Some(5000));

    let outgoing = client.tick(10);
    assert!(!outgoing.is_empty());
    assert!(outgoing.iter().all(|d| vimp_wire::legacy::WireKind::classify(d) == Some(vimp_wire::legacy::WireKind::Legacy)));
    assert!(outgoing.iter().any(|d| matches!(Msg::decode(d), Some(Msg::Ping { .. }))));

    assert_eq!(client.queue_move(5, &sample_pose(7.0), 10), Ok(()));
    let outgoing = client.tick(10);
    assert!(outgoing.iter().any(|d| matches!(Msg::decode(d), Some(Msg::Move { net: 5, .. }))));
    assert!(client.is_legacy());
}

#[test]
fn probe_password_reaches_new_server_password_gate() {
    let cfg = Config { password: Some("open-sesame".into()), ..Config::default() };
    let mut server = Core::new(cfg);

    let mut wrong = ClientConfig::new("Intruder");
    wrong.password = "nope".into();
    let mut client = ClientCore::new(wrong);
    let probe = client.tick(0);
    server.on_datagram(addr(41000), &probe[0], 0);
    let replies = server.take_out();
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0].0, addr(41000));
    assert_eq!(vimp_wire::legacy::WireKind::classify(&replies[0].1), Some(vimp_wire::legacy::WireKind::Legacy));
    assert!(client.on_datagram(&replies[0].1, 5));
    assert!(client.is_refused());
    assert_eq!(client.refusal().map(|(short, _)| short), Some("wrong password"));

    let mut right = ClientConfig::new("Friend");
    right.password = "open-sesame".into();
    let mut client = ClientCore::new(right);
    let probe = client.tick(0);
    server.on_datagram(addr(41001), &probe[0], 10);
    let replies = server.take_out();
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0].0, addr(41001));
    assert_eq!(vimp_wire::legacy::WireKind::classify(&replies[0].1), Some(vimp_wire::legacy::WireKind::V3));
    assert!(client.on_datagram(&replies[0].1, 15));
    assert!(client.is_v3());
    assert!(client.player_id().is_some());
}
