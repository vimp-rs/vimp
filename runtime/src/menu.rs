use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use vimp_ui::{key_by_name, key_ini_name, MenuRow, MenuView};

use crate::config::Ini;
use crate::lobby::{Lobby, PressOutcome};
use crate::resource_settings::Registry as ResourceSettings;
use crate::serverlist::{self, Server};
use crate::settings::{self, DEBUG_PAGE, SERVERS_PAGE, SETTINGS_PAGE, TITLES};

pub const MENU_HOLD_FRAMES: i32 = 10;
pub const STATUS_MS: u64 = 2500;
pub const WATCH_MS: u64 = 1000;
pub const LIST_STALE_MS: u64 = 60_000;

const VK_ESCAPE: u32 = 0x1B;
const VK_RETURN: u32 = 0x0D;
const VK_SPACE: u32 = 0x20;
const VK_TAB: u32 = 0x09;
const VK_PRIOR: u32 = 0x21;
const VK_NEXT: u32 = 0x22;
const VK_UP: u32 = 0x26;
const VK_DOWN: u32 = 0x28;
const VK_LEFT: u32 = 0x25;
const VK_RIGHT: u32 = 0x27;
const VK_GAMEPAD_A: u32 = 0xC3;
const VK_GAMEPAD_B: u32 = 0xC4;
const VK_GAMEPAD_RIGHT_SHOULDER: u32 = 0xC7;
const VK_GAMEPAD_LEFT_SHOULDER: u32 = 0xC8;
const VK_GAMEPAD_DPAD_UP: u32 = 0xCB;
const VK_GAMEPAD_DPAD_DOWN: u32 = 0xCC;
const VK_GAMEPAD_DPAD_LEFT: u32 = 0xCD;
const VK_GAMEPAD_DPAD_RIGHT: u32 = 0xCE;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

impl Choice {
    fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Choice {
            value: value.into(),
            label: label.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuEvent {
    Log(String),
    Notice { tag: &'static str, text: &'static str },
    RefreshLobby,
    PressServer { server: Server, outcome: PressOutcome },
    TestSound,
    HearSelf(bool),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum OptKind {
    Toggle,
    Level,
    Choice,
    Key { names: Vec<&'static str>, none_ok: bool },
    Device { mic: bool },
    Meter,
    Button,
}

#[derive(Clone, Debug)]
struct OptDef {
    key: &'static str,
    group: &'static str,
    label: &'static str,
    hint: String,
    choices: Vec<Choice>,
    kind: OptKind,
    page: u8,
    restart: bool,
    transient: bool,
    empty_is_value: bool,
    toggle_visual: bool,
    default: String,
}

fn fmt_g(value: f32) -> String {
    let v = f64::from(value);
    format!("{v}")
}

fn percent(value: f32) -> String {
    format!("{}%", (value * 100.0).round() as i32)
}

fn metres_label(value: f32) -> String {
    format!("{} m", value as i32)
}

fn seconds_label(value: f32) -> String {
    if value == 0.0 {
        "Never".to_string()
    } else {
        format!("{} s", value as i32)
    }
}

fn numbers(vs: &[f32], label: fn(f32) -> String) -> Vec<Choice> {
    vs.iter()
        .map(|&v| Choice::new(fmt_g(v), label(v)))
        .collect()
}

fn toggle_choices() -> Vec<Choice> {
    vec![Choice::new("1", "On"), Choice::new("0", "Off")]
}

fn toggle_def(key: &'static str, group: &'static str, label: &'static str, hint: &str, default: &str) -> OptDef {
    OptDef {
        key,
        group,
        label,
        hint: hint.to_string(),
        choices: toggle_choices(),
        kind: OptKind::Toggle,
        page: 0,
        restart: false,
        transient: false,
        empty_is_value: false,
        toggle_visual: true,
        default: default.to_string(),
    }
}

fn level_def(
    key: &'static str,
    group: &'static str,
    label: &'static str,
    hint: &str,
    choices: Vec<Choice>,
    default: &str,
) -> OptDef {
    OptDef {
        key,
        group,
        label,
        hint: hint.to_string(),
        choices,
        kind: OptKind::Level,
        page: 0,
        restart: false,
        transient: false,
        empty_is_value: false,
        toggle_visual: false,
        default: default.to_string(),
    }
}

fn choice_def(
    key: &'static str,
    group: &'static str,
    label: &'static str,
    hint: &str,
    choices: Vec<Choice>,
    default: &str,
    page: u8,
) -> OptDef {
    OptDef {
        key,
        group,
        label,
        hint: hint.to_string(),
        choices,
        kind: OptKind::Choice,
        page,
        restart: false,
        transient: false,
        empty_is_value: false,
        toggle_visual: false,
        default: default.to_string(),
    }
}

fn debug_toggle(key: &'static str, group: &'static str, label: &'static str, hint: &str, default: &str) -> OptDef {
    let mut o = toggle_def(key, group, label, hint, default);
    o.page = DEBUG_PAGE;
    o
}

fn modes(
    key: &'static str,
    group: &'static str,
    label: &'static str,
    hint: &str,
    choices: Vec<Choice>,
    default: &str,
) -> OptDef {
    choice_def(key, group, label, hint, choices, default, DEBUG_PAGE)
}

fn restart_row(
    key: &'static str,
    group: &'static str,
    label: &'static str,
    hint: &str,
    default: &str,
    choices: Vec<Choice>,
    toggle: bool,
) -> OptDef {
    OptDef {
        key,
        group,
        label,
        hint: hint.to_string(),
        choices,
        kind: OptKind::Choice,
        page: DEBUG_PAGE,
        restart: true,
        transient: false,
        empty_is_value: false,
        toggle_visual: toggle,
        default: default.to_string(),
    }
}

fn key_label(name: &str) -> String {
    match name {
        "none" => "None".to_string(),
        "CAPSLOCK" => "Caps Lock".to_string(),
        "LALT" => "Left Alt".to_string(),
        "UP" => "Up arrow".to_string(),
        "DOWN" => "Down arrow".to_string(),
        "LEFT" => "Left arrow".to_string(),
        "RIGHT" => "Right arrow".to_string(),
        other => other.to_string(),
    }
}

fn key_choices(names: &[&'static str]) -> Vec<Choice> {
    names
        .iter()
        .map(|&n| Choice::new(n, key_label(n)))
        .collect()
}

fn key_opt(
    key: &'static str,
    group: &'static str,
    label: &'static str,
    hint: &str,
    names: &[&'static str],
    default: &str,
    page: u8,
) -> OptDef {
    let none_ok = names.contains(&"none");
    OptDef {
        key,
        group,
        label,
        hint: hint.to_string(),
        choices: key_choices(names),
        kind: OptKind::Key {
            names: names.to_vec(),
            none_ok,
        },
        page,
        restart: false,
        transient: false,
        empty_is_value: false,
        toggle_visual: false,
        default: default.to_string(),
    }
}

fn device_def(key: &'static str, label: &'static str, hint: &str, mic: bool) -> OptDef {
    OptDef {
        key,
        group: "Microphone and speakers",
        label,
        hint: hint.to_string(),
        choices: vec![Choice::new("", "Windows default")],
        kind: OptKind::Device { mic },
        page: 0,
        restart: false,
        transient: false,
        empty_is_value: true,
        toggle_visual: false,
        default: String::new(),
    }
}

fn key_defs() -> Vec<OptDef> {
    let mut o = Vec::new();
    let n = "Interface";
    o.push(toggle_def(
        "debug",
        n,
        "Debug panel",
        "The network and sync panel, top left, and the world marks.",
        "0",
    ));
    o.push(level_def(
        "tag_range",
        n,
        "Name tag distance",
        "Players further away get no tag.",
        numbers(&[50.0, 100.0, 150.0, 250.0, 500.0], metres_label),
        "150",
    ));
    o.push(toggle_def(
        "disable_phone",
        n,
        "Game phone off",
        "On: the game's phone does not open (INPUT_PHONE disabled, and the T key kept from the game).",
        "1",
    ));
    o.push(level_def(
        "ui_scale",
        n,
        "Interface size",
        "Everything VI:MP draws, bigger or smaller.",
        numbers(&[0.75, 0.9, 1.0, 1.1, 1.25, 1.5], percent),
        "1",
    ));
    o.push(toggle_def(
        "voice",
        "Voice",
        "Voice chat",
        "Off: you neither hear nor are heard.",
        "1",
    ));
    o.push(choice_def(
        "voice_mode",
        "Voice",
        "Talk",
        "Push to talk: hold N. Open: when you speak. Listen only: never open the microphone.",
        vec![
            Choice::new("ptt", "Push to talk"),
            Choice::new("open", "Open microphone"),
            Choice::new("listen", "Listen only"),
        ],
        "ptt",
        0,
    ));
    o.push(level_def(
        "voice_volume",
        "Voice",
        "Voice volume",
        "How loud the others are.",
        numbers(&[0.0, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0], percent),
        "1",
    ));
    o.push(level_def(
        "mic_gain",
        "Voice",
        "Microphone gain",
        "How loud you are to the others.",
        numbers(&[0.5, 0.75, 1.0, 1.5, 2.0, 3.0], percent),
        "1",
    ));
    o.push(modes(
        "chat_lines",
        n,
        "Chat lines",
        "Lines of chat shown while you are not typing.",
        vec![
            Choice::new("3", "3"),
            Choice::new("5", "5"),
            Choice::new("7", "7"),
            Choice::new("10", "10"),
            Choice::new("15", "15"),
        ],
        "7",
    ));
    o.last_mut().unwrap().page = 0;
    o.push(modes(
        "chat_lines_typing",
        n,
        "Chat lines while typing",
        "Lines of chat shown while you type.",
        vec![
            Choice::new("8", "8"),
            Choice::new("12", "12"),
            Choice::new("16", "16"),
            Choice::new("20", "20"),
            Choice::new("30", "30"),
        ],
        "12",
    ));
    o.last_mut().unwrap().page = 0;
    o.push(device_def(
        "voice_input_device",
        "Microphone",
        "Where your voice comes from. Default follows Windows.",
        true,
    ));
    o.push(device_def(
        "voice_output_device",
        "Speakers or headphones",
        "Where the others' voices play. Default follows Windows.",
        false,
    ));
    o.push(OptDef {
        key: "mic_level",
        group: "Microphone and speakers",
        label: "Microphone level",
        hint: "Speak: the bar moves. The tick is where the open microphone starts.".to_string(),
        choices: vec![Choice::new("", "")],
        kind: OptKind::Meter,
        page: 0,
        restart: false,
        transient: true,
        empty_is_value: false,
        toggle_visual: false,
        default: String::new(),
    });
    o.push(OptDef {
        key: "hear_myself",
        group: "Microphone and speakers",
        label: "Hear yourself",
        hint: "Your microphone in your headphones, as the others hear it. Only you; off when the menu closes."
            .to_string(),
        choices: toggle_choices(),
        kind: OptKind::Choice,
        page: 0,
        restart: false,
        transient: true,
        empty_is_value: false,
        toggle_visual: false,
        default: "0".to_string(),
    });
    o.push(OptDef {
        key: "test_sound",
        group: "Microphone and speakers",
        label: "Test the speakers",
        hint: "Plays two notes where the voices play.".to_string(),
        choices: vec![Choice::new("play", "Play")],
        kind: OptKind::Button,
        page: 0,
        restart: false,
        transient: true,
        empty_is_value: false,
        toggle_visual: false,
        default: "play".to_string(),
    });
    let k = "Keys";
    o.push(key_opt(
        "chat_key",
        k,
        "Open the chat",
        "Enter, or a letter if you prefer.",
        &["Enter", "T", "Y", "U"],
        "Enter",
        0,
    ));
    o.push(key_opt(
        "players_key",
        k,
        "Player list",
        "Shows and hides the list of players.",
        &["F3", "F1", "F12", "P"],
        "F3",
        0,
    ));
    o.push(key_opt(
        "voice_key",
        k,
        "Push to talk",
        "Held to talk, when Talk is push to talk.",
        &["N", "CAPSLOCK", "LALT", "B", "Z"],
        "N",
        0,
    ));
    o.push(key_opt(
        "menu_key",
        k,
        "This menu",
        "Opens and closes these settings.",
        &["F2", "F1", "F12"],
        "F2",
        0,
    ));
    o.push(key_opt(
        "debug_key",
        k,
        "Debug panel",
        "Shows and hides the debug panel, when it is on.",
        &["F11", "F12", "F1"],
        "F11",
        0,
    ));
    o.push(key_opt(
        "scoreboard_key",
        k,
        "Scoreboard",
        "Held to show the scoreboard.",
        &["F4", "F1", "F12", "none"],
        "F4",
        0,
    ));
    o.push(key_opt(
        "map_key",
        k,
        "Minimap",
        "Brings the game's minimap up for a few seconds.",
        &["DOWN", "UP", "LEFT", "RIGHT", "none"],
        "DOWN",
        0,
    ));
    let mut c = restart_row(
        "console_key",
        k,
        "Console",
        "Opens the F8 console. Takes effect when the game starts again.",
        "F8",
        vec![
            Choice::new("F8", "F8"),
            Choice::new("F1", "F1"),
            Choice::new("F12", "F12"),
        ],
        false,
    );
    c.page = SETTINGS_PAGE;
    o.push(c);
    let mut m = restart_row(
        "big_map_key",
        k,
        "Big map",
        "Opens the game's map (game 1.0.2.1). Takes effect when the game starts again.",
        "none",
        vec![Choice::new("none", "None"), Choice::new("M", "M")],
        false,
    );
    m.page = SETTINGS_PAGE;
    o.push(m);
    let p = "Players and world";
    o.push(debug_toggle(
        "players_only",
        p,
        "Players only",
        "None of the game's own people or traffic.",
        "1",
    ));
    o.push(debug_toggle(
        "empty_world",
        p,
        "Empty world",
        "No people, traffic or parked cars over the whole map (with players_only=1).",
        "1",
    ));
    o.push(debug_toggle(
        "world_sync",
        p,
        "Server's clock and weather",
        "The time and weather the server says, the same for everyone.",
        "1",
    ));
    o.push(debug_toggle(
        "explosion_sync",
        p,
        "Explosions",
        "Explosions in your game are shown in the others' games, and theirs in yours.",
        "1",
    ));
    o.push(debug_toggle(
        "adaptive_delay",
        p,
        "Adaptive delay",
        "Each player shown as far behind as their poses need.",
        "1",
    ));
    let c = "Combat";
    o.push(modes(
        "damage_by_me",
        c,
        "Damage by me",
        "Which drops of a copy's health are ours.",
        vec![
            Choice::new("0", "0: as before"),
            Choice::new("1", "1: record or shot"),
            Choice::new("2", "2: record only"),
        ],
        "1",
    ));
    o.push(debug_toggle(
        "damage_sync",
        c,
        "Damage sync",
        "Health a copy loses to us goes to its player.",
        "1",
    ));
    o.push(debug_toggle(
        "melee_blame",
        c,
        "Melee blame",
        "A copy in reach that loses health while you fight: your blow.",
        "1",
    ));
    let mut mr = modes(
        "melee_react",
        c,
        "Melee react",
        "A blow taken is felt: a cry and a small push.",
        toggle_choices(),
        "1",
    );
    mr.toggle_visual = true;
    o.push(mr);
    o.push(modes(
        "hurt_apply",
        c,
        "Hurt apply",
        "1: hits on us use the game's damage. 0: health set directly.",
        vec![
            Choice::new("1", "1: game damage"),
            Choice::new("0", "0: set health"),
        ],
        "1",
    ));
    o.push(debug_toggle(
        "copy_hit_guard",
        c,
        "Copy hit guard",
        "Health a copy's own blows or car take from you is given back.",
        "1",
    ));
    o.push(debug_toggle(
        "shot_sync",
        c,
        "Shot sync",
        "Other players' shots fire a harmless bullet from their copy.",
        "1",
    ));
    o.push(debug_toggle(
        "shot_vehicle",
        c,
        "Drive-by shots",
        "Shots from a car are shown too.",
        "1",
    ));
    o.push(debug_toggle(
        "aim_sync",
        c,
        "Aim sync",
        "A copy raises its weapon while its player aims.",
        "1",
    ));
    o.push(debug_toggle(
        "death_sync",
        c,
        "Death sync",
        "A player's death kills their copy here.",
        "1",
    ));
    let w = "Weapons";
    o.push(key_opt(
        "weapon_drop_key",
        w,
        "Drop key",
        "Lets the weapon in hand go.",
        &["none", "B", "E", "F", "G", "Q", "X", "Z"],
        "none",
        DEBUG_PAGE,
    ));
    o.push(key_opt(
        "weapon_pickup_key",
        w,
        "Pick up key",
        "Picks up a weapon on the ground near you.",
        &["none", "B", "E", "F", "G", "Q", "X", "Z"],
        "E",
        DEBUG_PAGE,
    ));
    o.push(debug_toggle(
        "body_weapons",
        w,
        "Weapons on the body",
        "Carried weapons show on the copy's back and hips.",
        "1",
    ));
    o.push(key_opt(
        "point_key",
        w,
        "Point key",
        "Held to point where the camera looks.",
        &["none", "B", "E", "F", "G", "Q", "X", "Z"],
        "B",
        DEBUG_PAGE,
    ));
    let v = "Vehicles";
    o.push(key_opt(
        "passenger_key",
        v,
        "Passenger key",
        "Gets you into the nearest car's free passenger seat.",
        &["none", "B", "E", "F", "G", "Q", "X", "Z"],
        "G",
        DEBUG_PAGE,
    ));
    o.push(debug_toggle(
        "veh_wreck",
        v,
        "Wrecks",
        "A car that blows up in its driver's game blows up in yours.",
        "1",
    ));
    o.push(debug_toggle(
        "car_park",
        v,
        "Parked cars stay",
        "A car you leave behind stays in everyone's game.",
        "1",
    ));
    o.push(modes(
        "car_copies_max",
        v,
        "Car copies at most",
        "The most cars of other players made at once; the farthest wait.",
        vec![
            Choice::new("16", "16"),
            Choice::new("32", "32"),
            Choice::new("64", "64"),
            Choice::new("96", "96"),
            Choice::new("128", "128"),
        ],
        "96",
    ));
    o.push(debug_toggle(
        "veh_parts",
        v,
        "Vehicle damage",
        "Doors, tyres, windows, body and engine health.",
        "1",
    ));
    o.push(debug_toggle(
        "veh_burnout",
        v,
        "Burnouts",
        "Burnouts shown on copies.",
        "1",
    ));
    let of = "Outfits";
    o.push(modes(
        "outfit_mode",
        of,
        "Outfit mode",
        "How copies are dressed; changing it dresses them again.",
        vec![
            Choice::new("0", "0: pool"),
            Choice::new("1", "1: MetaPed"),
            Choice::new("2", "2: pool, then MetaPed"),
        ],
        "0",
    ));
    o.push(restart_row(
        "outfit_sync",
        of,
        "Outfit sync",
        "What you wear is sent; copies are dressed.",
        "1",
        toggle_choices(),
        true,
    ));
    o.push(restart_row(
        "outfit_body",
        of,
        "Outfit body",
        "A copy's own body goes in first.",
        "1",
        vec![
            Choice::new("0", "0"),
            Choice::new("1", "1"),
            Choice::new("2", "2"),
        ],
        false,
    ));
    o.push(restart_row(
        "outfit_allow",
        of,
        "Outfit allowed bodies",
        "Items' bodies put on the game's allowed list.",
        "1",
        toggle_choices(),
        true,
    ));
    let n = "Connection";
    o.push(level_def(
        "conn_lost_after",
        n,
        "Connection lost after",
        "Silence from the server before the box shows.",
        numbers(&[0.0, 2.0, 3.0, 5.0, 10.0, 20.0, 30.0], seconds_label),
        "3",
    ));
    o.last_mut().unwrap().page = DEBUG_PAGE;
    o.push(level_def(
        "conn_lost_countdown",
        n,
        "Countdown",
        "How long the box counts down before we disconnect.",
        numbers(&[5.0, 10.0, 15.0, 30.0, 60.0, 120.0], seconds_label),
        "15",
    ));
    o.last_mut().unwrap().page = DEBUG_PAGE;
    let l = "Logs";
    o.push(restart_row(
        "prompt_debug",
        l,
        "Prompt log",
        "In vimp.log, why each resource prompt is drawn or not.",
        "0",
        toggle_choices(),
        true,
    ));
    o.push(restart_row(
        "freeroam",
        l,
        "Freeroam",
        "No police, the server's spawn point (vimp play sets it).",
        "0",
        toggle_choices(),
        true,
    ));
    o
}

fn settings_key_name(vk: i32) -> String {
    if (0x70..=0x87).contains(&vk) {
        return format!("F{}", vk - 0x70 + 1);
    }
    if (i32::from(b'0')..=i32::from(b'9')).contains(&vk)
        || (i32::from(b'A')..=i32::from(b'Z')).contains(&vk)
    {
        return char::from(vk as u8).to_string();
    }
    if vk == 0x14 {
        return "CAPS LOCK".to_string();
    }
    if vk == 0xA4 {
        return "LEFT ALT".to_string();
    }
    format!("key {vk}")
}

fn short_name(name: &str, max: usize) -> String {
    let wide: Vec<u16> = name.encode_utf16().collect();
    if wide.len() <= max {
        return name.to_string();
    }
    let mut cut = max.saturating_sub(1);
    while cut > 0 && (wide[cut] & 0xFC00) == 0xDC00 {
        cut -= 1;
    }
    format!("{}.", String::from_utf16_lossy(&wide[..cut]))
}

fn file_mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

#[cfg(test)]
fn phone_home_label(value: &str) -> bool {
    value == "1"
}

#[derive(Clone, Debug)]
pub struct Menu {
    defs: Vec<OptDef>,
    values: BTreeMap<String, String>,
    file: BTreeMap<String, String>,
    ini_path: Option<PathBuf>,
    seen_mtime: Option<SystemTime>,
    seen_exists: bool,
    last_check: u64,
    devices_in: Vec<MenuDevice>,
    devices_out: Vec<MenuDevice>,
    pub open: bool,
    pub page: u8,
    pub sel: [i32; 3],
    pub status: String,
    pub status_at: u64,
    pub closing_key: u32,
    pub hold_frames: i32,
    pub voice_usable: bool,
    mic_meter: f32,
    mic_mark: f32,
    events: Vec<MenuEvent>,
}

impl Default for Menu {
    fn default() -> Self {
        Menu::new(None)
    }
}

impl Menu {
    pub fn new(ini_path: Option<PathBuf>) -> Self {
        let mut defs = key_defs();
        for def in &mut defs {
            if matches!(def.kind, OptKind::Key { .. }) {
                def.choices = key_choices(match &def.kind {
                    OptKind::Key { names, .. } => names,
                    _ => &[],
                });
            }
        }
        let ini = ini_path.as_deref().and_then(Ini::read);
        let mut values = BTreeMap::new();
        let mut file = BTreeMap::new();
        for def in &defs {
            let raw = if def.transient {
                String::new()
            } else {
                ini.as_ref()
                    .and_then(|i| i.get("vimp", def.key))
                    .unwrap_or("")
                    .to_string()
            };
            if !def.transient {
                file.insert(def.key.to_string(), raw.clone());
            }
            let value = if def.transient {
                def.default.clone()
            } else {
                initial_value(def, &raw)
            };
            values.insert(def.key.to_string(), value);
        }
        let mut menu = Menu {
            defs,
            values,
            file,
            ini_path,
            seen_mtime: None,
            seen_exists: false,
            last_check: 0,
            devices_in: Vec::new(),
            devices_out: Vec::new(),
            open: false,
            page: SETTINGS_PAGE,
            sel: [0; 3],
            status: String::new(),
            status_at: 0,
            closing_key: 0,
            hold_frames: 0,
            voice_usable: true,
            mic_meter: 0.0,
            mic_mark: -1.0,
            events: Vec::new(),
        };
        if let Some(path) = &menu.ini_path {
            menu.seen_mtime = file_mtime(path);
            menu.seen_exists = path.exists();
        }
        menu.refresh_key_choices();
        menu.refresh_devices(&[], &[]);
        menu
    }

    pub fn opt_count(&self) -> usize {
        self.defs.len()
    }

    pub fn ini_path(&self) -> Option<&Path> {
        self.ini_path.as_deref()
    }

    pub fn load_line(&self) -> String {
        format!(
            "settings: menu on {}, {} rows, watching {}",
            settings_key_name(self.menu_key_vk()),
            self.defs.len(),
            self.ini_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        )
    }

    fn opt(&self, key: &str) -> Option<&OptDef> {
        self.defs.iter().find(|d| d.key == key)
    }

    fn key_choices_for(&self, def: &OptDef) -> Vec<Choice> {
        def.choices.clone()
    }

    pub fn value(&self, key: &str) -> &str {
        self.values.get(key).map(String::as_str).unwrap_or("")
    }

    pub fn bool_value(&self, key: &str) -> bool {
        self.value(key) != "0"
    }

    pub fn f32_value(&self, key: &str) -> Option<f32> {
        self.value(key).parse::<f32>().ok().filter(|v| v.is_finite())
    }

    pub fn vk(&self, key: &str, default: &str) -> u32 {
        let raw = self.value(key);
        let vk = key_by_name(raw);
        if vk != 0 {
            return vk as u32;
        }
        let fallback = key_by_name(default);
        if fallback != 0 {
            fallback as u32
        } else {
            0
        }
    }

    pub fn menu_key_vk(&self) -> i32 {
        self.vk("menu_key", "F2") as i32
    }

    pub fn set_value(&mut self, key: &str, raw: &str) -> bool {
        let Some(def) = self.opt(key).cloned() else {
            return false;
        };
        if matches!(def.kind, OptKind::Meter | OptKind::Button) {
            return false;
        }
        let Some(normalized) = normalize_value(&def, raw) else {
            return false;
        };
        self.values.insert(key.to_string(), normalized);
        true
    }

    fn set_memory(&mut self, key: &str, value: &str) {
        self.values.insert(key.to_string(), value.to_string());
    }

    fn push_log(&mut self, line: String) {
        self.events.push(MenuEvent::Log(line));
    }

    fn write_value(&mut self, key: &str, value: &str) {
        if let Some(path) = self.ini_path.clone() {
            let ok = settings::write_key(&path, key, value);
            if ok {
                self.seen_mtime = file_mtime(&path);
                self.seen_exists = path.exists();
            } else {
                self.push_log(format!("settings: cannot write {}", path.display()));
            }
        }
        self.file.insert(key.to_string(), value.to_string());
    }

    fn refresh_key_choices(&mut self) {
        let values = self.values.clone();
        for def in &mut self.defs {
            let OptKind::Key { names, .. } = &def.kind else {
                continue;
            };
            if names.is_empty() {
                continue;
            }
            let mut choices = key_choices(names);
            let cur = values.get(def.key).map(String::as_str).unwrap_or(def.default.as_str());
            if !choices.iter().any(|c| c.value == cur) {
                choices.insert(0, Choice::new(cur, key_label(cur)));
            }
            def.choices = choices;
        }
    }

    fn refresh_voice_hints(&self, def: &OptDef) -> String {
        match def.key {
            "voice" if !self.voice_usable => {
                "No resource on this server uses voice chat (voice, pma-voice...). Your settings stay for the next."
                    .to_string()
            }
            "voice_mode" => {
                let key = settings_key_name(self.vk("voice_key", "N") as i32);
                format!(
                    "Push to talk: hold {key}. Open: when you speak. Listen only: never open the microphone."
                )
            }
            _ => def.hint.clone(),
        }
    }

    pub fn refresh_devices(&mut self, input: &[MenuDevice], output: &[MenuDevice]) {
        self.devices_in = input.to_vec();
        self.devices_out = output.to_vec();
        let current_in = self.value("voice_input_device").to_string();
        let current_out = self.value("voice_output_device").to_string();
        for def in &mut self.defs {
            let OptKind::Device { mic } = def.kind else {
                continue;
            };
            let list = if mic { &self.devices_in } else { &self.devices_out };
            let cur = if mic { &current_in } else { &current_out };
            let mut def_label = "Windows default".to_string();
            for d in list {
                if d.is_default {
                    def_label = format!("Default: {}", d.name);
                }
            }
            let mut choices = vec![Choice::new("", short_name(&def_label, 34))];
            let mut have = false;
            for d in list {
                choices.push(Choice::new(d.id.clone(), short_name(&d.name, 34)));
                if d.id == *cur {
                    have = true;
                }
            }
            if !cur.is_empty() && !have {
                choices.push(Choice::new(cur.clone(), "Not connected"));
            }
            def.choices = choices;
        }
    }

    pub fn set_mic_level(&mut self, meter: f32, mark: f32) {
        self.mic_meter = if meter.is_finite() { meter.clamp(0.0, 1.0) } else { 0.0 };
        self.mic_mark = if mark.is_finite() && mark >= 0.0 {
            mark.clamp(0.0, 1.0)
        } else {
            -1.0
        };
    }

    pub fn take_events(&mut self) -> Vec<MenuEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn active(&self) -> bool {
        self.open || self.closing_key != 0 || self.hold_frames > 0
    }

    pub fn holding(&self) -> bool {
        self.closing_key != 0 || self.hold_frames > 0
    }

    fn lobby_stale(&self, lobby: &Lobby, now: u64) -> bool {
        lobby.read_at == 0 || now.saturating_sub(lobby.read_at) > LIST_STALE_MS
    }

    fn request_refresh(&mut self, lobby: &mut Lobby) {
        if lobby.begin_refresh() {
            self.events.push(MenuEvent::RefreshLobby);
        }
    }

    pub fn open(&mut self, page: u8, now: u64, lobby: &mut Lobby) {
        self.open = true;
        self.page = page.min(SERVERS_PAGE);
        self.status.clear();
        self.status_at = 0;
        self.refresh_key_choices();
        if self.page == SERVERS_PAGE && self.lobby_stale(lobby, now) {
            self.request_refresh(lobby);
        }
    }

    fn close(&mut self, key: u32) {
        self.open = false;
        self.closing_key = key;
        self.hold_frames = 0;
        self.events.push(MenuEvent::HearSelf(false));
    }

    pub fn on_key(
        &mut self,
        key: u32,
        is_up: bool,
        was_down: bool,
        now: u64,
        typing: bool,
        console_open: bool,
        lobby: &mut Lobby,
        resources: &ResourceSettings,
    ) -> bool {
        if is_up {
            if self.closing_key != 0 && key == self.closing_key {
                self.closing_key = 0;
                self.hold_frames = MENU_HOLD_FRAMES;
            }
            return self.active();
        }
        if self.closing_key != 0 {
            return true;
        }
        if !self.open {
            if key == self.menu_key_vk() as u32 && !was_down && !typing && !console_open {
                self.open(if lobby.on { SERVERS_PAGE } else { SETTINGS_PAGE }, now, lobby);
                return true;
            }
            return false;
        }
        let n = self.row_count(lobby, resources);
        let menu_key = self.menu_key_vk() as u32;
        let sel = &mut self.sel[self.page as usize];
        if n > 0 {
            *sel = (*sel).clamp(0, n as i32 - 1);
        } else {
            *sel = 0;
        }
        if (key == menu_key && !was_down) || key == VK_ESCAPE || key == VK_GAMEPAD_B {
            self.close(key);
        } else if key == VK_TAB
            || key == VK_NEXT
            || key == VK_PRIOR
            || key == VK_GAMEPAD_LEFT_SHOULDER
            || key == VK_GAMEPAD_RIGHT_SHOULDER
        {
            self.page = settings::next_page(self.page);
            self.status.clear();
            if self.page == SERVERS_PAGE && self.lobby_stale(lobby, now) {
                self.request_refresh(lobby);
            }
        } else if n == 0 {
            return true;
        } else if key == VK_UP || key == VK_GAMEPAD_DPAD_UP {
            *sel = (*sel + n as i32 - 1) % n as i32;
        } else if key == VK_DOWN || key == VK_GAMEPAD_DPAD_DOWN {
            *sel = (*sel + 1) % n as i32;
        } else if key == VK_LEFT || key == VK_GAMEPAD_DPAD_LEFT {
            self.change(-1, now, lobby, resources);
        } else if key == VK_RIGHT
            || key == VK_GAMEPAD_DPAD_RIGHT
            || key == VK_RETURN
            || key == VK_SPACE
            || key == VK_GAMEPAD_A
        {
            self.change(1, now, lobby, resources);
        }
        true
    }

    pub fn finish_closing(&mut self, key_still_down: bool) {
        if self.open || !self.holding() {
            return;
        }
        if self.closing_key != 0 && self.closing_key < 0xC0 && !key_still_down {
            self.closing_key = 0;
            self.hold_frames = MENU_HOLD_FRAMES;
        }
        if self.closing_key == 0 {
            self.hold_frames -= 1;
            if self.hold_frames <= 0 {
                self.hold_frames = 0;
            }
        }
    }

    fn row_count(&self, lobby: &Lobby, resources: &ResourceSettings) -> usize {
        if self.page == SERVERS_PAGE {
            return lobby.list.len() + 1;
        }
        let base = self.defs.iter().filter(|d| d.page == self.page).count();
        if self.page == SETTINGS_PAGE {
            base + resources.rows().len()
        } else {
            base
        }
    }

    fn page_def_indices(&self, page: u8) -> Vec<usize> {
        self.defs
            .iter()
            .enumerate()
            .filter(|(_, d)| d.page == page)
            .map(|(i, _)| i)
            .collect()
    }

    pub fn change(&mut self, dir: i32, now: u64, lobby: &mut Lobby, resources: &ResourceSettings) {
        if self.page == SERVERS_PAGE {
            if dir < 0 {
                return;
            }
            let count = lobby.list.len() + 1;
            let sel = self.sel[SERVERS_PAGE as usize].clamp(0, count as i32 - 1);
            self.sel[SERVERS_PAGE as usize] = sel;
            if sel == 0 {
                self.request_refresh(lobby);
                return;
            }
            if let Some(server) = lobby.list.get((sel - 1) as usize).cloned() {
                let outcome = lobby.press(&server, now);
                self.events.push(MenuEvent::PressServer { server, outcome });
            }
            return;
        }
        let idxs = self.page_def_indices(self.page);
        let resource_rows = if self.page == SETTINGS_PAGE {
            resources.rows()
        } else {
            Vec::new()
        };
        let count = idxs.len() + resource_rows.len();
        if count == 0 {
            return;
        }
        let selected = self.sel[self.page as usize].clamp(0, count as i32 - 1) as usize;
        self.sel[self.page as usize] = selected as i32;
        if selected >= idxs.len() {
            let row = &resource_rows[selected - idxs.len()];
            let ok = resources.toggle(row.id);
            self.status = if ok { "Change queued" } else { "Change failed" }.to_string();
            self.status_at = now;
            return;
        }
        let def = self.defs[idxs[selected]].clone();
        let cur = self.value(def.key).to_string();
        match def.kind {
            OptKind::Meter => return,
            OptKind::Button => {
                let v = def
                    .choices
                    .first()
                    .map(|c| c.value.clone())
                    .unwrap_or_default();
                self.set_memory(def.key, &v);
                self.push_log(format!("settings: {}", def.key));
                self.status = "Playing".to_string();
                self.status_at = now;
                if def.key == "test_sound" {
                    self.events.push(MenuEvent::TestSound);
                }
                return;
            }
            _ if def.transient => {
                let choices = self.key_choices_for(&def);
                let n = choices.len() as i32;
                if n == 0 {
                    return;
                }
                let i = settings::index_of(
                    &choices.iter().map(|c| c.value.clone()).collect::<Vec<_>>(),
                    &cur,
                    matches!(def.kind, OptKind::Level),
                ) as i32;
                let next = (i + dir).rem_euclid(n) as usize;
                let chosen = choices[next].value.clone();
                self.set_memory(def.key, &chosen);
                if def.key == "hear_myself" {
                    self.events.push(MenuEvent::HearSelf(chosen != "0"));
                }
                return;
            }
            _ => {}
        }
        let choices = self.key_choices_for(&def);
        let n = choices.len() as i32;
        if n == 0 {
            return;
        }
        let level = matches!(def.kind, OptKind::Level);
        let i = settings::index_of(
            &choices.iter().map(|c| c.value.clone()).collect::<Vec<_>>(),
            &cur,
            level,
        ) as i32;
        let next = (i + dir).rem_euclid(n) as usize;
        let chosen = choices[next].value.clone();
        self.set_memory(def.key, &chosen);
        if def.restart {
            self.write_value(def.key, &chosen);
            self.push_log(format!(
                "settings: {}={} (read when the game starts)",
                def.key, chosen
            ));
            self.status = "Saved: restart the game".to_string();
            self.status_at = now;
        } else {
            self.write_value(def.key, &chosen);
            self.push_log(format!("settings: {}={}", def.key, chosen));
            self.status = "Saved".to_string();
            self.status_at = now;
        }
    }

    pub fn watch(&mut self, now: u64) {
        if now.saturating_sub(self.last_check) < WATCH_MS {
            return;
        }
        self.last_check = now;
        let Some(path) = self.ini_path.clone() else {
            return;
        };
        let mtime = file_mtime(&path);
        if mtime.is_none() || mtime == self.seen_mtime {
            self.seen_exists = path.exists();
            return;
        }
        self.seen_mtime = mtime;
        self.seen_exists = true;
        let Some(ini) = Ini::read(&path) else {
            return;
        };
        let mut changed = Vec::new();
        let defs = self.defs.clone();
        for def in &defs {
            if def.transient {
                continue;
            }
            let raw = ini.get("vimp", def.key).unwrap_or("").to_string();
            if self.file.get(def.key).map(String::as_str) != Some(raw.as_str()) {
                self.file.insert(def.key.to_string(), raw.clone());
                if def.restart || (raw.is_empty() && !def.empty_is_value) {
                    continue;
                }
                let current = self.value(def.key).to_string();
                if raw == current {
                    continue;
                }
                let Some(applied) = normalize_value(def, &raw) else {
                    continue;
                };
                if applied == current {
                    continue;
                }
                self.values.insert(def.key.to_string(), applied);
                if def.key == "menu_key" {
                    self.refresh_key_choices();
                }
                changed.push(format!("{}={}", def.key, raw));
            }
        }
        if changed.is_empty() {
            return;
        }
        self.push_log(format!("settings: vimp.ini changed: {}", changed.join(", ")));
        self.status = "Updated from vimp.ini".to_string();
        self.status_at = now;
        self.events.push(MenuEvent::Notice {
            tag: "Settings",
            text: "updated from the launcher",
        });
    }

    pub fn rows(&self, _now: u64, lobby: &Lobby, resources: &ResourceSettings) -> Vec<MenuRow> {
        let mut rows = Vec::new();
        if self.page == SERVERS_PAGE {
            let mut refresh = MenuRow::new();
            refresh.label = if lobby.on {
                "Offline: pick a server to play on".to_string()
            } else {
                format!("Playing on {}", lobby.current_server)
            };
            refresh.value = "Refresh".to_string();
            refresh.button = true;
            refresh.hint = "Enter twice on a server: the game restarts on it".to_string();
            rows.push(refresh);
            for s in &lobby.list {
                let mut r = MenuRow::new();
                r.group = if s.group == "saved" { "SAVED" } else { "PUBLIC" }.to_string();
                r.label = serverlist::title(s).to_string();
                let val = serverlist::value(s);
                r.value = if s.official {
                    format!("official \u{00b7} {val}")
                } else {
                    val
                };
                r.hint = s.addr.clone();
                rows.push(r);
            }
            return rows;
        }
        for def in self.defs.iter().filter(|d| d.page == self.page) {
            let choices = self.key_choices_for(def);
            let cur = self.value(def.key);
            let idx = settings::index_of(
                &choices.iter().map(|c| c.value.clone()).collect::<Vec<_>>(),
                cur,
                matches!(def.kind, OptKind::Level),
            );
            let mut r = MenuRow::new();
            r.group = def.group.to_string();
            r.label = if def.restart {
                format!("{} (restart)", def.label)
            } else {
                def.label.to_string()
            };
            r.hint = self.refresh_voice_hints(def);
            r.value = choices.get(idx).map(|c| c.label.clone()).unwrap_or_default();
            if def.toggle_visual {
                r.toggle = i32::from(cur != "0");
            }
            if matches!(def.kind, OptKind::Level) && choices.len() > 1 {
                r.level = idx as f32 / (choices.len() as f32 - 1.0);
            }
            if matches!(def.kind, OptKind::Meter) {
                r.meter = self.mic_meter;
                r.mark = self.mic_mark;
            }
            r.button = matches!(def.kind, OptKind::Button);
            rows.push(r);
        }
        if self.page == SETTINGS_PAGE {
            for setting in resources.rows() {
                let mut r = MenuRow::new();
                r.group = format!("Resource: {}", setting.resource);
                r.label = setting.label;
                r.hint = "Saved for this resource on this device.".to_string();
                r.toggle = i32::from(setting.value);
                r.plain = true;
                rows.push(r);
            }
        }
        rows
    }

    pub fn view(&mut self, now: u64, lobby: &Lobby, resources: &ResourceSettings) -> MenuView {
        let rows = self.rows(now, lobby, resources);
        let key_name = settings_key_name(self.menu_key_vk());
        let sel = &mut self.sel[self.page as usize];
        if rows.is_empty() {
            *sel = 0;
        } else {
            *sel = (*sel).clamp(0, rows.len() as i32 - 1);
        }
        let chosen = *sel;
        let status = if self.page == SERVERS_PAGE {
            lobby.status(now)
        } else if !self.status.is_empty() && now.saturating_sub(self.status_at) < STATUS_MS {
            self.status.clone()
        } else {
            String::new()
        };
        MenuView {
            title: TITLES[self.page as usize].to_string(),
            key_name,
            status,
            pages: format!("TAB {}", TITLES[settings::next_page(self.page) as usize]),
            rows,
            sel: chosen,
        }
    }
}

fn initial_value(def: &OptDef, raw: &str) -> String {
    if def.restart {
        if raw.is_empty() {
            def.default.clone()
        } else {
            normalize_value(def, raw).unwrap_or_else(|| def.default.clone())
        }
    } else if raw.is_empty() && !def.empty_is_value {
        def.default.clone()
    } else {
        normalize_value(def, raw).unwrap_or_else(|| def.default.clone())
    }
}

fn normalize_value(def: &OptDef, raw: &str) -> Option<String> {
    match &def.kind {
        OptKind::Toggle => Some(if raw == "0" { "0" } else { "1" }.to_string()),
        OptKind::Level => {
            let parsed = raw.trim().parse::<f64>().ok().filter(|v| v.is_finite())?;
            Some(format!("{}", parsed))
        }
        OptKind::Choice => {
            if def.choices.iter().any(|c| c.value == raw) {
                return Some(raw.to_string());
            }
            if def.empty_is_value && raw.is_empty() {
                return Some(String::new());
            }
            if def.choices.iter().all(|c| c.value.parse::<i64>().is_ok()) {
                let n = raw.trim().parse::<i64>().ok()?;
                let lo = def
                    .choices
                    .iter()
                    .filter_map(|c| c.value.parse::<i64>().ok())
                    .min()?;
                let hi = def
                    .choices
                    .iter()
                    .filter_map(|c| c.value.parse::<i64>().ok())
                    .max()?;
                let mut at = Some(n.clamp(lo, hi).to_string());
                if at.as_deref().is_some_and(|v| def.choices.iter().any(|c| c.value == v)) {
                    return at.take();
                }
            }
            None
        }
        OptKind::Key { none_ok, .. } => {
            let trimmed = raw.trim();
            if trimmed.eq_ignore_ascii_case("none") {
                return if *none_ok { Some("none".to_string()) } else { None };
            }
            let vk = key_by_name(trimmed);
            if vk != 0 {
                Some(key_ini_name(vk))
            } else {
                None
            }
        }
        OptKind::Device { .. } => Some(raw.to_string()),
        OptKind::Meter | OptKind::Button => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serverlist::Server;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNT: AtomicU64 = AtomicU64::new(0);

    fn temp_ini(text: &str) -> PathBuf {
        let id = COUNT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("vimp-menu-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("vimp.ini");
        fs::write(&path, text).unwrap();
        path
    }

    fn server(group: &str, label: &str, addr: &str, locked: bool) -> Server {
        Server {
            group: group.to_string(),
            label: label.to_string(),
            addr: addr.to_string(),
            online: true,
            same: true,
            locked,
            name: format!("{label} RP"),
            players: 10,
            max: 64,
            ping: 5,
            official: group == "public",
        }
    }

    #[test]
    fn catalog_has_57_options_with_expected_pages_and_defaults() {
        let m = Menu::new(None);
        assert_eq!(m.opt_count(), 57);
        let p0 = m.page_def_indices(SETTINGS_PAGE).len();
        let p1 = m.page_def_indices(DEBUG_PAGE).len();
        assert_eq!(p0, 24);
        assert_eq!(p1, 33);
        assert_eq!(m.value("debug"), "0");
        assert_eq!(m.value("tag_range"), "150");
        assert_eq!(m.value("disable_phone"), "1");
        assert_eq!(m.value("ui_scale"), "1");
        assert_eq!(m.value("voice"), "1");
        assert_eq!(m.value("voice_mode"), "ptt");
        assert_eq!(m.value("voice_volume"), "1");
        assert_eq!(m.value("mic_gain"), "1");
        assert_eq!(m.value("chat_lines"), "7");
        assert_eq!(m.value("chat_lines_typing"), "12");
        assert_eq!(m.value("mic_level"), "");
        assert_eq!(m.value("hear_myself"), "0");
        assert_eq!(m.value("test_sound"), "play");
        assert_eq!(m.value("menu_key"), "F2");
        assert_eq!(m.menu_key_vk(), 0x71);
        assert_eq!(m.value("console_key"), "F8");
        assert_eq!(m.value("big_map_key"), "none");
        assert_eq!(m.value("players_only"), "1");
        assert_eq!(m.value("damage_by_me"), "1");
        assert_eq!(m.value("melee_react"), "1");
        assert_eq!(m.value("weapon_drop_key"), "none");
        assert_eq!(m.value("weapon_pickup_key"), "E");
        assert_eq!(m.value("point_key"), "B");
        assert_eq!(m.value("passenger_key"), "G");
        assert_eq!(m.value("car_copies_max"), "96");
        assert_eq!(m.value("outfit_mode"), "0");
        assert_eq!(m.value("outfit_body"), "1");
        assert_eq!(m.value("conn_lost_after"), "3");
        assert_eq!(m.value("conn_lost_countdown"), "15");
        assert_eq!(m.value("prompt_debug"), "0");
        assert_eq!(m.value("freeroam"), "0");
        assert_eq!(m.load_line(), "settings: menu on F2, 57 rows, watching ");
    }

    #[test]
    fn ini_load_normalizes_keys_restart_defaults_and_custom_choices() {
        let path = temp_ini(
            "[vimp]\r\nmenu_key=F12\r\nplayers_key=t\r\nconsole_key=\r\nbig_map_key=M\r\nvoice_mode=listen\r\nvoice_input_device=mic-1\r\ncar_copies_max=999\r\noutfit_body=2\r\n",
        );
        let m = Menu::new(Some(path.clone()));
        assert_eq!(m.value("menu_key"), "F12");
        assert_eq!(m.menu_key_vk(), 0x7B);
        assert_eq!(m.value("players_key"), "T");
        assert_eq!(m.value("console_key"), "F8");
        assert_eq!(m.value("big_map_key"), "M");
        assert_eq!(m.value("voice_mode"), "listen");
        assert_eq!(m.value("voice_input_device"), "mic-1");
        assert_eq!(m.value("car_copies_max"), "128");
        assert_eq!(m.value("outfit_body"), "2");
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn key_open_close_hold_and_menu_open_page_rules() {
        let mut m = Menu::new(None);
        let mut lobby = Lobby::new("127.0.0.1:7788");
        let res = ResourceSettings::new();
        assert!(!m.on_key(0x71, false, false, 100, true, false, &mut lobby, &res));
        assert!(!m.open);
        assert!(!m.on_key(0x71, false, false, 100, false, true, &mut lobby, &res));
        assert!(!m.open);
        assert!(m.on_key(0x71, false, false, 100, false, false, &mut lobby, &res));
        assert!(m.open);
        assert_eq!(m.page, SETTINGS_PAGE);
        assert!(m.active());
        assert!(m.on_key(VK_ESCAPE, false, false, 110, false, false, &mut lobby, &res));
        assert!(!m.open);
        assert_eq!(m.closing_key, VK_ESCAPE);
        assert!(m.on_key(0x41, false, false, 111, false, false, &mut lobby, &res));
        assert!(m.on_key(VK_ESCAPE, true, false, 112, false, false, &mut lobby, &res));
        assert_eq!(m.closing_key, 0);
        assert_eq!(m.hold_frames, MENU_HOLD_FRAMES);
        for _ in 0..9 {
            m.finish_closing(false);
            assert!(m.holding());
        }
        m.finish_closing(false);
        assert!(!m.active());
        assert!(!m.on_key(0x41, false, false, 200, false, false, &mut lobby, &res));

        lobby.on = true;
        assert!(m.on_key(0x71, false, false, 300, false, false, &mut lobby, &res));
        assert_eq!(m.page, SERVERS_PAGE);
        assert_eq!(m.events.last(), Some(&MenuEvent::RefreshLobby));
        assert!(m.on_key(0x71, false, false, 310, false, false, &mut lobby, &res));
        assert!(!m.open);
    }

    #[test]
    fn late_release_of_closing_key_starts_the_hold_window() {
        let mut m = Menu::new(None);
        let mut lobby = Lobby::new("x");
        let res = ResourceSettings::new();
        m.on_key(0x71, false, false, 1, false, false, &mut lobby, &res);
        m.on_key(0x71, false, false, 2, false, false, &mut lobby, &res);
        assert_eq!(m.closing_key, 0x71);
        m.finish_closing(false);
        assert_eq!(m.closing_key, 0);
        assert_eq!(m.hold_frames, 9);
        m.finish_closing(true);
        assert_eq!(m.hold_frames, 8);
    }

    #[test]
    fn pages_cycle_and_arrows_wrap_selection() {
        let mut m = Menu::new(None);
        let mut lobby = Lobby::new("x");
        let res = ResourceSettings::new();
        m.open(SETTINGS_PAGE, 100, &mut lobby);
        m.on_key(VK_DOWN, false, false, 110, false, false, &mut lobby, &res);
        assert_eq!(m.sel[0], 1);
        m.on_key(VK_UP, false, false, 120, false, false, &mut lobby, &res);
        assert_eq!(m.sel[0], 0);
        m.on_key(VK_UP, false, false, 130, false, false, &mut lobby, &res);
        assert_eq!(m.sel[0], 23);
        m.on_key(VK_TAB, false, false, 140, false, false, &mut lobby, &res);
        assert_eq!(m.page, DEBUG_PAGE);
        m.on_key(VK_NEXT, false, false, 150, false, false, &mut lobby, &res);
        assert_eq!(m.page, SERVERS_PAGE);
        m.on_key(VK_PRIOR, false, false, 160, false, false, &mut lobby, &res);
        assert_eq!(m.page, SETTINGS_PAGE);
        m.on_key(VK_GAMEPAD_RIGHT_SHOULDER, false, false, 170, false, false, &mut lobby, &res);
        assert_eq!(m.page, DEBUG_PAGE);
        m.on_key(VK_GAMEPAD_LEFT_SHOULDER, false, false, 180, false, false, &mut lobby, &res);
        assert_eq!(m.page, SERVERS_PAGE);
    }

    #[test]
    fn toggle_change_applies_writes_ini_logs_and_sets_status() {
        let path = temp_ini("[vimp]\r\ndebug=0\r\nname=Ana\r\n");
        let mut m = Menu::new(Some(path.clone()));
        let mut lobby = Lobby::new("x");
        let res = ResourceSettings::new();
        m.open(SETTINGS_PAGE, 100, &mut lobby);
        m.change(1, 200, &mut lobby, &res);
        assert_eq!(m.value("debug"), "1");
        assert_eq!(m.status, "Saved");
        assert_eq!(m.status_at, 200);
        assert_eq!(m.take_events(), vec![MenuEvent::Log("settings: debug=1".into())]);
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("debug=1\r\n"));
        assert!(text.contains("name=Ana\r\n"));
        let view = m.view(210, &lobby, &res);
        assert_eq!(view.title, "SETTINGS");
        assert_eq!(view.key_name, "F2");
        assert_eq!(view.pages, "TAB DEBUG \u{00b7} TESTS");
        assert_eq!(view.status, "Saved");
        assert_eq!(view.rows[0].label, "Debug panel");
        assert_eq!(view.rows[0].toggle, 1);
        assert_eq!(view.rows[0].value, "On");
        let view = m.view(2700, &lobby, &res);
        assert_eq!(view.status, "");
        m.change(-1, 2300, &mut lobby, &res);
        assert_eq!(m.value("debug"), "0");
    }

    #[test]
    fn level_and_choice_changes_cycle_through_choices() {
        let mut m = Menu::new(None);
        let mut lobby = Lobby::new("x");
        let res = ResourceSettings::new();
        m.open(SETTINGS_PAGE, 10, &mut lobby);
        m.sel[0] = 1;
        m.change(1, 20, &mut lobby, &res);
        assert_eq!(m.value("tag_range"), "250");
        assert_eq!(m.take_events(), vec![MenuEvent::Log("settings: tag_range=250".into())]);
        m.change(1, 30, &mut lobby, &res);
        assert_eq!(m.value("tag_range"), "500");
        m.change(1, 40, &mut lobby, &res);
        assert_eq!(m.value("tag_range"), "50");
        m.change(-1, 50, &mut lobby, &res);
        assert_eq!(m.value("tag_range"), "500");
        m.sel[0] = 5;
        m.change(1, 60, &mut lobby, &res);
        assert_eq!(m.value("voice_mode"), "open");
        m.change(1, 70, &mut lobby, &res);
        assert_eq!(m.value("voice_mode"), "listen");
        m.change(1, 80, &mut lobby, &res);
        assert_eq!(m.value("voice_mode"), "ptt");
        let view = m.view(80, &lobby, &res);
        assert_eq!(view.rows[1].value, "500 m");
        assert!(view.rows[1].level > 0.99);
        assert_eq!(view.rows[5].value, "Push to talk");
    }

    #[test]
    fn restart_row_writes_ini_but_keeps_restart_log_and_status() {
        let path = temp_ini("[vimp]\r\n");
        let mut m = Menu::new(Some(path.clone()));
        let mut lobby = Lobby::new("x");
        let res = ResourceSettings::new();
        m.open(SETTINGS_PAGE, 10, &mut lobby);
        let idx = m
            .page_def_indices(SETTINGS_PAGE)
            .iter()
            .position(|&i| m.defs[i].key == "console_key")
            .unwrap();
        m.sel[0] = idx as i32;
        m.change(1, 20, &mut lobby, &res);
        assert_eq!(m.value("console_key"), "F1");
        assert_eq!(m.status, "Saved: restart the game");
        assert_eq!(
            m.take_events(),
            vec![MenuEvent::Log(
                "settings: console_key=F1 (read when the game starts)".into()
            )]
        );
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("console_key=F1\r\n"));
        let view = m.view(20, &lobby, &res);
        let row = view.rows.iter().find(|r| r.label == "Console (restart)").unwrap();
        assert_eq!(row.value, "F1");
        m.page = DEBUG_PAGE;
        let idx = m
            .page_def_indices(DEBUG_PAGE)
            .iter()
            .position(|&i| m.defs[i].key == "outfit_sync")
            .unwrap();
        m.sel[1] = idx as i32;
        m.change(1, 30, &mut lobby, &res);
        assert_eq!(m.value("outfit_sync"), "0");
        let view = m.view(30, &lobby, &res);
        let row = view.rows.iter().find(|r| r.label == "Outfit sync (restart)").unwrap();
        assert_eq!(row.toggle, 0);
    }

    #[test]
    fn transient_rows_hear_myself_and_test_sound_do_not_write() {
        let path = temp_ini("[vimp]\r\n");
        let mut m = Menu::new(Some(path.clone()));
        let mut lobby = Lobby::new("x");
        let res = ResourceSettings::new();
        m.open(SETTINGS_PAGE, 10, &mut lobby);
        let idx = m
            .page_def_indices(SETTINGS_PAGE)
            .iter()
            .position(|&i| m.defs[i].key == "hear_myself")
            .unwrap();
        m.sel[0] = idx as i32;
        m.change(1, 20, &mut lobby, &res);
        assert_eq!(m.value("hear_myself"), "1");
        assert_eq!(m.take_events(), vec![MenuEvent::HearSelf(true)]);
        m.change(1, 30, &mut lobby, &res);
        assert_eq!(m.value("hear_myself"), "0");
        assert_eq!(m.take_events(), vec![MenuEvent::HearSelf(false)]);
        assert_eq!(fs::read_to_string(&path).unwrap(), "[vimp]\r\n");
        assert!(m.status.is_empty());
        let idx = m
            .page_def_indices(SETTINGS_PAGE)
            .iter()
            .position(|&i| m.defs[i].key == "test_sound")
            .unwrap();
        m.sel[0] = idx as i32;
        m.change(1, 40, &mut lobby, &res);
        assert_eq!(m.status, "Playing");
        assert_eq!(
            m.take_events(),
            vec![
                MenuEvent::Log("settings: test_sound".into()),
                MenuEvent::TestSound
            ]
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "[vimp]\r\n");
        m.open(SETTINGS_PAGE, 50, &mut lobby);
        assert_eq!(m.value("hear_myself"), "0");
        m.on_key(VK_ESCAPE, false, false, 60, false, false, &mut lobby, &res);
        assert_eq!(m.take_events(), vec![MenuEvent::HearSelf(false)]);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn meter_row_shows_live_level_and_mark() {
        let mut m = Menu::new(None);
        let mut lobby = Lobby::new("x");
        let res = ResourceSettings::new();
        m.set_mic_level(0.42, 0.2);
        m.open(SETTINGS_PAGE, 10, &mut lobby);
        let view = m.view(10, &lobby, &res);
        let row = view.rows.iter().find(|r| r.label == "Microphone level").unwrap();
        assert!((row.meter - 0.42).abs() < 1e-6);
        assert!((row.mark - 0.2).abs() < 1e-6);
        m.set_mic_level(1.5, -1.0);
        let view = m.view(20, &lobby, &res);
        let row = view.rows.iter().find(|r| r.label == "Microphone level").unwrap();
        assert_eq!(row.meter, 1.0);
        assert_eq!(row.mark, -1.0);
        assert_eq!(row.value, "");
        let idx = m
            .page_def_indices(SETTINGS_PAGE)
            .iter()
            .position(|&i| m.defs[i].key == "mic_level")
            .unwrap();
        m.sel[0] = idx as i32;
        m.change(1, 30, &mut lobby, &res);
        assert!(m.take_events().is_empty());
    }

    #[test]
    fn key_rows_refresh_custom_value_and_cycle() {
        let mut m = Menu::new(Some(temp_ini("[vimp]\r\nplayers_key=t\r\n")));
        assert_eq!(m.value("players_key"), "T");
        let mut lobby = Lobby::new("x");
        let res = ResourceSettings::new();
        m.open(SETTINGS_PAGE, 10, &mut lobby);
        let v = m.view(10, &lobby, &res);
        let row = v.rows.iter().find(|r| r.label == "Player list").unwrap();
        assert_eq!(row.value, "T");
        let idx = m
            .page_def_indices(SETTINGS_PAGE)
            .iter()
            .position(|&i| m.defs[i].key == "players_key")
            .unwrap();
        m.sel[0] = idx as i32;
        m.change(1, 20, &mut lobby, &res);
        assert_eq!(m.value("players_key"), "F3");
        m.sel[0] = m
            .page_def_indices(SETTINGS_PAGE)
            .iter()
            .position(|&i| m.defs[i].key == "scoreboard_key")
            .unwrap() as i32;
        let v = m.view(30, &lobby, &res);
        let row = v.rows.iter().find(|r| r.label == "Scoreboard").unwrap();
        assert_eq!(row.value, "F4");
        m.change(1, 40, &mut lobby, &res);
        assert_eq!(m.value("scoreboard_key"), "F1");
        m.change(1, 50, &mut lobby, &res);
        assert_eq!(m.value("scoreboard_key"), "F12");
        m.change(1, 60, &mut lobby, &res);
        assert_eq!(m.value("scoreboard_key"), "none");
        let v = m.view(60, &lobby, &res);
        let row = v.rows.iter().find(|r| r.label == "Scoreboard").unwrap();
        assert_eq!(row.value, "None");
        assert_eq!(v.key_name, "F2");
    }

    #[test]
    fn device_rows_use_short_names_default_and_not_connected() {
        let mut m = Menu::new(None);
        let input = vec![
            MenuDevice { id: "mic-1".into(), name: "Microphone (Realtek(R) Audio)".into(), is_default: true },
            MenuDevice { id: "mic-2".into(), name: "USB Mic".into(), is_default: false },
        ];
        let output = vec![MenuDevice { id: "out-1".into(), name: "Speakers".into(), is_default: true }];
        m.refresh_devices(&input, &output);
        let mut lobby = Lobby::new("x");
        let res = ResourceSettings::new();
        m.open(SETTINGS_PAGE, 10, &mut lobby);
        let view = m.view(10, &lobby, &res);
        let mic = view.rows.iter().find(|r| r.label == "Microphone").unwrap();
        assert_eq!(mic.value, "Default: Microphone (Realtek(R) A.");
        let spk = view.rows.iter().find(|r| r.label == "Speakers or headphones").unwrap();
        assert_eq!(spk.value, "Default: Speakers");
        m.set_value("voice_input_device", "gone");
        m.refresh_devices(&input, &output);
        let view = m.view(20, &lobby, &res);
        let mic = view.rows.iter().find(|r| r.label == "Microphone").unwrap();
        assert_eq!(mic.value, "Not connected");
        let idx = m
            .page_def_indices(SETTINGS_PAGE)
            .iter()
            .position(|&i| m.defs[i].key == "voice_input_device")
            .unwrap();
        m.sel[0] = idx as i32;
        m.change(-1, 30, &mut lobby, &res);
        assert_eq!(m.value("voice_input_device"), "mic-2");
        let view = m.view(30, &lobby, &res);
        let mic = view.rows.iter().find(|r| r.label == "Microphone").unwrap();
        assert_eq!(mic.value, "USB Mic");
    }

    #[test]
    fn resource_rows_render_after_settings_and_toggle_queues() {
        let mut m = Menu::new(None);
        let res = ResourceSettings::new();
        res.add("hud", "show", "Show HUD", true).unwrap();
        let mut lobby = Lobby::new("x");
        m.open(SETTINGS_PAGE, 10, &mut lobby);
        let view = m.view(10, &lobby, &res);
        assert_eq!(view.rows.len(), 24 + 1);
        let row = view.rows.last().unwrap();
        assert_eq!(row.group, "Resource: hud");
        assert_eq!(row.label, "Show HUD");
        assert_eq!(row.hint, "Saved for this resource on this device.");
        assert_eq!(row.toggle, 1);
        assert!(row.plain);
        m.sel[0] = 24;
        m.change(1, 20, &mut lobby, &res);
        assert_eq!(m.status, "Change queued");
        assert_eq!(m.status_at, 20);
        assert!(res.next().is_some());
        m.change(1, 30, &mut lobby, &res);
        assert_eq!(m.status, "Change queued");
    }

    #[test]
    fn servers_page_rows_status_refresh_and_double_press() {
        let mut m = Menu::new(None);
        let mut lobby = Lobby::new("127.0.0.1:7788");
        lobby.on = true;
        let res = ResourceSettings::new();
        lobby.list = vec![
            server("saved", "Home", "1.1.1.1:7788", false),
            server("public", "Big", "2.2.2.2:7788", true),
        ];
        lobby.read_at = 100;
        m.open(SERVERS_PAGE, 100, &mut lobby);
        assert!(m.take_events().is_empty());
        let view = m.view(100, &lobby, &res);
        assert_eq!(view.title, "SERVERS");
        assert_eq!(view.pages, "TAB SETTINGS");
        assert_eq!(view.rows.len(), 3);
        assert_eq!(view.rows[0].label, "Offline: pick a server to play on");
        assert_eq!(view.rows[0].value, "Refresh");
        assert!(view.rows[0].button);
        assert_eq!(view.rows[1].group, "SAVED");
        assert_eq!(view.rows[1].label, "Home RP");
        assert_eq!(view.rows[1].hint, "1.1.1.1:7788");
        assert_eq!(view.rows[2].group, "PUBLIC");
        assert_eq!(view.rows[2].label, "Big RP");
        assert_eq!(view.rows[2].value, "official \u{00b7} 10/64 \u{00b7} 5 ms \u{00b7} password");

        m.sel[2] = 0;
        m.change(1, 110, &mut lobby, &res);
        assert_eq!(m.take_events(), vec![MenuEvent::RefreshLobby]);
        assert!(lobby.reading);
        m.change(-1, 120, &mut lobby, &res);
        assert!(m.take_events().is_empty());

        let mut fresh = Lobby::new("127.0.0.1:7788");
        fresh.on = true;
        fresh.list = lobby.list.clone();
        fresh.read_at = 100;
        m.on_key(VK_DOWN, false, false, 200, false, false, &mut fresh, &res);
        assert_eq!(m.sel[2], 1);
        m.on_key(VK_RETURN, false, false, 210, false, false, &mut fresh, &res);
        assert_eq!(m.take_events(), vec![MenuEvent::PressServer {
            server: fresh.list[0].clone(),
            outcome: PressOutcome::Armed,
        }]);
        assert_eq!(fresh.armed, "Home RP");
        let view = m.view(220, &fresh, &res);
        assert_eq!(view.status, "Enter again: the game restarts on Home RP");
        m.on_key(VK_RETURN, false, false, 230, false, false, &mut fresh, &res);
        assert_eq!(m.take_events(), vec![MenuEvent::PressServer {
            server: fresh.list[0].clone(),
            outcome: PressOutcome::Start {
                name: "Home RP".into(),
                addr: "1.1.1.1:7788".into(),
            },
        }]);
    }

    #[test]
    fn servers_page_stale_list_refreshes_on_open_and_tab_with_read_at() {
        let mut m = Menu::new(None);
        let mut lobby = Lobby::new("127.0.0.1:7788");
        lobby.on = true;
        lobby.read_at = 0;
        let res = ResourceSettings::new();
        m.open(SETTINGS_PAGE, 0, &mut lobby);
        m.on_key(VK_TAB, false, false, 100, false, false, &mut lobby, &res);
        assert_eq!(m.page, DEBUG_PAGE);
        m.on_key(VK_TAB, false, false, 200, false, false, &mut lobby, &res);
        assert_eq!(m.page, SERVERS_PAGE);
        assert_eq!(m.take_events(), vec![MenuEvent::RefreshLobby]);
        let mut fresh = Lobby::new("x");
        fresh.on = true;
        fresh.read_at = 1000;
        m.page = SETTINGS_PAGE;
        m.on_key(VK_NEXT, false, false, 1000 + LIST_STALE_MS, false, false, &mut fresh, &res);
        assert_eq!(m.page, DEBUG_PAGE);
        assert!(m.take_events().is_empty());
        m.on_key(VK_NEXT, false, false, 1000 + LIST_STALE_MS + 1, false, false, &mut fresh, &res);
        assert_eq!(m.page, SERVERS_PAGE);
        assert_eq!(m.take_events(), vec![MenuEvent::RefreshLobby]);
    }

    #[test]
    fn playing_server_label_uses_current_server_when_connected() {
        let mut m = Menu::new(None);
        let mut lobby = Lobby::new("play.example:7788");
        let res = ResourceSettings::new();
        m.open(SERVERS_PAGE, 100, &mut lobby);
        let view = m.view(100, &lobby, &res);
        assert_eq!(view.rows[0].label, "Playing on play.example:7788");
    }

    #[test]
    fn watch_applies_external_ini_changes_logs_notice_and_ignores_restart_rows() {
        let path = temp_ini("[vimp]\r\ndebug=0\r\ntag_range=150\r\nvoice_mode=ptt\r\nconsole_key=F8\r\n");
        let mut m = Menu::new(Some(path.clone()));
        let mut lobby = Lobby::new("x");
        let res = ResourceSettings::new();
        m.open(SETTINGS_PAGE, 10, &mut lobby);
        m.watch(500);
        assert!(m.take_events().is_empty());
        let mut text = fs::read_to_string(&path).unwrap();
        text = text.replace("debug=0", "debug=1");
        text = text.replace("tag_range=150", "tag_range=180");
        text = text.replace("console_key=F8", "console_key=F1");
        fs::write(&path, text).unwrap();
        m.watch(1500);
        assert_eq!(m.value("debug"), "1");
        assert_eq!(m.value("tag_range"), "180");
        assert_eq!(m.value("console_key"), "F8");
        assert_eq!(m.value("voice_mode"), "ptt");
        assert_eq!(m.status, "Updated from vimp.ini");
        assert_eq!(m.status_at, 1500);
        assert_eq!(
            m.take_events(),
            vec![
                MenuEvent::Log("settings: vimp.ini changed: debug=1, tag_range=180".into()),
                MenuEvent::Notice { tag: "Settings", text: "updated from the launcher" },
            ]
        );
        m.watch(2500);
        assert!(m.take_events().is_empty());
        m.watch(3600);
        assert!(m.take_events().is_empty());
        let view = m.view(3600, &lobby, &res);
        assert_eq!(view.rows[0].toggle, 1);
        assert_eq!(view.rows[1].value, "150 m");
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn watch_reads_voice_mode_and_clears_status_after_2500_ms() {
        let path = temp_ini("[vimp]\r\nvoice_mode=ptt\r\n");
        let mut m = Menu::new(Some(path.clone()));
        let mut lobby = Lobby::new("x");
        let res = ResourceSettings::new();
        m.open(SETTINGS_PAGE, 0, &mut lobby);
        m.watch(1000);
        fs::write(&path, "[vimp]\r\nvoice_mode=listen\r\n").unwrap();
        m.watch(2000);
        assert_eq!(m.value("voice_mode"), "listen");
        let view = m.view(4499, &lobby, &res);
        assert_eq!(view.status, "Updated from vimp.ini");
        let view = m.view(4500, &lobby, &res);
        assert_eq!(view.status, "");
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn voice_hints_follow_availability_and_key() {
        let mut m = Menu::new(None);
        let mut lobby = Lobby::new("x");
        let res = ResourceSettings::new();
        m.set_value("voice_key", "CAPSLOCK");
        m.open(SETTINGS_PAGE, 10, &mut lobby);
        let view = m.view(10, &lobby, &res);
        let voice = view.rows.iter().find(|r| r.label == "Voice chat").unwrap();
        assert_eq!(voice.hint, "Off: you neither hear nor are heard.");
        let mode = view.rows.iter().find(|r| r.label == "Talk").unwrap();
        assert_eq!(
            mode.hint,
            "Push to talk: hold CAPS LOCK. Open: when you speak. Listen only: never open the microphone."
        );
        m.voice_usable = false;
        let view = m.view(20, &lobby, &res);
        let voice = view.rows.iter().find(|r| r.label == "Voice chat").unwrap();
        assert_eq!(
            voice.hint,
            "No resource on this server uses voice chat (voice, pma-voice...). Your settings stay for the next."
        );
    }

    #[test]
    fn menu_key_change_takes_effect_for_opening_and_chip_name() {
        let path = temp_ini("[vimp]\r\nmenu_key=F2\r\n");
        let mut m = Menu::new(Some(path.clone()));
        let mut lobby = Lobby::new("x");
        let res = ResourceSettings::new();
        m.open(SETTINGS_PAGE, 10, &mut lobby);
        let idx = m
            .page_def_indices(SETTINGS_PAGE)
            .iter()
            .position(|&i| m.defs[i].key == "menu_key")
            .unwrap();
        m.sel[0] = idx as i32;
        m.change(1, 20, &mut lobby, &res);
        assert_eq!(m.value("menu_key"), "F1");
        assert_eq!(m.menu_key_vk(), 0x70);
        let view = m.view(20, &lobby, &res);
        assert_eq!(view.key_name, "F1");
        m.on_key(0x71, false, false, 30, false, false, &mut lobby, &res);
        assert!(m.open);
        assert!(m.on_key(0x70, false, false, 40, false, false, &mut lobby, &res));
        assert!(!m.open);
        assert_eq!(m.closing_key, 0x70);
        m.on_key(0x70, true, false, 45, false, false, &mut lobby, &res);
        assert_eq!(m.closing_key, 0);
        assert_eq!(m.hold_frames, MENU_HOLD_FRAMES);
        for _ in 0..MENU_HOLD_FRAMES {
            m.finish_closing(false);
        }
        assert!(!m.active());
        assert!(!m.on_key(0x71, false, false, 50, false, false, &mut lobby, &res));
        assert!(!m.open);
        assert!(m.on_key(0x70, false, false, 60, false, false, &mut lobby, &res));
        assert!(m.open);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn set_value_rejects_unknown_or_malformed_and_accepts_known() {
        let mut m = Menu::new(None);
        assert!(!m.set_value("nope", "1"));
        assert!(!m.set_value("tag_range", "abc"));
        assert!(!m.set_value("menu_key", "bogus"));
        assert!(!m.set_value("mic_level", "1"));
        assert!(!m.set_value("test_sound", "x"));
        assert!(m.set_value("tag_range", "180"));
        assert_eq!(m.value("tag_range"), "180");
        assert!(m.set_value("voice_mode", "open"));
        assert_eq!(m.value("voice_mode"), "open");
        assert!(!m.set_value("voice_mode", "bogus"));
        assert!(m.set_value("voice_input_device", ""));
    }

    #[test]
    fn phone_default_and_bool_helper() {
        assert!(phone_home_label("1"));
        assert!(!phone_home_label("0"));
        let m = Menu::new(None);
        assert!(m.bool_value("voice"));
        assert!(m.bool_value("disable_phone"));
        assert!(!m.bool_value("debug"));
        assert_eq!(m.vk("chat_key", "Enter"), 0x0D);
        assert_eq!(m.f32_value("tag_range"), Some(150.0));
    }

    #[test]
    fn open_refreshes_key_choices_and_devices_are_kept() {
        let path = temp_ini("[vimp]\r\n");
        let mut m = Menu::new(Some(path.clone()));
        m.refresh_devices(
            &[MenuDevice { id: "m".into(), name: "Mic".into(), is_default: false }],
            &[],
        );
        m.values.insert("menu_key".into(), "F12".into());
        let mut lobby = Lobby::new("x");
        m.open(SETTINGS_PAGE, 5, &mut lobby);
        let res = ResourceSettings::new();
        let view = m.view(5, &lobby, &res);
        let row = view.rows.iter().find(|r| r.label == "This menu").unwrap();
        assert_eq!(row.value, "F12");
        m.close(0x1B);
        m.open(SETTINGS_PAGE, 6, &mut lobby);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
