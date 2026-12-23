use std::collections::BTreeMap;
use std::fmt;
use std::net::{SocketAddr, ToSocketAddrs};
use std::path::Path;

use crate::runtime::RuntimeConfig;

pub const DEFAULT_PORT: u16 = 7788;
pub const DEFAULT_SERVER: &str = "127.0.0.1:7788";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EndpointError {
    Empty,
    Port,
    Resolve(String),
}

impl fmt::Display for EndpointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EndpointError::Empty => f.write_str("no server address"),
            EndpointError::Port => f.write_str("the port is not a number from 0 to 65535"),
            EndpointError::Resolve(msg) => write!(f, "cannot resolve {msg}"),
        }
    }
}

impl std::error::Error for EndpointError {}

pub fn parse_endpoint(server: &str, default_port: u16) -> Result<(String, u16), EndpointError> {
    let server = server.trim();
    if server.is_empty() {
        return Err(EndpointError::Empty);
    }
    if let Some(rest) = server.strip_prefix('[') {
        let Some(end) = rest.find(']') else {
            return Err(EndpointError::Empty);
        };
        let host = &rest[..end];
        if host.is_empty() {
            return Err(EndpointError::Empty);
        }
        let tail = &rest[end + 1..];
        if tail.is_empty() {
            return Ok((host.to_string(), default_port));
        }
        let Some(port) = tail.strip_prefix(':') else {
            return Err(EndpointError::Port);
        };
        let port = port.parse::<u16>().map_err(|_| EndpointError::Port)?;
        return Ok((host.to_string(), port));
    }
    let colons = server.bytes().filter(|&b| b == b':').count();
    if colons == 1 {
        let Some((host, port)) = server.split_once(':') else {
            return Err(EndpointError::Empty);
        };
        if host.is_empty() {
            return Err(EndpointError::Empty);
        }
        let port = port.parse::<u16>().map_err(|_| EndpointError::Port)?;
        Ok((host.to_string(), port))
    } else {
        Ok((server.to_string(), default_port))
    }
}

pub fn resolve_endpoint(server: &str) -> Result<SocketAddr, EndpointError> {
    let (host, port) = parse_endpoint(server, DEFAULT_PORT)?;
    let mut addrs = (host.as_str(), port)
        .to_socket_addrs()
        .map_err(|e| EndpointError::Resolve(format!("{server}: {e}")))?;
    addrs.next().ok_or_else(|| EndpointError::Resolve(server.to_string()))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ini {
    sections: BTreeMap<String, BTreeMap<String, String>>,
}

fn unquote(value: &str) -> String {
    let v = value.trim();
    let bytes = v.as_bytes();
    if bytes.len() >= 2 {
        let first = bytes[0];
        let last = bytes[bytes.len() - 1];
        if (first == b'"' && last == b'"') || (first == b'\'' && last == b'\'') {
            return v[1..v.len() - 1].to_string();
        }
    }
    v.to_string()
}

impl Ini {
    pub fn parse(text: &str) -> Ini {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut sections: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        let mut current: Option<String> = None;
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if let Some(inner) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                let name = inner.trim().to_ascii_lowercase();
                if !name.is_empty() {
                    current = Some(name);
                }
                continue;
            }
            let Some(section) = &current else {
                continue;
            };
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim().to_ascii_lowercase();
            if key.is_empty() {
                continue;
            }
            sections.entry(section.clone()).or_default().insert(key, unquote(value));
        }
        Ini { sections }
    }

    pub fn read(path: &Path) -> Option<Ini> {
        let bytes = std::fs::read(path).ok()?;
        Some(Ini::parse(&String::from_utf8_lossy(&bytes)))
    }

    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        let section = section.to_ascii_lowercase();
        let key = key.to_ascii_lowercase();
        self.sections.get(&section).and_then(|s| s.get(&key)).map(String::as_str)
    }
}

pub fn env_override(key: &str) -> Option<String> {
    let name = format!("VIMP_{}", key.to_ascii_uppercase());
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

pub fn option_value(ini: Option<&Ini>, key: &str) -> Option<String> {
    if let Some(v) = env_override(key) {
        return Some(v);
    }
    ini.and_then(|i| i.get("vimp", key)).map(str::to_string)
}

fn computer_name() -> String {
    std::env::var("COMPUTERNAME")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "Player".to_string())
}

fn atoi(text: &str) -> i32 {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let mut sign = 1i64;
    if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
        if bytes[i] == b'-' {
            sign = -1;
        }
        i += 1;
    }
    let mut value = 0i64;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        value = (value * 10 + i64::from(bytes[i] - b'0')).min(i64::from(i32::MAX) + 1);
        i += 1;
    }
    (sign * value).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

fn atof(text: &str) -> f64 {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let start = i;
    if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
        i += 1;
    }
    let mut digits = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        digits = true;
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            digits = true;
            i += 1;
        }
    }
    if digits && i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mark = i;
        i += 1;
        if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
            i += 1;
        }
        let exp_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_start {
            i = mark;
        }
    }
    if !digits {
        return 0.0;
    }
    text[start..i].parse::<f64>().unwrap_or(0.0)
}

fn ini_seconds(ini: Option<&Ini>, key: &str, default: &str, lo: i32, hi: i32) -> u64 {
    let raw = option_value(ini, key).unwrap_or_else(|| default.to_string());
    atoi(&raw).clamp(lo, hi) as u64 * 1000
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClientOptions {
    pub server: String,
    pub name: String,
    pub password: String,
    pub conn_lost_after_ms: u64,
    pub conn_lost_countdown_ms: u64,
    pub tag_height: f32,
    pub pause_hide_hud: bool,
    pub pause_keep_running: bool,
    pub pause_world_runs: bool,
    pub pause_block: bool,
    pub players_key: String,
    pub pad: String,
    pub voice: bool,
    pub voice_key: String,
    pub voice_mode: String,
    pub voice_volume: f32,
    pub mic_gain: f32,
    pub voice_vad: f32,
    pub voice_input_device: String,
    pub voice_output_device: String,
    pub voice_test_tone: bool,
}

impl Default for ClientOptions {
    fn default() -> Self {
        ClientOptions {
            server: DEFAULT_SERVER.to_string(),
            name: computer_name(),
            password: String::new(),
            conn_lost_after_ms: 3000,
            conn_lost_countdown_ms: 15000,
            tag_height: 1.0,
            pause_hide_hud: true,
            pause_keep_running: true,
            pause_world_runs: true,
            pause_block: true,
            players_key: "F3".to_string(),
            pad: String::new(),
            voice: true,
            voice_key: "N".to_string(),
            voice_mode: "ptt".to_string(),
            voice_volume: 1.0,
            mic_gain: 1.0,
            voice_vad: 0.02,
            voice_input_device: String::new(),
            voice_output_device: String::new(),
            voice_test_tone: false,
        }
    }
}

impl ClientOptions {
    pub fn load(ini_path: Option<&Path>) -> ClientOptions {
        let ini = ini_path.and_then(Ini::read);
        Self::from_ini(ini.as_ref())
    }

    pub fn from_ini(ini: Option<&Ini>) -> ClientOptions {
        let server = option_value(ini, "server")
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_SERVER.to_string());
        let raw_name = option_value(ini, "name").unwrap_or_default();
        let name = if raw_name.trim().is_empty() {
            computer_name()
        } else {
            raw_name
        };
        let password = option_value(ini, "password").unwrap_or_default();
        let conn_lost_after_ms = ini_seconds(ini, "conn_lost_after", "3", 0, 60);
        let conn_lost_countdown_ms = ini_seconds(ini, "conn_lost_countdown", "15", 1, 300);
        let tag_height = option_value(ini, "tag_height")
            .map(|raw| atof(&raw) as f32)
            .filter(|value| value.is_finite() && *value > 0.0)
            .unwrap_or(1.0);
        let pause_hide_hud = option_value(ini, "pause_hide_hud").map(|raw| raw != "0").unwrap_or(true);
        let pause_keep_running = option_value(ini, "pause_keep_running").map(|raw| raw != "0").unwrap_or(true);
        let pause_world_runs = option_value(ini, "pause_world_runs").map(|raw| raw != "0").unwrap_or(true);
        let pause_block = option_value(ini, "pause_block").map(|raw| raw != "0").unwrap_or(true);
        let players_key = option_value(ini, "players_key").unwrap_or_else(|| "F3".to_string());
        let pad = option_value(ini, "pad").unwrap_or_default();
        let voice = option_value(ini, "voice").map(|raw| raw != "0").unwrap_or(true);
        let voice_key = option_value(ini, "voice_key").unwrap_or_else(|| "N".to_string());
        let voice_mode = option_value(ini, "voice_mode").unwrap_or_else(|| "ptt".to_string());
        let voice_volume = atof(&option_value(ini, "voice_volume").unwrap_or_else(|| "1".to_string())) as f32;
        let mic_gain = atof(&option_value(ini, "mic_gain").unwrap_or_else(|| "1".to_string())) as f32;
        let voice_vad = atof(&option_value(ini, "voice_vad").unwrap_or_else(|| "0.02".to_string())) as f32;
        let voice_input_device = option_value(ini, "voice_input_device").unwrap_or_default();
        let voice_output_device = option_value(ini, "voice_output_device").unwrap_or_default();
        let voice_test_tone = option_value(ini, "voice_test_tone").is_some_and(|raw| raw == "1");
        ClientOptions {
            server,
            name,
            password,
            conn_lost_after_ms,
            conn_lost_countdown_ms,
            tag_height,
            pause_hide_hud,
            pause_keep_running,
            pause_world_runs,
            pause_block,
            players_key,
            pad,
            voice,
            voice_key,
            voice_mode,
            voice_volume,
            mic_gain,
            voice_vad,
            voice_input_device,
            voice_output_device,
            voice_test_tone,
        }
    }

    pub fn list_key_vk(&self) -> i32 {
        let vk = vimp_ui::key_by_name(&self.players_key);
        if vk != 0 {
            vk
        } else {
            0x72
        }
    }

    pub fn runtime_config(&self) -> RuntimeConfig {
        let mut config = RuntimeConfig::new(self.name.clone());
        config.client.password = self.password.clone();
        config.conn_lost_after_ms = self.conn_lost_after_ms;
        config.conn_lost_countdown_ms = self.conn_lost_countdown_ms;
        config.tag_height = self.tag_height;
        config.pause_hide_hud = self.pause_hide_hud;
        config.pause_keep_running = self.pause_keep_running;
        config.pause_world_runs = self.pause_world_runs;
        config.pause_block = self.pause_block;
        config.list_key_vk = self.list_key_vk();
        config.voice = self.voice;
        let vk = vimp_ui::key_by_name(&self.voice_key);
        config.voice_key_vk = if vk != 0 { vk } else { i32::from(b'N') };
        config.voice_mode = crate::voice::Mode::parse(&self.voice_mode);
        config.voice_volume = self.voice_volume;
        config.mic_gain = self.mic_gain;
        config.voice_vad = self.voice_vad;
        config.voice_input_device = self.voice_input_device.clone();
        config.voice_output_device = self.voice_output_device.clone();
        config.voice_test_tone = self.voice_test_tone;
        config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_parsing_matches_the_legacy_socket_rules() {
        assert_eq!(parse_endpoint("play.example:9001", 7788).unwrap(), ("play.example".into(), 9001));
        assert_eq!(parse_endpoint("play.example", 7788).unwrap(), ("play.example".into(), 7788));
        assert_eq!(parse_endpoint(" 127.0.0.1:7788 ", 7788).unwrap(), ("127.0.0.1".into(), 7788));
        assert_eq!(parse_endpoint("[::1]:9000", 7788).unwrap(), ("::1".into(), 9000));
        assert_eq!(parse_endpoint("[::1]", 7788).unwrap(), ("::1".into(), 7788));
        assert_eq!(parse_endpoint("2001:db8::1", 7788).unwrap(), ("2001:db8::1".into(), 7788));
        assert_eq!(parse_endpoint("", 7788), Err(EndpointError::Empty));
        assert_eq!(parse_endpoint("   ", 7788), Err(EndpointError::Empty));
        assert_eq!(parse_endpoint("host:notaport", 7788), Err(EndpointError::Port));
        assert_eq!(parse_endpoint("host:99999", 7788), Err(EndpointError::Port));
        assert_eq!(parse_endpoint("[::1]x", 7788), Err(EndpointError::Port));
        assert_eq!(resolve_endpoint("127.0.0.1:7788").unwrap(), "127.0.0.1:7788".parse().unwrap());
        assert!(matches!(resolve_endpoint("127.0.0.1:x"), Err(EndpointError::Port)));
    }

    #[test]
    fn ini_parsing_is_case_insensitive_and_unquotes_values() {
        let ini = Ini::parse(
            "\u{feff}; comment\n[other]\nserver=wrong\n[vimp]\nServer = \"play.example:9001\"\nname=Ana\npassword='secret'\n# note\nnum=1\n",
        );
        assert_eq!(ini.get("vimp", "server"), Some("play.example:9001"));
        assert_eq!(ini.get("VIMP", "NAME"), Some("Ana"));
        assert_eq!(ini.get("vimp", "password"), Some("secret"));
        assert_eq!(ini.get("vimp", "num"), Some("1"));
        assert_eq!(ini.get("vimp", "missing"), None);
        assert_eq!(ini.get("other", "server"), Some("wrong"));
        let opts = ClientOptions::from_ini(Some(&ini));
        assert_eq!(opts.server, "play.example:9001");
        assert_eq!(opts.name, "Ana");
        assert_eq!(opts.password, "secret");
        let config = opts.runtime_config();
        assert_eq!(config.client.name, "Ana");
        assert_eq!(config.client.password, "secret");
    }

    #[test]
    fn client_options_defaults_fill_empty_values() {
        let ini = Ini::parse("[vimp]\nserver=\nname=\npassword=\n");
        let opts = ClientOptions::from_ini(Some(&ini));
        assert_eq!(opts.server, DEFAULT_SERVER);
        assert!(!opts.name.is_empty());
        assert_eq!(opts.password, "");
        let none = ClientOptions::from_ini(None);
        assert_eq!(none.server, DEFAULT_SERVER);
        assert!(!none.name.is_empty());
    }

    #[test]
    fn connection_lost_ini_options_clamp_and_reach_runtime_config() {
        let ini = Ini::parse("[vimp]\nconn_lost_after=7\nconn_lost_countdown=25\n");
        let opts = ClientOptions::from_ini(Some(&ini));
        assert_eq!(opts.conn_lost_after_ms, 7000);
        assert_eq!(opts.conn_lost_countdown_ms, 25000);
        let config = opts.runtime_config();
        assert_eq!(config.conn_lost_after_ms, 7000);
        assert_eq!(config.conn_lost_countdown_ms, 25000);

        let ini = Ini::parse("[vimp]\nconn_lost_after=500\nconn_lost_countdown=0\n");
        let opts = ClientOptions::from_ini(Some(&ini));
        assert_eq!(opts.conn_lost_after_ms, 60000);
        assert_eq!(opts.conn_lost_countdown_ms, 1000);

        let ini = Ini::parse("[vimp]\nconn_lost_after=-5\nconn_lost_countdown=999\n");
        let opts = ClientOptions::from_ini(Some(&ini));
        assert_eq!(opts.conn_lost_after_ms, 0);
        assert_eq!(opts.conn_lost_countdown_ms, 300000);

        let ini = Ini::parse("[vimp]\nconn_lost_after=abc\nconn_lost_countdown=12x\n");
        let opts = ClientOptions::from_ini(Some(&ini));
        assert_eq!(opts.conn_lost_after_ms, 0);
        assert_eq!(opts.conn_lost_countdown_ms, 12000);

        let defaults = ClientOptions::from_ini(None);
        assert_eq!(defaults.conn_lost_after_ms, 3000);
        assert_eq!(defaults.conn_lost_countdown_ms, 15000);
    }

    #[test]
    fn hud_ini_options_parse_tag_height_pause_hide_and_players_key() {
        let ini = Ini::parse("[vimp]\ntag_height=1.8\npause_hide_hud=0\nplayers_key=t\n");
        let opts = ClientOptions::from_ini(Some(&ini));
        assert!((opts.tag_height - 1.8).abs() < 1e-6);
        assert!(!opts.pause_hide_hud);
        assert_eq!(opts.players_key, "t");
        assert_eq!(opts.list_key_vk(), i32::from(b'T'));
        let config = opts.runtime_config();
        assert!((config.tag_height - 1.8).abs() < 1e-6);
        assert!(!config.pause_hide_hud);
        assert_eq!(config.list_key_vk, i32::from(b'T'));

        let bad_key = Ini::parse("[vimp]\nplayers_key=ctrl\n");
        let opts = ClientOptions::from_ini(Some(&bad_key));
        assert_eq!(opts.list_key_vk(), 0x72);

        let broken_height = Ini::parse("[vimp]\ntag_height=-2\n");
        assert_eq!(ClientOptions::from_ini(Some(&broken_height)).tag_height, 1.0);
        let trailing = Ini::parse("[vimp]\ntag_height=2.5m\npause_hide_hud=yes\nplayers_key=enter\n");
        let opts = ClientOptions::from_ini(Some(&trailing));
        assert!((opts.tag_height - 2.5).abs() < 1e-6);
        assert!(opts.pause_hide_hud);
        assert_eq!(opts.list_key_vk(), 0x0D);

        let defaults = ClientOptions::from_ini(None);
        assert_eq!(defaults.tag_height, 1.0);
        assert!(defaults.pause_hide_hud);
        assert_eq!(defaults.list_key_vk(), 0x72);
        assert_eq!(vimp_ui::key_ini_name(defaults.runtime_config().list_key_vk), "F3");
    }

    #[test]
    fn pause_options_default_on_and_map_to_runtime_config() {
        let defaults = ClientOptions::from_ini(None);
        assert!(defaults.pause_keep_running);
        assert!(defaults.pause_world_runs);
        assert!(defaults.pause_block);
        let config = defaults.runtime_config();
        assert!(config.pause_keep_running);
        assert!(config.pause_world_runs);
        assert!(config.pause_block);

        let ini = Ini::parse(
            "[vimp]\npause_keep_running=0\npause_world_runs=0\npause_block=0\n",
        );
        let opts = ClientOptions::from_ini(Some(&ini));
        assert!(!opts.pause_keep_running);
        assert!(!opts.pause_world_runs);
        assert!(!opts.pause_block);
        let config = opts.runtime_config();
        assert!(!config.pause_keep_running);
        assert!(!config.pause_world_runs);
        assert!(!config.pause_block);

        let defaults = RuntimeConfig::new("Ana");
        assert!(defaults.pause_keep_running);
        assert!(defaults.pause_world_runs);
        assert!(defaults.pause_block);
    }

    #[test]
    fn voice_options_load_from_ini_and_fall_back_on_unknown_values() {
        let defaults = ClientOptions::from_ini(None);
        assert!(defaults.voice);
        assert_eq!(defaults.voice_key, "N");
        assert_eq!(defaults.voice_mode, "ptt");
        assert_eq!(defaults.voice_volume, 1.0);
        assert_eq!(defaults.mic_gain, 1.0);
        assert_eq!(defaults.voice_vad, 0.02);
        assert!(defaults.voice_input_device.is_empty());
        assert!(defaults.voice_output_device.is_empty());
        assert!(!defaults.voice_test_tone);
        let config = defaults.runtime_config();
        assert!(config.voice);
        assert_eq!(config.voice_key_vk, 0x4E);
        assert_eq!(config.voice_mode, crate::voice::Mode::Ptt);
        assert_eq!(config.voice_volume, 1.0);
        assert_eq!(config.mic_gain, 1.0);
        assert_eq!(config.voice_vad, 0.02);
        assert!(config.voice_input_device.is_empty());
        assert!(config.voice_output_device.is_empty());
        assert!(!config.voice_test_tone);

        let ini = Ini::parse(
            "[vimp]\nvoice=0\nvoice_key=F9\nvoice_mode=open\nvoice_volume=0.6\nmic_gain=1.5\nvoice_vad=0.05\nvoice_input_device=in-1\nvoice_output_device=out-2\nvoice_test_tone=1\n",
        );
        let config = ClientOptions::from_ini(Some(&ini)).runtime_config();
        assert!(!config.voice);
        assert_eq!(config.voice_key_vk, 0x78);
        assert_eq!(config.voice_mode, crate::voice::Mode::Open);
        assert!((config.voice_volume - 0.6).abs() < 1e-6);
        assert!((config.mic_gain - 1.5).abs() < 1e-6);
        assert!((config.voice_vad - 0.05).abs() < 1e-6);
        assert_eq!(config.voice_input_device, "in-1");
        assert_eq!(config.voice_output_device, "out-2");
        assert!(config.voice_test_tone);

        let numeric = Ini::parse("[vimp]\nvoice_key=20\nvoice_mode=listen\n");
        let config = ClientOptions::from_ini(Some(&numeric)).runtime_config();
        assert_eq!(config.voice_key_vk, 20);
        assert_eq!(config.voice_mode, crate::voice::Mode::Listen);

        let bad = Ini::parse("[vimp]\nvoice_key=bogus\nvoice_mode=nonsense\n");
        let config = ClientOptions::from_ini(Some(&bad)).runtime_config();
        assert_eq!(config.voice_key_vk, 0x4E);
        assert_eq!(config.voice_mode, crate::voice::Mode::Ptt);
    }

    #[test]
    fn pad_option_defaults_empty_and_reads_ini() {
        let defaults = ClientOptions::from_ini(None);
        assert_eq!(defaults.pad, "");
        let ini = Ini::parse("[vimp]\npad=2\n");
        assert_eq!(ClientOptions::from_ini(Some(&ini)).pad, "2");
        let ini = Ini::parse("[vimp]\npad=none\n");
        assert_eq!(ClientOptions::from_ini(Some(&ini)).pad, "none");
    }
}
