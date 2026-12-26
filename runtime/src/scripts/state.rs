use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use mlua::{Lua, MultiValue, Value};

use vimp_proto::latent;

use crate::colshape;
use crate::keyheld::Motion;
use crate::profiler::Profiler;
use crate::resource_draw;
use crate::resource_settings::{self, Registry};
use crate::resources::FileBudget;
use crate::scripterror;

use crate::voice::Scripted;

use super::env::{Entity, ScriptEnv, TuningEquipment};
use super::native_call::StringArena;

pub(crate) const UI_PAGE_FILE: &str = "__vimp_ui_page";
pub(crate) const MAPS_FILE: &str = "__vimp_maps";
pub(crate) const LOADSCREEN_FILE: &str = "__vimp_loadscreen";
pub(crate) const FROM_SERVER: i32 = 65535;
pub(crate) const SCRIPT_ERROR_EVENT: &str = "onClientScriptError";
pub(crate) const JOIN_LOG_LINES: usize = 14;
pub(crate) const SCRIPTS_HELLO_WINDOW_MS: u64 = 60_000;
pub(crate) const FILE_QUIET_MS: u64 = 500;

pub(crate) const KIND_EVENT: u8 = 2;
pub(crate) const KIND_FILE: u8 = 3;
pub(crate) const KIND_START: u8 = 4;
pub(crate) const KIND_STOP: u8 = 5;
pub(crate) const KIND_STATE: u8 = 6;
pub(crate) const KIND_CONVAR: u8 = 7;
pub(crate) const KIND_HELLO_LATENT: u8 = 14;
pub(crate) const KIND_LATENT: u8 = 15;
pub(crate) const KIND_FILE_REF: u8 = 33;
pub(crate) const KIND_FILE_WANT: u8 = 34;
pub(crate) const KIND_FILE_KEY: u8 = 35;
pub(crate) const KIND_HELLO_SEAL: u8 = 61;
pub(crate) const KIND_FILE_KEY_SEALED: u8 = 62;
pub(crate) const KIND_FILE_SEALED: u8 = 63;

pub(crate) const COL_SHAPE_EVERY_MS: u64 = 50;
pub(crate) const MAX_MARKERS_PER_RESOURCE: usize = 32;
pub(crate) const MAX_MARKERS_ALL: usize = 48;

pub(crate) fn lua_err(msg: impl Into<String>) -> mlua::Error {
    mlua::Error::RuntimeError(msg.into())
}

pub(crate) fn bad_arg(n: usize, msg: &str) -> mlua::Error {
    lua_err(format!("bad argument #{} ({})", n, msg))
}

pub(crate) fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Nil => "nil",
        Value::Boolean(_) => "boolean",
        Value::LightUserData(_) => "userdata",
        Value::Integer(_) | Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Table(_) => "table",
        Value::Function(_) => "function",
        Value::Thread(_) => "thread",
        Value::UserData(_) => "userdata",
        Value::Error(_) => "error",
        _ => "value",
    }
}

pub(crate) fn arg(args: &[Value], n: usize) -> Value {
    args.get(n - 1).cloned().unwrap_or(Value::Nil)
}

pub(crate) fn truthy(v: &Value) -> bool {
    !matches!(v, Value::Nil | Value::Boolean(false))
}

pub(crate) fn arg_truthy(args: &[Value], n: usize) -> bool {
    truthy(&arg(args, n))
}

pub(crate) fn format_lua_number(n: f64) -> String {
    if n.is_finite() && n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else if n.is_nan() {
        "nan".to_string()
    } else if n.is_infinite() {
        if n > 0.0 { "inf".to_string() } else { "-inf".to_string() }
    } else {
        let s = format!("{}", n);
        if !s.contains('.') && !s.contains('e') && !s.contains('E') {
            format!("{}.0", s)
        } else {
            s
        }
    }
}

pub(crate) fn string_bytes(v: &Value) -> Option<Vec<u8>> {
    match v {
        Value::String(s) => Some(s.as_bytes().to_vec()),
        Value::Integer(i) => Some(i.to_string().into_bytes()),
        Value::Number(f) => Some(format_lua_number(*f).into_bytes()),
        _ => None,
    }
}

pub(crate) fn value_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.to_string_lossy(),
        Value::Integer(i) => i.to_string(),
        Value::Number(f) => format_lua_number(*f),
        Value::Boolean(b) => b.to_string(),
        Value::Nil => "nil".to_string(),
        other => type_name(other).to_string(),
    }
}

pub(crate) fn check_string(args: &[Value], n: usize) -> mlua::Result<String> {
    let v = arg(args, n);
    string_bytes(&v)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .ok_or_else(|| bad_arg(n, &format!("string expected, got {}", type_name(&v))))
}

pub(crate) fn check_lstring(args: &[Value], n: usize) -> mlua::Result<Vec<u8>> {
    let v = arg(args, n);
    string_bytes(&v).ok_or_else(|| bad_arg(n, &format!("string expected, got {}", type_name(&v))))
}

pub(crate) fn opt_string(args: &[Value], n: usize, default: &str) -> mlua::Result<String> {
    let v = arg(args, n);
    if v.is_nil() {
        return Ok(default.to_string());
    }
    string_bytes(&v)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .ok_or_else(|| bad_arg(n, &format!("string expected, got {}", type_name(&v))))
}

pub(crate) fn opt_lstring(args: &[Value], n: usize, default: &[u8]) -> mlua::Result<Vec<u8>> {
    let v = arg(args, n);
    if v.is_nil() {
        return Ok(default.to_vec());
    }
    string_bytes(&v).ok_or_else(|| bad_arg(n, &format!("string expected, got {}", type_name(&v))))
}

fn parse_number_text(t: &str) -> Option<f64> {
    let s = t.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        let hex = hex.trim();
        if hex.is_empty() {
            return None;
        }
        if let Ok(v) = i64::from_str_radix(hex, 16) {
            return Some(v as f64);
        }
        if let Ok(v) = u64::from_str_radix(hex, 16) {
            return Some(v as f64);
        }
        return None;
    }
    let lower = s.to_ascii_lowercase();
    if lower == "inf" || lower == "+inf" || lower == "infinity" || lower == "+infinity" {
        return Some(f64::INFINITY);
    }
    if lower == "-inf" || lower == "-infinity" {
        return Some(f64::NEG_INFINITY);
    }
    if lower == "nan" || lower == "+nan" || lower == "-nan" {
        return Some(f64::NAN);
    }
    s.parse::<f64>().ok()
}

pub(crate) fn to_number(v: &Value) -> Option<f64> {
    match v {
        Value::Integer(i) => Some(*i as f64),
        Value::Number(f) => Some(*f),
        Value::String(s) => parse_number_text(&String::from_utf8_lossy(&s.as_bytes())),
        _ => None,
    }
}

pub(crate) fn is_number(v: &Value) -> bool {
    to_number(v).is_some()
}

pub(crate) fn check_number(args: &[Value], n: usize) -> mlua::Result<f64> {
    let v = arg(args, n);
    to_number(&v).ok_or_else(|| bad_arg(n, &format!("number expected, got {}", type_name(&v))))
}

pub(crate) fn opt_number(args: &[Value], n: usize, default: f64) -> mlua::Result<f64> {
    let v = arg(args, n);
    if v.is_nil() {
        Ok(default)
    } else {
        to_number(&v).ok_or_else(|| bad_arg(n, &format!("number expected, got {}", type_name(&v))))
    }
}

fn float_to_integer(f: f64) -> Option<i64> {
    if !f.is_finite() || f.fract() != 0.0 {
        return None;
    }
    if f >= -9223372036854775808.0 && f < 9223372036854775808.0 {
        Some(f as i64)
    } else {
        None
    }
}

pub(crate) fn to_integer_exact(v: &Value) -> Option<i64> {
    match v {
        Value::Integer(i) => Some(*i),
        Value::Number(f) => float_to_integer(*f),
        Value::String(s) => {
            let text = String::from_utf8_lossy(&s.as_bytes()).into_owned();
            let t = text.trim();
            if t.is_empty() {
                return None;
            }
            if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
                let hex = hex.trim();
                if let Ok(v) = i64::from_str_radix(hex, 16) {
                    return Some(v);
                }
                return u64::from_str_radix(hex, 16).ok().map(|v| v as i64);
            }
            if let Ok(i) = t.parse::<i64>() {
                return Some(i);
            }
            if let Ok(i) = t.parse::<u64>() {
                return Some(i as i64);
            }
            parse_number_text(t).and_then(float_to_integer)
        }
        _ => None,
    }
}

pub(crate) fn to_integer_loose(v: &Value) -> i64 {
    to_integer_exact(v).unwrap_or(0)
}

pub(crate) fn is_integer(v: &Value) -> bool {
    matches!(v, Value::Integer(_))
}

pub(crate) fn check_integer(args: &[Value], n: usize) -> mlua::Result<i64> {
    let v = arg(args, n);
    to_integer_exact(&v).ok_or_else(|| bad_arg(n, &format!("number has no integer representation, got {}", type_name(&v))))
}

pub(crate) fn opt_integer(args: &[Value], n: usize, default: i64) -> mlua::Result<i64> {
    let v = arg(args, n);
    if v.is_nil() {
        return Ok(default);
    }
    to_integer_exact(&v).ok_or_else(|| bad_arg(n, &format!("number has no integer representation, got {}", type_name(&v))))
}

pub(crate) fn check_table(args: &[Value], n: usize) -> mlua::Result<mlua::Table> {
    match arg(args, n) {
        Value::Table(t) => Ok(t),
        v => Err(bad_arg(n, &format!("table expected, got {}", type_name(&v)))),
    }
}

pub(crate) fn check_boolean(args: &[Value], n: usize) -> mlua::Result<bool> {
    match arg(args, n) {
        Value::Boolean(b) => Ok(b),
        v => Err(bad_arg(n, &format!("boolean expected, got {}", type_name(&v)))),
    }
}

pub(crate) fn r0() -> mlua::Result<MultiValue> {
    Ok(MultiValue::new())
}

pub(crate) fn r1(v: Value) -> mlua::Result<MultiValue> {
    Ok(MultiValue::from_vec(vec![v]))
}

pub(crate) fn rets(v: Vec<Value>) -> mlua::Result<MultiValue> {
    Ok(MultiValue::from_vec(v))
}

pub(crate) fn lua_int(i: i64) -> Value {
    Value::Integer(i)
}

pub(crate) fn lua_num(f: f64) -> Value {
    Value::Number(f)
}

pub(crate) fn lua_string(lua: &Lua, s: impl AsRef<[u8]>) -> mlua::Result<Value> {
    Ok(Value::String(lua.create_string(s.as_ref())?))
}

pub(crate) fn err_text(e: &mlua::Error) -> String {
    match e {
        mlua::Error::CallbackError { cause, .. } => err_text(cause),
        mlua::Error::RuntimeError(s) => s.clone(),
        mlua::Error::SyntaxError { message, .. } => message.clone(),
        other => other.to_string(),
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct BlipOptions {
    pub visible: bool,
    pub scale: f32,
    pub retries: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct KeyMap {
    pub cmd: String,
    pub res: String,
    pub vk: i32,
    pub raw: bool,
    pub down: bool,
    pub stale: bool,
    pub movement: Motion,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Waiting {
    pub paths: BTreeSet<String>,
    pub start: bool,
    pub scripts: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct LoadscreenState {
    pub res: String,
    pub manual: bool,
    pub up: bool,
    pub done: bool,
    pub opened_at: u64,
}

#[derive(Clone, Debug, Default)]
pub struct ScenarioAsk {
    pub ped: Entity,
    pub hash: u32,
    pub seq: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct PageAsk {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub tw: u32,
    pub th: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct PageTextureState {
    pub owner: String,
    pub slots: u32,
    pub asks: [Option<PageAsk>; 4],
    pub paused: [bool; 4],
    pub versions: [u32; 4],
    pub gap_ms: [u64; 4],
    pub copies: [u32; 4],
    pub kept: [bool; 4],
    pub layout: [i32; 4],
    pub state: [i32; 4],
    pub known_version: [u32; 4],
    pub counts: PagePictureCounts,
    pub seen: [u32; 16],
}

impl Default for PageTextureState {
    fn default() -> Self {
        PageTextureState {
            owner: String::new(),
            slots: 0,
            asks: [None; 4],
            paused: [false; 4],
            versions: [0; 4],
            gap_ms: [33; 4],
            copies: [0; 4],
            kept: [false; 4],
            layout: [0; 4],
            state: [0; 4],
            known_version: [0; 4],
            counts: PagePictureCounts::default(),
            seen: [0; 16],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct PagePictureCounts {
    pub pictures: u32,
    pub in_list: u32,
    pub start_copies: u32,
    pub no_texture: u32,
    pub no_barrier: u32,
    pub no_upload: u32,
    pub refresh_us: u64,
    pub refresh_max_us: u64,
    pub follows: u32,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PromptStore {
    pub prompts: BTreeMap<i32, PromptInfo>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PromptInfo {
    pub owner: String,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct EntityLists {
    pub known: bool,
    pub list: Vec<crate::scripts::env::Networked>,
    pub by_handle: HashMap<i32, usize>,
    pub by_net: HashMap<i32, usize>,
    pub pools: HashMap<i32, Vec<i32>>,
}

#[derive(Clone, Debug, Default)]
pub struct UsageRow {
    pub name: String,
    pub last_ms_per_frame: f32,
    pub last_peak_ms: f32,
    pub kb: u32,
}

pub(crate) struct Vm {
    pub name: String,
    pub lua: Lua,
    pub kvp: BTreeMap<String, Vec<u8>>,
    pub kvp_dirty: bool,
    pub js: bool,
    pub cs: bool,
    pub busy_ns: u64,
    pub peak_ns: u64,
    pub last_ms_per_frame: f32,
    pub last_peak_ms: f32,
    pub block_keys: bool,
    pub block_mouse: bool,
    pub markers: BTreeMap<i32, i32>,
    pub next_marker: i32,
    pub tuning_captures: BTreeMap<i64, TuningEquipment>,
    pub blips: BTreeMap<i32, BlipOptions>,
    pub pending_blips: bool,
    pub presence: [String; 11],
    pub presence_revision: u64,
}

impl Vm {
    pub fn new(name: String, lua: Lua) -> Self {
        Vm {
            name,
            lua,
            kvp: BTreeMap::new(),
            kvp_dirty: false,
            js: false,
            cs: false,
            busy_ns: 0,
            peak_ns: 0,
            last_ms_per_frame: 0.0,
            last_peak_ms: 0.0,
            block_keys: false,
            block_mouse: false,
            markers: BTreeMap::new(),
            next_marker: 1,
            tuning_captures: BTreeMap::new(),
            blips: BTreeMap::new(),
            pending_blips: false,
            presence: std::array::from_fn(|_| String::new()),
            presence_revision: 0,
        }
    }
}

pub(crate) struct Shared {
    pub env: Arc<dyn ScriptEnv>,
    pub runtimes: Option<super::runtimes::Runtimes>,
    pub enabled: bool,
    pub data_dir: String,
    pub start_ms: u64,
    pub latent: bool,
    pub latent_out: latent::Outbox,
    pub latent_in: latent::Inbox,
    pub vms: Vec<Vm>,
    pub draw_frame: resource_draw::Frame,
    pub settings: Arc<Registry>,
    pub files: BTreeMap<String, BTreeMap<String, Vec<u8>>>,
    pub file_budget: FileBudget,
    pub convars: BTreeMap<String, String>,
    pub states: BTreeMap<String, BTreeMap<String, Vec<u8>>>,
    pub commands: BTreeMap<String, String>,
    pub keys: Vec<KeyMap>,
    pub last_error: String,
    pub join_log: VecDeque<String>,
    pub resources_started: usize,
    pub current_file: String,
    pub last_file_at: u64,
    pub scripts_hello_at: u64,
    pub waiting: BTreeMap<String, Waiting>,
    pub has_file_key: bool,
    pub file_key: [u8; 32],
    pub seal_asked: bool,
    pub has_session: bool,
    pub seal_secret: [u8; 32],
    pub seal_pub: [u8; 32],
    pub session_key: [u8; 32],
    pub cache_dir: Option<PathBuf>,
    pub error_gate: scripterror::Gate,
    pub telling_error: bool,
    pub event_canceled: bool,
    pub was_event_canceled: bool,
    pub ents: Vec<Entity>,
    pub ent_ids: HashMap<(u64, u64), i32>,
    pub colshapes: colshape::Set,
    pub colshapes_at: u64,
    pub presence_revision: u64,
    pub presence_dirty: bool,
    pub voice_owner: String,
    pub scripted: Scripted,
    pub page_texture: PageTextureState,
    pub shots: BTreeMap<u32, String>,
    pub profiler: Profiler,
    pub prof_said: Vec<String>,
    pub was_focused: bool,
    pub usage_since: u64,
    pub usage_frames: i32,
    pub last_save: u64,
    pub world_touched_at: u64,
    pub scenario_ask: ScenarioAsk,
    pub loadscreen: LoadscreenState,
    pub lists: EntityLists,
    pub prompts: PromptStore,
    pub next_tuning_token: i64,
    pub refused_number_said: u32,
    pub refused_name_said: bool,
    pub file_limit_said: u32,
    pub cache_write_said: u32,
    pub arena: StringArena,
}

impl Shared {
    pub fn new(env: Arc<dyn ScriptEnv>, data_dir: &str, enabled: bool) -> Self {
        let start = env.now_ms();
        let settings = Arc::new(Registry::new());
        Shared {
            env,
            runtimes: None,
            enabled,
            data_dir: data_dir.to_string(),
            start_ms: start,
            latent: false,
            latent_out: latent::Outbox::default(),
            latent_in: latent::Inbox::default(),
            vms: Vec::new(),
            draw_frame: resource_draw::Frame::new(),
            settings,
            files: BTreeMap::new(),
            file_budget: FileBudget::default(),
            convars: BTreeMap::new(),
            states: BTreeMap::new(),
            commands: BTreeMap::new(),
            keys: Vec::new(),
            last_error: String::new(),
            join_log: VecDeque::new(),
            resources_started: 0,
            current_file: String::new(),
            last_file_at: 0,
            scripts_hello_at: 0,
            waiting: BTreeMap::new(),
            has_file_key: false,
            file_key: [0u8; 32],
            seal_asked: false,
            has_session: false,
            seal_secret: [0u8; 32],
            seal_pub: [0u8; 32],
            session_key: [0u8; 32],
            cache_dir: None,
            error_gate: scripterror::Gate::new(),
            telling_error: false,
            event_canceled: false,
            was_event_canceled: false,
            ents: vec![Entity::default()],
            ent_ids: HashMap::new(),
            colshapes: colshape::Set::new(),
            colshapes_at: 0,
            presence_revision: 0,
            presence_dirty: false,
            voice_owner: String::new(),
            scripted: Scripted::default(),
            page_texture: PageTextureState::default(),
            shots: BTreeMap::new(),
            profiler: Profiler::new(),
            prof_said: Vec::new(),
            was_focused: false,
            usage_since: 0,
            usage_frames: 0,
            last_save: 0,
            world_touched_at: 0,
            scenario_ask: ScenarioAsk::default(),
            loadscreen: LoadscreenState::default(),
            lists: EntityLists::default(),
            prompts: PromptStore::default(),
            next_tuning_token: 0,
            refused_number_said: 0,
            refused_name_said: false,
            file_limit_said: 0,
            cache_write_said: 0,
            arena: StringArena::new(),
        }
    }

    pub fn now(&self) -> u64 {
        self.env.now_ms()
    }

    pub fn log_line(&self, line: &str) {
        self.env.log(line);
    }

    pub fn join_log(&mut self, line: &str) {
        if line.is_empty() {
            return;
        }
        if self.join_log.back().is_some_and(|l| l == line) {
            return;
        }
        self.join_log.push_back(line.to_string());
        while self.join_log.len() > JOIN_LOG_LINES {
            self.join_log.pop_front();
        }
    }

    pub fn handle_of(&mut self, e: &Entity) -> i64 {
        if !e.valid() {
            return 0;
        }
        let k = (e.a, e.b);
        if let Some(&id) = self.ent_ids.get(&k) {
            return id as i64;
        }
        let id = self.ents.len() as i32;
        self.ents.push(*e);
        self.ent_ids.insert(k, id);
        id as i64
    }

    pub fn entity_of(&self, h: i64) -> Entity {
        if h <= 0 || h >= self.ents.len() as i64 {
            return Entity::default();
        }
        self.ents[h as usize]
    }

    pub fn find_vm(&self, name: &str) -> Option<usize> {
        self.vms.iter().position(|v| v.name == name)
    }

    pub fn find_vm_ci(&self, name: &str) -> Option<usize> {
        if let Some(i) = self.find_vm(name) {
            return Some(i);
        }
        self.vms.iter().position(|v| v.name.eq_ignore_ascii_case(name))
    }

    pub fn settings_prefix(res: &str) -> String {
        format!("{}{}:", resource_settings::KVP_PREFIX, res)
    }

    pub fn kvp_path(&self, res: &str) -> Option<std::path::PathBuf> {
        let base = if self.data_dir.is_empty() { std::path::Path::new(".") } else { std::path::Path::new(&self.data_dir) };
        crate::kvp_namespace::file(base, &self.env.server_address(), res)
    }

    pub fn kvp_load(&self, res: &str) -> Option<BTreeMap<String, Vec<u8>>> {
        let path = self.kvp_path(res)?;
        let all = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(BTreeMap::new()),
            Err(_) => return None,
        };
        let mut out = BTreeMap::new();
        let mut p = 0usize;
        while let (Some(k), Some(v)) = (take_str(&all, &mut p), take_str(&all, &mut p)) {
            out.insert(String::from_utf8_lossy(&k).into_owned(), v);
        }
        Some(out)
    }

    pub fn kvp_save(&mut self, vm_index: usize) {
        let name = self.vms[vm_index].name.clone();
        let mut disk = match self.kvp_load(&name) {
            Some(m) => m,
            None => {
                self.log_line(&format!("scripts: cannot read storage for {}", name));
                return;
            }
        };
        let own = Self::settings_prefix(&name);
        let reserved = resource_settings::KVP_PREFIX;
        let mut kvp = std::mem::take(&mut self.vms[vm_index].kvp);
        kvp.retain(|k, _| !(k.starts_with(reserved) && !k.starts_with(&own)));
        for (k, v) in disk.iter() {
            if k.starts_with(reserved) && !k.starts_with(&own) {
                kvp.insert(k.clone(), v.clone());
            }
        }
        disk.clear();
        let mut out = Vec::new();
        for (k, v) in kvp.iter() {
            put_str(&mut out, k.as_bytes());
            put_str(&mut out, v);
        }
        let path = self.kvp_path(&name);
        let Some(path) = path else {
            self.log_line(&format!("scripts: no storage file for {}", name));
            self.vms[vm_index].kvp = kvp;
            return;
        };
        self.vms[vm_index].kvp = kvp;
        if std::fs::write(&path, &out).is_err() {
            self.log_line(&format!("scripts: cannot write storage for {}", name));
            return;
        }
        self.vms[vm_index].kvp_dirty = false;
    }
}

pub(crate) fn put_str(out: &mut Vec<u8>, s: &[u8]) {
    let n = s.len().min(0xFFFF);
    out.push((n & 0xFF) as u8);
    out.push((n >> 8) as u8);
    out.extend_from_slice(&s[..n]);
}

pub(crate) fn take_str_slice<'a>(src: &'a [u8], pos: &mut usize) -> Option<&'a [u8]> {
    if *pos + 2 > src.len() {
        return None;
    }
    let len = usize::from(src[*pos]) | (usize::from(src[*pos + 1]) << 8);
    if *pos + 2 + len > src.len() {
        return None;
    }
    let out = &src[*pos + 2..*pos + 2 + len];
    *pos += 2 + len;
    Some(out)
}

pub(crate) fn take_str(src: &[u8], pos: &mut usize) -> Option<Vec<u8>> {
    take_str_slice(src, pos).map(<[u8]>::to_vec)
}

pub(crate) fn pack_one_string(s: &[u8]) -> Vec<u8> {
    let mut o = Vec::new();
    o.push(0x91);
    if s.len() < 32 {
        o.push(0xA0 | s.len() as u8);
    } else {
        o.push(0xDA);
        let n = s.len().min(0xFFFF);
        o.push((n >> 8) as u8);
        o.push((n & 0xFF) as u8);
    }
    o.extend_from_slice(&s[..s.len().min(0xFFFF)]);
    o
}

pub struct SharedCell {
    pub mutex: Mutex<Shared>,
}

impl SharedCell {
    pub fn new(shared: Shared) -> Arc<SharedCell> {
        Arc::new(SharedCell { mutex: Mutex::new(shared) })
    }
}

pub struct ScriptHost {
    pub(crate) cell: Arc<SharedCell>,
}

pub(crate) fn make_shared(env: Arc<dyn ScriptEnv>, data_dir: &str, enabled: bool) -> Arc<SharedCell> {
    SharedCell::new(Shared::new(env, data_dir, enabled))
}

impl SharedCell {
    pub fn lock(&self) -> MutexGuard<'_, Shared> {
        match self.mutex.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        }
    }
}
