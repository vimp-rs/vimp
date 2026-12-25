use crate::voice;
use std::collections::BTreeMap;
use vimp_proto::Msg;

pub const SET_FACIAL_MOOD: u64 = 0x59791CA11BEAE9E6;
pub const CLEAR_FACIAL_MOOD: u64 = 0xCFD4D778F92C407C;
pub const MOOD_TALKING: i32 = 0x686AB158;
pub const MOOD_NORMAL: i32 = 0xD4C40235u32 as i32;
pub const LIPS_PRIORITY: i32 = 2;

#[derive(Clone, Debug)]
pub struct FlowConfig {
    pub voice: bool,
    pub voice_key: i32,
    pub voice_mode: voice::Mode,
    pub voice_volume: f32,
    pub mic_gain: f32,
    pub vad_level: f32,
    pub voice_test_tone: bool,
    pub voice_in: String,
    pub voice_out: String,
}

impl Default for FlowConfig {
    fn default() -> Self {
        FlowConfig {
            voice: true,
            voice_key: 0x4E,
            voice_mode: voice::Mode::Ptt,
            voice_volume: 1.0,
            mic_gain: 1.0,
            vad_level: 0.02,
            voice_test_tone: false,
            voice_in: String::new(),
            voice_out: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct FlowState {
    pub on: bool,
    pub state_at: u64,
    pub channel_sent: i32,
    pub listens_sent: Vec<i32>,
    pub used_said: bool,
    pub lips_broken: bool,
    pub lips_lines: i32,
    pub last_log: u64,
}

impl Default for FlowState {
    fn default() -> Self {
        FlowState {
            on: false,
            state_at: 0,
            channel_sent: 0,
            listens_sent: Vec::new(),
            used_said: false,
            lips_broken: false,
            lips_lines: 0,
            last_log: 0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct LipCopy {
    pub spawned: bool,
    pub ped: i32,
    pub lips_ped: i32,
    pub lips_talking: bool,
}

pub trait Host {
    fn install_callbacks(&mut self);
    fn my_id(&mut self) -> i32;
    fn scripted_active(&mut self) -> bool;
    fn scripted_muted(&mut self) -> bool;
    fn scripted_has_target(&mut self) -> bool;
    fn scripted_proximity(&mut self) -> f32;
    fn scripted_target_channels(&mut self) -> Vec<i32>;
    fn scripted_target_players(&mut self) -> Vec<u16>;
    fn scripted_channel(&mut self) -> i32;
    fn scripted_listens(&mut self) -> Vec<i32>;
    fn scripted_ptt_until(&mut self) -> u64;
    fn scripted_radio(&mut self, id: u16) -> bool;
    fn scripted_override(&mut self, id: u16) -> Option<f32>;
    fn key_down(&mut self, vk: i32) -> bool;
    fn start_devices(&mut self) -> bool;
    fn stop_devices(&mut self);
    fn transmit_for(&mut self, now: u64, ms: u64);
    fn set_muted(&mut self, value: bool);
    fn set_open_mic(&mut self, value: bool);
    fn set_listen_only(&mut self, value: bool);
    fn set_vad_level(&mut self, value: f32);
    fn set_volume(&mut self, value: f32);
    fn set_mic_gain(&mut self, value: f32);
    fn set_fake_mic(&mut self, value: bool);
    fn set_devices(&mut self, input: &str, output: &str);
    fn set_route(&mut self, route: &voice::Route);
    fn place(&mut self, id: u16, placement: &voice::Placement);
    fn speakers(&mut self) -> Vec<(u16, f32)>;
    fn talking(&mut self, id: u16, now: u64) -> bool;
    fn mic_level(&mut self) -> f32;
    fn frames_sent(&mut self) -> u32;
    fn frames_played(&mut self) -> u32;
    fn frames_lost(&mut self) -> u32;
    fn entity_coords(&mut self, ped: i32) -> [f32; 3];
    fn cam_yaw_rad(&mut self) -> f32;
    fn send_msg(&mut self, bytes: Vec<u8>);
    fn set_lips(&mut self, ped: i32, talking: bool) -> bool;
    fn log(&mut self, line: String);
}

pub fn voice_start<H: Host>(host: &mut H, cfg: &FlowConfig, st: &mut FlowState) {
    if !cfg.voice || st.on {
        return;
    }
    host.install_callbacks();
    host.set_open_mic(cfg.voice_mode == voice::Mode::Open);
    host.set_listen_only(cfg.voice_mode == voice::Mode::Listen);
    host.set_vad_level(cfg.vad_level);
    host.set_volume(cfg.voice_volume);
    host.set_mic_gain(cfg.mic_gain);
    host.set_fake_mic(cfg.voice_test_tone);
    host.set_devices(&cfg.voice_in, &cfg.voice_out);
    st.on = host.start_devices();
    host.log(format!(
        "voice: on for a resource of this server ({}, key 0x{:02X})",
        cfg.voice_mode.name(),
        cfg.voice_key
    ));
}

pub fn voice_stop<H: Host>(host: &mut H, st: &mut FlowState) {
    if !st.on {
        return;
    }
    host.stop_devices();
    st.on = false;
    host.log("voice: off (microphone and speakers closed)".to_string());
}

pub fn voice_follow_resources<H: Host>(
    host: &mut H,
    cfg: &FlowConfig,
    st: &mut FlowState,
) {
    let used = host.my_id() >= 0 && host.scripted_active();
    if used != st.used_said {
        host.log(format!(
            "voice: {}",
            if used {
                "a resource of this server uses voice chat"
            } else {
                "no resource uses voice chat now"
            }
        ));
    }
    st.used_said = used;
    let want = cfg.voice && used;
    if want && !st.on {
        voice_start(host, cfg, st);
    } else if !want && st.on {
        voice_stop(host, st);
    }
}

pub fn voice_frame<H: Host>(
    host: &mut H,
    cfg: &FlowConfig,
    st: &mut FlowState,
    me: i32,
    now: u64,
    focused: bool,
    remotes: &BTreeMap<u16, (bool, [f32; 3])>,
) {
    if !st.on {
        return;
    }
    let key_down = focused && cfg.voice && host.key_down(cfg.voice_key);
    if key_down || (cfg.voice && now < host.scripted_ptt_until()) {
        host.transmit_for(now, if key_down { 120 } else { 60 });
    }
    if cfg.voice_test_tone && cfg.voice && now % 5000 < 3000 {
        host.transmit_for(now, 60);
    }
    let muted = (host.scripted_active() && host.scripted_muted()) || !cfg.voice;
    host.set_muted(muted);
    host.set_open_mic(cfg.voice_mode == voice::Mode::Open);
    host.set_volume(if cfg.voice { cfg.voice_volume } else { 0.0 });
    host.set_mic_gain(cfg.mic_gain);

    let route = if host.scripted_has_target() {
        voice::Route {
            flags: 0,
            range: host.scripted_proximity(),
            channels: host.scripted_target_channels(),
            players: host.scripted_target_players(),
        }
    } else {
        let prox = host.scripted_proximity();
        voice::Route {
            flags: voice::PROXIMITY,
            range: if prox > 0.0 { prox } else { 0.0 },
            channels: Vec::new(),
            players: Vec::new(),
        }
    };
    host.set_route(&route);

    let my = host.my_id();
    if my >= 0 {
        let channel = host.scripted_channel();
        let listens = host.scripted_listens();
        if channel != st.channel_sent
            || listens != st.listens_sent
            || now.wrapping_sub(st.state_at) > 1000
        {
            let n = listens.len().min(voice::MAX_TARGETS);
            let msg = Msg::VoiceState {
                channel,
                listens: listens[..n].to_vec(),
            };
            host.send_msg(msg.encode());
            st.channel_sent = channel;
            st.listens_sent = listens;
            st.state_at = now;
        }
    }

    if now.wrapping_sub(st.last_log) >= 10000 {
        st.last_log = now;
        let mut who = String::new();
        let log_speakers = host.speakers();
        for (id, _range) in &log_speakers {
            who.push(' ');
            who.push_str(&id.to_string());
            if host.talking(*id, now) {
                who.push_str("(talking)");
            }
        }
        let route_word = if host.scripted_active() && host.scripted_has_target() {
            "script route"
        } else {
            "proximity"
        };
        let spoken = if who.is_empty() {
            " none".to_string()
        } else {
            who
        };
        let mic = host.mic_level();
        let sent = host.frames_sent();
        let played = host.frames_played();
        let lost = host.frames_lost();
        host.log(format!(
            "voice: mic {:.4}, sent {}, played {}, made up {}, {}, speakers:{}",
            mic, sent, played, lost, route_word, spoken
        ));
    }

    let mine = host.entity_coords(me);
    let yaw = host.cam_yaw_rad();
    let right = [yaw.cos(), yaw.sin()];
    let speakers = host.speakers();
    for (id, range) in speakers {
        let mut p = voice::Placement::default();
        p.radio = host.scripted_radio(id);
        if let Some(gain) = host.scripted_override(id) {
            p.gain = gain;
        } else if let Some((true, at)) = remotes.get(&id) {
            let d = [at[0] - mine[0], at[1] - mine[1], at[2] - mine[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let rr = if range > 1.0 { range } else { 1.0 };
            p.gain = 0.25f32.max(1.0f32.min(1.0 - 0.6 * dist / rr));
            let h = (d[0] * d[0] + d[1] * d[1]).sqrt();
            if h > 0.5 {
                p.pan = 0.8 * (d[0] * right[0] + d[1] * right[1]) / h;
            }
        }
        host.place(id, &p);
    }
}

pub fn lips_frame<H: Host>(
    host: &mut H,
    st: &mut FlowState,
    voice_on: bool,
    now: u64,
    remotes: &mut BTreeMap<u16, LipCopy>,
) {
    if st.lips_broken {
        return;
    }
    for (id, r) in remotes.iter_mut() {
        if !r.spawned {
            r.lips_talking = false;
            continue;
        }
        if r.ped != r.lips_ped {
            r.lips_ped = r.ped;
            r.lips_talking = false;
        }
        let want = voice_on && host.talking(*id, now);
        if want == r.lips_talking {
            continue;
        }
        if !host.set_lips(r.ped, want) {
            st.lips_broken = true;
            host.log(
                "voice: setting a copy's facial mood faulted: mouths of players who talk stay still from now on"
                    .to_string(),
            );
            return;
        }
        r.lips_talking = want;
        if st.lips_lines < 20 {
            st.lips_lines += 1;
            host.log(format!(
                "voice: player {} {}: their copy's mouth {}{}",
                id,
                if want { "talks" } else { "stopped" },
                if want { "moves" } else { "rests" },
                if st.lips_lines == 20 {
                    " (last mouth line)"
                } else {
                    ""
                }
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        my_id: i32,
        active: bool,
        sc_muted: bool,
        has_target: bool,
        proximity: f32,
        channels: Vec<i32>,
        players: Vec<u16>,
        channel: i32,
        listens: Vec<i32>,
        ptt_until: u64,
        radio: Vec<u16>,
        overrides: BTreeMap<u16, f32>,
        key: bool,
        start_ok: bool,
        speakers: Vec<(u16, f32)>,
        talking: Vec<u16>,
        mic: f32,
        sent: u32,
        played: u32,
        lost: u32,
        coords: [f32; 3],
        yaw: f32,
        lips_ok: bool,
        calls: Vec<String>,
        logs: Vec<String>,
        routes: Vec<voice::Route>,
        placed: Vec<(u16, voice::Placement)>,
        messages: Vec<Vec<u8>>,
        lips: Vec<(i32, bool)>,
    }

    fn mock() -> Mock {
        Mock {
            my_id: 7,
            active: false,
            sc_muted: false,
            has_target: false,
            proximity: 0.0,
            channels: Vec::new(),
            players: Vec::new(),
            channel: 0,
            listens: Vec::new(),
            ptt_until: 0,
            radio: Vec::new(),
            overrides: BTreeMap::new(),
            key: false,
            start_ok: true,
            speakers: Vec::new(),
            talking: Vec::new(),
            mic: 0.0,
            sent: 0,
            played: 0,
            lost: 0,
            coords: [0.0; 3],
            yaw: 0.0,
            lips_ok: true,
            calls: Vec::new(),
            logs: Vec::new(),
            routes: Vec::new(),
            placed: Vec::new(),
            messages: Vec::new(),
            lips: Vec::new(),
        }
    }

    impl Host for Mock {
        fn install_callbacks(&mut self) {
            self.calls.push("callbacks".to_string());
        }
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn scripted_active(&mut self) -> bool {
            self.active
        }
        fn scripted_muted(&mut self) -> bool {
            self.sc_muted
        }
        fn scripted_has_target(&mut self) -> bool {
            self.has_target
        }
        fn scripted_proximity(&mut self) -> f32 {
            self.proximity
        }
        fn scripted_target_channels(&mut self) -> Vec<i32> {
            self.channels.clone()
        }
        fn scripted_target_players(&mut self) -> Vec<u16> {
            self.players.clone()
        }
        fn scripted_channel(&mut self) -> i32 {
            self.channel
        }
        fn scripted_listens(&mut self) -> Vec<i32> {
            self.listens.clone()
        }
        fn scripted_ptt_until(&mut self) -> u64 {
            self.ptt_until
        }
        fn scripted_radio(&mut self, id: u16) -> bool {
            self.radio.contains(&id)
        }
        fn scripted_override(&mut self, id: u16) -> Option<f32> {
            self.overrides.get(&id).copied()
        }
        fn key_down(&mut self, _vk: i32) -> bool {
            self.calls.push(format!("key {}", _vk));
            self.key
        }
        fn start_devices(&mut self) -> bool {
            self.calls.push("start".to_string());
            self.start_ok
        }
        fn stop_devices(&mut self) {
            self.calls.push("stop".to_string());
        }
        fn transmit_for(&mut self, now: u64, ms: u64) {
            self.calls.push(format!("transmit {} {}", now, ms));
        }
        fn set_muted(&mut self, value: bool) {
            self.calls.push(format!("muted {}", value));
        }
        fn set_open_mic(&mut self, value: bool) {
            self.calls.push(format!("open_mic {}", value));
        }
        fn set_listen_only(&mut self, value: bool) {
            self.calls.push(format!("listen_only {}", value));
        }
        fn set_vad_level(&mut self, value: f32) {
            self.calls.push(format!("vad {}", value));
        }
        fn set_volume(&mut self, value: f32) {
            self.calls.push(format!("volume {}", value));
        }
        fn set_mic_gain(&mut self, value: f32) {
            self.calls.push(format!("gain {}", value));
        }
        fn set_fake_mic(&mut self, value: bool) {
            self.calls.push(format!("fake {}", value));
        }
        fn set_devices(&mut self, input: &str, output: &str) {
            self.calls.push(format!("devices {}|{}", input, output));
        }
        fn set_route(&mut self, route: &voice::Route) {
            self.calls.push("route".to_string());
            self.routes.push(route.clone());
        }
        fn place(&mut self, id: u16, placement: &voice::Placement) {
            self.calls.push(format!("place {}", id));
            self.placed.push((id, placement.clone()));
        }
        fn speakers(&mut self) -> Vec<(u16, f32)> {
            self.speakers.clone()
        }
        fn talking(&mut self, id: u16, _now: u64) -> bool {
            self.talking.contains(&id)
        }
        fn mic_level(&mut self) -> f32 {
            self.mic
        }
        fn frames_sent(&mut self) -> u32 {
            self.sent
        }
        fn frames_played(&mut self) -> u32 {
            self.played
        }
        fn frames_lost(&mut self) -> u32 {
            self.lost
        }
        fn entity_coords(&mut self, _ped: i32) -> [f32; 3] {
            self.coords
        }
        fn cam_yaw_rad(&mut self) -> f32 {
            self.yaw
        }
        fn send_msg(&mut self, bytes: Vec<u8>) {
            self.calls.push("send".to_string());
            self.messages.push(bytes);
        }
        fn set_lips(&mut self, ped: i32, talking: bool) -> bool {
            self.calls.push(format!("lips {} {}", ped, talking));
            self.lips.push((ped, talking));
            self.lips_ok
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn voice_start_gates_configures_devices_and_logs() {
        let mut h = mock();
        let cfg = FlowConfig {
            voice_key: 0x4E,
            voice_in: "mic".to_string(),
            voice_out: "spk".to_string(),
            ..FlowConfig::default()
        };
        let mut st = FlowState::default();
        voice_start(&mut h, &cfg, &mut st);
        assert!(st.on);
        assert_eq!(
            h.calls,
            vec![
                "callbacks",
                "open_mic false",
                "listen_only false",
                "vad 0.02",
                "volume 1",
                "gain 1",
                "fake false",
                "devices mic|spk",
                "start"
            ]
        );
        assert_eq!(
            h.logs,
            vec!["voice: on for a resource of this server (ptt, key 0x4E)"]
        );

        h.calls.clear();
        h.logs.clear();
        voice_start(&mut h, &cfg, &mut st);
        assert!(h.calls.is_empty());
        assert!(h.logs.is_empty());

        let mut st2 = FlowState::default();
        let listen = FlowConfig {
            voice_mode: voice::Mode::Listen,
            voice_test_tone: true,
            vad_level: 0.5,
            voice_volume: 0.8,
            mic_gain: 1.2,
            ..FlowConfig::default()
        };
        h.start_ok = false;
        voice_start(&mut h, &listen, &mut st2);
        assert!(!st2.on);
        assert_eq!(
            h.calls,
            vec![
                "callbacks",
                "open_mic false",
                "listen_only true",
                "vad 0.5",
                "volume 0.8",
                "gain 1.2",
                "fake true",
                "devices |",
                "start"
            ]
        );
        assert_eq!(
            h.logs,
            vec!["voice: on for a resource of this server (listen, key 0x4E)"]
        );

        h.calls.clear();
        h.logs.clear();
        let off = FlowConfig {
            voice: false,
            ..FlowConfig::default()
        };
        voice_start(&mut h, &off, &mut st2);
        assert!(h.calls.is_empty());
        assert!(h.logs.is_empty());
    }

    #[test]
    fn voice_stop_only_when_on() {
        let mut h = mock();
        let mut st = FlowState::default();
        voice_stop(&mut h, &mut st);
        assert!(h.calls.is_empty());
        assert!(h.logs.is_empty());

        st.on = true;
        voice_stop(&mut h, &mut st);
        assert!(!st.on);
        assert_eq!(h.calls, vec!["stop"]);
        assert_eq!(
            h.logs,
            vec!["voice: off (microphone and speakers closed)"]
        );
    }

    #[test]
    fn follow_resources_logs_transitions_and_starts_or_stops() {
        let mut h = mock();
        h.my_id = -1;
        h.active = true;
        let cfg = FlowConfig::default();
        let mut st = FlowState::default();
        voice_follow_resources(&mut h, &cfg, &mut st);
        assert!(!st.used_said);
        assert!(!st.on);
        assert!(h.logs.is_empty());

        h.my_id = 3;
        voice_follow_resources(&mut h, &cfg, &mut st);
        assert!(st.used_said);
        assert!(st.on);
        assert_eq!(
            h.logs,
            vec![
                "voice: a resource of this server uses voice chat",
                "voice: on for a resource of this server (ptt, key 0x4E)"
            ]
        );

        h.logs.clear();
        h.calls.clear();
        voice_follow_resources(&mut h, &cfg, &mut st);
        assert!(h.logs.is_empty());
        assert!(h.calls.is_empty());

        h.active = false;
        voice_follow_resources(&mut h, &cfg, &mut st);
        assert!(!st.used_said);
        assert!(!st.on);
        assert_eq!(
            h.logs,
            vec![
                "voice: no resource uses voice chat now",
                "voice: off (microphone and speakers closed)"
            ]
        );

        h.logs.clear();
        h.calls.clear();
        h.active = true;
        let off = FlowConfig {
            voice: false,
            ..FlowConfig::default()
        };
        voice_follow_resources(&mut h, &off, &mut st);
        assert!(st.used_said);
        assert!(!st.on);
        assert_eq!(h.logs, vec!["voice: a resource of this server uses voice chat"]);
        assert!(h.calls.is_empty());
    }

    #[test]
    fn voice_frame_does_nothing_when_off() {
        let mut h = mock();
        let cfg = FlowConfig::default();
        let mut st = FlowState::default();
        let remotes = BTreeMap::new();
        voice_frame(&mut h, &cfg, &mut st, 1, 2000, true, &remotes);
        assert!(h.calls.is_empty());
        assert!(h.logs.is_empty());
        assert!(h.messages.is_empty());
    }

    #[test]
    fn voice_frame_transmit_paths() {
        let cfg = FlowConfig::default();
        let remotes = BTreeMap::new();
        let mut st = FlowState {
            on: true,
            ..FlowState::default()
        };

        let mut h = mock();
        h.my_id = -1;
        h.key = true;
        voice_frame(&mut h, &cfg, &mut st, 1, 2000, false, &remotes);
        assert!(!h.calls.iter().any(|c| c.starts_with("transmit")));
        assert!(!h.calls.iter().any(|c| c.starts_with("key")));

        h.calls.clear();
        voice_frame(&mut h, &cfg, &mut st, 1, 2000, true, &remotes);
        assert!(h.calls.contains(&"transmit 2000 120".to_string()));

        h.calls.clear();
        h.key = false;
        h.ptt_until = 2500;
        voice_frame(&mut h, &cfg, &mut st, 1, 2000, true, &remotes);
        assert!(h.calls.contains(&"transmit 2000 60".to_string()));

        h.calls.clear();
        h.ptt_until = 2000;
        voice_frame(&mut h, &cfg, &mut st, 1, 2000, true, &remotes);
        assert!(!h.calls.iter().any(|c| c.starts_with("transmit")));

        h.calls.clear();
        h.key = true;
        h.ptt_until = 9999;
        let off = FlowConfig {
            voice: false,
            ..FlowConfig::default()
        };
        voice_frame(&mut h, &off, &mut st, 1, 2000, true, &remotes);
        assert!(!h.calls.iter().any(|c| c.starts_with("transmit")));
        assert!(h.calls.contains(&"muted true".to_string()));
        assert!(h.calls.contains(&"volume 0".to_string()));
        assert!(h.calls.contains(&"gain 1".to_string()));

        h.calls.clear();
        let tone = FlowConfig {
            voice_test_tone: true,
            ..FlowConfig::default()
        };
        h.key = false;
        h.ptt_until = 0;
        voice_frame(&mut h, &tone, &mut st, 1, 2000, false, &remotes);
        assert!(h.calls.contains(&"transmit 2000 60".to_string()));
        h.calls.clear();
        voice_frame(&mut h, &tone, &mut st, 1, 3500, false, &remotes);
        assert!(!h.calls.iter().any(|c| c.starts_with("transmit")));
        h.calls.clear();
        voice_frame(&mut h, &tone, &mut st, 1, 5000, false, &remotes);
        assert!(h.calls.contains(&"transmit 5000 60".to_string()));
    }

    #[test]
    fn voice_frame_settings_and_routes() {
        let mut h = mock();
        h.my_id = -1;
        h.active = true;
        h.sc_muted = true;
        h.has_target = true;
        h.proximity = 12.5;
        h.channels = vec![4, 5];
        h.players = vec![2, 9];
        h.speakers = Vec::new();
        let cfg = FlowConfig {
            voice_mode: voice::Mode::Open,
            voice_volume: 0.7,
            mic_gain: 1.5,
            ..FlowConfig::default()
        };
        let mut st = FlowState {
            on: true,
            ..FlowState::default()
        };
        let remotes = BTreeMap::new();
        voice_frame(&mut h, &cfg, &mut st, 1, 2000, false, &remotes);
        assert!(h.calls.contains(&"muted true".to_string()));
        assert!(h.calls.contains(&"open_mic true".to_string()));
        assert!(h.calls.contains(&"volume 0.7".to_string()));
        assert!(h.calls.contains(&"gain 1.5".to_string()));
        assert_eq!(
            h.routes,
            vec![voice::Route {
                flags: 0,
                range: 12.5,
                channels: vec![4, 5],
                players: vec![2, 9],
            }]
        );
        assert!(!h.calls.iter().any(|c| c == "send"));

        h.calls.clear();
        h.routes.clear();
        h.has_target = false;
        h.proximity = 5.0;
        h.active = false;
        voice_frame(&mut h, &cfg, &mut st, 1, 2001, false, &remotes);
        assert!(h.calls.contains(&"muted false".to_string()));
        assert_eq!(
            h.routes,
            vec![voice::Route {
                flags: voice::PROXIMITY,
                range: 5.0,
                channels: Vec::new(),
                players: Vec::new(),
            }]
        );

        h.routes.clear();
        h.proximity = 0.0;
        voice_frame(&mut h, &cfg, &mut st, 1, 2002, false, &remotes);
        assert_eq!(h.routes[0].range, 0.0);
        h.routes.clear();
        h.proximity = -3.0;
        voice_frame(&mut h, &cfg, &mut st, 1, 2003, false, &remotes);
        assert_eq!(h.routes[0].range, 0.0);
    }

    #[test]
    fn voice_frame_voice_state_sends_on_change_or_every_second() {
        let mut h = mock();
        h.my_id = -1;
        h.channel = 7;
        h.listens = vec![7, 8];
        let cfg = FlowConfig::default();
        let mut st = FlowState {
            on: true,
            ..FlowState::default()
        };
        let remotes = BTreeMap::new();
        voice_frame(&mut h, &cfg, &mut st, 1, 100, false, &remotes);
        assert!(h.messages.is_empty());
        assert_eq!(st.channel_sent, 0);

        h.my_id = 3;
        voice_frame(&mut h, &cfg, &mut st, 1, 100, false, &remotes);
        assert_eq!(h.messages.len(), 1);
        let expected = Msg::VoiceState {
            channel: 7,
            listens: vec![7, 8],
        }
        .encode();
        assert_eq!(h.messages[0], expected);
        assert_eq!(st.channel_sent, 7);
        assert_eq!(st.listens_sent, vec![7, 8]);
        assert_eq!(st.state_at, 100);

        voice_frame(&mut h, &cfg, &mut st, 1, 1100, false, &remotes);
        assert_eq!(h.messages.len(), 1);
        voice_frame(&mut h, &cfg, &mut st, 1, 1101, false, &remotes);
        assert_eq!(h.messages.len(), 2);
        assert_eq!(st.state_at, 1101);

        h.channel = 9;
        h.listens = (0..70).collect();
        voice_frame(&mut h, &cfg, &mut st, 1, 1102, false, &remotes);
        assert_eq!(h.messages.len(), 3);
        let expected = Msg::VoiceState {
            channel: 9,
            listens: (0..64).collect(),
        }
        .encode();
        assert_eq!(h.messages[2], expected);
        assert_eq!(st.listens_sent.len(), 70);
        assert_eq!(st.channel_sent, 9);
        assert_eq!(st.state_at, 1102);

        h.listens = (0..70).collect();
        h.my_id = -1;
        voice_frame(&mut h, &cfg, &mut st, 1, 5000, false, &remotes);
        assert_eq!(h.messages.len(), 3);
        assert_eq!(st.state_at, 1102);
    }

    #[test]
    fn voice_frame_periodic_stats_log() {
        let mut h = mock();
        h.my_id = -1;
        h.active = true;
        h.has_target = true;
        h.speakers = vec![(3, 10.0), (5, 8.0)];
        h.talking = vec![3];
        h.mic = 0.5;
        h.sent = 12;
        h.played = 10;
        h.lost = 2;
        let cfg = FlowConfig::default();
        let mut st = FlowState {
            on: true,
            ..FlowState::default()
        };
        let remotes = BTreeMap::new();
        voice_frame(&mut h, &cfg, &mut st, 1, 9999, false, &remotes);
        assert!(h.logs.is_empty());
        voice_frame(&mut h, &cfg, &mut st, 1, 10000, false, &remotes);
        assert_eq!(
            h.logs,
            vec!["voice: mic 0.5000, sent 12, played 10, made up 2, script route, speakers: 3(talking) 5"]
        );
        assert_eq!(st.last_log, 10000);
        voice_frame(&mut h, &cfg, &mut st, 1, 10999, false, &remotes);
        assert_eq!(h.logs.len(), 1);
        voice_frame(&mut h, &cfg, &mut st, 1, 20000, false, &remotes);
        assert_eq!(h.logs.len(), 2);
        assert_eq!(st.last_log, 20000);

        h.active = false;
        h.has_target = false;
        h.speakers = Vec::new();
        voice_frame(&mut h, &cfg, &mut st, 1, 30000, false, &remotes);
        assert_eq!(
            h.logs[2],
            "voice: mic 0.5000, sent 12, played 10, made up 2, proximity, speakers: none"
        );
    }

    #[test]
    fn voice_frame_places_speakers_by_override_radio_and_distance() {
        let mut h = mock();
        h.my_id = -1;
        h.speakers = vec![
            (3, 10.0),
            (5, 10.0),
            (6, 8.0),
            (7, 9.0),
            (8, 0.0),
            (9, 5.0),
        ];
        h.overrides.insert(3, 0.4);
        h.radio = vec![3, 5, 7];
        h.coords = [0.0, 0.0, 0.0];
        h.yaw = 0.0;
        let cfg = FlowConfig::default();
        let mut st = FlowState {
            on: true,
            last_log: 5000,
            ..FlowState::default()
        };
        let mut remotes = BTreeMap::new();
        remotes.insert(3, (true, [1.0, 0.0, 0.0]));
        remotes.insert(5, (true, [3.0, 4.0, 0.0]));
        remotes.insert(6, (true, [0.0, 0.0, 0.0]));
        remotes.insert(7, (false, [1.0, 1.0, 1.0]));
        remotes.insert(8, (true, [100.0, 0.0, 0.0]));
        remotes.insert(9, (true, [0.0, -3.0, 0.0]));
        voice_frame(&mut h, &cfg, &mut st, 1, 5000, false, &remotes);
        assert_eq!(h.placed.len(), 6);
        let p3 = &h.placed[0].1;
        assert_eq!(h.placed[0].0, 3);
        assert!(close(p3.gain, 0.4));
        assert!(close(p3.pan, 0.0));
        assert!(p3.radio);
        let p5 = &h.placed[1].1;
        assert_eq!(h.placed[1].0, 5);
        assert!(close(p5.gain, 0.7));
        assert!(close(p5.pan, 0.48));
        assert!(p5.radio);
        let p6 = &h.placed[2].1;
        assert_eq!(h.placed[2].0, 6);
        assert!(close(p6.gain, 1.0));
        assert!(close(p6.pan, 0.0));
        assert!(!p6.radio);
        let p7 = &h.placed[3].1;
        assert_eq!(h.placed[3].0, 7);
        assert!(close(p7.gain, 1.0));
        assert!(close(p7.pan, 0.0));
        assert!(p7.radio);
        let p8 = &h.placed[4].1;
        assert_eq!(h.placed[4].0, 8);
        assert!(close(p8.gain, 0.25));
        assert!(close(p8.pan, 0.8));
        let p9 = &h.placed[5].1;
        assert_eq!(h.placed[5].0, 9);
        assert!(close(p9.gain, 0.64));
        assert!(close(p9.pan, 0.0));

        let mut h2 = mock();
        h2.my_id = -1;
        h2.speakers = vec![(9, 5.0)];
        h2.yaw = std::f32::consts::FRAC_PI_2;
        let mut remotes2 = BTreeMap::new();
        remotes2.insert(9, (true, [0.0, -3.0, 0.0]));
        let mut st2 = FlowState {
            on: true,
            last_log: 6000,
            ..FlowState::default()
        };
        voice_frame(&mut h2, &cfg, &mut st2, 1, 6000, false, &remotes2);
        assert_eq!(h2.placed.len(), 1);
        assert!(close(h2.placed[0].1.gain, 0.64));
        assert!(close(h2.placed[0].1.pan, -0.8));

        let mut h3 = mock();
        h3.my_id = -1;
        h3.speakers = vec![(4, 10.0)];
        h3.coords = [10.0, 10.0, 0.0];
        h3.yaw = 0.0;
        let mut remotes3 = BTreeMap::new();
        remotes3.insert(4, (true, [13.0, 14.0, 0.0]));
        let mut st3 = FlowState {
            on: true,
            last_log: 7000,
            ..FlowState::default()
        };
        voice_frame(&mut h3, &cfg, &mut st3, 1, 7000, false, &remotes3);
        assert!(close(h3.placed[0].1.gain, 0.7));
        assert!(close(h3.placed[0].1.pan, 0.48));
    }

    #[test]
    fn lips_frame_handles_broken_unspawned_new_copy_and_toggles() {
        let mut h = mock();
        let mut st = FlowState {
            lips_broken: true,
            ..FlowState::default()
        };
        let mut remotes = BTreeMap::new();
        remotes.insert(
            10,
            LipCopy {
                spawned: true,
                ped: 5,
                lips_ped: 5,
                lips_talking: true,
            },
        );
        lips_frame(&mut h, &mut st, true, 100, &mut remotes);
        assert!(h.calls.is_empty());
        assert!(remotes[&10].lips_talking);

        st.lips_broken = false;
        remotes.insert(
            11,
            LipCopy {
                spawned: false,
                ped: 6,
                lips_ped: 6,
                lips_talking: true,
            },
        );
        remotes.insert(
            12,
            LipCopy {
                spawned: true,
                ped: 33,
                lips_ped: 22,
                lips_talking: true,
            },
        );
        lips_frame(&mut h, &mut st, true, 100, &mut remotes);
        assert_eq!(h.lips, vec![(5, false)]);
        assert!(!remotes[&10].lips_talking);
        assert!(!remotes[&11].lips_talking);
        assert_eq!(remotes[&12].lips_ped, 33);
        assert!(!remotes[&12].lips_talking);
        assert_eq!(
            h.logs,
            vec!["voice: player 10 stopped: their copy's mouth rests"]
        );
        assert_eq!(st.lips_lines, 1);

        h.calls.clear();
        h.lips.clear();
        h.logs.clear();
        h.talking = vec![10, 12];
        lips_frame(&mut h, &mut st, true, 101, &mut remotes);
        assert_eq!(h.lips, vec![(5, true), (33, true)]);
        assert!(remotes[&10].lips_talking);
        assert!(remotes[&12].lips_talking);
        assert_eq!(
            h.logs,
            vec![
                "voice: player 10 talks: their copy's mouth moves",
                "voice: player 12 talks: their copy's mouth moves"
            ]
        );
        assert_eq!(st.lips_lines, 3);

        h.calls.clear();
        h.lips.clear();
        h.logs.clear();
        lips_frame(&mut h, &mut st, true, 102, &mut remotes);
        assert!(h.calls.is_empty());
        assert!(h.logs.is_empty());
    }

    #[test]
    fn lips_frame_voice_off_suppresses_talk_and_skips_unspawned() {
        let mut h = mock();
        let mut st = FlowState::default();
        h.talking = vec![10];
        let mut remotes = BTreeMap::new();
        remotes.insert(
            10,
            LipCopy {
                spawned: true,
                ped: 5,
                lips_ped: 6,
                lips_talking: false,
            },
        );
        remotes.insert(
            11,
            LipCopy {
                spawned: false,
                ped: 7,
                lips_ped: 7,
                lips_talking: true,
            },
        );
        lips_frame(&mut h, &mut st, false, 100, &mut remotes);
        assert!(h.lips.is_empty());
        assert!(h.logs.is_empty());
        assert_eq!(remotes[&10].lips_ped, 5);
        assert!(!remotes[&10].lips_talking);
        assert!(!remotes[&11].lips_talking);
        assert_eq!(st.lips_lines, 0);
    }

    #[test]
    fn lips_frame_fault_breaks_and_caps_log_lines() {
        let mut h = mock();
        h.talking = vec![10, 11];
        h.lips_ok = false;
        let mut st = FlowState::default();
        let mut remotes = BTreeMap::new();
        remotes.insert(
            10,
            LipCopy {
                spawned: true,
                ped: 5,
                lips_ped: 5,
                lips_talking: false,
            },
        );
        remotes.insert(
            11,
            LipCopy {
                spawned: true,
                ped: 6,
                lips_ped: 6,
                lips_talking: false,
            },
        );
        lips_frame(&mut h, &mut st, true, 100, &mut remotes);
        assert!(st.lips_broken);
        assert_eq!(h.lips, vec![(5, true)]);
        assert!(!remotes[&10].lips_talking);
        assert!(!remotes[&11].lips_talking);
        assert_eq!(
            h.logs,
            vec!["voice: setting a copy's facial mood faulted: mouths of players who talk stay still from now on"]
        );
        h.calls.clear();
        lips_frame(&mut h, &mut st, true, 101, &mut remotes);
        assert!(h.calls.is_empty());

        let mut h2 = mock();
        h2.talking = vec![10];
        let mut st2 = FlowState {
            lips_lines: 19,
            ..FlowState::default()
        };
        let mut remotes2 = BTreeMap::new();
        remotes2.insert(
            10,
            LipCopy {
                spawned: true,
                ped: 5,
                lips_ped: 5,
                lips_talking: false,
            },
        );
        lips_frame(&mut h2, &mut st2, true, 200, &mut remotes2);
        assert_eq!(st2.lips_lines, 20);
        assert_eq!(
            h2.logs,
            vec!["voice: player 10 talks: their copy's mouth moves (last mouth line)"]
        );
        h2.talking.clear();
        lips_frame(&mut h2, &mut st2, true, 201, &mut remotes2);
        assert_eq!(h2.lips, vec![(5, true), (5, false)]);
        assert!(!remotes2[&10].lips_talking);
        assert_eq!(st2.lips_lines, 20);
        assert_eq!(h2.logs.len(), 1);
    }
}
