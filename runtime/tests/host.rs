use std::net::SocketAddr;

use vimp_client::{
    chatcmd, roster, serverui, ClientRuntime, ConnectionState, Part, Protocol, RuntimeConfig, RuntimeEvent,
};
use vimp_net::SendError;
use vimp_proto::{blob, Item, Msg};
use vimp_server::{Config, Core, ScriptIn};
use vimp_wire::handshake::{encode_accept, server_inspect_hello, HelloKind};
use vimp_wire::{
    Frame, Item as WireItem, Kind, Reliable, FEATURE_SNAPSHOT_V3, KNOWN_FEATURES,
};

fn addr(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}

fn connect_fake_v3(server_features: u32, now: u64) -> ClientRuntime {
    let mut rt = ClientRuntime::new(RuntimeConfig::new("Ana"));
    let probe = rt.tick(0, None);
    assert_eq!(probe.len(), 1);
    let hello = server_inspect_hello(&probe[0], server_features).unwrap();
    assert!(matches!(hello.kind, HelloKind::V3(_)));
    let mut reply = Vec::new();
    encode_accept(9, 30, 5_000, rt.session(), hello.kind, &mut reply).unwrap();
    assert!(rt.on_datagram(&reply, now));
    assert_eq!(rt.connection_state(), ConnectionState::Connected(Protocol::V3));
    rt
}

fn v3_item_datagrams(out: &[Vec<u8>]) -> Vec<WireItem> {
    let mut items = Vec::new();
    for datagram in out {
        let Ok(frame) = Frame::parse(datagram) else { continue };
        if frame.kind == Kind::Reliable {
            items.extend(Reliable::decode_frame(frame).unwrap().items.into_iter().map(|(_, item)| item));
        }
    }
    items
}

#[test]
fn v3_runtime_requests_chat_and_roster_and_relays_chat_with_server() {
    let mut server = Core::new(Config::default());
    let at_a = addr(43100);
    let at_b = addr(43101);
    let mut a = ClientRuntime::new(RuntimeConfig::new("Ana"));
    let probe = a.tick(0, None);
    assert_eq!(probe.len(), 1);
    server.on_datagram(at_a, &probe[0], 0);
    let out = server.take_out();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].0, at_a);
    assert!(a.on_datagram(&out[0].1, 1));
    assert_eq!(a.connection_state(), ConnectionState::Connected(Protocol::V3));
    let id_a = a.player_id().unwrap();
    assert!(a.take_events().iter().any(|e| matches!(e, RuntimeEvent::Connected { protocol: Protocol::V3, player_id } if *player_id == id_a)));

    for datagram in a.tick(10, None) {
        server.on_datagram(at_a, &datagram, 10);
    }
    server.step(20);
    for (to, datagram) in server.take_out() {
        assert_eq!(to, at_a);
        assert!(a.on_datagram(&datagram, 21));
    }
    let events = a.take_events();
    assert!(events.iter().any(|e| matches!(
        e,
        RuntimeEvent::Chat { from: 0, name, line } if name.is_empty() && line.contains("Welcome to")
    )), "{events:?}");
    assert!(events.iter().any(|e| matches!(e, RuntimeEvent::RosterUpdated { players: 1, first: true })), "{events:?}");
    assert!(a.roster_on());
    assert_eq!(a.roster().get(&id_a).map(String::as_str), Some("Ana"));

    let mut b = ClientRuntime::new(RuntimeConfig::new("Ben"));
    let probe = b.tick(0, None);
    server.on_datagram(at_b, &probe[0], 30);
    for (to, datagram) in server.take_out() {
        if to == at_b {
            assert!(b.on_datagram(&datagram, 31));
        } else {
            assert_eq!(to, at_a);
            assert!(a.on_datagram(&datagram, 31));
        }
    }
    let id_b = b.player_id().unwrap();
    assert_ne!(id_a, id_b);
    for datagram in b.tick(40, None) {
        server.on_datagram(at_b, &datagram, 40);
    }
    server.step(50);
    for (to, datagram) in server.take_out() {
        if to == at_a {
            assert!(a.on_datagram(&datagram, 51));
        } else if to == at_b {
            assert!(b.on_datagram(&datagram, 51));
        } else {
            panic!("unexpected destination {to}");
        }
    }
    let events_a = a.take_events();
    let events_b = b.take_events();
    assert!(events_a.iter().any(|e| matches!(e, RuntimeEvent::RosterUpdated { players: 2, first: false })), "{events_a:?}");
    assert!(events_b.iter().any(|e| matches!(e, RuntimeEvent::RosterUpdated { players: 2, first: true })), "{events_b:?}");
    assert!(events_b.iter().any(|e| matches!(e, RuntimeEvent::Chat { from: 0, .. })), "{events_b:?}");
    assert_eq!(a.roster().len(), 2);
    assert_eq!(b.roster().len(), 2);
    assert_eq!(b.roster().get(&id_a).map(String::as_str), Some("Ana"));
    assert_eq!(b.roster().get(&id_b).map(String::as_str), Some("Ben"));

    assert_eq!(a.send_chat("hola"), Ok(()));
    for datagram in a.tick(60, None) {
        server.on_datagram(at_a, &datagram, 60);
    }
    server.step(70);
    let mut got_a = false;
    let mut got_b = false;
    for (to, datagram) in server.take_out() {
        if to == at_a {
            assert!(a.on_datagram(&datagram, 71));
            got_a = true;
        } else if to == at_b {
            assert!(b.on_datagram(&datagram, 71));
            got_b = true;
        }
    }
    assert!(got_a && got_b);
    let events_a = a.take_events();
    let events_b = b.take_events();
    let expected_a = RuntimeEvent::Chat { from: id_a, name: "Ana".into(), line: "hola".into() };
    let expected_b = RuntimeEvent::Chat { from: id_a, name: "Ana".into(), line: "hola".into() };
    assert!(events_a.contains(&expected_a), "{events_a:?}");
    assert!(events_b.contains(&expected_b), "{events_b:?}");
}

#[test]
fn legacy_runtime_assembles_split_roster_chat_convar_and_resmon_blobs() {
    let mut rt = ClientRuntime::new(RuntimeConfig::new("OldSchool"));
    assert_eq!(rt.send_chat("nobody"), Err(SendError::NotConnected));
    let welcome = Msg::welcome_with_session(5, 20, 5000, rt.session());
    assert!(rt.on_datagram(&welcome, 5));
    assert_eq!(rt.connection_state(), ConnectionState::Connected(Protocol::Legacy));
    assert!(rt.take_events().iter().any(|e| matches!(e, RuntimeEvent::Connected { protocol: Protocol::Legacy, player_id: 5 })));

    rt.set_server_chat_json(r#"{"vimpChat":{"commands":["passive","car"]}}"#);
    assert!(rt.server_chat().listed);
    assert_eq!(chatcmd::route("car", rt.server_chat()), chatcmd::Route::ToServer);
    assert_eq!(chatcmd::route("players", rt.server_chat()), chatcmd::Route::RunHere);

    let out = rt.tick(6, None);
    let asked = out.iter().filter_map(|d| Msg::decode(d)).any(|m| {
        matches!(m, Msg::Rel { item: Item::Blob { kind, .. }, .. } if kind == blob::KIND_HELLO_SCRIPTS)
    });
    assert!(asked);

    let mut seq = 1u32;
    let mut send_blob = |rt: &mut ClientRuntime, kind: u8, body: &[u8]| {
        for item in blob::split(kind, body) {
            let frame = Msg::Rel { seq, item }.encode();
            seq += 1;
            assert!(rt.on_datagram(&frame, 10));
        }
    };

    let list: Vec<(u16, String)> = (1..=20u16).map(|i| (i, format!("Player{i:02} long name here"))).collect();
    let roster_body = blob::players(list.iter().map(|(id, name)| (*id, name.as_str())));
    assert!(blob::split(roster::KIND_PLAYERS, &roster_body).len() > 1);
    send_blob(&mut rt, roster::KIND_PLAYERS, &roster_body);
    let events = rt.take_events();
    assert!(events.iter().any(|e| matches!(e, RuntimeEvent::RosterUpdated { players: 20, first: true })), "{events:?}");
    assert!(rt.roster_on());
    assert_eq!(rt.roster().len(), 20);
    assert_eq!(rt.roster()[&7], "Player07 long name here");

    send_blob(&mut rt, roster::KIND_PLAYERS, &[1, 0, 1]);
    let events = rt.take_events();
    assert!(events.iter().any(|e| matches!(e, RuntimeEvent::RosterUnreadable { bytes: 3 })), "{events:?}");
    assert_eq!(rt.roster().len(), 20);

    send_blob(&mut rt, blob::KIND_CHAT, &blob::chat(5, "OldSchool", "hola"));
    let events = rt.take_events();
    assert!(events.contains(&RuntimeEvent::Chat { from: 5, name: "OldSchool".into(), line: "hola".into() }), "{events:?}");

    send_blob(&mut rt, blob::KIND_CONVAR, &blob::convar(serverui::ALL_CONVAR, "off"));
    let events = rt.take_events();
    assert!(events.iter().any(|e| matches!(e, RuntimeEvent::ServerUiChanged { .. })), "{events:?}");
    assert!(rt.server_ui().any());
    assert!(rt.server_ui().is_off(Part::Tags));
    assert!(rt.server_ui().is_off(Part::Chat));
    assert_eq!(rt.convar(serverui::ALL_CONVAR), "off");

    send_blob(&mut rt, blob::KIND_CONVAR, &blob::convar(serverui::convar_of(Part::Badge), "on"));
    let events = rt.take_events();
    assert!(events.iter().any(|e| matches!(
        e,
        RuntimeEvent::ServerUiChanged { off } if !off.is_off(Part::Badge) && off.is_off(Part::Tags)
    )), "{events:?}");
    assert!(!rt.server_ui().is_off(Part::Badge));

    send_blob(&mut rt, blob::KIND_DEVTOOLS, &[1]);
    let events = rt.take_events();
    assert!(events.contains(&RuntimeEvent::Devtools { allowed: true }), "{events:?}");
    send_blob(&mut rt, blob::KIND_DEVTOOLS, &[0]);
    assert!(rt.take_events().contains(&RuntimeEvent::Devtools { allowed: false }));
    send_blob(&mut rt, blob::KIND_DEVTOOLS, &[]);
    assert!(rt.take_events().contains(&RuntimeEvent::Devtools { allowed: false }));

    assert!(rt.resmon_mut().command(None).starts_with("resmon: on"));
    let usage = [
        blob::ResUsage { name: "chat".into(), ms_per_s: 0.5, peak_ms: 0.25, mem_kb: 312 },
        blob::ResUsage { name: "fast".into(), ms_per_s: 9.0, peak_ms: 1.0, mem_kb: 90 },
    ];
    send_blob(&mut rt, blob::KIND_RESMON, &blob::resmon(blob::RESMON_OK, &usage));
    let events = rt.take_events();
    assert!(events.iter().any(|e| matches!(e, RuntimeEvent::ResmonAnswer { status } if *status == blob::RESMON_OK)), "{events:?}");
    assert_eq!(rt.resmon().srv.len(), 2);
    assert_eq!(rt.resmon().srv[0].name, "fast");
    assert_eq!(rt.resmon().srv[1].name, "chat");

    let out = rt.tick(1000, None);
    let asked = out.iter().filter_map(|d| Msg::decode(d)).any(|m| {
        matches!(m, Msg::Rel { item: Item::Blob { kind, .. }, .. } if kind == blob::KIND_RESMON_ASK)
    });
    assert!(asked);
}

#[test]
fn v3_runtime_sends_hello_requests_and_gates_blobs_on_gameplay_feature() {
    let mut rt = connect_fake_v3(KNOWN_FEATURES, 0);
    let out = rt.tick(10, None);
    let items = v3_item_datagrams(&out);
    assert!(items.contains(&WireItem::Blob { kind: blob::KIND_HELLO_SCRIPTS, more: false, data: Vec::new() }));
    assert!(items.contains(&WireItem::Blob { kind: blob::KIND_HELLO_CHAT, more: false, data: Vec::new() }));
    assert!(items.contains(&WireItem::Blob { kind: blob::KIND_HELLO_PLAYERS, more: false, data: Vec::new() }));
    assert_eq!(rt.send_chat("hi"), Ok(()));
    assert!(rt.take_events().iter().any(|e| matches!(e, RuntimeEvent::Connected { protocol: Protocol::V3, player_id: 9 })));

    let mut convar_frame = Vec::new();
    Reliable {
        ack_upto: 0,
        ack_mask: 0,
        items: vec![(1, WireItem::Blob { kind: blob::KIND_CONVAR, more: false, data: blob::convar("vimp_ui_chat", "off") })],
    }
    .encode(&mut convar_frame)
    .unwrap();
    assert!(rt.on_datagram(&convar_frame, 20));
    let events = rt.take_events();
    assert!(events.iter().any(|e| matches!(
        e,
        RuntimeEvent::ServerUiChanged { off } if off.is_off(Part::Chat)
    )), "{events:?}");

    let mut devtools_frame = Vec::new();
    Reliable {
        ack_upto: 0,
        ack_mask: 0,
        items: vec![(2, WireItem::Blob { kind: blob::KIND_DEVTOOLS, more: false, data: vec![1] })],
    }
    .encode(&mut devtools_frame)
    .unwrap();
    assert!(rt.on_datagram(&devtools_frame, 21));
    assert!(rt.take_events().contains(&RuntimeEvent::Devtools { allowed: true }));

    let mut limited = connect_fake_v3(FEATURE_SNAPSHOT_V3, 0);
    assert_eq!(limited.send_chat("hi"), Err(SendError::Unsupported));
    assert_eq!(limited.send_blob(blob::KIND_HELLO_CHAT, &[]), Err(SendError::Unsupported));
    let out = limited.tick(10, None);
    assert!(v3_item_datagrams(&out).is_empty());
}

#[test]
fn v3_runtime_reassembles_multi_piece_blobs_and_reports_resmon() {
    let mut rt = connect_fake_v3(KNOWN_FEATURES, 0);
    let _ = rt.take_events();
    let list: Vec<(u16, String)> = (1..=30u16).map(|i| (i, format!("Player{i:02} with a long enough name"))).collect();
    let roster_body = blob::players(list.iter().map(|(id, name)| (*id, name.as_str())));
    let pieces = blob::split(roster::KIND_PLAYERS, &roster_body);
    assert!(pieces.len() > 2);
    let next_seq = pieces.len() as u32 + 1;
    let items: Vec<(u32, WireItem)> = pieces
        .iter()
        .enumerate()
        .map(|(i, item)| match item {
            Item::Blob { kind, more, data } => (i as u32 + 1, WireItem::Blob { kind: *kind, more: *more, data: data.clone() }),
            _ => unreachable!(),
        })
        .collect();
    let mut frame = Vec::new();
    Reliable { ack_upto: 0, ack_mask: 0, items }.encode(&mut frame).unwrap();
    assert!(rt.on_datagram(&frame, 20));
    let events = rt.take_events();
    assert!(
        events.iter().any(|e| matches!(e, RuntimeEvent::RosterUpdated { players: 30, first: true })),
        "{events:?}"
    );
    assert_eq!(rt.roster().len(), 30);
    assert_eq!(rt.roster()[&23], "Player23 with a long enough name");

    let usage = [
        blob::ResUsage { name: "slow".into(), ms_per_s: 3.5, peak_ms: 1.0, mem_kb: 2048 },
        blob::ResUsage { name: "fast".into(), ms_per_s: 0.25, peak_ms: 0.1, mem_kb: 128 },
    ];
    let resmon_body = blob::resmon(blob::RESMON_OK, &usage);
    let mut frame = Vec::new();
    Reliable {
        ack_upto: 0,
        ack_mask: 0,
        items: vec![(
            next_seq,
            WireItem::Blob { kind: blob::KIND_RESMON, more: false, data: resmon_body },
        )],
    }
    .encode(&mut frame)
    .unwrap();
    assert!(rt.on_datagram(&frame, 30));
    let events = rt.take_events();
    assert!(
        events.iter().any(|e| matches!(e, RuntimeEvent::ResmonAnswer { status } if *status == blob::RESMON_OK)),
        "{events:?}"
    );
    assert_eq!(rt.resmon().srv.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["slow", "fast"]);
    assert_eq!(rt.resmon().srv_status, Some(blob::RESMON_OK));
}

#[test]
fn v3_runtime_says_hello_scripts_and_gets_script_blobs_and_resmon_answers() {
    let mut server = Core::new(Config::default());
    let at = addr(43102);
    let mut rt = ClientRuntime::new(RuntimeConfig::new("Ana"));
    let probe = rt.tick(0, None);
    server.on_datagram(at, &probe[0], 0);
    for (to, d) in server.take_out() {
        assert_eq!(to, at);
        assert!(rt.on_datagram(&d, 1));
    }
    let id = rt.player_id().unwrap();
    let _ = rt.take_events();
    for d in rt.tick(10, None) {
        server.on_datagram(at, &d, 10);
    }
    let ins = server.take_script_in();
    assert!(ins.iter().any(|i| matches!(i, ScriptIn::ScriptsReady { id: x } if *x == id)), "{ins:?}");

    server.send_blob(id as i32, blob::KIND_CONVAR, &blob::convar(serverui::convar_of(Part::Chat), "off"));
    server.send_blob(id as i32, blob::KIND_DEVTOOLS, &[1]);
    server.step(20);
    let mut delivered = false;
    for (to, d) in server.take_out() {
        assert_eq!(to, at);
        delivered |= rt.on_datagram(&d, 21);
    }
    assert!(delivered);
    let events = rt.take_events();
    assert!(
        events.iter().any(|e| matches!(e, RuntimeEvent::ServerUiChanged { off } if off.is_off(Part::Chat))),
        "{events:?}"
    );
    assert!(events.contains(&RuntimeEvent::Devtools { allowed: true }), "{events:?}");

    assert!(rt.resmon_mut().command(None).starts_with("resmon: on"));
    for d in rt.tick(1000, None) {
        server.on_datagram(at, &d, 1000);
    }
    let ins = server.take_script_in();
    assert!(ins.iter().any(|i| matches!(i, ScriptIn::Resmon { from } if *from == id)), "{ins:?}");
    let usage = [blob::ResUsage { name: "chat".into(), ms_per_s: 0.75, peak_ms: 0.5, mem_kb: 2048 }];
    server.send_blob(id as i32, blob::KIND_RESMON, &blob::resmon(blob::RESMON_OK, &usage));
    server.step(1010);
    let mut delivered = false;
    for (to, d) in server.take_out() {
        assert_eq!(to, at);
        delivered |= rt.on_datagram(&d, 1011);
    }
    assert!(delivered);
    let events = rt.take_events();
    assert!(
        events.iter().any(|e| matches!(e, RuntimeEvent::ResmonAnswer { status } if *status == blob::RESMON_OK)),
        "{events:?}"
    );
    assert_eq!(rt.resmon().srv.len(), 1);
    assert_eq!(rt.resmon().srv[0].name, "chat");
}
