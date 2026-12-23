use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use rusty_opus::{Application, OpusDecoder, OpusEncoder, SignalType};

pub const RATE: i32 = 48_000;
pub const FRAME: usize = 960;
pub const VOICE: u8 = 7;
pub const VOICE_STATE: u8 = 8;
pub const VOICE_FROM: u8 = 14;
pub const VOICE_ACK: u8 = 15;
pub const ACK_MUTED: u8 = 1;
pub const PROXIMITY: u8 = 1;
pub const MAX_DATA: usize = 200;
pub const MAX_TARGETS: usize = 64;

pub type Logger = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub flags: u8,
    pub range: f32,
    pub channels: Vec<i32>,
    pub players: Vec<u16>,
}

impl Default for Route {
    fn default() -> Self {
        Route { flags: PROXIMITY, range: 15.0, channels: Vec::new(), players: Vec::new() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub gain: f32,
    pub pan: f32,
    pub radio: bool,
}

impl Default for Placement {
    fn default() -> Self {
        Placement { gain: 1.0, pan: 0.0, radio: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Ptt,
    Open,
    Listen,
}

impl Mode {
    pub fn parse(s: &str) -> Mode {
        match s {
            "listen" => Mode::Listen,
            "open" => Mode::Open,
            _ => Mode::Ptt,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Mode::Listen => "listen",
            Mode::Open => "open",
            Mode::Ptt => "ptt",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputSource {
    None,
    TestTone,
    Microphone,
}

pub fn input_source(listen: bool, fake: bool) -> InputSource {
    if listen {
        InputSource::None
    } else if fake {
        InputSource::TestTone
    } else {
        InputSource::Microphone
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VoiceFrame {
    pub seq: u16,
    pub flags: u8,
    pub range: f32,
    pub channels: Vec<i32>,
    pub players: Vec<u16>,
    pub data: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ack {
    pub at: u64,
    pub seq: u16,
    pub heard_by: u16,
    pub muted: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub on: bool,
    pub talking: bool,
    pub mode: Mode,
    pub key: String,
    pub level: f32,
    pub monitor: bool,
    pub muted: bool,
    pub ack_at: u64,
    pub now: u64,
    pub heard_by: i32,
    pub server_muted: bool,
}

impl Default for State {
    fn default() -> Self {
        State {
            on: false,
            talking: false,
            mode: Mode::Ptt,
            key: String::new(),
            level: 0.0,
            monitor: false,
            muted: false,
            ack_at: 0,
            now: 0,
            heard_by: 0,
            server_muted: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scripted {
    pub active: bool,
    pub channel: i32,
    pub listens: Vec<i32>,
    pub has_target: bool,
    pub target_channels: Vec<i32>,
    pub target_players: Vec<u16>,
    pub proximity: f32,
    pub overrides: BTreeMap<u16, f32>,
    pub radio: BTreeSet<u16>,
    pub muted: bool,
    pub ptt_until: u64,
}

impl Default for Scripted {
    fn default() -> Self {
        Scripted {
            active: false,
            channel: 0,
            listens: Vec::new(),
            has_target: false,
            target_channels: Vec::new(),
            target_players: Vec::new(),
            proximity: 3.0,
            overrides: BTreeMap::new(),
            radio: BTreeSet::new(),
            muted: false,
            ptt_until: 0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Target {
    pub channels: Vec<i32>,
    pub players: Vec<u16>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScriptVoice {
    pub channel: i32,
    pub listens: Vec<i32>,
    pub targets: BTreeMap<i32, Target>,
    pub target: i32,
    pub proximity: f32,
    pub muted: bool,
    pub overrides: BTreeMap<u16, f32>,
    pub radios: Vec<u16>,
}

impl Default for ScriptVoice {
    fn default() -> Self {
        ScriptVoice {
            channel: 0,
            listens: Vec::new(),
            targets: BTreeMap::new(),
            target: 0,
            proximity: 3.0,
            muted: false,
            overrides: BTreeMap::new(),
            radios: Vec::new(),
        }
    }
}

impl Scripted {
    pub fn apply(&mut self, voice: &ScriptVoice) {
        self.active = true;
        self.channel = voice.channel;
        self.listens = voice.listens.clone();
        self.listens.sort_unstable();
        self.listens.dedup();
        self.has_target = false;
        self.target_channels.clear();
        self.target_players.clear();
        if voice.target != 0 {
            if let Some(target) = voice.targets.get(&voice.target) {
                self.has_target = true;
                self.target_channels = target.channels.clone();
                self.target_channels.sort_unstable();
                self.target_channels.dedup();
                self.target_players = target.players.clone();
                self.target_players.sort_unstable();
                self.target_players.dedup();
            }
        }
        self.proximity = voice.proximity;
        self.muted = voice.muted;
        self.overrides = voice
            .overrides
            .iter()
            .filter(|(_, &value)| value.is_finite() && value >= 0.0)
            .map(|(&id, &value)| (id, value))
            .collect();
        self.radio = voice.radios.iter().copied().collect();
    }

    pub fn deactivate(&mut self) {
        *self = Scripted::default();
    }
}

fn store_f32(slot: &AtomicU32, value: f32) {
    slot.store(value.to_bits(), Ordering::Relaxed);
}

fn load_f32(slot: &AtomicU32) -> f32 {
    f32::from_bits(slot.load(Ordering::Relaxed))
}

struct Stream {
    dec: Option<OpusDecoder>,
    q: BTreeMap<u32, Vec<u8>>,
    last_ext: u32,
    any: bool,
    playing: bool,
    next: u32,
    lost: u32,
    last_recv: u64,
    range: f32,
    at: Placement,
    hp_x: f32,
    hp_y: f32,
    lp_y: f32,
}

impl Stream {
    fn new() -> Stream {
        Stream {
            dec: OpusDecoder::new(RATE, 1).ok(),
            q: BTreeMap::new(),
            last_ext: 0,
            any: false,
            playing: false,
            next: 0,
            lost: 0,
            last_recv: 0,
            range: 0.0,
            at: Placement::default(),
            hp_x: 0.0,
            hp_y: 0.0,
            lp_y: 0.0,
        }
    }
}

struct Inner {
    local_mutes: BTreeMap<u16, String>,
    streams: BTreeMap<u16, Stream>,
    route: Route,
    ack: Ack,
    mon: Vec<i16>,
    outbox: Vec<VoiceFrame>,
    seq: u16,
}

struct DeviceInfo {
    in_id: String,
    out_id: String,
    mic_name: String,
    speaker_name: String,
}

pub struct Core {
    encoder: Mutex<Option<OpusEncoder>>,
    inner: Mutex<Inner>,
    devices: Mutex<DeviceInfo>,
    listen_only: AtomicBool,
    tx_until: AtomicU64,
    last_sent: AtomicU64,
    vad_until: AtomicU64,
    open_mic: AtomicBool,
    monitor: AtomicBool,
    muted: AtomicBool,
    fake_mic: AtomicBool,
    vad_level: AtomicU32,
    mic_gain: AtomicU32,
    volume: AtomicU32,
    mic_level: AtomicU32,
    frames_sent: AtomicU32,
    frames_played: AtomicU32,
    frames_lost: AtomicU32,
    mic_state: AtomicI32,
    speaker_state: AtomicI32,
    tone: AtomicI32,
}

impl Core {
    pub fn new() -> Core {
        let encoder = OpusEncoder::new(RATE, 1, Application::Voip).ok().map(|mut enc| {
            enc.bitrate_bps = 32_000;
            enc.use_inband_fec = true;
            enc.packet_loss_perc = 10;
            enc.signal_type = Some(SignalType::Voice);
            enc
        });
        Core {
            encoder: Mutex::new(encoder),
            inner: Mutex::new(Inner {
                local_mutes: BTreeMap::new(),
                streams: BTreeMap::new(),
                route: Route::default(),
                ack: Ack::default(),
                mon: Vec::new(),
                outbox: Vec::new(),
                seq: 0,
            }),
            devices: Mutex::new(DeviceInfo {
                in_id: String::new(),
                out_id: String::new(),
                mic_name: String::new(),
                speaker_name: String::new(),
            }),
            listen_only: AtomicBool::new(false),
            tx_until: AtomicU64::new(0),
            last_sent: AtomicU64::new(0),
            vad_until: AtomicU64::new(0),
            open_mic: AtomicBool::new(false),
            monitor: AtomicBool::new(false),
            muted: AtomicBool::new(false),
            fake_mic: AtomicBool::new(false),
            vad_level: AtomicU32::new(0.02f32.to_bits()),
            mic_gain: AtomicU32::new(1.0f32.to_bits()),
            volume: AtomicU32::new(1.0f32.to_bits()),
            mic_level: AtomicU32::new(0),
            frames_sent: AtomicU32::new(0),
            frames_played: AtomicU32::new(0),
            frames_lost: AtomicU32::new(0),
            mic_state: AtomicI32::new(0),
            speaker_state: AtomicI32::new(0),
            tone: AtomicI32::new(-1),
        }
    }

    pub fn take_outgoing(&self) -> Vec<VoiceFrame> {
        std::mem::take(&mut self.inner.lock().unwrap().outbox)
    }

    pub fn transmit_for(&self, now: u64, ms: u64) {
        if self.listen_only() {
            return;
        }
        let until = now.saturating_add(ms);
        if until > self.tx_until.load(Ordering::Relaxed) {
            self.tx_until.store(until, Ordering::Relaxed);
        }
    }

    pub fn set_listen_only(&self, listen: bool) {
        self.listen_only.store(listen, Ordering::Relaxed);
        self.tx_until.store(0, Ordering::Relaxed);
        self.vad_until.store(0, Ordering::Relaxed);
        self.last_sent.store(0, Ordering::Relaxed);
        store_f32(&self.mic_level, 0.0);
        self.monitor.store(false, Ordering::Relaxed);
        self.inner.lock().unwrap().mon.clear();
    }

    pub fn listen_only(&self) -> bool {
        self.listen_only.load(Ordering::Relaxed)
    }

    pub fn mute_speaker(&self, id: u16, name: &str) {
        let mut st = self.inner.lock().unwrap();
        st.local_mutes.insert(id, name.to_string());
        st.streams.remove(&id);
    }

    pub fn unmute_speaker(&self, id: u16) {
        self.inner.lock().unwrap().local_mutes.remove(&id);
    }

    pub fn update_roster(&self, roster: &BTreeMap<u16, String>) {
        let mut st = self.inner.lock().unwrap();
        st.local_mutes.retain(|id, name| roster.get(id).is_some_and(|n| n == name));
    }

    pub fn reset_session(&self) {
        let mut st = self.inner.lock().unwrap();
        st.local_mutes.clear();
        st.streams.clear();
    }

    pub fn set_route(&self, route: Route) {
        self.inner.lock().unwrap().route = route;
    }

    pub fn on_ack(&self, seq: u16, heard_by: u16, flags: u8, now: u64) {
        let mut st = self.inner.lock().unwrap();
        st.ack = Ack { at: now, seq, heard_by, muted: flags & ACK_MUTED != 0 };
    }

    pub fn ack(&self) -> Ack {
        self.inner.lock().unwrap().ack
    }

    pub fn state(&self, on: bool, mode: Mode, key: &str, scripted_muted: bool, now: u64) -> State {
        let ack = self.ack();
        State {
            on,
            talking: on && !self.muted() && (self.self_talking(now) || self.transmitting(now)),
            mode,
            key: key.to_string(),
            level: self.mic_level(),
            monitor: self.monitor(),
            muted: scripted_muted,
            ack_at: ack.at,
            now,
            heard_by: i32::from(ack.heard_by),
            server_muted: ack.muted,
        }
    }

    pub fn set_devices(&self, input: &str, output: &str) {
        let mut d = self.devices.lock().unwrap();
        d.in_id = input.to_string();
        d.out_id = output.to_string();
    }

    pub fn device_ids(&self) -> (String, String) {
        let d = self.devices.lock().unwrap();
        (d.in_id.clone(), d.out_id.clone())
    }

    pub fn mic_name(&self) -> String {
        self.devices.lock().unwrap().mic_name.clone()
    }

    pub fn speaker_name(&self) -> String {
        self.devices.lock().unwrap().speaker_name.clone()
    }

    fn set_device_names(&self, mic: &str, speaker: &str) {
        let mut d = self.devices.lock().unwrap();
        d.mic_name = mic.to_string();
        d.speaker_name = speaker.to_string();
    }

    pub fn set_open_mic(&self, value: bool) {
        self.open_mic.store(value, Ordering::Relaxed);
    }

    pub fn open_mic(&self) -> bool {
        self.open_mic.load(Ordering::Relaxed)
    }

    pub fn set_vad_level(&self, value: f32) {
        store_f32(&self.vad_level, value);
    }

    pub fn vad_level(&self) -> f32 {
        load_f32(&self.vad_level)
    }

    pub fn set_mic_gain(&self, value: f32) {
        store_f32(&self.mic_gain, value);
    }

    pub fn mic_gain(&self) -> f32 {
        load_f32(&self.mic_gain)
    }

    pub fn set_volume(&self, value: f32) {
        store_f32(&self.volume, value);
    }

    pub fn volume(&self) -> f32 {
        load_f32(&self.volume)
    }

    pub fn set_muted(&self, value: bool) {
        self.muted.store(value, Ordering::Relaxed);
    }

    pub fn muted(&self) -> bool {
        self.muted.load(Ordering::Relaxed)
    }

    pub fn set_fake_mic(&self, value: bool) {
        self.fake_mic.store(value, Ordering::Relaxed);
    }

    pub fn fake_mic(&self) -> bool {
        self.fake_mic.load(Ordering::Relaxed)
    }

    pub fn set_monitor(&self, value: bool) {
        self.monitor.store(value, Ordering::Relaxed);
    }

    pub fn monitor(&self) -> bool {
        self.monitor.load(Ordering::Relaxed)
    }

    pub fn mic_level(&self) -> f32 {
        load_f32(&self.mic_level)
    }

    pub fn frames_sent(&self) -> u32 {
        self.frames_sent.load(Ordering::Relaxed)
    }

    pub fn frames_played(&self) -> u32 {
        self.frames_played.load(Ordering::Relaxed)
    }

    pub fn frames_lost(&self) -> u32 {
        self.frames_lost.load(Ordering::Relaxed)
    }

    pub fn mic_state(&self) -> i32 {
        self.mic_state.load(Ordering::Relaxed)
    }

    pub fn speaker_state(&self) -> i32 {
        self.speaker_state.load(Ordering::Relaxed)
    }

    pub fn last_sent(&self) -> u64 {
        self.last_sent.load(Ordering::Relaxed)
    }

    pub fn self_talking(&self, now: u64) -> bool {
        let sent = self.last_sent.load(Ordering::Relaxed);
        !self.listen_only() && sent != 0 && now.saturating_sub(sent) < 250
    }

    pub fn transmitting(&self, now: u64) -> bool {
        now < self.tx_until.load(Ordering::Relaxed) || now < self.vad_until.load(Ordering::Relaxed)
    }

    pub fn test_sound(&self) {
        self.tone.store(0, Ordering::Relaxed);
    }

    pub fn test_sound_playing(&self) -> bool {
        self.tone.load(Ordering::Relaxed) >= 0
    }

    pub fn on_from(&self, from: u16, seq: u16, range: f32, data: &[u8], now: u64) {
        if data.is_empty() || data.len() > MAX_DATA {
            return;
        }
        let mut st = self.inner.lock().unwrap();
        if st.local_mutes.contains_key(&from) {
            return;
        }
        let s = st.streams.entry(from).or_insert_with(Stream::new);
        let ext = if s.any {
            s.last_ext.wrapping_add(seq.wrapping_sub(s.last_ext as u16) as i16 as i32 as u32)
        } else {
            0x1_0000u32 + u32::from(seq)
        };
        if !s.any || (ext.wrapping_sub(s.last_ext) as i32) > 0 {
            s.last_ext = ext;
        }
        s.any = true;
        s.last_recv = now;
        s.range = range;
        if s.playing && (ext.wrapping_sub(s.next) as i32) < 0 {
            return;
        }
        s.q.insert(ext, data.to_vec());
        while s.q.len() > 25 {
            let k = *s.q.keys().next().unwrap();
            s.q.remove(&k);
        }
    }

    pub fn place(&self, id: u16, placement: &Placement) {
        let mut st = self.inner.lock().unwrap();
        if let Some(s) = st.streams.get_mut(&id) {
            s.at = placement.clone();
        }
    }

    pub fn talking(&self, id: u16, now: u64) -> bool {
        let st = self.inner.lock().unwrap();
        st.streams.get(&id).is_some_and(|s| now.saturating_sub(s.last_recv) < 250)
    }

    pub fn speakers(&self) -> Vec<(u16, f32)> {
        let st = self.inner.lock().unwrap();
        st.streams.iter().map(|(&id, s)| (id, s.range)).collect()
    }

    pub fn capture(&self, pcm: &[i16], now: u64) {
        if self.listen_only() || pcm.len() < FRAME {
            return;
        }
        let gain = self.mic_gain();
        let mut frame = [0i16; FRAME];
        let mut sum = 0f64;
        for i in 0..FRAME {
            let mut v = f32::from(pcm[i]) * gain;
            if v > 32767.0 {
                v = 32767.0;
            } else if v < -32768.0 {
                v = -32768.0;
            }
            frame[i] = v as i16;
            let vd = f64::from(v);
            sum += vd * vd;
        }
        let rms = ((sum / FRAME as f64).sqrt() / 32768.0) as f32;
        store_f32(&self.mic_level, rms);
        {
            let mut st = self.inner.lock().unwrap();
            if self.monitor() {
                st.mon.extend_from_slice(&frame);
                if st.mon.len() > 4 * FRAME {
                    let cut = st.mon.len() - 4 * FRAME;
                    st.mon.drain(..cut);
                }
            } else {
                st.mon.clear();
            }
        }
        if self.open_mic() && rms >= self.vad_level() {
            self.vad_until.store(now.saturating_add(300), Ordering::Relaxed);
        }
        let tx = now < self.tx_until.load(Ordering::Relaxed) || now < self.vad_until.load(Ordering::Relaxed);
        if !tx || self.muted() {
            return;
        }
        let mut input = [0f32; FRAME];
        for i in 0..FRAME {
            input[i] = f32::from(frame[i]) / 32768.0;
        }
        let mut data = [0u8; MAX_DATA];
        let n = {
            let mut enc = self.encoder.lock().unwrap();
            let Some(enc) = enc.as_mut() else {
                return;
            };
            match enc.encode(&input, FRAME, &mut data) {
                Ok(n) => n,
                Err(_) => return,
            }
        };
        if n == 0 || n > MAX_DATA {
            return;
        }
        let mut st = self.inner.lock().unwrap();
        let seq = st.seq;
        st.seq = st.seq.wrapping_add(1);
        let route = st.route.clone();
        st.outbox.push(VoiceFrame {
            seq,
            flags: route.flags,
            range: route.range,
            channels: route.channels.iter().take(MAX_TARGETS).copied().collect(),
            players: route.players.iter().take(MAX_TARGETS).copied().collect(),
            data: data[..n].to_vec(),
        });
        self.last_sent.store(now, Ordering::Relaxed);
        self.frames_sent.fetch_add(1, Ordering::Relaxed);
    }

    pub fn mix(&self, stereo: &mut [i16], now: u64) {
        if stereo.len() < FRAME * 2 {
            return;
        }
        let mut acc = [0f32; FRAME * 2];
        let mut pcm = [0f32; FRAME];
        let mut played_inc = 0u32;
        let mut lost_inc = 0u32;
        {
            let mut st = self.inner.lock().unwrap();
            let ids: Vec<u16> = st.streams.keys().copied().collect();
            for id in ids {
                let expire = match st.streams.get(&id) {
                    Some(s) => now.saturating_sub(s.last_recv) > 10_000 && s.q.is_empty(),
                    None => false,
                };
                if expire {
                    st.streams.remove(&id);
                    continue;
                }
                let s = st.streams.get_mut(&id).unwrap();
                if s.dec.is_none() {
                    continue;
                }
                if !s.playing {
                    if s.q.is_empty() || (s.q.len() < 3 && now.saturating_sub(s.last_recv) < 80) {
                        continue;
                    }
                    s.playing = true;
                    s.next = *s.q.keys().next().unwrap();
                    s.lost = 0;
                }
                while s.q.len() > 8 {
                    let k = *s.q.keys().next().unwrap();
                    s.q.remove(&k);
                }
                if let Some((&first, _)) = s.q.iter().next() {
                    if (first.wrapping_sub(s.next) as i32) > 0 && s.q.len() > 4 {
                        s.next = first;
                    }
                }
                let got;
                if let Some(data) = s.q.remove(&s.next) {
                    let dec = s.dec.as_mut().unwrap();
                    got = dec.decode(&data, FRAME, &mut pcm).unwrap_or(0);
                    s.lost = 0;
                    played_inc += 1;
                } else if s.lost < 5 && (!s.q.is_empty() || now.saturating_sub(s.last_recv) < 100) {
                    let next_seq = s.next.wrapping_add(1);
                    let fec = s.q.get(&next_seq).cloned();
                    let dec = s.dec.as_mut().unwrap();
                    got = match fec {
                        Some(nx) => dec.decode_fec(&nx, FRAME, &mut pcm).unwrap_or(0),
                        None => dec.decode(&[], FRAME, &mut pcm).unwrap_or(0),
                    };
                    s.lost += 1;
                    lost_inc += 1;
                } else {
                    s.playing = false;
                    continue;
                }
                s.next = s.next.wrapping_add(1);
                if got != FRAME {
                    continue;
                }
                if s.at.radio {
                    const A: f32 = 0.962;
                    const B: f32 = 0.33;
                    for sample in pcm.iter_mut() {
                        let x = *sample;
                        s.hp_y = A * (s.hp_y + x - s.hp_x);
                        s.hp_x = x;
                        s.lp_y += B * (s.hp_y - s.lp_y);
                        *sample = (s.lp_y * 2.5).tanh() * 0.6;
                    }
                }
                let pan = s.at.pan.clamp(-1.0, 1.0);
                let ang = (pan + 1.0) * 0.78539816f32;
                let gl = (s.at.gain * ang.cos() * 1.41421356f32).min(1.0);
                let gr = (s.at.gain * ang.sin() * 1.41421356f32).min(1.0);
                for i in 0..FRAME {
                    acc[2 * i] += pcm[i] * gl;
                    acc[2 * i + 1] += pcm[i] * gr;
                }
            }
            let volume = self.volume() * 32767.0;
            for x in acc.iter_mut() {
                *x *= volume;
            }
            if self.monitor() && st.mon.len() >= FRAME {
                for i in 0..FRAME {
                    let x = f32::from(st.mon[i]);
                    acc[2 * i] += x;
                    acc[2 * i + 1] += x;
                }
                st.mon.drain(..FRAME);
            }
        }
        if played_inc > 0 {
            self.frames_played.fetch_add(played_inc, Ordering::Relaxed);
        }
        if lost_inc > 0 {
            self.frames_lost.fetch_add(lost_inc, Ordering::Relaxed);
        }
        let t0 = self.tone.load(Ordering::Relaxed);
        if t0 >= 0 {
            const K_NOTE: i32 = RATE * 3 / 10;
            const K_GAP: i32 = RATE / 20;
            const K_END: i32 = 2 * K_NOTE + K_GAP;
            for i in 0..FRAME {
                let t = t0 + i as i32;
                if t >= K_END {
                    break;
                }
                let second = t >= K_NOTE + K_GAP;
                if !second && t >= K_NOTE {
                    continue;
                }
                let at = if second { t - K_NOTE - K_GAP } else { t };
                let f = if second { 880.0f32 } else { 659.25f32 };
                let env = (at as f32 / 480.0).min(1.0) * ((K_NOTE - at) as f32 / 2400.0).min(1.0);
                let x = 0.3 * env * (6.2831853f32 * f * at as f32 / RATE as f32).sin() * 32767.0;
                acc[2 * i] += x;
                acc[2 * i + 1] += x;
            }
            self.tone.store(if t0 + FRAME as i32 >= K_END { -1 } else { t0 + FRAME as i32 }, Ordering::Relaxed);
        }
        for i in 0..FRAME * 2 {
            let x = acc[i];
            let y = if x > 32767.0 {
                32767.0
            } else if x < -32768.0 {
                -32768.0
            } else {
                x
            };
            stereo[i] = y as i16;
        }
    }
}

impl Default for Core {
    fn default() -> Self {
        Core::new()
    }
}

pub struct FrameContext<'a> {
    pub on: bool,
    pub now: u64,
    pub focused: bool,
    pub key_down: bool,
    pub voice_enabled: bool,
    pub mode: Mode,
    pub volume: f32,
    pub mic_gain: f32,
    pub test_tone: bool,
    pub scripted: &'a Scripted,
    pub me_pos: Option<[f32; 3]>,
    pub yaw_rad: f32,
    pub remotes: &'a BTreeMap<u16, [f32; 3]>,
}

impl Core {
    pub fn frame(&self, ctx: &FrameContext<'_>) {
        if !ctx.on {
            return;
        }
        let sc = ctx.scripted;
        let key_down = ctx.focused && ctx.voice_enabled && ctx.key_down;
        if key_down || (ctx.voice_enabled && ctx.now < sc.ptt_until) {
            self.transmit_for(ctx.now, if key_down { 120 } else { 60 });
        }
        if ctx.test_tone && ctx.voice_enabled && ctx.now % 5000 < 3000 {
            self.transmit_for(ctx.now, 60);
        }
        self.set_muted((sc.active && sc.muted) || !ctx.voice_enabled);
        self.set_open_mic(ctx.mode == Mode::Open);
        self.set_volume(if ctx.voice_enabled { ctx.volume } else { 0.0 });
        self.set_mic_gain(ctx.mic_gain);
        let route = if sc.has_target {
            Route {
                flags: 0,
                range: sc.proximity,
                channels: sc.target_channels.clone(),
                players: sc.target_players.clone(),
            }
        } else {
            Route {
                flags: PROXIMITY,
                range: if sc.proximity > 0.0 { sc.proximity } else { 0.0 },
                channels: Vec::new(),
                players: Vec::new(),
            }
        };
        self.set_route(route);
        let right = [ctx.yaw_rad.cos(), ctx.yaw_rad.sin()];
        for (id, range) in self.speakers() {
            let mut p = Placement::default();
            p.radio = sc.radio.contains(&id);
            if let Some(&ov) = sc.overrides.get(&id) {
                p.gain = ov;
            } else if let (Some(mine), Some(&at)) = (ctx.me_pos, ctx.remotes.get(&id)) {
                let d = [at[0] - mine[0], at[1] - mine[1], at[2] - mine[2]];
                let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                let rr = if range > 1.0 { range } else { 1.0 };
                p.gain = (1.0 - 0.6 * dist / rr).clamp(0.25, 1.0);
                let h = (d[0] * d[0] + d[1] * d[1]).sqrt();
                if h > 0.5 {
                    p.pan = 0.8 * (d[0] * right[0] + d[1] * right[1]) / h;
                }
            }
            self.place(id, &p);
        }
    }
}

#[cfg(windows)]
mod platform {
    use super::{Core, Device, InputSource, Logger, RATE, FRAME};
    use std::ffi::c_void;
    use std::ptr;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, OnceLock};
    use std::thread::JoinHandle;
    use std::time::Duration;

    #[repr(C, packed(1))]
    struct WaveFormatEx {
        tag: u16,
        channels: u16,
        rate: u32,
        bytes_per_s: u32,
        block_align: u16,
        bits: u16,
        extra: u16,
    }

    #[repr(C)]
    struct WaveHdr {
        data: *mut u8,
        len: u32,
        recorded: u32,
        user: usize,
        flags: u32,
        loops: u32,
        next: *mut WaveHdr,
        reserved: usize,
    }

    const WAVE_MAPPER: u32 = 0xFFFF_FFFF;
    const WHDR_DONE: u32 = 1;
    const DRV_QUERYFUNCTIONINSTANCEID: u32 = 0x0800 + 17;
    const DRV_QUERYFUNCTIONINSTANCEIDSIZE: u32 = 0x0800 + 18;
    const HDR: u32 = std::mem::size_of::<WaveHdr>() as u32;

    #[link(name = "winmm")]
    extern "system" {
        fn waveInGetNumDevs() -> u32;
        fn waveOutGetNumDevs() -> u32;
        fn waveInMessage(h: isize, msg: u32, p1: usize, p2: usize) -> u32;
        fn waveOutMessage(h: isize, msg: u32, p1: usize, p2: usize) -> u32;
        fn waveInOpen(h: *mut isize, dev: u32, fmt: *const WaveFormatEx, cb: usize, inst: usize, flags: u32) -> u32;
        fn waveInPrepareHeader(h: isize, hdr: *mut WaveHdr, size: u32) -> u32;
        fn waveInUnprepareHeader(h: isize, hdr: *mut WaveHdr, size: u32) -> u32;
        fn waveInAddBuffer(h: isize, hdr: *mut WaveHdr, size: u32) -> u32;
        fn waveInStart(h: isize) -> u32;
        fn waveInStop(h: isize) -> u32;
        fn waveInReset(h: isize) -> u32;
        fn waveInClose(h: isize) -> u32;
        fn waveOutOpen(h: *mut isize, dev: u32, fmt: *const WaveFormatEx, cb: usize, inst: usize, flags: u32) -> u32;
        fn waveOutPrepareHeader(h: isize, hdr: *mut WaveHdr, size: u32) -> u32;
        fn waveOutUnprepareHeader(h: isize, hdr: *mut WaveHdr, size: u32) -> u32;
        fn waveOutWrite(h: isize, hdr: *mut WaveHdr, size: u32) -> u32;
        fn waveOutReset(h: isize) -> u32;
        fn waveOutClose(h: isize) -> u32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetTickCount64() -> u64;
    }

    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, flags: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(clsid: *const Guid, outer: *mut c_void, ctx: u32, iid: *const Guid, out: *mut *mut c_void) -> i32;
        fn CoTaskMemFree(p: *mut c_void);
        fn PropVariantClear(p: *mut PropVariant) -> i32;
    }

    const RATE_U32: u32 = RATE as u32;
    const FRAME_BYTES_IN: u32 = (FRAME * 2) as u32;
    const FRAME_BYTES_OUT: u32 = (FRAME * 4) as u32;
    const N_IN: usize = 4;
    const N_OUT: usize = 3;

    fn mono16() -> WaveFormatEx {
        WaveFormatEx { tag: 1, channels: 1, rate: RATE_U32, bytes_per_s: RATE_U32 * 2, block_align: 2, bits: 16, extra: 0 }
    }

    fn stereo16() -> WaveFormatEx {
        WaveFormatEx { tag: 1, channels: 2, rate: RATE_U32, bytes_per_s: RATE_U32 * 4, block_align: 4, bits: 16, extra: 0 }
    }

    fn done(h: &WaveHdr) -> bool {
        unsafe { ptr::read_volatile(&h.flags) & WHDR_DONE != 0 }
    }

    fn from_wide(p: *const u16) -> String {
        if p.is_null() {
            return String::new();
        }
        let mut n = 0;
        unsafe {
            while *p.add(n) != 0 {
                n += 1;
            }
            String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
        }
    }

    fn wave_number(input: bool, id: &str) -> u32 {
        if id.is_empty() {
            return WAVE_MAPPER;
        }
        let n = unsafe { if input { waveInGetNumDevs() } else { waveOutGetNumDevs() } };
        for i in 0..n {
            let msg = |m: u32, p1: usize, p2: usize| unsafe {
                if input {
                    waveInMessage(i as isize, m, p1, p2)
                } else {
                    waveOutMessage(i as isize, m, p1, p2)
                }
            };
            let mut size: u32 = 0;
            if msg(DRV_QUERYFUNCTIONINSTANCEIDSIZE, &mut size as *mut u32 as usize, 0) != 0 || !(2..=4096).contains(&size) {
                continue;
            }
            let mut buf = vec![0u16; size as usize / 2 + 1];
            if msg(DRV_QUERYFUNCTIONINSTANCEID, buf.as_mut_ptr() as usize, size as usize) == 0 && from_wide(buf.as_ptr()) == id {
                return i;
            }
        }
        WAVE_MAPPER
    }

    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);

    #[repr(C)]
    struct PropertyKey {
        fmtid: Guid,
        pid: u32,
    }

    #[repr(C)]
    struct PropVariant {
        vt: u16,
        r: [u16; 3],
        val: *mut u16,
        pad: usize,
    }

    const CLSID_MMDEVICEENUMERATOR: Guid = Guid(0xBCDE0395, 0xE52F, 0x467C, [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E]);
    const IID_IMMDEVICEENUMERATOR: Guid = Guid(0xA95664D2, 0x9614, 0x4F35, [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6]);
    const PKEY_DEVICE_FRIENDLYNAME: PropertyKey =
        PropertyKey { fmtid: Guid(0xa45c254e, 0xdf1c, 0x4efd, [0x80, 0x20, 0x67, 0xd1, 0x46, 0xa8, 0x50, 0xe0]), pid: 14 };
    const VT_LPWSTR: u16 = 31;

    unsafe fn vt(obj: *mut c_void, n: usize) -> *const c_void {
        let table = *(obj as *const *const *const c_void);
        *table.add(n)
    }

    unsafe fn release(obj: *mut c_void) {
        let f: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(vt(obj, 2));
        f(obj);
    }

    unsafe fn describe(dev: *mut c_void) -> Device {
        let mut d = Device { id: String::new(), name: String::new(), is_default: false };
        let get_id: extern "system" fn(*mut c_void, *mut *mut u16) -> i32 = std::mem::transmute(vt(dev, 5));
        let mut id: *mut u16 = ptr::null_mut();
        if get_id(dev, &mut id) >= 0 {
            d.id = from_wide(id);
            CoTaskMemFree(id as *mut c_void);
        }
        let open: extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 = std::mem::transmute(vt(dev, 4));
        let mut store: *mut c_void = ptr::null_mut();
        if open(dev, 0, &mut store) >= 0 && !store.is_null() {
            let get: extern "system" fn(*mut c_void, *const PropertyKey, *mut PropVariant) -> i32 = std::mem::transmute(vt(store, 5));
            let mut v = PropVariant { vt: 0, r: [0; 3], val: ptr::null_mut(), pad: 0 };
            if get(store, &PKEY_DEVICE_FRIENDLYNAME, &mut v) >= 0 && v.vt == VT_LPWSTR {
                d.name = from_wide(v.val);
            }
            PropVariantClear(&mut v);
            release(store);
        }
        if d.name.is_empty() {
            d.name = d.id.clone();
        }
        d
    }

    fn enumerate(input: bool) -> Vec<Device> {
        let mut out = Vec::new();
        unsafe {
            let co = CoInitializeEx(ptr::null_mut(), 0);
            let mut en: *mut c_void = ptr::null_mut();
            if CoCreateInstance(&CLSID_MMDEVICEENUMERATOR, ptr::null_mut(), 0x17, &IID_IMMDEVICEENUMERATOR, &mut en) >= 0 && !en.is_null() {
                let flow = if input { 1 } else { 0 };
                let mut def = String::new();
                let get_default: extern "system" fn(*mut c_void, u32, u32, *mut *mut c_void) -> i32 = std::mem::transmute(vt(en, 4));
                let mut dev: *mut c_void = ptr::null_mut();
                if get_default(en, flow, 0, &mut dev) >= 0 && !dev.is_null() {
                    def = describe(dev).id;
                    release(dev);
                }
                let enum_all: extern "system" fn(*mut c_void, u32, u32, *mut *mut c_void) -> i32 = std::mem::transmute(vt(en, 3));
                let mut all: *mut c_void = ptr::null_mut();
                if enum_all(en, flow, 1, &mut all) >= 0 && !all.is_null() {
                    let count: extern "system" fn(*mut c_void, *mut u32) -> i32 = std::mem::transmute(vt(all, 3));
                    let item: extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 = std::mem::transmute(vt(all, 4));
                    let mut n = 0u32;
                    count(all, &mut n);
                    for i in 0..n {
                        let mut dev: *mut c_void = ptr::null_mut();
                        if item(all, i, &mut dev) < 0 || dev.is_null() {
                            continue;
                        }
                        let mut d = describe(dev);
                        release(dev);
                        d.is_default = d.id == def;
                        if d.is_default {
                            out.insert(0, d);
                        } else {
                            out.push(d);
                        }
                    }
                    release(all);
                }
                release(en);
            }
            if co >= 0 {
                CoUninitialize();
            }
        }
        out
    }

    pub fn devices(microphones: bool) -> Vec<Device> {
        std::thread::spawn(move || enumerate(microphones)).join().unwrap_or_default()
    }

    fn name_of(microphones: bool, id: &str) -> String {
        for d in enumerate(microphones) {
            if if id.is_empty() { d.is_default } else { d.id == id } {
                return d.name;
            }
        }
        String::new()
    }

    struct DeviceGlobals {
        run: AtomicBool,
        core: Mutex<Option<Arc<Core>>>,
        log: Mutex<Option<Logger>>,
        thread: Mutex<Option<JoinHandle<()>>>,
    }

    fn globals() -> &'static DeviceGlobals {
        static GLOBALS: OnceLock<DeviceGlobals> = OnceLock::new();
        GLOBALS.get_or_init(|| DeviceGlobals {
            run: AtomicBool::new(false),
            core: Mutex::new(None),
            log: Mutex::new(None),
            thread: Mutex::new(None),
        })
    }

    fn now_ms() -> u64 {
        unsafe { GetTickCount64() }
    }

    fn device_loop(core: Arc<Core>, log: Logger) {
        let (mut in_id, mut out_id) = core.device_ids();
        let input = super::input_source(core.listen_only(), core.fake_mic());
        let listen = input == InputSource::None;
        let in_num = if listen { WAVE_MAPPER } else { wave_number(true, &in_id) };
        let out_num = wave_number(false, &out_id);
        if !listen && !in_id.is_empty() && in_num == WAVE_MAPPER {
            log(&format!("voice: microphone {in_id} is not connected: using Windows' default"));
            in_id.clear();
        }
        if !out_id.is_empty() && out_num == WAVE_MAPPER {
            log(&format!("voice: speakers {out_id} are not connected: using Windows' default"));
            out_id.clear();
        }
        let fake = input == InputSource::TestTone;

        let fmt_in = mono16();
        let fmt_out = stereo16();
        let mut wi: isize = 0;
        let mut wo: isize = 0;
        if unsafe { waveOutOpen(&mut wo, out_num, &fmt_out, 0, 0, 0) } != 0 {
            log("voice: no speakers (waveOutOpen failed): voice is off");
            wo = 0;
        }
        let mut in_buf: Vec<[i16; FRAME]> = vec![[0i16; FRAME]; N_IN];
        let mut out_buf: Vec<[i16; FRAME * 2]> = vec![[0i16; FRAME * 2]; N_OUT];
        let mut in_hdr: Vec<WaveHdr> = (0..N_IN)
            .map(|i| WaveHdr {
                data: in_buf[i].as_mut_ptr() as *mut u8,
                len: FRAME_BYTES_IN,
                recorded: 0,
                user: 0,
                flags: 0,
                loops: 0,
                next: ptr::null_mut(),
                reserved: 0,
            })
            .collect();
        let mut out_hdr: Vec<WaveHdr> = (0..N_OUT)
            .map(|i| WaveHdr {
                data: out_buf[i].as_mut_ptr() as *mut u8,
                len: FRAME_BYTES_OUT,
                recorded: 0,
                user: 0,
                flags: 0,
                loops: 0,
                next: ptr::null_mut(),
                reserved: 0,
            })
            .collect();
        if wo != 0 {
            for i in 0..N_OUT {
                unsafe {
                    waveOutPrepareHeader(wo, &mut out_hdr[i], HDR);
                    ptr::write_bytes(out_buf[i].as_mut_ptr(), 0, FRAME_BYTES_OUT as usize);
                    waveOutWrite(wo, &mut out_hdr[i], HDR);
                }
            }
        }
        if listen {
            log("voice: listen only (microphone not opened)");
        } else if fake {
            log("voice: test tone instead of the microphone (voice_test_tone)");
        } else if unsafe { waveInOpen(&mut wi, in_num, &fmt_in, 0, 0, 0) } != 0 {
            log("voice: no microphone (waveInOpen failed): you can hear, not talk");
            wi = 0;
        } else {
            for i in 0..N_IN {
                unsafe {
                    waveInPrepareHeader(wi, &mut in_hdr[i], HDR);
                    waveInAddBuffer(wi, &mut in_hdr[i], HDR);
                }
            }
            unsafe { waveInStart(wi) };
        }
        let mic = if wi != 0 { name_of(true, &in_id) } else if fake { "test tone".to_string() } else { String::new() };
        let spk = if wo != 0 { name_of(false, &out_id) } else { String::new() };
        core.set_device_names(&mic, &spk);
        core.mic_state.store(
            if listen {
                0
            } else if wi != 0 || fake {
                1
            } else {
                -1
            },
            Ordering::Relaxed,
        );
        core.speaker_state.store(if wo != 0 { 1 } else { -1 }, Ordering::Relaxed);
        if wo != 0 || wi != 0 || fake {
            let in_def = if in_id.is_empty() { " (default)" } else { "" };
            let out_def = if out_id.is_empty() { " (default)" } else { "" };
            log(&format!(
                "voice: devices open (48 kHz, 20 ms frames): microphone \"{mic}\"{in_def}, speakers \"{spk}\"{out_def}"
            ));
        }
        let mut fake_t: u32 = 0;
        while globals().run.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
            let now = now_ms();
            if wi != 0 {
                for i in 0..N_IN {
                    if !done(&in_hdr[i]) {
                        continue;
                    }
                    if in_hdr[i].recorded as usize == FRAME_BYTES_IN as usize {
                        core.capture(&in_buf[i], now);
                    }
                    in_hdr[i].flags &= !WHDR_DONE;
                    unsafe {
                        waveInAddBuffer(wi, &mut in_hdr[i], HDR);
                    }
                }
            }
            if wo != 0 {
                for j in 0..N_OUT {
                    if !done(&out_hdr[j]) {
                        continue;
                    }
                    if fake {
                        let mut f = [0i16; FRAME];
                        for i in 0..FRAME {
                            let t = fake_t as f32 / RATE_U32 as f32;
                            let pitch = if (fake_t / (RATE_U32 * 2 / 5)) % 2 != 0 { 330.0f32 } else { 220.0f32 };
                            let env = (std::f32::consts::PI * 3.0 * t).sin().abs();
                            f[i] = (9000.0f32 * env * (std::f32::consts::TAU * pitch * t).sin()) as i16;
                            fake_t += 1;
                        }
                        core.capture(&f, now);
                    }
                    core.mix(&mut out_buf[j], now);
                    out_hdr[j].flags &= !WHDR_DONE;
                    unsafe {
                        waveOutWrite(wo, &mut out_hdr[j], HDR);
                    }
                }
            }
        }
        unsafe {
            if wi != 0 {
                waveInStop(wi);
                waveInReset(wi);
                for i in 0..N_IN {
                    waveInUnprepareHeader(wi, &mut in_hdr[i], HDR);
                }
                waveInClose(wi);
            }
            if wo != 0 {
                waveOutReset(wo);
                for j in 0..N_OUT {
                    waveOutUnprepareHeader(wo, &mut out_hdr[j], HDR);
                }
                waveOutClose(wo);
            }
        }
    }

    pub fn start_devices(core: Arc<Core>, log: Logger) -> bool {
        let g = globals();
        if g.run.swap(true, Ordering::SeqCst) {
            return true;
        }
        *g.core.lock().unwrap() = Some(core.clone());
        *g.log.lock().unwrap() = Some(log.clone());
        let handle = std::thread::spawn(move || device_loop(core, log));
        *g.thread.lock().unwrap() = Some(handle);
        true
    }

    pub fn stop_devices() {
        let g = globals();
        if !g.run.swap(false, Ordering::SeqCst) {
            return;
        }
        let handle = g.thread.lock().unwrap().take();
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }

    pub fn restart_devices() {
        let g = globals();
        let core = g.core.lock().unwrap().clone();
        let log = g.log.lock().unwrap().clone();
        if let (Some(core), Some(log)) = (core, log) {
            stop_devices();
            start_devices(core, log);
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::{Core, Device, Logger};
    use std::sync::Arc;

    pub fn devices(_microphones: bool) -> Vec<Device> {
        Vec::new()
    }

    pub fn start_devices(_core: Arc<Core>, _log: Logger) -> bool {
        false
    }

    pub fn stop_devices() {}

    pub fn restart_devices() {}
}

pub use platform::{devices, restart_devices, start_devices, stop_devices};

#[cfg(test)]
mod tests {
    use super::*;

    fn tone_frame(phase: &mut f64, amplitude: f64) -> [i16; FRAME] {
        let mut out = [0i16; FRAME];
        for sample in out.iter_mut() {
            *sample = (amplitude * phase.sin()) as i16;
            *phase += 2.0 * std::f64::consts::PI * 440.0 / RATE as f64;
        }
        out
    }

    fn talk(now: &mut u64, a: &Core, b: &Core, frames: usize) -> Vec<i16> {
        let mut phase = 0f64;
        let mut heard = Vec::new();
        let mut out = [0i16; FRAME * 2];
        for _ in 0..frames + 15 {
            *now += 20;
            if heard.len() / FRAME < frames {
                let tone = tone_frame(&mut phase, 9000.0);
                a.transmit_for(*now, 40);
                a.capture(&tone, *now);
                for frame in a.take_outgoing() {
                    b.on_from(1, frame.seq, frame.range, &frame.data, *now);
                }
            }
            b.mix(&mut out, *now);
            for i in 0..FRAME {
                heard.push(out[2 * i]);
            }
        }
        heard
    }

    fn tone_hz_and_level(heard: &[i16]) -> (f64, f64) {
        let mut crossings = 0i64;
        let mut sum = 0f64;
        let mut loud = 0f64;
        let mut b = 0;
        while b + FRAME <= heard.len() {
            let mut e = 0f64;
            let mut c = 0i64;
            for i in b..b + FRAME {
                let x = f64::from(heard[i]);
                e += x * x;
                if i > b && (heard[i - 1] < 0) != (heard[i] < 0) {
                    c += 1;
                }
            }
            sum += e;
            if (e / FRAME as f64).sqrt() > 500.0 {
                crossings += c;
                loud += 1.0;
            }
            b += FRAME;
        }
        let level = (sum / heard.len().max(1) as f64).sqrt();
        if loud < 10.0 {
            return (0.0, level);
        }
        (crossings as f64 / (loud * FRAME as f64 / RATE as f64) / 2.0, level)
    }

    #[test]
    fn microphone_is_not_played_back_unless_asked_and_the_chime_plays_and_stops() {
        let c = Core::new();
        let mut mic = [0i16; FRAME];
        for (i, sample) in mic.iter_mut().enumerate() {
            *sample = (8000.0 * (i as f64 * 0.0576).sin()) as i16;
        }
        let mut out = [0i16; FRAME * 2];
        c.capture(&mic, 1);
        c.mix(&mut out, 1);
        assert!(out.iter().all(|&x| x == 0));
        c.set_monitor(true);
        c.capture(&mic, 2);
        c.mix(&mut out, 2);
        assert_eq!(out[200], mic[100]);
        assert_eq!(out[201], mic[100]);
        c.set_monitor(false);
        c.test_sound();
        let mut frames = 0;
        let mut loud = 0i16;
        while c.test_sound_playing() && frames < 100 {
            c.mix(&mut out, 3);
            frames += 1;
            for &x in out.iter() {
                if x > loud {
                    loud = x;
                }
            }
        }
        assert!((30..=36).contains(&frames), "{frames}");
        assert!(loud > 8000, "{loud}");
    }

    #[test]
    fn open_mic_vad_transmits_and_mute_suppresses_it() {
        let c = Core::new();
        c.set_open_mic(true);
        c.set_vad_level(0.02);
        let mut phase = 0f64;
        let loud = tone_frame(&mut phase, 9000.0);
        c.capture(&loud, 1_000);
        assert_eq!(c.take_outgoing().len(), 1);
        assert!(c.mic_level() > 0.1);
        assert!(c.transmitting(1_100));
        let silent = [0i16; FRAME];
        c.capture(&silent, 1_400);
        assert!(c.take_outgoing().is_empty());
        c.set_muted(true);
        c.transmit_for(1_500, 500);
        c.capture(&loud, 1_500);
        assert!(c.take_outgoing().is_empty());
        c.set_muted(false);
        c.capture(&loud, 1_510);
        assert_eq!(c.take_outgoing().len(), 1);
    }

    #[test]
    fn push_to_talk_respects_listen_only_and_carries_the_route() {
        let c = Core::new();
        c.set_route(Route {
            flags: 0,
            range: 7.5,
            channels: vec![4, 5],
            players: vec![9, 10],
        });
        let mut phase = 0f64;
        let tone = tone_frame(&mut phase, 8000.0);
        c.transmit_for(100, 40);
        c.capture(&tone, 100);
        let outgoing = c.take_outgoing();
        assert_eq!(outgoing.len(), 1);
        let frame = &outgoing[0];
        assert_eq!(frame.seq, 0);
        assert_eq!(frame.flags, 0);
        assert_eq!(frame.range, 7.5);
        assert_eq!(frame.channels, vec![4, 5]);
        assert_eq!(frame.players, vec![9, 10]);
        assert!(!frame.data.is_empty());
        assert!(frame.data.len() <= MAX_DATA);
        assert!(c.self_talking(100));
        assert!(!c.self_talking(350));
        c.set_listen_only(true);
        c.transmit_for(500, 1_000);
        c.capture(&tone, 500);
        assert!(c.take_outgoing().is_empty());
        assert!(!c.self_talking(500));
    }

    #[test]
    fn opus_round_trip_delivers_a_440_hz_tone() {
        let a = Core::new();
        let b = Core::new();
        let mut now = 1_000u64;
        let heard = talk(&mut now, &a, &b, 100);
        let (hz, level) = tone_hz_and_level(&heard);
        assert!(hz > 400.0 && hz < 480.0, "{hz}");
        assert!(level > 1000.0, "{level}");
        assert!(a.frames_sent() >= 90);
        assert!(b.frames_played() >= 80);
        assert!(b.talking(1, now - 300) || b.frames_played() > 80);
        assert!(a.take_outgoing().is_empty());
    }

    #[test]
    fn packet_loss_uses_concealment_and_frames_made_up_are_counted() {
        let a = Core::new();
        let b = Core::new();
        let mut now = 2_000u64;
        let mut phase = 0f64;
        let mut heard = Vec::new();
        let mut out = [0i16; FRAME * 2];
        let frames = 150;
        let mut produced = 0;
        for f in 0..frames + 25 {
            now += 20;
            if f < frames {
                let tone = tone_frame(&mut phase, 9000.0);
                a.transmit_for(now, 40);
                a.capture(&tone, now);
                for frame in a.take_outgoing() {
                    if f % 5 != 2 {
                        b.on_from(1, frame.seq, frame.range, &frame.data, now);
                    }
                    produced += 1;
                }
            }
            b.mix(&mut out, now);
            for i in 0..FRAME {
                heard.push(out[2 * i]);
            }
        }
        let (hz, level) = tone_hz_and_level(&heard);
        assert!(produced > 100);
        assert!(b.frames_lost() > 0);
        assert!((hz > 380.0 && hz < 500.0) || level > 1000.0);
    }

    #[test]
    fn ack_and_mute_follow_the_speaker_lifecycle() {
        let c = Core::new();
        c.on_ack(7, 3, ACK_MUTED, 12_345);
        let ack = c.ack();
        assert_eq!(ack, Ack { at: 12_345, seq: 7, heard_by: 3, muted: true });
        c.on_ack(8, 0, 0, 12_400);
        assert!(!c.ack().muted);
        assert_eq!(c.ack().heard_by, 0);

        let packet = [0x78u8, 0x01, 0x02];
        c.on_from(2, 1, 10.0, &packet, 1_000);
        assert!(c.talking(2, 1_249));
        assert!(!c.talking(2, 1_250));
        assert_eq!(c.speakers(), vec![(2, 10.0)]);
        c.place(2, &Placement { gain: 0.5, pan: 0.25, radio: true });
        c.mute_speaker(2, "Bob");
        assert!(c.speakers().is_empty());
        c.on_from(2, 2, 10.0, &packet, 1_100);
        assert!(!c.talking(2, 1_100));
        let mut roster = BTreeMap::new();
        roster.insert(2u16, "Bob".to_string());
        c.update_roster(&roster);
        c.unmute_speaker(2);
        c.on_from(2, 2, 10.0, &packet, 1_100);
        assert!(c.talking(2, 1_100));
        c.mute_speaker(2, "Bob");
        roster.insert(2, "Bobby".to_string());
        c.update_roster(&roster);
        c.on_from(2, 3, 9.0, &packet, 1_200);
        assert!(c.talking(2, 1_200));
        c.reset_session();
        assert!(c.speakers().is_empty());
    }

    #[test]
    fn scripted_voice_applies_targets_overrides_radios_and_state_reports_voice() {
        let mut sc = Scripted::default();
        let mut targets = BTreeMap::new();
        targets.insert(2, Target { channels: vec![5, 4, 4], players: vec![9, 7, 9] });
        let mut overrides = BTreeMap::new();
        overrides.insert(3, 0.6);
        overrides.insert(4, -1.0);
        sc.apply(&ScriptVoice {
            channel: 4,
            listens: vec![6, 5, 6],
            targets,
            target: 2,
            proximity: 12.5,
            muted: true,
            overrides,
            radios: vec![7, 8, 7],
        });
        assert!(sc.active);
        assert_eq!(sc.channel, 4);
        assert_eq!(sc.listens, vec![5, 6]);
        assert!(sc.has_target);
        assert_eq!(sc.target_channels, vec![4, 5]);
        assert_eq!(sc.target_players, vec![7, 9]);
        assert_eq!(sc.proximity, 12.5);
        assert!(sc.muted);
        assert_eq!(sc.overrides.get(&3), Some(&0.6));
        assert!(!sc.overrides.contains_key(&4));
        assert_eq!(sc.radio.iter().copied().collect::<Vec<_>>(), vec![7, 8]);
        sc.apply(&ScriptVoice { target: 3, ..ScriptVoice::default() });
        assert!(sc.active);
        assert!(!sc.has_target);
        assert!(sc.target_channels.is_empty() && sc.target_players.is_empty());
        sc.deactivate();
        assert!(!sc.active);

        let c = Core::new();
        c.set_open_mic(true);
        c.set_vad_level(0.02);
        c.transmit_for(1_000, 40);
        let tone = [9_000i16; FRAME];
        c.capture(&tone, 1_000);
        c.on_ack(7, 2, ACK_MUTED, 1_234);
        let s = c.state(true, Mode::Open, "N", true, 1_010);
        assert!(s.on);
        assert!(s.talking);
        assert_eq!(s.mode, Mode::Open);
        assert_eq!(s.key, "N");
        assert!(s.level > 0.0);
        assert!(!s.monitor);
        assert!(s.muted);
        assert_eq!(s.ack_at, 1_234);
        assert_eq!(s.now, 1_010);
        assert_eq!(s.heard_by, 2);
        assert!(s.server_muted);
        let muted = c.state(true, Mode::Open, "N", false, 1_010);
        assert!(muted.talking);
        c.set_muted(true);
        assert!(!c.state(true, Mode::Open, "N", false, 1_010).talking);
        assert!(!c.state(false, Mode::Open, "N", false, 1_010).talking);
        let _ = c.take_outgoing();
    }

    #[test]
    fn devices_configuration_is_kept() {
        let c = Core::new();
        c.set_devices("in-id", "out-id");
        assert_eq!(c.device_ids(), ("in-id".to_string(), "out-id".to_string()));
        assert_eq!(c.mic_state(), 0);
        assert_eq!(c.speaker_state(), 0);
        assert_eq!(Mode::parse("listen").name(), "listen");
        assert_eq!(Mode::parse("open").name(), "open");
        assert_eq!(Mode::parse("ptt").name(), "ptt");
        assert_eq!(Mode::parse("anything").name(), "ptt");
        assert_eq!(input_source(true, true), InputSource::None);
        assert_eq!(input_source(false, true), InputSource::TestTone);
        assert_eq!(input_source(false, false), InputSource::Microphone);
    }
}
