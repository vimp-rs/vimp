use std::collections::BTreeMap;

use vimp_net::{ClientConfig, ClientCore, Phase, SendError};
use vimp_proto::{blob, Item, Pose};
use vimp_wire::FEATURE_GAMEPLAY_V3;

use crate::chatcmd::{self, ServerChat};
use crate::netlost::{LostBox, Out as NetLostOut, Watch};
use crate::resmon::ResmonState;
use crate::roster;
use crate::serverui::{self, Off};
use crate::world::{RemotePose, RemoteWorld};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    V3,
    Legacy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionState {
    Probing,
    Connected(Protocol),
    Refused { reason: String, detail: Option<String> },
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeEvent {
    Connected { protocol: Protocol, player_id: u16 },
    Refused { reason: String, detail: Option<String> },
    Closed,
    RemotesExpired(Vec<u16>),
    Chat { from: u16, name: String, line: String },
    RosterUpdated { players: usize, first: bool },
    RosterUnreadable { bytes: usize },
    ServerUiChanged { off: Off },
    ResmonAnswer { status: u8 },
    ResmonUnreadable { bytes: usize },
    Devtools { allowed: bool },
    NetLostShown { after_s: u64, countdown_s: u64 },
    NetLostBack,
    NetLostDropped { silent_s: u64 },
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct JoinProgress {
    pub busy: bool,
    pub bytes: u64,
    pub file_count: usize,
    pub resource_count: usize,
    pub started_count: usize,
    pub current: String,
    pub log: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    pub client: ClientConfig,
    pub move_rate_hz: u16,
    pub interpolation_delay_ms: u32,
    pub remote_timeout_ms: u64,
    pub conn_lost_after_ms: u64,
    pub conn_lost_countdown_ms: u64,
}

impl RuntimeConfig {
    pub fn new(name: impl Into<String>) -> Self {
        RuntimeConfig {
            client: ClientConfig::new(name),
            move_rate_hz: 20,
            interpolation_delay_ms: 100,
            remote_timeout_ms: 5000,
            conn_lost_after_ms: 3000,
            conn_lost_countdown_ms: 15000,
        }
    }
}

pub struct ClientRuntime {
    pub config: RuntimeConfig,
    net: ClientCore,
    world: RemoteWorld,
    blob_asm: blob::Asm,
    roster: BTreeMap<u16, String>,
    roster_on: bool,
    convars: BTreeMap<String, String>,
    server_ui: Off,
    server_chat: ServerChat,
    resmon: ResmonState,
    last_move_at: Option<u64>,
    last_state: ConnectionState,
    last_player: Option<u16>,
    last_heard: u64,
    ever_joined: bool,
    lost: Watch,
    lost_at: u64,
    events: Vec<RuntimeEvent>,
    moves_sent: u64,
}

fn state_of(net: &ClientCore) -> ConnectionState {
    if let Some(v3) = net.v3() {
        if let Some(reason) = &v3.refused {
            return ConnectionState::Refused { reason: reason.clone(), detail: None };
        }
        if v3.closed || net.is_closed() {
            return ConnectionState::Closed;
        }
        return ConnectionState::Connected(Protocol::V3);
    }
    match net.phase() {
        Phase::Probing => ConnectionState::Probing,
        Phase::V3 => ConnectionState::Connected(Protocol::V3),
        Phase::Legacy => match net.legacy() {
            Some(legacy) if legacy.refused.is_some() => {
                ConnectionState::Refused { reason: legacy.refused.clone().unwrap_or_default(), detail: None }
            }
            Some(legacy) if legacy.id.is_some() && !net.is_closed() => ConnectionState::Connected(Protocol::Legacy),
            Some(_) if net.is_closed() => ConnectionState::Closed,
            _ => ConnectionState::Probing,
        },
        Phase::Refused => match net.refusal() {
            Some((reason, detail)) => {
                ConnectionState::Refused { reason: reason.to_string(), detail: detail.map(str::to_string) }
            }
            None => ConnectionState::Refused { reason: String::new(), detail: None },
        },
    }
}

impl ClientRuntime {
    pub fn new(config: RuntimeConfig) -> Self {
        let net = ClientCore::new(config.client.clone());
        let world = RemoteWorld::new(config.remote_timeout_ms);
        let last_state = state_of(&net);
        ClientRuntime {
            config,
            net,
            world,
            blob_asm: blob::Asm::default(),
            roster: BTreeMap::new(),
            roster_on: false,
            convars: BTreeMap::new(),
            server_ui: Off::default(),
            server_chat: ServerChat::default(),
            resmon: ResmonState::default(),
            last_move_at: None,
            last_state,
            last_player: None,
            last_heard: 0,
            ever_joined: false,
            lost: Watch::default(),
            lost_at: 0,
            events: Vec::new(),
            moves_sent: 0,
        }
    }

    pub fn net(&self) -> &ClientCore {
        &self.net
    }

    pub fn net_mut(&mut self) -> &mut ClientCore {
        &mut self.net
    }

    pub fn world(&self) -> &RemoteWorld {
        &self.world
    }

    pub fn session(&self) -> u64 {
        self.net.session()
    }

    pub fn player_id(&self) -> Option<u16> {
        if self.net.is_closed() {
            None
        } else {
            self.net.player_id()
        }
    }

    pub fn protocol(&self) -> Option<Protocol> {
        if self.net.is_closed() {
            return None;
        }
        if self.net.is_v3() {
            Some(Protocol::V3)
        } else if self.net.is_legacy() && self.net.player_id().is_some() {
            Some(Protocol::Legacy)
        } else {
            None
        }
    }

    pub fn connection_state(&self) -> ConnectionState {
        state_of(&self.net)
    }

    pub fn refusal(&self) -> Option<(&str, Option<&str>)> {
        self.net.refusal()
    }

    pub fn connecting(&self) -> Option<&str> {
        let legacy = self.net.legacy()?;
        if legacy.id.is_some() {
            return None;
        }
        legacy.connecting.as_deref()
    }

    pub fn last_pong(&self) -> Option<u64> {
        if let Some(v3) = self.net.v3() {
            v3.last_pong
        } else if let Some(legacy) = self.net.legacy() {
            legacy.last_pong
        } else {
            None
        }
    }

    pub fn last_heard(&self) -> u64 {
        self.last_heard
    }

    pub fn ever_joined(&self) -> bool {
        self.ever_joined
    }

    pub fn connection_lost(&self) -> &Watch {
        &self.lost
    }

    pub fn lost_box(&self, now: u64) -> Option<LostBox> {
        self.lost.box_state(now, self.config.conn_lost_countdown_ms, self.lost_at)
    }

    pub fn ping_ms(&self) -> Option<u64> {
        if let Some(v3) = self.net.v3() {
            v3.clock.rtt_ms
        } else if let Some(legacy) = self.net.legacy() {
            legacy.clock.rtt_ms
        } else {
            None
        }
    }

    pub fn server_now(&self, now: u64) -> Option<u32> {
        if let Some(v3) = self.net.v3() {
            v3.clock.server_now(now)
        } else if let Some(legacy) = self.net.legacy() {
            legacy.clock.server_now(now)
        } else {
            None
        }
    }

    pub fn moves_sent(&self) -> u64 {
        self.moves_sent
    }

    pub fn roster(&self) -> &BTreeMap<u16, String> {
        &self.roster
    }

    pub fn roster_on(&self) -> bool {
        self.roster_on
    }

    pub fn convars(&self) -> &BTreeMap<String, String> {
        &self.convars
    }

    pub fn convar(&self, name: &str) -> &str {
        self.convars.get(name).map(String::as_str).unwrap_or("")
    }

    pub fn server_ui(&self) -> &Off {
        &self.server_ui
    }

    pub fn server_chat(&self) -> &ServerChat {
        &self.server_chat
    }

    pub fn set_server_chat(&mut self, chat: ServerChat) {
        self.server_chat = chat;
    }

    pub fn set_server_chat_json(&mut self, json: &str) {
        self.server_chat = chatcmd::server_chat(json);
    }

    pub fn resmon(&self) -> &ResmonState {
        &self.resmon
    }

    pub fn resmon_mut(&mut self) -> &mut ResmonState {
        &mut self.resmon
    }

    pub fn send_blob(&mut self, kind: u8, body: &[u8]) -> Result<(), SendError> {
        if self.net.is_closed() {
            return Err(SendError::NotConnected);
        }
        if let Some(v3) = self.net.v3_mut() {
            if v3.closed {
                return Err(SendError::NotConnected);
            }
            if v3.features() & FEATURE_GAMEPLAY_V3 == 0 {
                return Err(SendError::Unsupported);
            }
            return v3.send_blob(kind, body).map_err(|_| SendError::Unsupported);
        }
        if let Some(legacy) = self.net.legacy_mut() {
            if legacy.id.is_none() {
                return Err(SendError::NotConnected);
            }
            legacy.send_blob(kind, body);
            return Ok(());
        }
        Err(SendError::NotConnected)
    }

    pub fn send_chat(&mut self, line: &str) -> Result<(), SendError> {
        self.send_blob(blob::KIND_CHAT, line.as_bytes())
    }

    pub fn take_events(&mut self) -> Vec<RuntimeEvent> {
        std::mem::take(&mut self.events)
    }

    fn on_connected(&mut self) {
        self.blob_asm = blob::Asm::default();
        self.roster.clear();
        self.roster_on = false;
        self.convars.clear();
        self.server_ui = Off::default();
        self.resmon.reset_server();
        let _ = self.send_blob(blob::KIND_HELLO_SCRIPTS, &[]);
        let _ = self.send_blob(blob::KIND_HELLO_CHAT, &[]);
        let _ = self.send_blob(blob::KIND_HELLO_PLAYERS, &[]);
    }

    fn sync_state(&mut self) {
        let state = state_of(&self.net);
        let player = if self.net.is_closed() { None } else { self.net.player_id() };
        if state == self.last_state && player == self.last_player {
            return;
        }
        let changed_state = state != self.last_state;
        let connected = matches!(state, ConnectionState::Connected(_));
        let was_connected = matches!(self.last_state, ConnectionState::Connected(_));
        let player_changed = player != self.last_player;
        if changed_state {
            match &state {
                ConnectionState::Connected(protocol) => {
                    self.ever_joined = true;
                    self.events.push(RuntimeEvent::Connected {
                        protocol: *protocol,
                        player_id: player.unwrap_or(0),
                    });
                }
                ConnectionState::Refused { reason, detail } => {
                    self.ever_joined = false;
                    self.events.push(RuntimeEvent::Refused { reason: reason.clone(), detail: detail.clone() });
                }
                ConnectionState::Closed => {
                    self.ever_joined = false;
                    self.events.push(RuntimeEvent::Closed);
                }
                ConnectionState::Probing => {
                    self.ever_joined = false;
                }
            }
        } else if connected {
            if let ConnectionState::Connected(protocol) = state {
                self.events.push(RuntimeEvent::Connected { protocol, player_id: player.unwrap_or(0) });
            }
        }
        self.last_state = state;
        self.last_player = player;
        if connected && (!was_connected || changed_state || player_changed) {
            self.on_connected();
        }
    }

    fn clear_session(&mut self) {
        self.world.clear();
        self.blob_asm = blob::Asm::default();
        self.roster.clear();
        self.roster_on = false;
        self.convars.clear();
        let had_ui = self.server_ui != Off::default();
        self.server_ui = Off::default();
        self.resmon.reset_server();
        self.resmon.mine.clear();
        if had_ui {
            self.events.push(RuntimeEvent::ServerUiChanged { off: Off::default() });
        }
    }

    fn step_netlost(&mut self, now: u64, out: &mut Vec<Vec<u8>>) {
        if self.net.is_closed() {
            return;
        }
        let after = self.config.conn_lost_after_ms;
        let count = self.config.conn_lost_countdown_ms;
        let was_lost = self.lost.lost_since != 0;
        match self.lost.step(now, self.last_heard, self.ever_joined, after, count) {
            NetLostOut::Nothing => {}
            NetLostOut::Show => {
                if !was_lost {
                    self.events.push(RuntimeEvent::NetLostShown { after_s: after / 1000, countdown_s: count / 1000 });
                }
            }
            NetLostOut::Back => {
                self.events.push(RuntimeEvent::NetLostBack);
            }
            NetLostOut::Disconnect => {
                let silent_s = if self.last_heard == 0 || now < self.last_heard {
                    0
                } else {
                    (now - self.last_heard) / 1000
                };
                let bye = self.net.bye();
                if !bye.is_empty() {
                    out.push(bye);
                }
                self.lost_at = now;
                self.ever_joined = false;
                self.clear_session();
                self.events.push(RuntimeEvent::NetLostDropped { silent_s });
                self.sync_state();
            }
        }
    }

    fn handle_blob(&mut self, kind: u8, body: &[u8], now: u64) {
        match kind {
            blob::KIND_CHAT => {
                if let Some((from, name, line)) = blob::read_chat(body) {
                    self.events.push(RuntimeEvent::Chat { from, name, line });
                }
            }
            blob::KIND_PLAYERS => {
                let mut parsed = BTreeMap::new();
                if roster::parse(body, &mut parsed) {
                    let first = !self.roster_on;
                    self.roster = parsed;
                    self.roster_on = true;
                    self.events.push(RuntimeEvent::RosterUpdated { players: self.roster.len(), first });
                } else {
                    self.events.push(RuntimeEvent::RosterUnreadable { bytes: body.len() });
                }
            }
            blob::KIND_CONVAR => {
                if let Some((name, value)) = blob::read_convar(body) {
                    self.convars.insert(name, value);
                    let off = {
                        let convars = &self.convars;
                        serverui::read(|name| convars.get(name).cloned().unwrap_or_default())
                    };
                    if off != self.server_ui {
                        self.server_ui = off;
                        self.events.push(RuntimeEvent::ServerUiChanged { off });
                    }
                }
            }
            blob::KIND_RESMON => {
                if self.resmon.on_answer(body, now) {
                    let status = self.resmon.srv_status.unwrap_or(0);
                    self.events.push(RuntimeEvent::ResmonAnswer { status });
                } else {
                    self.events.push(RuntimeEvent::ResmonUnreadable { bytes: body.len() });
                }
            }
            blob::KIND_DEVTOOLS => {
                let allowed = body.first() == Some(&1);
                self.events.push(RuntimeEvent::Devtools { allowed });
            }
            _ => {}
        }
    }

    fn drain_v3_blobs(&mut self, now: u64) {
        let items = self.net.take_v3_items();
        for item in items {
            if let Item::Blob { kind, more, data } = item {
                if let Some((kind, body)) = self.blob_asm.push(kind, more, &data) {
                    self.handle_blob(kind, &body, now);
                }
            }
        }
    }

    fn drain_legacy_blobs(&mut self, now: u64) {
        let blobs = self.net.legacy_mut().map(|legacy| std::mem::take(&mut legacy.blobs)).unwrap_or_default();
        for (kind, body) in blobs {
            self.handle_blob(kind, &body, now);
        }
    }

    pub fn tick(&mut self, now: u64, local_pose: Option<&Pose>) -> Vec<Vec<u8>> {
        if !self.net.is_closed() {
            if let (Some(id), Some(pose)) = (self.net.player_id(), local_pose) {
                let interval = (1000 / u64::from(self.config.move_rate_hz.max(1))).max(1);
                let due = self.last_move_at.is_none_or(|last| now.saturating_sub(last) >= interval);
                if due && self.net.queue_move(id, pose, now).is_ok() {
                    self.last_move_at = Some(now);
                    self.moves_sent += 1;
                }
            }
            if self.net.player_id().is_some() && self.resmon.step(now) {
                let _ = self.send_blob(blob::KIND_RESMON_ASK, &[]);
            }
        }
        let mut out = self.net.tick(now);
        self.sync_state();
        self.step_netlost(now, &mut out);
        out
    }

    pub fn on_datagram(&mut self, datagram: &[u8], now: u64) -> bool {
        if !self.net.on_datagram(datagram, now) {
            return false;
        }
        self.last_heard = now;
        if self.net.is_v3() {
            for entry in self.net.take_v3_snapshot_entries() {
                self.world.apply_entry(entry, now);
            }
        }
        self.sync_state();
        if self.net.is_v3() {
            self.drain_v3_blobs(now);
        } else if self.net.is_legacy() {
            self.drain_legacy_blobs(now);
        }
        true
    }

    pub fn remote_poses(&mut self, now: u64) -> Vec<RemotePose> {
        let expired = self.world.remove_expired(now);
        if !expired.is_empty() {
            self.events.push(RuntimeEvent::RemotesExpired(expired));
        }
        let Some(server_now) = self.server_now(now) else { return Vec::new() };
        let render_time = server_now.wrapping_sub(self.config.interpolation_delay_ms);
        if self.net.is_v3() {
            self.world.playback(render_time)
        } else if let Some(legacy) = self.net.legacy() {
            legacy
                .remotes
                .iter()
                .filter_map(|(&net, remote)| {
                    remote.timeline.at(render_time).map(|pose| RemotePose { net, pose })
                })
                .collect()
        } else {
            Vec::new()
        }
    }

    pub fn bye(&mut self) -> Vec<u8> {
        let out = self.net.bye();
        self.sync_state();
        out
    }
}
