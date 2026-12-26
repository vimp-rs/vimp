use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use vimp_proto::client::Client as LegacyClient;
use vimp_proto::{blob, ClockSync, Item as ProtoItem, Pose, RelRecv, RelSend};
use vimp_wire::handshake::{client_handle_reply, client_probe, Reply};
use vimp_wire::{
    Ack, Bye, Frame, GlobalBlips, Item as WireItem, Kind, Move, Ping, Pong, Pose as WirePose, ReadyAck, Refuse,
    Reliable, SnapshotEntry, SnapshotView, Voice, VoiceAck, VoiceFrom, VoiceState, WireError, FEATURE_GAMEPLAY_V3,
    KNOWN_FEATURES, MAX_DATAGRAM,
};

pub const PROBE_INTERVAL_MS: u64 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Probing,
    V3,
    Legacy,
    Refused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendError {
    NotConnected,
    InvalidPose,
    Unsupported,
}

#[derive(Debug, Clone)]
pub struct ClientConfig {
    pub name: String,
    pub key: String,
    pub password: String,
    pub server_key: String,
    pub discord_pass: String,
    pub client_version: String,
    pub features: u32,
    pub session: u64,
}

impl ClientConfig {
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        let session = fresh_session(&name);
        ClientConfig {
            name,
            key: String::new(),
            password: String::new(),
            server_key: String::new(),
            discord_pass: String::new(),
            client_version: env!("CARGO_PKG_VERSION").to_string(),
            features: KNOWN_FEATURES,
            session,
        }
    }
}

pub fn fresh_session(seed: &str) -> u64 {
    use std::hash::{BuildHasher, Hasher};
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write(seed.as_bytes());
    hasher.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    hasher.write_u128(nanos);
    hasher.finish().max(1)
}

pub fn from_legacy_pose(pose: &vimp_proto::Pose) -> WirePose {
    WirePose::from_legacy(pose)
}

pub fn to_legacy_pose(pose: &WirePose) -> vimp_proto::Pose {
    pose.to_legacy()
}

pub struct V3Client {
    pub ack: ReadyAck,
    pub clock: ClockSync,
    pub last_pong: Option<u64>,
    pub last_snapshot_tick: Option<u32>,
    pub remotes: BTreeMap<u16, SnapshotEntry>,
    pub snapshots_received: u64,
    pub closed: bool,
    pub refused: Option<String>,
    pub voice_frames: Vec<VoiceFrom>,
    pub voice_acks: Vec<VoiceAck>,
    pub global_blips: Vec<GlobalBlips>,
    move_seq: u32,
    last_ping: Option<u64>,
    pings: u32,
    snapshot_entries: Vec<SnapshotEntry>,
    tx: RelSend,
    rx: RelRecv,
    items: Vec<ProtoItem>,
    out: Vec<Vec<u8>>,
}

impl V3Client {
    pub fn from_ack(ack: ReadyAck, now: u64) -> Self {
        let mut clock = ClockSync::default();
        clock.offset = Some(ack.server_ms as i64 - now as i64);
        let mut tx = RelSend::default();
        tx.rto_mode = true;
        tx.fast_retransmit = true;
        V3Client {
            ack,
            clock,
            last_pong: None,
            last_snapshot_tick: None,
            remotes: BTreeMap::new(),
            snapshots_received: 0,
            closed: false,
            refused: None,
            voice_frames: Vec::new(),
            voice_acks: Vec::new(),
            global_blips: Vec::new(),
            move_seq: 0,
            last_ping: None,
            pings: 0,
            snapshot_entries: Vec::new(),
            tx,
            rx: RelRecv::default(),
            items: Vec::new(),
            out: Vec::new(),
        }
    }

    fn gameplay(&self) -> bool {
        self.ack.features & FEATURE_GAMEPLAY_V3 != 0
    }

    pub fn player_id(&self) -> u16 {
        self.ack.player_id
    }

    pub fn tick_hz(&self) -> u16 {
        self.ack.tick_hz
    }

    pub fn features(&self) -> u32 {
        self.ack.features
    }

    pub fn last_move_seq(&self) -> u32 {
        self.move_seq
    }

    pub fn take_snapshot_entries(&mut self) -> Vec<SnapshotEntry> {
        std::mem::take(&mut self.snapshot_entries)
    }

    pub fn take_items(&mut self) -> Vec<ProtoItem> {
        std::mem::take(&mut self.items)
    }

    pub fn take_voice_frames(&mut self) -> Vec<VoiceFrom> {
        std::mem::take(&mut self.voice_frames)
    }

    pub fn take_voice_acks(&mut self) -> Vec<VoiceAck> {
        std::mem::take(&mut self.voice_acks)
    }

    pub fn take_global_blips(&mut self) -> Vec<GlobalBlips> {
        std::mem::take(&mut self.global_blips)
    }

    pub fn queued(&self) -> usize {
        self.out.len()
    }

    pub fn reliable_pending(&self) -> usize {
        self.tx.pending()
    }

    pub fn tick(&mut self, now: u64) -> Vec<Vec<u8>> {
        let mut out = std::mem::take(&mut self.out);
        if self.closed {
            return out;
        }
        let every = if self.pings < 4 { 250 } else { 1000 };
        if self.last_ping.is_none_or(|last| now.saturating_sub(last) >= every) {
            let mut buf = Vec::with_capacity(12);
            if (Ping { client_ms: now }).encode(&mut buf).is_ok() {
                out.push(buf);
            }
            self.last_ping = Some(now);
            self.pings += 1;
        }
        if self.gameplay() {
            if self.tx.has_work(now) {
                let (upto, mask) = self.rx.ack_pair();
                let batches = self.tx.due_batches(now, 64, MAX_DATAGRAM.saturating_sub(3), upto, mask);
                if !batches.is_empty() {
                    self.rx.clear_ack_due();
                    for m in batches {
                        if let vimp_proto::Msg::RelBatch { ack_upto, ack_mask, items } = m {
                            let msg = Reliable {
                                ack_upto,
                                ack_mask,
                                items: items.into_iter().map(|(seq, it)| (seq, WireItem::from_legacy(&it))).collect(),
                            };
                            let mut buf = Vec::new();
                            if msg.encode(&mut buf).is_ok() {
                                out.push(buf);
                            }
                        }
                    }
                }
            }
            if let Some(vimp_proto::Msg::Ack { upto, mask }) = self.rx.take_ack() {
                let mut buf = Vec::with_capacity(12);
                if (Ack { upto, mask }).encode(&mut buf).is_ok() {
                    out.push(buf);
                }
            }
        }
        out
    }

    pub fn on_datagram(&mut self, datagram: &[u8], now: u64) -> bool {
        let Ok(frame) = Frame::parse(datagram) else { return false };
        match frame.kind {
            Kind::Pong => {
                let Ok(pong) = Pong::decode_frame(frame) else { return false };
                self.clock.on_pong(pong.client_ms, pong.server_ms, now);
                self.last_pong = Some(now);
                true
            }
            Kind::Snapshot => {
                let Ok(view) = SnapshotView::parse_frame(frame) else { return false };
                if self
                    .last_snapshot_tick
                    .is_some_and(|last| view.tick().wrapping_sub(last) as i32 <= 0)
                {
                    return false;
                }
                self.last_snapshot_tick = Some(view.tick());
                for entry in view.iter() {
                    self.remotes.insert(entry.net, entry);
                    self.snapshot_entries.push(entry);
                }
                self.snapshots_received += 1;
                true
            }
            Kind::Bye => {
                if Bye::decode_frame(frame).is_err() {
                    return false;
                }
                self.closed = true;
                true
            }
            Kind::Refuse => {
                let Ok(refuse) = Refuse::decode_frame(frame) else { return false };
                self.closed = true;
                self.refused = Some(refuse.reason.to_string());
                true
            }
            Kind::Ack => {
                let Ok(ack) = Ack::decode_frame(frame) else { return false };
                if !self.gameplay() {
                    return false;
                }
                self.tx.on_ack_at(ack.upto, ack.mask, now);
                true
            }
            Kind::Reliable => {
                let Ok(rel) = Reliable::decode_frame(frame) else { return false };
                if !self.gameplay() {
                    return false;
                }
                self.tx.on_ack_at(rel.ack_upto, rel.ack_mask, now);
                for (seq, item) in rel.items {
                    for ready in self.rx.on_rel(seq, item.to_legacy()) {
                        self.items.push(ready);
                    }
                }
                true
            }
            Kind::VoiceFrom => {
                let Ok(frame) = VoiceFrom::decode_frame(frame) else { return false };
                if !self.gameplay() {
                    return false;
                }
                self.voice_frames.push(frame);
                true
            }
            Kind::VoiceAck => {
                let Ok(ack) = VoiceAck::decode_frame(frame) else { return false };
                if !self.gameplay() {
                    return false;
                }
                self.voice_acks.push(ack);
                true
            }
            Kind::GlobalBlips => {
                let Ok(blips) = GlobalBlips::decode_frame(frame) else { return false };
                if !self.gameplay() {
                    return false;
                }
                self.global_blips.push(blips);
                true
            }
            _ => false,
        }
    }

    pub fn queue_item(&mut self, item: ProtoItem) -> Result<(), WireError> {
        if self.closed || !self.gameplay() {
            return Err(WireError::UnexpectedKind);
        }
        self.tx.push(item);
        Ok(())
    }

    pub fn send_blob(&mut self, kind: u8, body: &[u8]) -> Result<(), WireError> {
        if self.closed || !self.gameplay() {
            return Err(WireError::UnexpectedKind);
        }
        for item in blob::split(kind, body) {
            self.tx.push(item);
        }
        Ok(())
    }

    pub fn queue_voice_state(&mut self, channel: i32, listens: Vec<i32>) -> Result<(), WireError> {
        if self.closed || !self.gameplay() {
            return Err(WireError::UnexpectedKind);
        }
        let mut buf = Vec::new();
        VoiceState { channel, listens }.encode(&mut buf)?;
        self.out.push(buf);
        Ok(())
    }

    pub fn queue_voice(&mut self, voice: &Voice) -> Result<(), WireError> {
        if self.closed || !self.gameplay() {
            return Err(WireError::UnexpectedKind);
        }
        let mut buf = Vec::new();
        voice.encode(&mut buf)?;
        self.out.push(buf);
        Ok(())
    }

    pub fn queue_move(&mut self, net: u16, pose: &Pose, now: u64) -> Result<(), SendError> {
        if self.closed {
            return Err(SendError::NotConnected);
        }
        let time = self.clock.server_now(now).ok_or(SendError::NotConnected)?;
        let seq = self.move_seq.wrapping_add(1);
        let message = Move { net, seq, time, pose: from_legacy_pose(pose) };
        let mut buf = Vec::with_capacity(39);
        message.encode(&mut buf).map_err(|_| SendError::InvalidPose)?;
        self.move_seq = seq;
        self.out.push(buf);
        Ok(())
    }

    pub fn queue_ack(&mut self, ack: Ack) -> Result<(), WireError> {
        if self.closed {
            return Err(WireError::UnexpectedKind);
        }
        let mut buf = Vec::with_capacity(12);
        ack.encode(&mut buf)?;
        self.out.push(buf);
        Ok(())
    }

    pub fn queue_bye(&mut self) -> Option<Vec<u8>> {
        if self.closed {
            return None;
        }
        let mut buf = Vec::with_capacity(4);
        if Bye.encode(&mut buf).is_err() {
            return None;
        }
        self.closed = true;
        Some(buf)
    }
}

enum State {
    Probing,
    V3(Box<V3Client>),
    Legacy(Box<LegacyClient>),
    Refused { reason: String, detail: Option<String> },
}

pub struct ClientCore {
    pub config: ClientConfig,
    session: u64,
    state: State,
    last_probe: Option<u64>,
    closed: bool,
}

fn legacy_client(config: &ClientConfig) -> LegacyClient {
    let mut legacy = LegacyClient::new(&config.name);
    legacy.session = config.session;
    if !config.key.is_empty() {
        legacy.key = Some(config.key.clone());
    }
    if !config.discord_pass.is_empty() {
        legacy.discord_pass = Some(config.discord_pass.clone());
    }
    legacy
}

impl ClientCore {
    pub fn new(config: ClientConfig) -> Self {
        let session = if config.session == 0 { fresh_session(&config.name) } else { config.session };
        let mut config = config;
        config.session = session;
        ClientCore { config, session, state: State::Probing, last_probe: None, closed: false }
    }

    pub fn is_closed(&self) -> bool {
        self.closed || matches!(&self.state, State::V3(v3) if v3.closed)
    }

    pub fn session(&self) -> u64 {
        self.session
    }

    pub fn phase(&self) -> Phase {
        match &self.state {
            State::Probing => Phase::Probing,
            State::V3(_) => Phase::V3,
            State::Legacy(_) => Phase::Legacy,
            State::Refused { .. } => Phase::Refused,
        }
    }

    pub fn is_probing(&self) -> bool {
        self.phase() == Phase::Probing
    }

    pub fn is_v3(&self) -> bool {
        self.phase() == Phase::V3
    }

    pub fn is_legacy(&self) -> bool {
        self.phase() == Phase::Legacy
    }

    pub fn is_refused(&self) -> bool {
        self.phase() == Phase::Refused
    }

    pub fn player_id(&self) -> Option<u16> {
        match &self.state {
            State::V3(v3) => Some(v3.player_id()),
            State::Legacy(legacy) => legacy.id,
            _ => None,
        }
    }

    pub fn refusal(&self) -> Option<(&str, Option<&str>)> {
        match &self.state {
            State::Refused { reason, detail } => Some((reason.as_str(), detail.as_deref())),
            State::Legacy(legacy) if legacy.id.is_none() => legacy.refused.as_deref().map(|r| (r, None)),
            _ => None,
        }
    }

    pub fn v3(&self) -> Option<&V3Client> {
        match &self.state {
            State::V3(v3) => Some(v3.as_ref()),
            _ => None,
        }
    }

    pub fn v3_mut(&mut self) -> Option<&mut V3Client> {
        match &mut self.state {
            State::V3(v3) => Some(v3.as_mut()),
            _ => None,
        }
    }

    pub fn legacy(&self) -> Option<&LegacyClient> {
        match &self.state {
            State::Legacy(legacy) => Some(legacy.as_ref()),
            _ => None,
        }
    }

    pub fn reliable_pending(&self) -> usize {
        match &self.state {
            State::V3(v3) => v3.reliable_pending(),
            State::Legacy(legacy) => legacy.reliable_pending(),
            State::Probing | State::Refused { .. } => 0,
        }
    }

    pub fn clock_have(&self) -> bool {
        self.clock_offset_option().is_some()
    }

    pub fn clock_offset(&self) -> i64 {
        self.clock_offset_option().unwrap_or(0)
    }

    fn clock_offset_option(&self) -> Option<i64> {
        match &self.state {
            State::V3(v3) => v3.clock.offset,
            State::Legacy(legacy) => legacy.clock.offset,
            State::Probing | State::Refused { .. } => None,
        }
    }

    pub fn legacy_mut(&mut self) -> Option<&mut LegacyClient> {
        match &mut self.state {
            State::Legacy(legacy) => Some(legacy.as_mut()),
            _ => None,
        }
    }

    pub fn take_v3_snapshot_entries(&mut self) -> Vec<SnapshotEntry> {
        match &mut self.state {
            State::V3(v3) => v3.take_snapshot_entries(),
            _ => Vec::new(),
        }
    }

    pub fn take_v3_items(&mut self) -> Vec<ProtoItem> {
        match &mut self.state {
            State::V3(v3) => v3.take_items(),
            _ => Vec::new(),
        }
    }

    pub fn take_v3_voice_frames(&mut self) -> Vec<VoiceFrom> {
        match &mut self.state {
            State::V3(v3) => v3.take_voice_frames(),
            _ => Vec::new(),
        }
    }

    pub fn take_v3_voice_acks(&mut self) -> Vec<VoiceAck> {
        match &mut self.state {
            State::V3(v3) => v3.take_voice_acks(),
            _ => Vec::new(),
        }
    }

    pub fn take_voice_frames(&mut self) -> Vec<(u16, u16, f32, Vec<u8>)> {
        match &mut self.state {
            State::V3(v3) => v3
                .take_voice_frames()
                .into_iter()
                .map(|frame| (frame.from, frame.seq, frame.range, frame.data))
                .collect(),
            State::Legacy(legacy) => legacy.take_voice_frames(),
            State::Probing | State::Refused { .. } => Vec::new(),
        }
    }

    pub fn take_voice_acks(&mut self) -> Vec<(u16, u16, u8)> {
        match &mut self.state {
            State::V3(v3) => v3
                .take_voice_acks()
                .into_iter()
                .map(|ack| (ack.seq, ack.heard_by, ack.flags))
                .collect(),
            State::Legacy(legacy) => legacy.take_voice_acks(),
            State::Probing | State::Refused { .. } => Vec::new(),
        }
    }

    pub fn queue_voice_state(&mut self, channel: i32, listens: Vec<i32>) -> Result<(), SendError> {
        if self.is_closed() {
            return Err(SendError::NotConnected);
        }
        match &mut self.state {
            State::V3(v3) => {
                if v3.features() & FEATURE_GAMEPLAY_V3 == 0 {
                    return Err(SendError::Unsupported);
                }
                v3.queue_voice_state(channel, listens).map_err(|_| SendError::Unsupported)
            }
            State::Legacy(legacy) => {
                if legacy.id.is_none() {
                    return Err(SendError::NotConnected);
                }
                if legacy.queue_voice_state(channel, listens) {
                    Ok(())
                } else {
                    Err(SendError::NotConnected)
                }
            }
            State::Probing | State::Refused { .. } => Err(SendError::NotConnected),
        }
    }

    pub fn queue_voice(
        &mut self,
        seq: u16,
        flags: u8,
        range: f32,
        channels: Vec<i32>,
        players: Vec<u16>,
        data: Vec<u8>,
    ) -> Result<(), SendError> {
        if self.is_closed() {
            return Err(SendError::NotConnected);
        }
        match &mut self.state {
            State::V3(v3) => {
                if v3.features() & FEATURE_GAMEPLAY_V3 == 0 {
                    return Err(SendError::Unsupported);
                }
                v3.queue_voice(&Voice { seq, flags, range, channels, players, data })
                    .map_err(|_| SendError::Unsupported)
            }
            State::Legacy(legacy) => {
                if legacy.id.is_none() {
                    return Err(SendError::NotConnected);
                }
                if legacy.queue_voice(seq, flags, range, channels, players, data) {
                    Ok(())
                } else {
                    Err(SendError::NotConnected)
                }
            }
            State::Probing | State::Refused { .. } => Err(SendError::NotConnected),
        }
    }

    pub fn take_v3_global_blips(&mut self) -> Vec<GlobalBlips> {
        match &mut self.state {
            State::V3(v3) => v3.take_global_blips(),
            _ => Vec::new(),
        }
    }

    fn probe_datagram(&self) -> Vec<u8> {
        client_probe(
            &self.config.name,
            &self.config.key,
            &self.config.password,
            self.session,
            &self.config.client_version,
            &self.config.server_key,
            &self.config.discord_pass,
            self.config.features,
        )
    }

    pub fn tick(&mut self, now: u64) -> Vec<Vec<u8>> {
        if self.closed {
            return Vec::new();
        }
        if matches!(self.state, State::Probing) {
            if self.last_probe.is_none_or(|last| now.saturating_sub(last) >= PROBE_INTERVAL_MS) {
                self.last_probe = Some(now);
                return vec![self.probe_datagram()];
            }
            return Vec::new();
        }
        match &mut self.state {
            State::V3(v3) => v3.tick(now),
            State::Legacy(legacy) => legacy.tick(now),
            State::Probing | State::Refused { .. } => Vec::new(),
        }
    }

    pub fn on_datagram(&mut self, datagram: &[u8], now: u64) -> bool {
        if self.is_closed() {
            return false;
        }
        if matches!(self.state, State::Probing) {
            match client_handle_reply(datagram, self.session, self.config.features) {
                Reply::Ignore => {
                    if datagram.len() >= 3 && datagram[..2] == vimp_proto::MAGIC {
                        if let Some((session, _)) = vimp_proto::Msg::read_connecting(datagram) {
                            if session == self.session {
                                let mut legacy = legacy_client(&self.config);
                                legacy.on_datagram(datagram, now);
                                self.state = State::Legacy(Box::new(legacy));
                                return true;
                            }
                        }
                    }
                    false
                }
                Reply::Refused { reason, detail } => {
                    self.state = State::Refused { reason, detail };
                    true
                }
                Reply::V3(ack) => {
                    let v3 = V3Client::from_ack(ack, now);
                    self.state = State::V3(Box::new(v3));
                    true
                }
                Reply::Legacy { .. } => {
                    let mut legacy = legacy_client(&self.config);
                    legacy.on_datagram(datagram, now);
                    let welcomed = legacy.id.is_some();
                    if welcomed {
                        self.state = State::Legacy(Box::new(legacy));
                    } else if let Some(reason) = legacy.refused.take() {
                        self.state = State::Refused { reason, detail: None };
                    } else {
                        return false;
                    }
                    true
                }
            }
        } else {
            match &mut self.state {
                State::V3(v3) => v3.on_datagram(datagram, now),
                State::Legacy(legacy) => {
                    if datagram.len() < 2 || datagram[..2] == vimp_wire::MAGIC {
                        return false;
                    }
                    if datagram[..2] != vimp_proto::MAGIC {
                        return false;
                    }
                    if !legacy.accepts(datagram) {
                        return false;
                    }
                    legacy.on_datagram(datagram, now);
                    true
                }
                State::Probing | State::Refused { .. } => false,
            }
        }
    }

    pub fn queue_move(&mut self, net: u16, pose: &Pose, now: u64) -> Result<(), SendError> {
        if self.is_closed() {
            return Err(SendError::NotConnected);
        }
        match &mut self.state {
            State::V3(v3) => v3.queue_move(net, pose, now),
            State::Legacy(legacy) => {
                if legacy.id.is_none() || legacy.server_now(now).is_none() {
                    return Err(SendError::NotConnected);
                }
                legacy.send_move(net, *pose, now);
                Ok(())
            }
            State::Probing | State::Refused { .. } => Err(SendError::NotConnected),
        }
    }

    pub fn bye(&mut self) -> Vec<u8> {
        if self.closed {
            return Vec::new();
        }
        match &mut self.state {
            State::V3(v3) => {
                let out = v3.queue_bye().unwrap_or_default();
                if !out.is_empty() {
                    self.closed = true;
                }
                out
            }
            State::Legacy(legacy) => {
                let out = legacy.bye();
                if !out.is_empty() {
                    self.closed = true;
                }
                out
            }
            State::Probing | State::Refused { .. } => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vimp_proto::Msg;
    use vimp_wire::encode_accept;
    use vimp_wire::handshake::{server_inspect_hello, HelloKind};
    use vimp_wire::legacy::WireKind;
    use vimp_wire::{encode_snapshot, FEATURE_SNAPSHOT_V3};

    fn config(session: u64) -> ClientConfig {
        let mut cfg = ClientConfig::new("Ana");
        cfg.session = session;
        cfg.key = "install0123456789".into();
        cfg.password = "pw".into();
        cfg.server_key = "serverkey0123456789".into();
        cfg.features = KNOWN_FEATURES;
        cfg
    }

    fn with_v3(session: u64, server_features: u32, now: u64) -> ClientCore {
        let mut client = ClientCore::new(config(session));
        let probe = client.tick(0);
        assert_eq!(probe.len(), 1);
        let hello = server_inspect_hello(&probe[0], server_features).unwrap();
        assert!(matches!(hello.kind, HelloKind::V3(_)));
        let mut reply = Vec::new();
        encode_accept(9, 30, 5_000, session, hello.kind, &mut reply).unwrap();
        assert!(client.on_datagram(&reply, now));
        assert!(client.is_v3());
        client
    }

    fn sample_pose(x: f32) -> Pose {
        Pose { pos: [x, 2.0, 3.0], heading: 0.5, vel: [1.0, 0.0, 0.0], flags: 1, rot: [0.1, -0.1], spin: None }
    }

    #[test]
    fn probe_retransmits_on_schedule_with_full_hello_fields() {
        let mut client = ClientCore::new(config(4242));
        assert_eq!(client.phase(), Phase::Probing);
        let first = client.tick(100);
        assert_eq!(first.len(), 1);
        assert_eq!(vimp_wire::legacy::WireKind::classify(&first[0]), Some(vimp_wire::legacy::WireKind::Legacy));
        assert_eq!(Msg::hello_version(&first[0]), Some(vimp_proto::VERSION));
        assert_eq!(Msg::hello_password(&first[0]).as_deref(), Some("pw"));
        assert_eq!(Msg::hello_session(&first[0]), Some(4242));
        assert_eq!(Msg::hello_server_key(&first[0]).as_deref(), Some("serverkey0123456789"));
        assert_eq!(Msg::hello_key(&first[0]).as_deref(), Some("install0123456789"));
        assert!(client.tick(1099).is_empty());
        let second = client.tick(1100);
        assert_eq!(second.len(), 1);
        assert_eq!(second[0], first[0]);
        assert!(!client.on_datagram(b"V3\x04\0\x01", 1150));
        assert!(client.is_probing());
    }

    #[test]
    fn v3_acceptance_selects_v3_with_masked_features_and_clock() {
        let mut client = with_v3(77, FEATURE_SNAPSHOT_V3 | 0x40, 1000);
        let v3 = client.v3().unwrap();
        assert_eq!(v3.player_id(), 9);
        assert_eq!(client.player_id(), Some(9));
        assert_eq!(v3.tick_hz(), 30);
        assert_eq!(v3.features(), FEATURE_SNAPSHOT_V3);
        assert_eq!(v3.clock.offset, Some(4000));
        assert_eq!(v3.clock.server_now(1000), Some(5000));
        let pings = client.tick(1000);
        assert_eq!(pings.len(), 1);
        let frame = Frame::parse(&pings[0]).unwrap();
        assert_eq!(frame.kind, Kind::Ping);
        let ping = Ping::decode_frame(frame).unwrap();
        assert_eq!(ping.client_ms, 1000);
        let mut pong = Vec::new();
        Pong { client_ms: 1000, server_ms: 5050 }.encode(&mut pong).unwrap();
        assert!(client.on_datagram(&pong, 1100));
        let v3 = client.v3().unwrap();
        assert_eq!(v3.clock.rtt_ms, Some(100));
        assert_eq!(v3.clock.offset, Some(4000));
        assert_eq!(v3.clock.server_now(1100), Some(5100));
    }

    #[test]
    fn v3_zero_shared_features_still_negotiates_v3() {
        let mut client = ClientCore::new(config(88));
        let probe = client.tick(0);
        let hello = server_inspect_hello(&probe[0], 0).unwrap();
        assert_eq!(hello.kind, HelloKind::V3(0));
        let mut reply = Vec::new();
        encode_accept(4, 20, 10, 88, hello.kind, &mut reply).unwrap();
        assert!(client.on_datagram(&reply, 0));
        assert!(client.is_v3());
        assert_eq!(client.v3().unwrap().features(), 0);
    }

    #[test]
    fn v3_snapshots_update_remotes_and_ignore_stale_ticks() {
        let mut client = with_v3(5, KNOWN_FEATURES, 0);
        let entries = vec![
            SnapshotEntry { net: 2, time: 100, pose: from_legacy_pose(&sample_pose(1.0)) },
            SnapshotEntry { net: 3, time: 101, pose: from_legacy_pose(&sample_pose(2.0)) },
        ];
        let mut newer = Vec::new();
        encode_snapshot(10, 0, &entries, &mut newer).unwrap();
        assert!(client.on_datagram(&newer, 50));
        let v3 = client.v3().unwrap();
        assert_eq!(v3.snapshots_received, 1);
        assert_eq!(v3.last_snapshot_tick, Some(10));
        assert_eq!(v3.remotes.len(), 2);
        assert_eq!(v3.remotes[&2].pose.pos[0], 1.0);
        assert_eq!(v3.remotes[&3].time, 101);
        let drained = client.take_v3_snapshot_entries();
        assert_eq!(drained.len(), 2);
        assert_eq!(drained[0].net, 2);
        assert_eq!(drained[1].net, 3);
        assert!(client.take_v3_snapshot_entries().is_empty());

        let older_entries = vec![SnapshotEntry { net: 2, time: 90, pose: from_legacy_pose(&sample_pose(99.0)) }];
        let mut older = Vec::new();
        encode_snapshot(9, 0, &older_entries, &mut older).unwrap();
        assert!(!client.on_datagram(&older, 60));
        assert_eq!(client.v3().unwrap().remotes[&2].pose.pos[0], 1.0);
        assert_eq!(client.v3().unwrap().snapshots_received, 1);
        assert!(client.take_v3_snapshot_entries().is_empty());

        let mut duplicate = Vec::new();
        encode_snapshot(10, 0, &older_entries, &mut duplicate).unwrap();
        assert!(!client.on_datagram(&duplicate, 70));
        assert_eq!(client.v3().unwrap().last_snapshot_tick, Some(10));
        assert!(client.take_v3_snapshot_entries().is_empty());
    }

    #[test]
    fn v3_moves_use_server_clock_and_increasing_sequence() {
        let mut client = with_v3(6, KNOWN_FEATURES, 1000);
        client.queue_move(9, &sample_pose(4.0), 1250).unwrap();
        client.queue_move(9, &sample_pose(5.0), 1300).unwrap();
        assert_eq!(client.v3().unwrap().last_move_seq(), 2);
        let datagrams = client.tick(1300);
        let moves: Vec<_> = datagrams
            .iter()
            .map(|d| Frame::parse(d).unwrap())
            .filter(|f| f.kind == Kind::Move)
            .map(|f| Move::decode_frame(f).unwrap())
            .collect();
        assert_eq!(moves.len(), 2);
        assert_eq!(moves[0].seq, 1);
        assert_eq!(moves[1].seq, 2);
        assert_eq!(moves[0].time, 5250);
        assert_eq!(moves[1].time, 5300);
        assert_eq!(moves[1].pose.pos[0], 5.0);
        let mut bad = sample_pose(1.0);
        bad.pos[0] = f32::NAN;
        assert_eq!(client.queue_move(9, &bad, 1400), Err(SendError::InvalidPose));
        assert_eq!(client.v3().unwrap().last_move_seq(), 2);
    }

    #[test]
    fn v3_ack_refuse_and_bye_flow() {
        let mut client = with_v3(10, KNOWN_FEATURES, 0);
        assert!(client.v3_mut().unwrap().queue_ack(Ack { upto: 5, mask: 0}).is_ok());
        let queued = client.tick(0);
        assert!(queued.iter().any(|d| {
            let Ok(frame) = Frame::parse(d) else { return false };
            frame.kind == Kind::Ack && Ack::decode_frame(frame).unwrap() == Ack { upto: 5, mask: 0 }
        }));
        let bye = client.bye();
        assert_eq!(Frame::parse(&bye).unwrap().kind, Kind::Bye);
        assert!(client.v3().unwrap().closed);
        assert!(client.bye().is_empty());
        assert!(client.tick(100).is_empty());
        assert_eq!(client.queue_move(9, &sample_pose(1.0), 100), Err(SendError::NotConnected));

        let mut other = with_v3(11, KNOWN_FEATURES, 0);
        let mut refuse = Vec::new();
        Refuse { reason: "server full" }.encode(&mut refuse).unwrap();
        assert!(other.on_datagram(&refuse, 10));
        assert_eq!(other.v3().unwrap().refused.as_deref(), Some("server full"));
        assert!(other.v3().unwrap().closed);
    }

    #[test]
    fn legacy_welcome_falls_back_and_keeps_session() {
        let mut client = ClientCore::new(config(555));
        client.tick(0);
        assert_eq!(client.tick(500).len(), 0);
        let welcome = Msg::welcome_with_session(5, 20, 9000, 555);
        assert!(client.on_datagram(&welcome, 10));
        assert!(client.is_legacy());
        assert_eq!(client.player_id(), Some(5));
        let legacy = client.legacy().unwrap();
        assert_eq!(legacy.session, 555);
        assert_eq!(legacy.key.as_deref(), Some("install0123456789"));
        assert_eq!(legacy.clock.offset, Some(8990));
        assert_eq!(legacy.server_now(10), Some(9000));
        let out = client.tick(20);
        assert!(!out.is_empty());
        for datagram in &out {
            assert_eq!(vimp_wire::legacy::WireKind::classify(datagram), Some(vimp_wire::legacy::WireKind::Legacy));
        }
        assert_eq!(client.queue_move(5, &sample_pose(1.0), 30), Ok(()));
        let out = client.tick(30);
        assert!(out.iter().any(|d| matches!(Msg::decode(d), Some(Msg::Move { net: 5, .. }))));
        let mut v3_ping = Vec::new();
        Ping { client_ms: 1 }.encode(&mut v3_ping).unwrap();
        assert!(!client.on_datagram(&v3_ping, 40));
    }

    #[test]
    fn stale_welcome_is_ignored_until_matching_session_arrives() {
        let mut client = ClientCore::new(config(777));
        client.tick(0);
        let stale = Msg::welcome_with_session(1, 20, 500, 999);
        assert!(!client.on_datagram(&stale, 5));
        assert!(client.is_probing());
        let fresh = Msg::welcome_with_session(2, 20, 600, 777);
        assert!(client.on_datagram(&fresh, 10));
        assert!(client.is_legacy());
        assert_eq!(client.player_id(), Some(2));
    }

    #[test]
    fn legacy_refusal_keeps_full_text_and_stops() {
        let mut client = ClientCore::new(config(123));
        client.tick(0);
        let refuse = Msg::refuse_with_text("Update VI:MP", "This server runs a newer VI:MP.");
        assert!(client.on_datagram(&refuse, 5));
        assert!(client.is_refused());
        assert_eq!(client.refusal(), Some(("Update VI:MP", Some("This server runs a newer VI:MP."))));
        assert!(client.tick(1000).is_empty());
        assert_eq!(client.queue_move(1, &sample_pose(1.0), 1000), Err(SendError::NotConnected));
        assert!(client.bye().is_empty());
    }

    #[test]
    fn legacy_server_can_refuse_old_version_and_client_stays_refused() {
        let mut client = ClientCore::new(config(124));
        client.tick(0);
        let refuse = Msg::Refuse { reason: "wrong password".into() }.encode();
        assert!(client.on_datagram(&refuse, 5));
        assert_eq!(client.refusal(), Some(("wrong password", None)));
        assert!(!client.on_datagram(&refuse, 6));
    }

    #[test]
    fn fresh_sessions_are_nonzero_and_distinct() {
        let a = fresh_session("Ana");
        let b = fresh_session("Ana");
        assert_ne!(a, 0);
        assert_ne!(b, 0);
        assert_ne!(a, b);
    }

    #[test]
    fn wire_and_legacy_pose_conversion_roundtrips_fields() {
        let legacy = sample_pose(12.0);
        let wire = from_legacy_pose(&legacy);
        assert!((wire.heading - legacy.heading.to_radians()).abs() < 1e-6);
        assert_eq!(wire.rot, legacy.rot);
        assert_eq!(wire.flags, legacy.flags);
        let back = to_legacy_pose(&wire);
        assert_eq!(back.pos, legacy.pos);
        assert_eq!(back.vel, legacy.vel);
        assert!((back.heading - legacy.heading).abs() < 1e-5);
        assert_eq!(back.rot, legacy.rot);
        assert_eq!(back.flags, legacy.flags);
        assert_eq!(back.spin, None);
    }

    fn reliables(datagrams: &[Vec<u8>]) -> Vec<Reliable> {
        datagrams
            .iter()
            .filter_map(|d| {
                let frame = Frame::parse(d).ok()?;
                (frame.kind == Kind::Reliable).then(|| Reliable::decode_frame(frame).unwrap())
            })
            .collect()
    }

    fn acks(datagrams: &[Vec<u8>]) -> Vec<Ack> {
        datagrams
            .iter()
            .filter_map(|d| {
                let frame = Frame::parse(d).ok()?;
                (frame.kind == Kind::Ack).then(|| Ack::decode_frame(frame).unwrap())
            })
            .collect()
    }

    #[test]
    fn v3_reliable_items_send_ack_and_retransmit_until_acked() {
        let mut client = with_v3(20, KNOWN_FEATURES, 0);
        client.v3_mut().unwrap().send_blob(blob::KIND_CHAT, b"hello").unwrap();
        let out = client.tick(100);
        let rel = reliables(&out);
        assert_eq!(rel.len(), 1);
        assert_eq!((rel[0].ack_upto, rel[0].ack_mask), (0, 0));
        assert_eq!(rel[0].items.len(), 1);
        assert_eq!(rel[0].items[0].0, 1);
        assert_eq!(rel[0].items[0].1, WireItem::Blob { kind: blob::KIND_CHAT, more: false, data: b"hello".to_vec() });
        assert!(out.iter().all(|d| WireKind::classify(d) == Some(WireKind::V3)));

        let quiet = client.tick(150);
        assert!(reliables(&quiet).is_empty());

        let resent = client.tick(500);
        let rel = reliables(&resent);
        assert_eq!(rel.len(), 1);
        assert_eq!(rel[0].items.len(), 1);
        assert_eq!(rel[0].items[0].0, 1);
        assert_eq!(rel[0].items[0].1, WireItem::Blob { kind: blob::KIND_CHAT, more: false, data: b"hello".to_vec() });

        let mut ack = Vec::new();
        Ack { upto: 1, mask: 0 }.encode(&mut ack).unwrap();
        assert!(client.on_datagram(&ack, 510));
        for later in [540, 800, 1200] {
            assert!(reliables(&client.tick(later)).is_empty(), "acked item must not be sent again");
        }
    }

    #[test]
    fn v3_reliable_receive_is_ordered_and_acked() {
        let mut client = with_v3(21, KNOWN_FEATURES, 0);
        let blob = |data: &[u8]| WireItem::Blob { kind: blob::KIND_CHAT, more: false, data: data.to_vec() };
        let mut out_of_order = Vec::new();
        Reliable { ack_upto: 0, ack_mask: 0, items: vec![(3, blob(b"third")), (1, blob(b"first"))] }.encode(&mut out_of_order).unwrap();
        assert!(client.on_datagram(&out_of_order, 10));
        let items = client.take_v3_items();
        assert_eq!(items, vec![ProtoItem::Blob { kind: blob::KIND_CHAT, more: false, data: b"first".to_vec() }]);
        assert!(client.take_v3_items().is_empty());
        let datagrams = client.tick(20);
        assert_eq!(acks(&datagrams), vec![Ack { upto: 1, mask: 1 }]);
        assert!(datagrams.iter().all(|d| WireKind::classify(d) == Some(WireKind::V3)));

        let mut middle = Vec::new();
        Reliable { ack_upto: 0, ack_mask: 0, items: vec![(2, blob(b"second"))] }.encode(&mut middle).unwrap();
        assert!(client.on_datagram(&middle, 30));
        let items = client.take_v3_items();
        assert_eq!(
            items,
            vec![
                ProtoItem::Blob { kind: blob::KIND_CHAT, more: false, data: b"second".to_vec() },
                ProtoItem::Blob { kind: blob::KIND_CHAT, more: false, data: b"third".to_vec() },
            ]
        );
        let datagrams = client.tick(40);
        assert_eq!(acks(&datagrams), vec![Ack { upto: 3, mask: 0 }]);

        let mut duplicate = Vec::new();
        Reliable { ack_upto: 0, ack_mask: 0, items: vec![(2, blob(b"again"))] }.encode(&mut duplicate).unwrap();
        assert!(client.on_datagram(&duplicate, 50));
        assert!(client.take_v3_items().is_empty());
        assert_eq!(acks(&client.tick(60)), vec![Ack { upto: 3, mask: 0 }]);
    }

    #[test]
    fn v3_gameplay_channels_are_gated_by_feature_bit() {
        let mut client = with_v3(22, FEATURE_SNAPSHOT_V3, 0);
        assert_eq!(client.v3().unwrap().features() & FEATURE_GAMEPLAY_V3, 0);
        assert_eq!(client.v3_mut().unwrap().queue_item(ProtoItem::Gone { net: 1 }), Err(WireError::UnexpectedKind));
        assert_eq!(client.v3_mut().unwrap().send_blob(blob::KIND_CHAT, b"x"), Err(WireError::UnexpectedKind));
        assert_eq!(client.v3_mut().unwrap().queue_voice_state(1, Vec::new()), Err(WireError::UnexpectedKind));
        assert_eq!(
            client.v3_mut().unwrap().queue_voice(&Voice { seq: 1, flags: 0, range: 1.0, channels: Vec::new(), players: Vec::new(), data: vec![1] }),
            Err(WireError::UnexpectedKind)
        );
        let mut rel = Vec::new();
        Reliable { ack_upto: 1, ack_mask: 0, items: vec![(1, WireItem::Gone { net: 2 })] }.encode(&mut rel).unwrap();
        assert!(!client.on_datagram(&rel, 10));
        assert!(client.take_v3_items().is_empty());
        let mut from = Vec::new();
        VoiceFrom { from: 2, seq: 1, range: 5.0, data: vec![1, 2] }.encode(&mut from).unwrap();
        assert!(!client.on_datagram(&from, 11));
        assert!(client.take_v3_voice_frames().is_empty());
        let mut blips = Vec::new();
        GlobalBlips { seq: 1, part: 0, parts: 1, players: vec![(2, [1.0, 2.0, 3.0])] }.encode(&mut blips).unwrap();
        assert!(!client.on_datagram(&blips, 12));
        assert!(client.take_v3_global_blips().is_empty());
        let out = client.tick(1000);
        assert!(out.iter().all(|d| Frame::parse(d).unwrap().kind == Kind::Ping));
    }

    #[test]
    fn legacy_client_queues_and_receives_voice_frames() {
        let mut client = ClientCore::new(config(888));
        client.tick(0);
        let welcome = Msg::welcome_with_session(4, 20, 5000, 888);
        assert!(client.on_datagram(&welcome, 5));
        assert!(client.is_legacy());
        assert_eq!(client.queue_voice_state(5, vec![7, 8]), Ok(()));
        assert_eq!(client.queue_voice(9, 1, 20.0, vec![5], vec![2], vec![0xFC; 32]), Ok(()));
        let out = client.tick(10);
        assert!(out.iter().all(|d| WireKind::classify(d) == Some(WireKind::Legacy)));
        assert!(out.iter().any(|d| matches!(Msg::decode(d), Some(Msg::VoiceState { channel: 5, .. }))));
        assert!(out.iter().any(|d| matches!(Msg::decode(d), Some(Msg::Voice { seq: 9, flags: 1, .. }))));
        let from = Msg::VoiceFrom { from: 2, seq: 3, range: 12.0, data: vec![1, 2, 3] }.encode();
        let ack = Msg::VoiceAck { seq: 9, heard_by: 2, flags: 1 }.encode();
        assert!(client.on_datagram(&from, 20));
        assert!(client.on_datagram(&ack, 21));
        assert_eq!(client.take_voice_frames(), vec![(2, 3, 12.0, vec![1, 2, 3])]);
        assert_eq!(client.take_voice_acks(), vec![(9, 2, 1)]);
        assert!(client.take_voice_frames().is_empty());
        assert!(client.take_voice_acks().is_empty());
    }

    #[test]
    fn voice_and_global_blips_roundtrip_on_the_client() {
        let mut client = with_v3(23, KNOWN_FEATURES, 0);
        client.v3_mut().unwrap().queue_voice_state(5, vec![7, 8]).unwrap();
        let voice = Voice { seq: 9, flags: 1, range: 25.0, channels: vec![5], players: vec![2], data: vec![0xFC; 32] };
        client.v3_mut().unwrap().queue_voice(&voice).unwrap();
        let out = client.tick(100);
        assert!(out.iter().all(|d| WireKind::classify(d) == Some(WireKind::V3)));
        let frames: Vec<_> = out.iter().map(|d| Frame::parse(d).unwrap()).collect();
        let state = frames.iter().find(|f| f.kind == Kind::VoiceState).expect("voice state frame");
        assert_eq!(VoiceState::decode_frame(*state).unwrap(), VoiceState { channel: 5, listens: vec![7, 8] });
        let v = frames.iter().find(|f| f.kind == Kind::Voice).expect("voice frame");
        assert_eq!(Voice::decode_frame(*v).unwrap(), voice);

        let mut from = Vec::new();
        VoiceFrom { from: 4, seq: 9, range: 25.0, data: vec![1, 2, 3] }.encode(&mut from).unwrap();
        assert!(client.on_datagram(&from, 110));
        let mut ack = Vec::new();
        VoiceAck { seq: 9, heard_by: 1, flags: 1 }.encode(&mut ack).unwrap();
        assert!(client.on_datagram(&ack, 111));
        let mut blips = Vec::new();
        GlobalBlips { seq: 12, part: 0, parts: 1, players: vec![(4, [1.5, 2.5, 3.5])] }.encode(&mut blips).unwrap();
        assert!(client.on_datagram(&blips, 112));

        assert_eq!(client.take_v3_voice_frames(), vec![VoiceFrom { from: 4, seq: 9, range: 25.0, data: vec![1, 2, 3] }]);
        assert_eq!(client.take_v3_voice_acks(), vec![VoiceAck { seq: 9, heard_by: 1, flags: 1 }]);
        assert_eq!(
            client.take_v3_global_blips(),
            vec![GlobalBlips { seq: 12, part: 0, parts: 1, players: vec![(4, [1.5, 2.5, 3.5])] }]
        );
    }

    #[test]
    fn reliable_pending_reports_queued_items_per_protocol() {
        let mut probing = ClientCore::new(config(1));
        assert_eq!(probing.reliable_pending(), 0);
        probing.tick(0);
        assert_eq!(probing.reliable_pending(), 0);

        let mut v3 = with_v3(2, KNOWN_FEATURES, 0);
        assert_eq!(v3.reliable_pending(), 0);
        v3.v3_mut().unwrap().send_blob(vimp_proto::blob::KIND_HELLO_SCRIPTS, &[]);
        assert_eq!(v3.reliable_pending(), 1);
        v3.v3_mut().unwrap().send_blob(vimp_proto::blob::KIND_EVENT, &[5u8; 4096]);
        assert!(v3.reliable_pending() > 1);

        let mut legacy = ClientCore::new(config(3));
        legacy.tick(0);
        let welcome = Msg::welcome_with_session(4, 20, 5000, 3);
        assert!(legacy.on_datagram(&welcome, 5));
        assert_eq!(legacy.reliable_pending(), 0);
        legacy.legacy_mut().unwrap().send_blob(vimp_proto::blob::KIND_HELLO_SCRIPTS, &[]);
        assert_eq!(legacy.reliable_pending(), 1);
    }

    #[test]
    fn clock_accessors_follow_v3_and_legacy_offsets() {
        let mut probing = ClientCore::new(config(4));
        assert!(!probing.clock_have());
        assert_eq!(probing.clock_offset(), 0);

        let mut v3 = with_v3(5, KNOWN_FEATURES, 0);
        assert!(v3.clock_have());
        assert_eq!(v3.clock_offset(), 5_000);

        let mut legacy = ClientCore::new(config(6));
        legacy.tick(0);
        let welcome = Msg::welcome_with_session(4, 20, 5000, 6);
        assert!(legacy.on_datagram(&welcome, 5));
        assert!(legacy.clock_have());
        assert_eq!(legacy.clock_offset(), 5_000 - 5);
    }
}
