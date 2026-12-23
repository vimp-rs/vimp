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

fn ini_seconds(ini: Option<&Ini>, key: &str, default: &str, lo: i32, hi: i32) -> u64 {
    let raw = option_value(ini, key).unwrap_or_else(|| default.to_string());
    atoi(&raw).clamp(lo, hi) as u64 * 1000
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientOptions {
    pub server: String,
    pub name: String,
    pub password: String,
    pub conn_lost_after_ms: u64,
    pub conn_lost_countdown_ms: u64,
}

impl Default for ClientOptions {
    fn default() -> Self {
        ClientOptions {
            server: DEFAULT_SERVER.to_string(),
            name: computer_name(),
            password: String::new(),
            conn_lost_after_ms: 3000,
            conn_lost_countdown_ms: 15000,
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
        ClientOptions {
            server,
            name,
            password,
            conn_lost_after_ms,
            conn_lost_countdown_ms,
        }
    }

    pub fn runtime_config(&self) -> RuntimeConfig {
        let mut config = RuntimeConfig::new(self.name.clone());
        config.client.password = self.password.clone();
        config.conn_lost_after_ms = self.conn_lost_after_ms;
        config.conn_lost_countdown_ms = self.conn_lost_countdown_ms;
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
}
