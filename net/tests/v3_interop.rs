use std::net::SocketAddr;
use vimp_net::{ClientConfig, ClientCore, Phase};
use vimp_proto::Pose;
use vimp_server::{Config, Core};
use vimp_wire::{Frame, Kind};

fn addr(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}

fn sample_pose(x: f32) -> Pose {
    Pose { pos: [x, 2.0, 3.0], heading: 0.5, vel: [1.0, 0.0, 0.0], flags: 1, rot: [0.1, -0.1], spin: None }
}

#[test]
fn new_client_and_new_server_negotiate_v3_and_relay_snapshots() {
    let mut server = Core::new(Config::default());
    let at_a = addr(42000);
    let at_b = addr(42001);
    let mut a = ClientCore::new(ClientConfig::new("Ana"));
    let mut b = ClientCore::new(ClientConfig::new("Ben"));
    let pa = a.tick(0);
    let pb = b.tick(0);
    assert_eq!(pa.len(), 1);
    assert_eq!(pb.len(), 1);
    server.on_datagram(at_a, &pa[0], 0);
    server.on_datagram(at_b, &pb[0], 0);
    server.poll(0);

    let mut a_ready = false;
    let mut b_ready = false;
    for (to, datagram) in server.take_out() {
        assert_eq!(vimp_wire::legacy::WireKind::classify(&datagram), Some(vimp_wire::legacy::WireKind::V3));
        assert_eq!(Frame::parse(&datagram).unwrap().kind, Kind::ReadyAck);
        if to == at_a {
            assert!(a.on_datagram(&datagram, 5));
            a_ready = true;
        } else if to == at_b {
            assert!(b.on_datagram(&datagram, 5));
            b_ready = true;
        }
    }
    assert!(a_ready && b_ready);
    assert_eq!(a.phase(), Phase::V3);
    assert_eq!(b.phase(), Phase::V3);
    let id_a = a.player_id().unwrap();
    let id_b = b.player_id().unwrap();
    assert_ne!(id_a, id_b);
    assert_eq!(a.v3().unwrap().ack.session, a.session());
    assert_eq!(b.v3().unwrap().ack.session, b.session());
    assert!(a.v3().unwrap().features() != 0);

    a.queue_move(id_a, &sample_pose(12.5), 5).unwrap();
    let outgoing = a.tick(5);
    assert!(outgoing.iter().any(|d| Frame::parse(d).unwrap().kind == Kind::Move));
    for datagram in &outgoing {
        server.on_datagram(at_a, datagram, 5);
    }
    let pongs = server.take_out();
    assert_eq!(pongs.len(), 1);
    assert_eq!(pongs[0].0, at_a);
    assert_eq!(Frame::parse(&pongs[0].1).unwrap().kind, Kind::Pong);
    assert!(a.on_datagram(&pongs[0].1, 7));
    assert!(a.v3().unwrap().clock.rtt_ms.is_some());

    server.step(50);
    let mut b_got_snapshot = false;
    for (to, datagram) in server.take_out() {
        assert_eq!(vimp_wire::legacy::WireKind::classify(&datagram), Some(vimp_wire::legacy::WireKind::V3));
        let kind = Frame::parse(&datagram).unwrap().kind;
        assert!(matches!(kind, Kind::Snapshot | Kind::Reliable), "unexpected v3 frame {kind:?}");
        if to == at_b {
            assert!(b.on_datagram(&datagram, 51));
            if kind == Kind::Snapshot {
                b_got_snapshot = true;
            }
        } else if to == at_a {
            assert!(a.on_datagram(&datagram, 51));
        } else {
            panic!("unexpected destination {to}");
        }
    }
    assert!(b_got_snapshot);
    let items = b.take_v3_items();
    assert!(items.iter().any(|item| matches!(item, vimp_proto::Item::Entity { net, .. } if *net == id_a)));
    let v3b = b.v3().unwrap();
    assert_eq!(v3b.snapshots_received, 1);
    let entry = v3b.remotes.get(&id_a).expect("B sees A in a v3 snapshot");
    assert_eq!(entry.time, 0);
    assert_eq!(entry.pose.pos, [12.5, 2.0, 3.0]);
    assert!(!v3b.remotes.contains_key(&id_b));

    let bye = a.bye();
    assert_eq!(Frame::parse(&bye).unwrap().kind, Kind::Bye);
    server.on_datagram(at_a, &bye, 60);
    assert_eq!(server.player_count(), 1);
}
