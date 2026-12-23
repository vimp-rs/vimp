use vimp_net::{ClientConfig, ClientCore, Phase};
use vimp_proto::Pose;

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
}

#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    pub client: ClientConfig,
    pub move_rate_hz: u16,
    pub interpolation_delay_ms: u32,
    pub remote_timeout_ms: u64,
}

impl RuntimeConfig {
    pub fn new(name: impl Into<String>) -> Self {
        RuntimeConfig {
            client: ClientConfig::new(name),
            move_rate_hz: 20,
            interpolation_delay_ms: 100,
            remote_timeout_ms: 5000,
        }
    }
}

pub struct ClientRuntime {
    pub config: RuntimeConfig,
    net: ClientCore,
    world: RemoteWorld,
    last_move_at: Option<u64>,
    last_state: ConnectionState,
    events: Vec<RuntimeEvent>,
    moves_sent: u64,
}

fn state_of(net: &ClientCore) -> ConnectionState {
    if let Some(v3) = net.v3() {
        if let Some(reason) = &v3.refused {
            return ConnectionState::Refused { reason: reason.clone(), detail: None };
        }
        if v3.closed {
            return ConnectionState::Closed;
        }
        return ConnectionState::Connected(Protocol::V3);
    }
    match net.phase() {
        Phase::Probing => ConnectionState::Probing,
        Phase::V3 => ConnectionState::Connected(Protocol::V3),
        Phase::Legacy => match net.legacy() {
            Some(legacy) if legacy.id.is_some() => ConnectionState::Connected(Protocol::Legacy),
            Some(legacy) if legacy.refused.is_some() => {
                ConnectionState::Refused { reason: legacy.refused.clone().unwrap_or_default(), detail: None }
            }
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
        ClientRuntime { config, net, world, last_move_at: None, last_state, events: Vec::new(), moves_sent: 0 }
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
        self.net.player_id()
    }

    pub fn protocol(&self) -> Option<Protocol> {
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

    pub fn take_events(&mut self) -> Vec<RuntimeEvent> {
        std::mem::take(&mut self.events)
    }

    fn sync_state(&mut self) {
        let state = state_of(&self.net);
        if state == self.last_state {
            return;
        }
        match &state {
            ConnectionState::Connected(protocol) => {
                self.events.push(RuntimeEvent::Connected {
                    protocol: *protocol,
                    player_id: self.net.player_id().unwrap_or(0),
                });
            }
            ConnectionState::Refused { reason, detail } => {
                self.events.push(RuntimeEvent::Refused { reason: reason.clone(), detail: detail.clone() });
            }
            ConnectionState::Closed => self.events.push(RuntimeEvent::Closed),
            ConnectionState::Probing => {}
        }
        self.last_state = state;
    }

    pub fn tick(&mut self, now: u64, local_pose: Option<&Pose>) -> Vec<Vec<u8>> {
        if let (Some(id), Some(pose)) = (self.net.player_id(), local_pose) {
            let interval = (1000 / u64::from(self.config.move_rate_hz.max(1))).max(1);
            let due = self.last_move_at.is_none_or(|last| now.saturating_sub(last) >= interval);
            if due && self.net.queue_move(id, pose, now).is_ok() {
                self.last_move_at = Some(now);
                self.moves_sent += 1;
            }
        }
        let out = self.net.tick(now);
        self.sync_state();
        out
    }

    pub fn on_datagram(&mut self, datagram: &[u8], now: u64) -> bool {
        if !self.net.on_datagram(datagram, now) {
            return false;
        }
        if self.net.is_v3() {
            for entry in self.net.take_v3_snapshot_entries() {
                self.world.apply_entry(entry, now);
            }
        }
        self.sync_state();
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
