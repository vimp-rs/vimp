use std::collections::{BTreeMap, BTreeSet};

use vimp_net::{ClientConfig, ClientCore, Phase, SendError};
use vimp_proto::{blob, Item, Pose};
use vimp_wire::FEATURE_GAMEPLAY_V3;

use crate::chatcmd::{self, ServerChat};
use crate::netlost::{LostBox, Out as NetLostOut, Watch};
use crate::resmon::ResmonState;
use crate::resources::Resources;
use crate::roster;
use crate::scripts::ScriptHost;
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
    pub tag_height: f32,
    pub pause_hide_hud: bool,
    pub pause_keep_running: bool,
    pub pause_world_runs: bool,
    pub pause_block: bool,
    pub list_key_vk: i32,
    pub voice: bool,
    pub voice_key_vk: i32,
    pub voice_mode: crate::voice::Mode,
    pub voice_volume: f32,
    pub mic_gain: f32,
    pub voice_vad: f32,
    pub voice_input_device: String,
    pub voice_output_device: String,
    pub voice_test_tone: bool,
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
            tag_height: 1.0,
            pause_hide_hud: true,
            pause_keep_running: true,
            pause_world_runs: true,
            pause_block: true,
            list_key_vk: 0x72,
            voice: true,
            voice_key_vk: 0x4E,
            voice_mode: crate::voice::Mode::Ptt,
            voice_volume: 1.0,
            mic_gain: 1.0,
            voice_vad: 0.02,
            voice_input_device: String::new(),
            voice_output_device: String::new(),
            voice_test_tone: false,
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
    resources: Resources,
    scripts: Option<ScriptHost>,
    shown: crate::jitter::ClockSlew,
    last_move_at: Option<u64>,
    last_state: ConnectionState,
    last_player: Option<u16>,
    last_heard: u64,
    ever_joined: bool,
    lost: Watch,
    lost_at: u64,
    events: Vec<RuntimeEvent>,
    moves_sent: u64,
    sent_health: Option<i32>,
    max_health: i32,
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
            resources: Resources::new(),
            scripts: None,
            shown: crate::jitter::ClockSlew::default(),
            last_move_at: None,
            last_state,
            last_player: None,
            last_heard: 0,
            ever_joined: false,
            lost: Watch::default(),
            lost_at: 0,
            events: Vec::new(),
            moves_sent: 0,
            sent_health: None,
            max_health: 100,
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

    pub fn clock_have(&self) -> bool {
        self.net.clock_have()
    }

    pub fn clock_offset(&self) -> i64 {
        self.net.clock_offset()
    }

    pub fn shown_have(&self) -> bool {
        self.shown.have
    }

    pub fn shown_offset(&self) -> f64 {
        self.shown.offset
    }

    pub fn moves_sent(&self) -> u64 {
        self.moves_sent
    }

    pub fn sent_health(&self) -> Option<i32> {
        self.sent_health
    }

    pub fn max_health(&self) -> i32 {
        self.world
            .players()
            .filter(|p| p.kind == vimp_proto::ENTITY_PLAYER && p.have_health)
            .map(|p| i32::from(p.health))
            .fold(self.max_health, i32::max)
    }

    pub fn set_sent_health(&mut self, packed: Option<i32>) {
        if let Some(value) = packed {
            let low = (value & 0xFFFF) as u16 as i16;
            self.max_health = self.max_health.max(i32::from(low));
        }
        self.sent_health = packed;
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

    pub fn resources(&self) -> &Resources {
        &self.resources
    }

    pub fn attach_scripts(&mut self, host: ScriptHost) {
        self.scripts = Some(host);
    }

    pub fn scripts(&self) -> Option<&ScriptHost> {
        self.scripts.as_ref()
    }

    pub fn join_busy(&self, now: u64) -> bool {
        match &self.scripts {
            Some(scripts) => scripts.join_busy(),
            None => self.resources.join_busy(now),
        }
    }

    pub fn join_progress(&self, now: u64) -> JoinProgress {
        match &self.scripts {
            Some(scripts) => scripts.join_progress(),
            None => self.resources.join_progress(now),
        }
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

    pub fn send_node(
        &mut self,
        net: u16,
        node: u8,
        version: u16,
        data: &[u8],
    ) -> Result<(), SendError> {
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
            return v3
                .queue_item(Item::Node {
                    net,
                    node,
                    version,
                    data: data.to_vec(),
                })
                .map_err(|_| SendError::Unsupported);
        }
        Err(SendError::NotConnected)
    }

    pub fn send_claim(&mut self, local: u16, entity_kind: u8) -> Result<(), SendError> {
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
            return v3
                .queue_item(Item::Claim {
                    local,
                    kind: entity_kind,
                })
                .map_err(|_| SendError::Unsupported);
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
        self.resources.reset();
        if let Some(scripts) = &self.scripts {
            scripts.reset();
        }
        self.sent_health = None;
        if let Some(legacy) = self.net.legacy_mut() {
            legacy.hello_net(blob::NET_PLAYER_BASELINE);
        }
        let scripts_hello = self.scripts.as_ref().is_none_or(|scripts| scripts.enabled());
        if scripts_hello {
            let _ = self.send_blob(blob::KIND_HELLO_LATENT, &[]);
            let script_hello = self.scripts.as_ref().map(|scripts| {
                let caching = scripts.caching();
                let seal = if caching { scripts.seal_hello() } else { Vec::new() };
                let js = scripts.javascript();
                let cs = scripts.csharp() && scripts.cs_allowed();
                (caching, seal, js, cs)
            });
            if let Some((caching, seal, js, cs)) = script_hello {
                if caching {
                    if !seal.is_empty() {
                        let _ = self.send_blob(blob::KIND_HELLO_SEAL, &seal);
                    }
                    let _ = self.send_blob(blob::KIND_HELLO_CACHE, &[]);
                }
                if js {
                    let _ = self.send_blob(blob::KIND_HELLO_JS, &[]);
                }
                if cs {
                    let _ = self.send_blob(blob::KIND_HELLO_CS, &[]);
                }
            }
            let _ = self.send_blob(blob::KIND_HELLO_SCRIPTS, &[]);
        }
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
        self.sent_health = None;
        self.blob_asm = blob::Asm::default();
        self.roster.clear();
        self.roster_on = false;
        self.convars.clear();
        let had_ui = self.server_ui != Off::default();
        self.server_ui = Off::default();
        self.resmon.reset_server();
        self.resmon.mine.clear();
        self.resources.reset();
        if let Some(scripts) = &self.scripts {
            scripts.reset();
        }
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
                if let Some(scripts) = &self.scripts {
                    scripts.on_blob(kind, body);
                }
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
            blob::KIND_EVENT
            | blob::KIND_FILE
            | blob::KIND_START
            | blob::KIND_STOP
            | blob::KIND_STATE
            | blob::KIND_HELLO_LATENT
            | blob::KIND_LATENT
            | blob::KIND_FILE_REF
            | blob::KIND_FILE_KEY | blob::KIND_HELLO_SEAL | blob::KIND_FILE_KEY_SEALED | blob::KIND_FILE_SEALED => {
                if let Some(scripts) = &self.scripts {
                    scripts.on_blob(kind, body);
                } else {
                    self.resources.on_blob(kind, body, now);
                    let wants = self.resources.take_outbox();
                    for (kind, body) in wants {
                        let _ = self.send_blob(kind, &body);
                    }
                }
            }
            _ => {}
        }
    }

    fn drain_v3_items(&mut self, now: u64) {
        let items = self.net.take_v3_items();
        let my_id = self.player_id();
        for item in items {
            match item {
                Item::Blob { kind, more, data } => {
                    if let Some((kind, body)) = self.blob_asm.push(kind, more, &data) {
                        self.handle_blob(kind, &body, now);
                    }
                }
                Item::Entity { net, owner, kind, local } => {
                    if Some(net) == my_id || (local != 0 && Some(owner) == my_id) {
                        continue;
                    }
                    self.world.set_entity(net, owner, kind, now);
                }
                Item::PlayerBaseline { net, t, pose } => {
                    if Some(net) == my_id {
                        continue;
                    }
                    let gameplay = self
                        .net
                        .v3()
                        .is_some_and(|v3| v3.features() & FEATURE_GAMEPLAY_V3 != 0);
                    if !gameplay {
                        continue;
                    }
                    self.world.apply_baseline(net, t, pose, now);
                }
                Item::Gone { net } => {
                    self.world.forget(net);
                }
                Item::Node { net, node, version, data } => {
                    self.world.apply_node(net, node, version, &data, now);
                }
                Item::Event { net, event, data, .. } => {
                    self.world.apply_event(net, event, &data, now);
                }
                Item::Claim { .. } => {}
            }
        }
    }

    fn sync_legacy_remotes(&mut self, now: u64) {
        struct LegacyRemote {
            net: u16,
            owner: u16,
            kind: u8,
            samples: Vec<(u32, Pose)>,
            nodes: Vec<(u8, u16, Vec<u8>)>,
        }
        let Some(legacy) = self.net.legacy() else { return };
        let remotes: Vec<LegacyRemote> = legacy
            .remotes
            .iter()
            .map(|(&net, remote)| {
                let mut samples = Vec::with_capacity(remote.timeline.len());
                for i in 0..remote.timeline.len() {
                    if let Some((t, pose)) = remote.timeline.nth(i) {
                        samples.push((t, pose));
                    }
                }
                let nodes = remote
                    .nodes
                    .iter()
                    .map(|(&node, (version, data))| (node, *version, data.clone()))
                    .collect();
                LegacyRemote { net, owner: remote.owner, kind: remote.kind, samples, nodes }
            })
            .collect();
        let present: BTreeSet<u16> = remotes.iter().map(|r| r.net).collect();
        let gone: Vec<u16> = self.world.nets().filter(|net| !present.contains(net)).collect();
        for net in gone {
            self.world.forget(net);
        }
        for remote in remotes {
            self.world.set_entity(remote.net, remote.owner, remote.kind, now);
            for (t, pose) in remote.samples {
                self.world.apply_legacy_pose(remote.net, t, pose, now);
            }
            for (node, version, data) in remote.nodes {
                self.world.apply_node(remote.net, node, version, &data, now);
            }
        }
    }

    fn drain_legacy_events(&mut self, now: u64) {
        let events = self
            .net
            .legacy_mut()
            .map(|legacy| std::mem::take(&mut legacy.events))
            .unwrap_or_default();
        for (net, _t, event, data) in events {
            self.world.apply_event(net, event, &data, now);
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
        if self.clock_have() {
            self.shown.step(self.clock_offset(), now);
        }
        if let Some(scripts) = &self.scripts {
            scripts.tick();
        }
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
            self.drain_v3_items(now);
        } else if self.net.is_legacy() {
            self.sync_legacy_remotes(now);
            self.drain_legacy_events(now);
            self.drain_legacy_blobs(now);
        }
        true
    }

    pub fn remote_poses(&mut self, now: u64) -> Vec<RemotePose> {
        let expired = self.world.remove_expired(now);
        if !expired.is_empty() {
            if let Some(legacy) = self.net.legacy_mut() {
                for net in &expired {
                    legacy.remotes.remove(net);
                }
            }
            self.events.push(RuntimeEvent::RemotesExpired(expired));
        }
        let Some(server_now) = self.server_now(now) else { return Vec::new() };
        let render_time = server_now.wrapping_sub(self.config.interpolation_delay_ms);
        self.world.playback(render_time)
    }

    pub fn bye(&mut self) -> Vec<u8> {
        let out = self.net.bye();
        self.sync_state();
        out
    }
}

#[cfg(test)]
mod script_host_tests {
    use super::*;
    use crate::scripts::env::{NullEnv, ScriptEnv};
    use std::sync::Arc;

    #[test]
    fn attached_script_host_handles_resource_blobs_and_resets() {
        let mut rt = ClientRuntime::new(RuntimeConfig::new("Tester"));
        let env: Arc<dyn ScriptEnv> = Arc::new(NullEnv);
        let host = ScriptHost::new(env, "C:\\vimp-test", true);
        rt.attach_scripts(host);
        assert!(rt.scripts().is_some());
        rt.handle_blob(
            blob::KIND_FILE,
            &blob::file("demo", "client.lua", b"TriggerServerEvent('ready', 1)"),
            10,
        );
        rt.handle_blob(
            blob::KIND_START,
            &blob::start("demo", &["client.lua".to_string()]),
            12,
        );
        let progress = rt.join_progress(20);
        assert_eq!(progress.resource_count, 1);
        assert_eq!(progress.started_count, 1);
        assert_eq!(progress.file_count, 1);
        rt.handle_blob(blob::KIND_STOP, &blob::stop("demo"), 20);
        assert_eq!(rt.join_progress(25).started_count, 1);
        rt.clear_session();
        let cleared = rt.join_progress(40);
        assert_eq!(cleared.resource_count, 0);
        assert_eq!(cleared.started_count, 0);
    }

    #[test]
    fn send_node_requires_v3_and_queues_a_node_item() {
        let mut rt = ClientRuntime::new(RuntimeConfig::new("Tester"));
        assert!(matches!(
            rt.send_node(7, 17, 1, &[1, 2, 3]),
            Err(SendError::NotConnected)
        ));
        let probe = rt.tick(0, None);
        assert_eq!(probe.len(), 1);
        let hello = vimp_wire::server_inspect_hello(&probe[0], vimp_wire::KNOWN_FEATURES).unwrap();
        let mut reply = Vec::new();
        vimp_wire::encode_accept(9, 30, 5_000, rt.session(), hello.kind, &mut reply).unwrap();
        assert!(rt.on_datagram(&reply, 10));
        assert!(rt.net().is_v3());
        let before = rt.net().reliable_pending();
        assert!(rt.send_node(7, 17, 1, &[1, 2, 3]).is_ok());
        assert_eq!(rt.net().reliable_pending(), before + 1);
    }

    #[test]
    fn send_claim_requires_v3_and_queues_a_claim_item() {
        let mut rt = ClientRuntime::new(RuntimeConfig::new("Tester"));
        assert!(matches!(
            rt.send_claim(3, 2),
            Err(SendError::NotConnected)
        ));
        let probe = rt.tick(0, None);
        assert_eq!(probe.len(), 1);
        let hello = vimp_wire::server_inspect_hello(&probe[0], vimp_wire::KNOWN_FEATURES).unwrap();
        let mut reply = Vec::new();
        vimp_wire::encode_accept(9, 30, 5_000, rt.session(), hello.kind, &mut reply).unwrap();
        assert!(rt.on_datagram(&reply, 10));
        assert!(rt.net().is_v3());
        let before = rt.net().reliable_pending();
        assert!(rt.send_claim(3, 2).is_ok());
        assert_eq!(rt.net().reliable_pending(), before + 1);
    }

    #[test]
    fn shown_clock_steps_only_after_clock_sync_and_exposes_pending() {
        let mut rt = ClientRuntime::new(RuntimeConfig::new("Tester"));
        let session = rt.session();
        assert!(!rt.clock_have());
        rt.tick(0, None);
        rt.tick(1, None);
        assert!(!rt.shown_have());
        let welcome = vimp_proto::Msg::welcome_with_session(4, 20, 5000, session);
        assert!(rt.on_datagram(&welcome, 5));
        assert!(rt.clock_have());
        assert_eq!(rt.clock_offset(), 4995);
        assert!(!rt.shown_have());
        rt.tick(6, None);
        assert!(rt.shown_have());
        assert_eq!(rt.shown_offset(), 4995.0);
        let before = rt.net().reliable_pending();
        assert!(rt.send_blob(blob::KIND_HELLO_SCRIPTS, &[]).is_ok());
        assert_eq!(rt.net().reliable_pending(), before + 1);
    }
}
