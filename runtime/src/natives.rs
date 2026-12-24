use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use mlua::Value;

use crate::speclists::joaat;

const SOURCE: &str = include_str!("../../client/natives_fivem.inc");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeDef {
    pub name: &'static str,
    pub id: u64,
    pub ret: u8,
    pub args: &'static str,
}

struct Tables {
    defs: Vec<NativeDef>,
    by_name: BTreeMap<&'static str, usize>,
    by_id: HashMap<u64, usize>,
}

fn parse_line(line: &'static str) -> Option<NativeDef> {
    let line = line.trim();
    let rest = line.strip_prefix('{')?;
    let (name, rest) = parse_quoted(rest)?;
    let rest = rest.trim_start().strip_prefix(',')?.trim_start();
    let rest = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X"))?;
    let end = rest.find("ull")?;
    let id = u64::from_str_radix(&rest[..end], 16).ok()?;
    let rest = rest[end + 3..].trim_start().strip_prefix(',')?.trim_start();
    let rest = rest.strip_prefix('\'')?;
    let ret = *rest.as_bytes().first()?;
    let rest = rest[1..].strip_prefix('\'')?.trim_start().strip_prefix(',')?.trim_start();
    let (args, _) = parse_quoted(rest)?;
    Some(NativeDef { name, id, ret, args })
}

fn parse_quoted(s: &'static str) -> Option<(&'static str, &'static str)> {
    let bytes = s.as_bytes();
    if bytes.first() != Some(&b'"') {
        return None;
    }
    let mut i = 1;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let out = &s[1..i];
            return Some((out, &s[i + 1..]));
        }
        i += 1;
    }
    None
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut defs = Vec::new();
        for line in SOURCE.lines() {
            if let Some(def) = parse_line(line) {
                defs.push(def);
            }
        }
        defs.sort_by(|a, b| a.name.cmp(b.name));
        let mut by_name = BTreeMap::new();
        let mut by_id = HashMap::new();
        for (i, d) in defs.iter().enumerate() {
            by_name.insert(d.name, i);
            by_id.insert(d.id, i);
        }
        Tables { defs, by_name, by_id }
    })
}

pub fn find(name: &str) -> Option<&'static NativeDef> {
    let t = tables();
    let index = *t.by_name.get(name)?;
    Some(&t.defs[index])
}

pub fn find_by_id(id: u64) -> Option<&'static NativeDef> {
    let t = tables();
    let index = *t.by_id.get(&id)?;
    Some(&t.defs[index])
}

pub fn all() -> &'static [NativeDef] {
    &tables().defs
}

pub fn name64(name: &str) -> u64 {
    let rotl = |x: u64, r: u32| (x << r) | (x >> (64 - r));
    let fmix = |mut k: u64| {
        k ^= k >> 33;
        k = k.wrapping_mul(0xff51_afd7_ed55_8ccd);
        k ^= k >> 33;
        k = k.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        k ^= k >> 33;
        k
    };
    let bytes: Vec<u8> = name
        .bytes()
        .map(|c| if c.is_ascii_uppercase() { c + 32 } else { c })
        .collect();
    let len = bytes.len();
    let nblocks = len / 16;
    let c1: u64 = 0x87c3_7b91_1142_53d5;
    let c2: u64 = 0x4cf5_ad43_2745_937f;
    let mut h1: u64 = 0;
    let mut h2: u64 = 0;
    let load = |at: usize, n: usize| -> u64 {
        let mut v = 0u64;
        for i in 0..n {
            v |= (bytes[at + i] as u64) << (8 * i);
        }
        v
    };
    for i in 0..nblocks {
        let mut k1 = load(i * 16, 8);
        let mut k2 = load(i * 16 + 8, 8);
        k1 = k1.wrapping_mul(c1);
        k1 = rotl(k1, 31);
        k1 = k1.wrapping_mul(c2);
        h1 ^= k1;
        h1 = rotl(h1, 27);
        h1 = h1.wrapping_add(h2);
        h1 = h1.wrapping_mul(5).wrapping_add(0x52dc_e729);
        k2 = k2.wrapping_mul(c2);
        k2 = rotl(k2, 33);
        k2 = k2.wrapping_mul(c1);
        h2 ^= k2;
        h2 = rotl(h2, 31);
        h2 = h2.wrapping_add(h1);
        h2 = h2.wrapping_mul(5).wrapping_add(0x3849_5ab5);
    }
    let tail = nblocks * 16;
    let rest = len & 15;
    if rest > 8 {
        let mut k2 = load(tail + 8, rest - 8);
        k2 = k2.wrapping_mul(c2);
        k2 = rotl(k2, 33);
        k2 = k2.wrapping_mul(c1);
        h2 ^= k2;
    }
    if rest > 0 {
        let mut k1 = load(tail, rest.min(8));
        k1 = k1.wrapping_mul(c1);
        k1 = rotl(k1, 31);
        k1 = k1.wrapping_mul(c2);
        h1 ^= k1;
    }
    h1 ^= len as u64;
    h2 ^= len as u64;
    h1 = h1.wrapping_add(h2);
    h2 = h2.wrapping_add(h1);
    h1 = fmix(h1);
    h2 = fmix(h2);
    h1.wrapping_add(h2)
}

pub fn joaat_bytes(bytes: &[u8]) -> u32 {
    let mut h = 0u32;
    for &b in bytes {
        let c = if b.is_ascii_uppercase() { b + 32 } else { b };
        h = h.wrapping_add(c as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h = h.wrapping_add(h << 15);
    h
}

pub fn arg_int(value: &Value) -> u32 {
    match value {
        Value::Boolean(b) => {
            if *b {
                1
            } else {
                0
            }
        }
        Value::Integer(i) => *i as u32,
        Value::Number(n) => (*n as i64) as u32,
        Value::String(s) => joaat_bytes(&s.as_bytes()),
        _ => 0,
    }
}

pub fn arg_hash(value: &Value) -> u64 {
    if let Value::String(s) = value {
        let bytes = s.as_bytes();
        if bytes.len() >= 2 && bytes[0] == b'0' && (bytes[1] == b'x' || bytes[1] == b'X') {
            let mut n = 0usize;
            let mut v = 0u64;
            for &c in &bytes[2..] {
                let d = match c {
                    b'0'..=b'9' => c - b'0',
                    b'a'..=b'f' => c - b'a' + 10,
                    b'A'..=b'F' => c - b'A' + 10,
                    _ => 255,
                };
                if d == 255 || n >= 16 {
                    n = 0;
                    break;
                }
                v = (v << 4) | d as u64;
                n += 1;
            }
            if n >= 9 {
                return v;
            }
        }
    } else if let Value::Integer(i) = value {
        if *i < i32::MIN as i64 || *i > u32::MAX as i64 {
            return *i as u64;
        }
    }
    arg_int(value) as u64
}

pub fn parse_hash_text(text: &str) -> Option<u32> {
    let t = text.trim();
    let (neg, digits) = if let Some(r) = t.strip_prefix('-') { (true, r) } else { (false, t) };
    let value = if let Some(hex) = digits.strip_prefix("0x").or_else(|| digits.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).ok()?
    } else if let Some(hex) = digits.strip_prefix("0X") {
        u64::from_str_radix(hex, 16).ok()?
    } else {
        digits.parse::<u64>().ok()?
    };
    let value = if neg { (value as i64).wrapping_neg() as u64 } else { value };
    Some(value as u32)
}

pub fn map_picture(value: &Value) -> Option<u64> {
    if let Value::Integer(_) = value {
        return Some(arg_hash(value));
    }
    let Value::String(s) = value else { return None };
    let bytes = s.as_bytes();
    if bytes.len() >= 2 && bytes[0] == b'0' && (bytes[1] == b'x' || bytes[1] == b'X') {
        if bytes.len() < 3 || bytes.len() > 18 {
            return None;
        }
        let text = std::str::from_utf8(&bytes[2..]).ok()?;
        return u64::from_str_radix(text, 16).ok();
    }
    if bytes.is_empty() || bytes.len() > 128 || bytes[0].is_ascii_digit() {
        return None;
    }
    if !bytes.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_') {
        return None;
    }
    let text = std::str::from_utf8(&bytes).ok()?;
    Some(name64(text))
}

pub const REFUSED_NATIVES: [u64; 1] = [0x29A3_4B68_232D_56CB];

pub fn refused_native(id: u64) -> bool {
    REFUSED_NATIVES.contains(&id)
}

const WORLD_PREFIXES: [&str; 9] = [
    "SetClock",
    "PauseClock",
    "AddToClockTime",
    "AdvanceClockTime",
    "SetWeather",
    "SetOverrideWeather",
    "ClearOverrideWeather",
    "ClearWeatherTypePersist",
    "SetMillisecondsPerGameMinute",
];

pub fn sets_world(name: &str) -> bool {
    WORLD_PREFIXES.iter().any(|p| name.starts_with(p))
}

pub const SCENARIO_IN_PLACE_HASH: u64 = 0xEDD6_EAB0_ADB4_ABC9;
pub const SCENARIO_AT_POSITION: u64 = 0xCB50_C32E_B2E0_9E03;
pub const ATTACH_ENTITY: u64 = 0x54F8_6920_9464_42C7;
pub const BLIP_ADD_IDS: [u64; 3] = [
    0x0969_2FFD_AAB2_62AC,
    0x2591_839E_DC08_B3D0,
    0x3D69_D139_C1A6_C206,
];
pub const BLIP_RETRY_IDS: [u64; 5] = [
    0xF812_ADA3_8B08_B2CD,
    0x665C_250F_429D_2678,
    0x67B5_3D6E_1226_9B48,
    0x40E9_21D0_99D2_C9B5,
    0xC287_3E90_4FA6_2842,
];
pub const BLIP_FORGET_IDS: [u64; 2] = [0xB855_5AB5_0D3C_3625, 0xC1E3_4A62_5065_B4E0];
pub const PROMPT_DELETE: u64 = 0xB2EC_30A6_FF12_1772;
pub const DELETE_SCENARIO_POINT: u64 = 0xB0A5_FD7C_7E6B_7201;

pub const DOOR_FROM_ENTITY: u64 = 0x00D3_1BCE_4663_9701;
pub const REQUEST_DOOR_FLAGS: u64 = 0x3952_69F1_9E3F_424E;
pub const CLOSE_DOOR: u64 = 0xA1F2_7C0D_57E6_73AA;
pub const CLEAR_DOOR_FLAGS: u64 = 0xADC1_34C2_1B0A_B75D;
pub const SET_DOOR_OPEN_RATIO: u64 = 0xD861_1357_9EC7_9365;
pub const IS_LOCKED_DOOR: u64 = 0x3ADE_A79D_DF95_AD81;
pub const GET_DOOR_OPEN_RATIO: u64 = 0x5682_93CB_26F4_DBBC;

pub const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
pub const SET_ENTITY_AS_MISSION_ENTITY: u64 = 0xF7D1_A791_23E6_3D77;
pub const DELETE_ENTITY: u64 = 0x42E6_5B68_B32C_7387;
pub const GET_ENTITY_MODEL: u64 = 0x6DEF_2C9A_2589_560C;
pub const GET_GROUND_Z: u64 = 0x9CE6_1954_D5D6_3565;
pub const SET_ENTITY_RENDER_TARGETS: u64 = 0x1490_BD4C_B4A1_F498;

pub const WATER_HEIGHT_IDS: [u64; 3] = [
    0xD77E_C096_0357_4DC0,
    0x5D9D_3FC0_230C_96F5,
    0xE1CE_BD1D_D4CB_AE05,
];

pub fn writes_height(id: u64) -> bool {
    WATER_HEIGHT_IDS.contains(&id)
}

pub fn gives_order(def: &NativeDef) -> bool {
    def.ret == b'-'
        && def.args.starts_with('e')
        && (def.name.starts_with("Task") || def.name.starts_with("ClearPedTasks") || def.name == "StopAnimTask")
}

pub fn is_js_file(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() > 3 && b[b.len() - 3..].eq_ignore_ascii_case(&b".js"[..])
}

pub fn is_cs_file(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() > 8 && b[b.len() - 8..].eq_ignore_ascii_case(&b".net.dll"[..])
}

pub fn vk_of(key: &str) -> i32 {
    let k = key.to_ascii_uppercase();
    let b = k.as_bytes();
    if b.len() == 1 && (b[0].is_ascii_uppercase() || b[0].is_ascii_digit()) {
        return b[0] as i32;
    }
    if b.len() >= 2 && b[0] == b'F' && b[1].is_ascii_digit() {
        let n: i32 = k[1..].parse().unwrap_or(0);
        if (1..=24).contains(&n) {
            return 0x70 + n - 1;
        }
    }
    if b.len() == 7 && k.starts_with("NUMPAD") && b[6].is_ascii_digit() {
        return 0x60 + (b[6] - b'0') as i32;
    }
    match k.as_str() {
        "LMENU" => 0xA4,
        "RMENU" => 0xA5,
        "LCONTROL" => 0xA2,
        "RCONTROL" => 0xA3,
        "LSHIFT" => 0xA0,
        "RSHIFT" => 0xA1,
        "TAB" => 0x09,
        "CAPITAL" | "CAPSLOCK" => 0x14,
        "SPACE" => 0x20,
        "RETURN" => 0x0D,
        "ESCAPE" => 0x1B,
        "BACK" => 0x08,
        "INSERT" => 0x2D,
        "DELETE" => 0x2E,
        "HOME" => 0x24,
        "END" => 0x23,
        "PAGEUP" => 0x21,
        "PAGEDOWN" => 0x22,
        "UP" => 0x26,
        "DOWN" => 0x28,
        "LEFT" => 0x25,
        "RIGHT" => 0x27,
        "MULTIPLY" => 0x6A,
        "ADD" => 0x6B,
        "SUBTRACT" => 0x6D,
        "DECIMAL" => 0x6E,
        "DIVIDE" => 0x6F,
        "GRAVE" => 0xC0,
        "MINUS" => 0xBD,
        "EQUALS" | "PLUS" => 0xBB,
        "LBRACKET" => 0xDB,
        "RBRACKET" => 0xDD,
        "SEMICOLON" => 0xBA,
        "APOSTROPHE" => 0xDE,
        "COMMA" => 0xBC,
        "PERIOD" => 0xBE,
        "SLASH" => 0xBF,
        "BACKSLASH" => 0xDC,
        "NUMLOCK" => 0x90,
        "SCROLL" => 0x91,
        "PAUSE" => 0x13,
        "LALT" => 0xA4,
        "RALT" => 0xA5,
        "LCTRL" => 0xA2,
        "RCTRL" => 0xA3,
        _ => 0,
    }
}

pub fn joaat_str(s: &str) -> u32 {
    joaat(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_parses_rows_in_name_order_with_ids() {
        assert!(all().len() > 5000);
        let d = find("GetEntityCoords").expect("GetEntityCoords");
        assert_eq!(d.id, 0x6C66_0BB2_5792_A0F9);
        assert_eq!(d.ret, b'v');
        assert!(find_by_id(d.id).is_some());
        assert!(find("NoSuchNativeAnywhere").is_none());
        assert!(find_by_id(0).is_none());
        let sorted = all().windows(2).all(|w| w[0].name < w[1].name);
        assert!(sorted);
    }

    #[test]
    fn arg_helpers_match_lua_rules() {
        assert_eq!(arg_int(&Value::Boolean(true)), 1);
        assert_eq!(arg_int(&Value::Integer(-1)), u32::MAX);
        assert_eq!(arg_int(&Value::Number(2.9)), 2);
        let s = mlua::Lua::new();
        let v = Value::String(s.create_string("hello").unwrap());
        assert_eq!(arg_int(&v), joaat("hello"));
        assert_eq!(arg_hash(&Value::Integer(7)), 7);
        assert_eq!(arg_hash(&Value::Integer(0x1_0000_0001)), 0x1_0000_0001);
        assert_eq!(arg_hash(&Value::Integer(-3)), (-3i64 as u32) as u64);
        let long = Value::String(s.create_string("0xAB8A9425D879B1C4").unwrap());
        assert_eq!(arg_hash(&long), 0xAB8A_9425_D879_B1C4);
        let short = Value::String(s.create_string("0x1234").unwrap());
        assert_eq!(arg_hash(&short), joaat("0x1234") as u64);
    }

    #[test]
    fn pure_tables_and_rules_match_the_client() {
        assert!(refused_native(0x29A3_4B68_232D_56CB));
        assert!(sets_world("SetWeather"));
        assert!(sets_world("SetMillisecondsPerGameMinute"));
        assert!(!sets_world("GetWeather"));
        assert!(writes_height(0xD77E_C096_0357_4DC0));
        let d = find("TaskGoToCoordAnyMeans").unwrap();
        assert_eq!(gives_order(d), d.ret == b'-' && d.args.starts_with('e') && d.name.starts_with("Task"));
        assert!(is_js_file("a.JS"));
        assert!(is_cs_file("a.NET.DLL"));
        assert!(!is_js_file(".js"));
        assert_eq!(vk_of("lmenu"), 0xA4);
        assert_eq!(vk_of("f8"), 0x77);
        assert_eq!(vk_of("NUMPAD5"), 0x65);
        assert_eq!(vk_of("A"), 0x41);
        assert_eq!(vk_of("nope"), 0);
        assert_eq!(name64("Dinghy"), name64("dinghy"));
        assert_ne!(name64("dinghy"), name64("dinghy2"));
        assert_eq!(map_picture(&Value::String(mlua::Lua::new().create_string("blip_shop").unwrap())), Some(name64("blip_shop")));
        assert_eq!(map_picture(&Value::Integer(12)), Some(12));
    }
}
