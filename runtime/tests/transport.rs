use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use vimp_client::{ClientLink, ConnectionState, Protocol, RuntimeConfig, RuntimeEvent, UdpTransport};
use vimp_net::SendError;
use vimp_proto::Pose;
use vimp_server::{Config as ServerConfig, Core};

fn nonblocking_loopback() -> (UdpSocket, SocketAddr) {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.set_nonblocking(true).unwrap();
    let addr = socket.local_addr().unwrap();
    (socket, addr)
}

fn recv_from(socket: &UdpSocket, timeout_ms: u64) -> (Vec<u8>, SocketAddr) {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let mut buf = [0u8; 65_535];
    loop {
        match socket.recv_from(&mut buf) {
            Ok((n, from)) => return (buf[..n].to_vec(), from),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    panic!("no datagram in {timeout_ms} ms");
                }
                thread::sleep(Duration::from_millis(1));
            }
            Err(e) => panic!("recv_from: {e}"),
        }
    }
}

fn drain(socket: &UdpSocket, core: &mut Core, now: u64) {
    let mut buf = [0u8; 65_535];
    while let Ok((n, from)) = socket.recv_from(&mut buf) {
        core.on_datagram(from, &buf[..n], now);
    }
    core.step(now);
    for (to, datagram) in core.take_out() {
        let _ = socket.send_to(&datagram, to);
    }
}

#[test]
fn client_link_handshakes_over_udp_and_carries_chat_and_moves() {
    let (server, server_addr) = nonblocking_loopback();
    let mut core = Core::new(ServerConfig::default());
    let mut link = ClientLink::open(&server_addr.to_string(), RuntimeConfig::new("Ana")).unwrap();
    assert!(link.is_linked());
    assert_eq!(link.peer(), Some(server_addr));
    let client_addr = SocketAddr::from(([127, 0, 0, 1], link.local_addr().unwrap().unwrap().port()));

    let step = link.poll(0, None).unwrap();
    assert_eq!(step.sent, 1);
    assert_eq!(step.received, 0);
    assert!(step.events.is_empty());
    let (probe, from) = recv_from(&server, 1000);
    assert_eq!(from, client_addr);
    core.on_datagram(from, &probe, 0);
    let out = core.take_out();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].0, client_addr);
    server.send_to(&out[0].1, client_addr).unwrap();

    let step = link.poll(5, None).unwrap();
    assert_eq!(step.received, 1);
    assert!(step.events.iter().any(|e| matches!(
        e,
        RuntimeEvent::Connected { protocol: Protocol::V3, player_id } if *player_id != 0
    )));
    assert_eq!(link.runtime().connection_state(), ConnectionState::Connected(Protocol::V3));

    let mut events = Vec::new();
    let mut now = 10u64;
    for _ in 0..24 {
        if let Ok(step) = link.poll(now, None) {
            events.extend(step.events);
        }
        drain(&server, &mut core, now);
        now += 25;
        thread::sleep(Duration::from_millis(2));
        if events.iter().any(|e| matches!(e, RuntimeEvent::RosterUpdated { players: 1, first: true }))
            && events.iter().any(|e| matches!(e, RuntimeEvent::Chat { from: 0, .. }))
        {
            break;
        }
    }
    assert!(events.iter().any(|e| matches!(e, RuntimeEvent::RosterUpdated { players: 1, first: true })), "{events:?}");
    assert!(events.iter().any(|e| matches!(e, RuntimeEvent::Chat { from: 0, .. })), "{events:?}");
    assert_eq!(link.runtime().roster().len(), 1);
    let id = link.runtime().player_id().unwrap();
    assert_eq!(link.runtime().roster().get(&id).map(String::as_str), Some("Ana"));

    assert_eq!(link.runtime_mut().send_chat("hola"), Ok(()));
    let pose = Pose {
        pos: [10.0, 20.0, 30.0],
        heading: 0.5,
        vel: [1.0, 0.0, 0.0],
        flags: 0,
        rot: [0.0, 0.0],
        spin: None,
    };
    link.runtime_mut().send_chat("moves").unwrap();
    events.clear();
    for _ in 0..32 {
        if let Ok(step) = link.poll(now, Some(&pose)) {
            events.extend(step.events);
        }
        drain(&server, &mut core, now);
        now += 25;
        thread::sleep(Duration::from_millis(2));
        if events.iter().any(|e| matches!(e, RuntimeEvent::Chat { line, .. } if line == "moves")) {
            break;
        }
    }
    assert!(
        events.iter().any(|e| matches!(e, RuntimeEvent::Chat { from, name, line } if *from == id && name == "Ana" && line == "hola")),
        "{events:?}"
    );
    assert!(events.iter().any(|e| matches!(e, RuntimeEvent::Chat { line, .. } if line == "moves")), "{events:?}");
    assert!(link.stats.datagrams_sent >= 3, "{:?}", link.stats);
    assert!(link.stats.datagrams_received >= 2, "{:?}", link.stats);
    assert!(link.stats.bytes_sent > 0 && link.stats.bytes_received > 0);
}

#[test]
fn transport_drops_other_peers_and_offline_link_never_sends() {
    let (server, server_addr) = nonblocking_loopback();
    let (other, _) = nonblocking_loopback();
    let transport = UdpTransport::open(&server_addr.to_string()).unwrap();
    let local = SocketAddr::from(([127, 0, 0, 1], transport.local_addr().unwrap().port()));
    other.send_to(b"intruder", local).unwrap();
    thread::sleep(Duration::from_millis(2));
    assert!(transport.receive().unwrap().is_empty());
    server.send_to(b"hello", local).unwrap();
    let got = {
        let deadline = Instant::now() + Duration::from_millis(500);
        loop {
            let got = transport.receive().unwrap();
            if !got.is_empty() || Instant::now() >= deadline {
                break got;
            }
            thread::sleep(Duration::from_millis(1));
        }
    };
    assert_eq!(got, vec![b"hello".to_vec()]);
    assert!(UdpTransport::open("127.0.0.1:notaport").is_err());

    let mut offline = ClientLink::offline(RuntimeConfig::new("Ana"));
    assert!(!offline.is_linked());
    assert_eq!(offline.peer(), None);
    assert!(offline.local_addr().is_none());
    let step = offline.poll(0, None).unwrap();
    assert_eq!((step.sent, step.received), (0, 0));
    assert_eq!(offline.runtime_mut().send_chat("hi"), Err(SendError::NotConnected));
    assert_eq!(offline.bye(), 0);
}
