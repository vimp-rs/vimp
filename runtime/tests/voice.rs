use std::net::SocketAddr;

use vimp_client::voice::{Core as VoiceCore, Route, FRAME, PROXIMITY, RATE};
use vimp_client::{ClientRuntime, RuntimeConfig};
use vimp_proto::Pose;
use vimp_server::{Config, Core as Server};
use vimp_wire::{Frame, Kind};

fn addr(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}

fn pose(x: f32) -> Pose {
    Pose { pos: [x, 0.0, 7.0], heading: 0.0, vel: [0.0; 3], flags: 0, rot: [0.0; 2], spin: None }
}

struct Peer {
    rt: ClientRuntime,
    voice: VoiceCore,
    id: u16,
    at: SocketAddr,
    pose: Pose,
    loss: f64,
    drop_voice: bool,
    rng: u64,
}

impl Peer {
    fn new(name: &str, port: u16, pos: f32) -> Peer {
        Peer {
            rt: ClientRuntime::new(RuntimeConfig::new(name)),
            voice: VoiceCore::new(),
            id: 0,
            at: addr(port),
            pose: pose(pos),
            loss: 0.0,
            drop_voice: false,
            rng: 0x9E37_79B9_7F4A_7C15,
        }
    }

    fn deliver(&mut self, datagram: &[u8], now: u64) {
        if self.drop_voice && self.loss > 0.0 {
            if let Ok(frame) = Frame::parse(datagram) {
                if frame.kind == Kind::VoiceFrom {
                    self.rng = self.rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    let roll = ((self.rng >> 33) as f64) / ((1u64 << 31) as f64);
                    if roll < self.loss {
                        return;
                    }
                }
            }
        }
        if !self.rt.on_datagram(datagram, now) {
            return;
        }
        for (from, seq, range, data) in self.rt.net_mut().take_voice_frames() {
            self.voice.on_from(from, seq, range, &data, now);
        }
        for (seq, heard_by, flags) in self.rt.net_mut().take_voice_acks() {
            self.voice.on_ack(seq, heard_by, flags, now);
        }
    }

    fn flush_voice(&mut self) {
        for frame in self.voice.take_outgoing() {
            self.rt
                .net_mut()
                .queue_voice(frame.seq, frame.flags, frame.range, frame.channels, frame.players, frame.data)
                .unwrap();
        }
    }

    fn tick(&mut self, server: &mut Server, now: u64) {
        self.flush_voice();
        let datagrams = self.rt.tick(now, Some(&self.pose));
        for datagram in datagrams {
            server.on_datagram(self.at, &datagram, now);
        }
    }
}

fn pump(server: &mut Server, a: &mut Peer, b: &mut Peer, now: u64) {
    a.tick(server, now);
    b.tick(server, now);
    server.step(now);
    for (to, datagram) in server.take_out() {
        if to == a.at {
            a.deliver(&datagram, now);
        } else if to == b.at {
            b.deliver(&datagram, now);
        }
    }
}

fn connect(server: &mut Server, a: &mut Peer, b: &mut Peer) {
    for (peer, now) in [(a as &mut Peer, 0u64), (&mut *b, 1u64)] {
        for datagram in peer.rt.tick(now, None) {
            server.on_datagram(peer.at, &datagram, now);
        }
    }
    server.poll(1);
    for (to, datagram) in server.take_out() {
        if to == a.at {
            assert!(a.rt.on_datagram(&datagram, 5), "a refused the accept");
        } else if to == b.at {
            assert!(b.rt.on_datagram(&datagram, 5), "b refused the accept");
        }
    }
    a.id = a.rt.player_id().expect("a connected");
    b.id = b.rt.player_id().expect("b connected");
    for _ in 0..3 {
        a.tick(server, 10);
        b.tick(server, 10);
        server.step(10);
        for (to, datagram) in server.take_out() {
            if to == a.at {
                a.deliver(&datagram, 10);
            } else if to == b.at {
                b.deliver(&datagram, 10);
            }
        }
    }
}

fn measure(heard: &[i16]) -> (f64, f64) {
    let mut crossings = 0u32;
    let mut sum = 0.0f64;
    let mut loud = 0.0f64;
    for block in heard.chunks_exact(FRAME) {
        let mut energy = 0.0f64;
        let mut c = 0u32;
        for i in 0..block.len() {
            energy += f64::from(block[i]) * f64::from(block[i]);
            if i > 0 && (block[i - 1] < 0) != (block[i] < 0) {
                c += 1;
            }
        }
        sum += energy;
        if (energy / FRAME as f64).sqrt() > 500.0 {
            crossings += c;
            loud += 1.0;
        }
    }
    let level = (sum / heard.len() as f64).sqrt();
    if loud < 10.0 {
        return (0.0, level);
    }
    (crossings as f64 / (loud * FRAME as f64 / RATE as f64) / 2.0, level)
}

#[allow(clippy::too_many_arguments)]
fn talk(
    server: &mut Server,
    a: &mut Peer,
    b: &mut Peer,
    frames: usize,
    route: Route,
    phase: &mut f64,
    now: &mut u64,
) -> (f64, f64) {
    a.voice.set_route(route);
    let mut heard = Vec::with_capacity((frames + 15) * FRAME);
    let mut out = [0i16; FRAME * 2];
    for f in 0..frames + 15 {
        *now += 20;
        if f < frames {
            let mut tone = [0i16; FRAME];
            for sample in tone.iter_mut() {
                *sample = (9000.0 * phase.sin()) as i16;
                *phase += 2.0 * std::f64::consts::PI * 440.0 / f64::from(RATE);
            }
            a.voice.transmit_for(*now, 40);
            a.voice.capture(&tone, *now);
        }
        pump(server, a, b, *now);
        b.voice.mix(&mut out, *now);
        for i in 0..FRAME {
            heard.push(out[2 * i]);
        }
    }
    measure(&heard)
}

#[test]
fn voice_through_a_real_server_by_channel_proximity_name_and_loss() {
    let mut server = Server::new(Config::default());
    let mut a = Peer::new("voiceA", 43100, 0.0);
    let mut b = Peer::new("voiceB", 43101, 5.0);
    connect(&mut server, &mut a, &mut b);
    assert_ne!(a.id, b.id);

    a.rt.net_mut().queue_voice_state(4, Vec::new()).unwrap();
    b.rt.net_mut().queue_voice_state(5, Vec::new()).unwrap();
    let mut now = 100u64;
    pump(&mut server, &mut a, &mut b, now);
    pump(&mut server, &mut a, &mut b, now + 20);
    now += 40;

    let mut phase = 0.0f64;
    let by_channel = Route { flags: 0, range: 0.0, channels: vec![5], players: Vec::new() };
    let played = b.voice.frames_played();
    let (hz, level) = talk(&mut server, &mut a, &mut b, 100, by_channel.clone(), &mut phase, &mut now);
    assert!(hz > 400.0 && hz < 480.0, "by channel: expected 440 Hz, got {hz:.0} Hz (level {level:.0})");
    assert!(level > 1000.0, "by channel: level {level:.0}");
    assert!(b.voice.talking(a.id, now - 300) || b.voice.frames_played() - played > 80);
    let ack = a.voice.ack();
    assert!(ack.at != 0 && ack.heard_by == 1 && !ack.muted, "ack {ack:?}");

    let other = Route { flags: 0, range: 0.0, channels: vec![9], players: Vec::new() };
    let (hz, level) = talk(&mut server, &mut a, &mut b, 50, other, &mut phase, &mut now);
    assert!(level < 50.0, "to another channel: level {level:.0}, hz {hz:.0}");
    assert_eq!(a.voice.ack().heard_by, 0);

    let nearby = Route { flags: PROXIMITY, range: 10.0, channels: Vec::new(), players: Vec::new() };
    let (hz, level) = talk(&mut server, &mut a, &mut b, 60, nearby, &mut phase, &mut now);
    assert!(hz > 400.0 && hz < 480.0 && level > 1000.0, "in range: {hz:.0} Hz, level {level:.0}");
    let far = Route { flags: PROXIMITY, range: 3.0, channels: Vec::new(), players: Vec::new() };
    let (hz, level) = talk(&mut server, &mut a, &mut b, 50, far, &mut phase, &mut now);
    assert!(level < 50.0, "out of range: level {level:.0}, hz {hz:.0}");

    let by_name = Route { flags: 0, range: 0.0, channels: Vec::new(), players: vec![b.id] };
    let (hz, level) = talk(&mut server, &mut a, &mut b, 60, by_name, &mut phase, &mut now);
    assert!(hz > 400.0 && hz < 480.0 && level > 1000.0, "to B by name: {hz:.0} Hz, level {level:.0}");

    b.loss = 0.2;
    b.drop_voice = true;
    let lost = b.voice.frames_lost();
    let (hz, level) = talk(&mut server, &mut a, &mut b, 150, by_channel, &mut phase, &mut now);
    assert!(hz > 400.0 && hz < 480.0, "20% loss: expected 440 Hz, got {hz:.0} Hz (level {level:.0})");
    assert!(level > 1000.0, "20% loss: level {level:.0}");
    assert!(b.voice.frames_lost() > lost, "20% loss: gaps were not filled ({} -> {})", lost, b.voice.frames_lost());
}

#[test]
fn voice_state_and_frames_require_negotiated_gameplay_v3() {
    let mut server = Server::new(Config::default());
    let mut cfg = RuntimeConfig::new("voiceGate");
    cfg.client.features = 0;
    let mut rt = ClientRuntime::new(cfg);
    let at = addr(43110);
    for datagram in rt.tick(0, None) {
        server.on_datagram(at, &datagram, 0);
    }
    server.poll(0);
    let ready = server.take_out();
    assert!(!ready.is_empty());
    for (to, datagram) in ready {
        assert_eq!(to, at);
        assert!(rt.on_datagram(&datagram, 5));
    }
    assert!(rt.player_id().is_some());
    assert!(rt.net_mut().queue_voice_state(1, vec![1]).is_err());
    assert!(rt.net_mut().queue_voice(0, 1, 10.0, vec![1], vec![2], vec![0xFC; 16]).is_err());
}
