use crate::api::{
    KeyboardHandler, ScriptMain, VhPad, GET_FRAME_COUNT, GET_ID_OF_THIS_THREAD, HOOK_VERSION,
    KNOWN_BUILD, NATIVE_RET_CELLS, PLAYER_PED_ID, VH_BLOCK_KEYBOARD, VH_BLOCK_PAD_NAV,
};
use crate::client::{chat_vk, ClientShell, SystemClipboard};
use crate::detour::RawDetour;
use crate::fiber::{self, ScriptRegistry};
use crate::input::{self, BlockState, PadPoller};
use crate::natives::{self, Invoker, NativeContext, NativeHandler};
use crate::overlay::{OverlayItem, OverlayState};
use crate::pe::PeImage;
use crate::plugin::{self, Plugin};
use crate::present::{self, PresentHost};
use crate::providers::GameEnv;
use crate::schedule::ThreadElection;
use std::cell::UnsafeCell;
use std::collections::{BTreeMap, HashMap};
use std::ffi::c_void;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{
    AtomicBool, AtomicI32, AtomicI64, AtomicU32, AtomicU64, AtomicUsize, Ordering,
};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use vimp_client::menu::Menu;
use vimp_client::voice::{self, FrameContext, Mode, Scripted};
use vimp_client::{ChatKey, ChatMods, ClientOptions, HostEnv, Profiler, RuntimeConfig};
use vimp_present::{Mods, TextMetrics};
use windows_sys::Win32::Foundation::{CloseHandle, HMODULE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Module32FirstW, Module32NextW, MODULEENTRY32W, TH32CS_SNAPMODULE,
    TH32CS_SNAPMODULE32,
};
use windows_sys::Win32::System::LibraryLoader::{
    GetModuleFileNameW, GetModuleHandleExW, GetModuleHandleW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
    GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
};
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::System::Threading::{
    CreateThread, GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId, Sleep,
    TerminateProcess,
};

const IMAGE_PREFIXES: [&str; 3] = ["victory-image-", "darner-image-", "larp-image-"];
const GAME_PDB: &[u8] = b"game_scarlett_master.pdb";
const MIN_GAME_IMAGE: usize = 64 << 20;
const DEBUG_DIRECTORY_INDEX: usize = 6;
const IMAGE_DEBUG_TYPE_CODEVIEW: u32 = 2;
const DEBUG_DIR_ENTRY_SIZE: usize = 28;

pub struct KeyState {
    pub was_down: [u8; 256],
}

impl Default for KeyState {
    fn default() -> Self {
        KeyState { was_down: [0; 256] }
    }
}

pub struct TickGate {
    pub last_frame: i64,
    pub election: ThreadElection,
    pub report_ticks: u32,
    pub report_start: u64,
    pub reports: u32,
}

impl Default for TickGate {
    fn default() -> Self {
        TickGate {
            last_frame: -1,
            election: ThreadElection::new(),
            report_ticks: 0,
            report_start: 0,
            reports: 0,
        }
    }
}

pub struct App {
    pub invoker: Mutex<Invoker>,
    pub pause: Mutex<crate::pause::Keeper>,
    pub frontend: Mutex<vimp_client::frontend::Frontend>,
    pub presence: Mutex<vimp_client::discord_presence::Mailbox>,
    pub markers: Mutex<vimp_client::script_env_marker::EnvMarkerState>,
    pub slowmo: Mutex<vimp_client::slowmo::State>,
    pub signtext: Mutex<vimp_client::signtext::State>,
    pub profiler: Mutex<Profiler>,
    pub voice: VoiceHost,
    pub scripts: ScriptRegistry,
    pub overlay: Mutex<OverlayState>,
    pub block: BlockState,
    pub keyboard: Mutex<Vec<KeyboardHandler>>,
    pub key_state: Mutex<KeyState>,
    pub pads: Mutex<PadPoller>,
    pub reload: AtomicBool,
    pub ticking: AtomicBool,
    pub tick_thread: AtomicU32,
    pub hook_dir: RwLock<PathBuf>,
    pub shadow_root: RwLock<Option<PathBuf>>,
    pub plugins: Mutex<Vec<Plugin>>,
    pub generation: AtomicU32,
    pub game_base: AtomicUsize,
    pub game_size: AtomicUsize,
    pub game_build: AtomicU32,
    pub tick: Mutex<TickGate>,
    pub client: Mutex<ClientShell>,
    pub my_id: AtomicI32,
    pub input_taken: AtomicBool,
    pub typing: AtomicBool,
    pub menu_open: AtomicBool,
    pub script_out: Mutex<Vec<(u8, Vec<u8>)>>,
    pub script_nodes: Mutex<Vec<(u16, u8, u16, Vec<u8>)>>,
    pub script_claims: Mutex<Vec<(u16, u8)>>,
    pub notices: Mutex<Vec<(String, String, u32)>>,
    pub net_pending: AtomicUsize,
    pub server_endpoint: Mutex<String>,
    pub clock_have: AtomicBool,
    pub clock_offset: AtomicI64,
    pub devtools_off: AtomicBool,
    pub ui_unit: AtomicU32,
    pub voice_state_now: Mutex<Option<voice::State>>,
    pub metrics: TextMetrics,
    pub log_cursor: AtomicU64,
    pub fps: AtomicU32,
    fps_since: AtomicU64,
    fps_frames: AtomicU32,
    pub present: Mutex<PresentHost>,
}

pub struct VoiceHost {
    pub core: Arc<voice::Core>,
    pub scripted: Mutex<Scripted>,
    pub on: AtomicBool,
    used_said: AtomicBool,
    sent: Mutex<VoiceSent>,
}

#[derive(Default)]
struct VoiceSent {
    channel: i32,
    listens: Vec<i32>,
    state_at: u64,
    last_log: u64,
    applied: Option<AppliedVoice>,
}

#[derive(Clone, PartialEq)]
struct AppliedVoice {
    mode: Mode,
    input: String,
    output: String,
    fake: bool,
    vad: f32,
}

impl VoiceHost {
    pub fn new() -> VoiceHost {
        VoiceHost {
            core: Arc::new(voice::Core::new()),
            scripted: Mutex::new(Scripted::default()),
            on: AtomicBool::new(false),
            used_said: AtomicBool::new(false),
            sent: Mutex::new(VoiceSent::default()),
        }
    }

    pub fn apply_scripted(&self, voice: &voice::ScriptVoice) {
        self.scripted.lock().unwrap().apply(voice);
    }

    pub fn stop_scripted(&self) {
        self.scripted.lock().unwrap().deactivate();
    }

    pub fn state(&self, cfg: &RuntimeConfig, now: u64) -> voice::State {
        let sc = self.scripted.lock().unwrap();
        let key = vimp_ui::key_ini_name(cfg.voice_key_vk);
        self.core.state(self.on.load(Ordering::Relaxed), cfg.voice_mode, &key, sc.muted, now)
    }

    pub fn talking(&self, id: i32, my_id: i32, now: u64) -> bool {
        if id == my_id {
            self.core.self_talking(now)
        } else {
            id >= 0 && self.core.talking(id as u16, now)
        }
    }
}

fn applied_voice(cfg: &RuntimeConfig) -> AppliedVoice {
    AppliedVoice {
        mode: cfg.voice_mode,
        input: cfg.voice_input_device.clone(),
        output: cfg.voice_output_device.clone(),
        fake: cfg.voice_test_tone,
        vad: cfg.voice_vad,
    }
}

fn voice_live_settings(app: &App, cfg: &RuntimeConfig) {
    let next = applied_voice(cfg);
    let mut sent = app.voice.sent.lock().unwrap();
    if sent.applied.as_ref() == Some(&next) {
        return;
    }
    let prev = sent.applied.replace(next.clone());
    drop(sent);
    let core = &app.voice.core;
    core.set_vad_level(cfg.voice_vad);
    core.set_fake_mic(cfg.voice_test_tone);
    core.set_devices(&cfg.voice_input_device, &cfg.voice_output_device);
    let listen = cfg.voice_mode == Mode::Listen;
    let listen_changed = prev.as_ref().is_some_and(|p| (p.mode == Mode::Listen) != listen);
    if listen_changed {
        core.set_listen_only(listen);
    }
    core.set_open_mic(cfg.voice_mode == Mode::Open);
    core.set_volume(cfg.voice_volume);
    core.set_mic_gain(cfg.mic_gain);
    let restart = prev.as_ref().is_some_and(|p| {
        p.input != next.input || p.output != next.output || p.fake != next.fake || (p.mode == Mode::Listen) != listen
    });
    if restart {
        voice::restart_devices();
    }
}

fn voice_follow(app: &App, cfg: &RuntimeConfig, joined: bool) {
    let used = joined && app.voice.scripted.lock().map(|s| s.active).unwrap_or(false);
    if used != app.voice.used_said.swap(used, Ordering::Relaxed) {
        crate::logf!(
            "voice: {}",
            if used {
                "a resource of this server uses voice chat"
            } else {
                "no resource uses voice chat now"
            }
        );
    }
    let want = cfg.voice && used;
    let on = app.voice.on.load(Ordering::Relaxed);
    if want && !on {
        let core = &app.voice.core;
        core.set_open_mic(cfg.voice_mode == Mode::Open);
        core.set_listen_only(cfg.voice_mode == Mode::Listen);
        core.set_vad_level(cfg.voice_vad);
        core.set_volume(cfg.voice_volume);
        core.set_mic_gain(cfg.mic_gain);
        core.set_fake_mic(cfg.voice_test_tone);
        core.set_devices(&cfg.voice_input_device, &cfg.voice_output_device);
        app.voice.sent.lock().unwrap().applied = Some(applied_voice(cfg));
        let logger: voice::Logger = Arc::new(|line: &str| crate::logf!("{line}"));
        let started = voice::start_devices(app.voice.core.clone(), logger);
        app.voice.on.store(started, Ordering::Relaxed);
        crate::logf!(
            "voice: on for a resource of this server ({}, key 0x{:02X})",
            cfg.voice_mode.name(),
            cfg.voice_key_vk
        );
    } else if !want && on {
        voice::stop_devices();
        app.voice.on.store(false, Ordering::Relaxed);
        crate::logf!("voice: off (microphone and speakers closed)");
    } else if want && on {
        voice_live_settings(app, cfg);
    }
}

fn voice_pump(
    app: &App,
    client: &mut ClientShell,
    now: u64,
    focused: bool,
    key_down: bool,
    me_pos: Option<[f32; 3]>,
    yaw: f32,
    remotes: &BTreeMap<u16, [f32; 3]>,
) {
    let runtime = client.link.runtime_mut();
    voice_follow(app, &runtime.config, runtime.player_id().is_some());
    let core = &app.voice.core;
    for (from, seq, range, data) in runtime.net_mut().take_voice_frames() {
        core.on_from(from, seq, range, &data, now);
    }
    for (seq, heard_by, flags) in runtime.net_mut().take_voice_acks() {
        core.on_ack(seq, heard_by, flags, now);
    }
    if app.voice.on.load(Ordering::Relaxed) {
        let sc = app.voice.scripted.lock().unwrap().clone();
        let cfg = &runtime.config;
        let ctx = FrameContext {
            on: true,
            now,
            focused,
            key_down,
            voice_enabled: cfg.voice,
            mode: cfg.voice_mode,
            volume: cfg.voice_volume,
            mic_gain: cfg.mic_gain,
            test_tone: cfg.voice_test_tone,
            scripted: &sc,
            me_pos,
            yaw_rad: yaw,
            remotes,
        };
        core.frame(&ctx);
        let joined = runtime.player_id().is_some();
        let mut state_out = None;
        let mut log_line = None;
        {
            let mut sent = app.voice.sent.lock().unwrap();
            if joined
                && (sc.channel != sent.channel
                    || sc.listens != sent.listens
                    || now.saturating_sub(sent.state_at) > 1000)
            {
                let listens: Vec<i32> = sc.listens.iter().take(voice::MAX_TARGETS).copied().collect();
                state_out = Some((sc.channel, listens));
                sent.channel = sc.channel;
                sent.listens = sc.listens.clone();
                sent.state_at = now;
            }
            if now.saturating_sub(sent.last_log) >= 10_000 {
                sent.last_log = now;
                let mut who = String::new();
                for (id, _) in core.speakers() {
                    who.push(' ');
                    who.push_str(&id.to_string());
                    if core.talking(id, now) {
                        who.push_str("(talking)");
                    }
                }
                log_line = Some(format!(
                    "voice: mic {:.4}, sent {}, played {}, made up {}, {}, speakers:{}",
                    core.mic_level(),
                    core.frames_sent(),
                    core.frames_played(),
                    core.frames_lost(),
                    if sc.active && sc.has_target { "script route" } else { "proximity" },
                    if who.is_empty() { " none".to_string() } else { who }
                ));
            }
        }
        if let Some((channel, listens)) = state_out {
            let _ = runtime.net_mut().queue_voice_state(channel, listens);
        }
        if let Some(line) = log_line {
            crate::logf!("{line}");
        }
    }
    for frame in core.take_outgoing() {
        let _ = runtime.net_mut().queue_voice(
            frame.seq,
            frame.flags,
            frame.range,
            frame.channels,
            frame.players,
            frame.data,
        );
    }
}

static APP: OnceLock<App> = OnceLock::new();

pub fn app() -> &'static App {
    APP.get_or_init(|| {
        let metrics = TextMetrics::new();
        let shell = ClientShell::offline(
            RuntimeConfig::new("Player"),
            Box::new(metrics.clone()),
            Box::new(SystemClipboard),
        );
        App {
            invoker: Mutex::new(Invoker::new(None)),
            pause: Mutex::new(crate::pause::Keeper::default()),
            frontend: Mutex::new(vimp_client::frontend::Frontend::new()),
            presence: Mutex::new(vimp_client::discord_presence::Mailbox::new()),
            markers: Mutex::new(vimp_client::script_env_marker::EnvMarkerState::default()),
            slowmo: Mutex::new(vimp_client::slowmo::State::new()),
            signtext: Mutex::new(vimp_client::signtext::State::new()),
            profiler: Mutex::new(Profiler::new()),
            voice: VoiceHost::new(),
            scripts: ScriptRegistry::new(),
            overlay: Mutex::new(OverlayState::new()),
            block: BlockState::new(),
            keyboard: Mutex::new(Vec::new()),
            key_state: Mutex::new(KeyState::default()),
            pads: Mutex::new(PadPoller::new()),
            reload: AtomicBool::new(false),
            ticking: AtomicBool::new(false),
            tick_thread: AtomicU32::new(0),
            hook_dir: RwLock::new(PathBuf::new()),
            shadow_root: RwLock::new(None),
            plugins: Mutex::new(Vec::new()),
            generation: AtomicU32::new(0),
            game_base: AtomicUsize::new(0),
            game_size: AtomicUsize::new(0),
            game_build: AtomicU32::new(0),
            tick: Mutex::new(TickGate::default()),
            client: Mutex::new(shell),
            my_id: AtomicI32::new(-1),
            input_taken: AtomicBool::new(false),
            typing: AtomicBool::new(false),
            menu_open: AtomicBool::new(false),
            script_out: Mutex::new(Vec::new()),
            script_nodes: Mutex::new(Vec::new()),
            script_claims: Mutex::new(Vec::new()),
            notices: Mutex::new(Vec::new()),
            net_pending: AtomicUsize::new(0),
            server_endpoint: Mutex::new(String::new()),
            clock_have: AtomicBool::new(false),
            clock_offset: AtomicI64::new(0),
            devtools_off: AtomicBool::new(false),
            ui_unit: AtomicU32::new(1.0f32.to_bits()),
            voice_state_now: Mutex::new(None),
            metrics,
            log_cursor: AtomicU64::new(0),
            fps: AtomicU32::new(0),
            fps_since: AtomicU64::new(0),
            fps_frames: AtomicU32::new(0),
            present: Mutex::new(PresentHost::new()),
        }
    })
}

fn render_frame(app: &App, now: u64) {
    let (items, textures): (Vec<OverlayItem>, Vec<PathBuf>) = {
        let Ok(mut overlay) = app.overlay.lock() else {
            return;
        };
        overlay.append_toasts(now);
        overlay.end_frame();
        (overlay.published().to_vec(), overlay.textures().to_vec())
    };
    let local_running = app.scripts.active_len() + app.scripts.pending_len() > 0;
    present::render_overlay(app, &items, &textures, local_running, now);
}

#[derive(Clone, Copy)]
struct TickInfo {
    frame: NativeHandler,
    thread: NativeHandler,
    original: NativeHandler,
}

static TICK_INFO: OnceLock<TickInfo> = OnceLock::new();
static DETOUR: Mutex<Option<RawDetour>> = Mutex::new(None);
static STARTED: AtomicBool = AtomicBool::new(false);
static READY: AtomicBool = AtomicBool::new(false);

struct RetBuf(UnsafeCell<[u64; NATIVE_RET_CELLS]>);
unsafe impl Sync for RetBuf {}
static REFUSED_RET: RetBuf = RetBuf(UnsafeCell::new([0; NATIVE_RET_CELLS]));

fn refused_ret() -> *mut u64 {
    REFUSED_RET.0.get() as *mut u64
}

pub fn register_script(module: usize, main: ScriptMain) {
    app().scripts.register(module, main);
    crate::logf!("script registered by module 0x{module:X}");
}

pub fn unregister_script(module: usize) {
    let touched = app().scripts.unregister(module);
    crate::logf!("script unregistered by module 0x{module:X} ({touched} stopped)");
}

pub fn script_wait(ms: u32) {
    if !fiber::set_wake_at(ms as u64) {
        crate::logf!("scriptWait called outside a script fiber");
    }
}

pub fn request_reload() {
    app().reload.store(true, Ordering::Release);
}

pub fn native_init(id: u64) {
    app().invoker.lock().unwrap().init(id);
}

pub fn native_push64(cell: u64) {
    app().invoker.lock().unwrap().push64(cell);
}

pub fn native_call() -> *mut u64 {
    let app = app();
    if !fiber::in_script() || unsafe { GetCurrentThreadId() } != app.tick_thread.load(Ordering::Acquire) {
        crate::logf!("nativeCall refused outside a script fiber");
        return refused_ret();
    }
    let mut invoker = app.invoker.lock().unwrap();
    let result = invoker.call();
    result.as_ptr() as *mut u64
}

pub fn native_exists(id: u64) -> i32 {
    let invoker = app().invoker.lock().unwrap();
    i32::from(invoker.native_exists(id))
}

pub fn keyboard_register(handler: KeyboardHandler) {
    app().keyboard.lock().unwrap().push(handler);
}

pub fn keyboard_unregister(handler: KeyboardHandler) {
    app()
        .keyboard
        .lock()
        .unwrap()
        .retain(|&entry| !std::ptr::fn_addr_eq(entry, handler));
}

pub fn block_game_input(what: u32) {
    app().block.request(what);
}

#[allow(clippy::missing_safety_doc)]
pub unsafe fn get_pad_state(out: *mut VhPad) -> i32 {
    if out.is_null() {
        return 0;
    }
    let app = app();
    let mut pads = app.pads.lock().unwrap();
    input::poll_pads(&mut pads);
    let (merged, any) = pads.merged();
    *out = merged;
    i32::from(any)
}

pub fn draw_rect(x: f32, y: f32, w: f32, h: f32, rgba: u32) {
    app().overlay.lock().unwrap().draw_rect(x, y, w, h, rgba);
}

pub fn draw_text(text: &str, x: f32, y: f32, size: f32, rgba: u32, align: i32) {
    app().overlay.lock().unwrap().draw_text(text, x, y, size, rgba, align);
}

pub fn create_texture(text: &str) -> i32 {
    if text.is_empty() {
        return -1;
    }
    let relative = text.len() < 2
        || (text.as_bytes()[1] != b':' && !text.starts_with('\\') && !text.starts_with('/'));
    let path = if relative {
        let dir = app().hook_dir.read().unwrap().clone();
        dir.join(text)
    } else {
        PathBuf::from(text)
    };
    if !path.exists() {
        crate::logf!("createTexture: no file {text}");
        return -1;
    }
    app().overlay.lock().unwrap().register_texture(path)
}

pub fn draw_image(texture: i32, x: f32, y: f32, w: f32, h: f32, opacity: f32) {
    app().overlay.lock().unwrap().draw_image(texture, x, y, w, h, opacity);
}

pub fn show_notification(text: &str) {
    let now = unsafe { GetTickCount64() };
    app().overlay.lock().unwrap().notify(text, now);
}

pub fn worker_notice(strong: &str, rest: &str, colour: u32) {
    if let Ok(mut q) = app().notices.lock() {
        if q.len() < 64 {
            q.push((strong.to_string(), rest.to_string(), colour));
        }
    }
}

pub fn game_version() -> u32 {
    app().game_build.load(Ordering::Acquire)
}

pub fn hook_version() -> u32 {
    HOOK_VERSION
}

pub fn game_base() -> *mut c_void {
    app().game_base.load(Ordering::Acquire) as *mut c_void
}

pub fn game_image_range() -> Option<(u64, u64)> {
    let app = app();
    let base = app.game_base.load(Ordering::Acquire) as u64;
    let size = app.game_size.load(Ordering::Acquire) as u64;
    if base == 0 || size == 0 {
        None
    } else {
        Some((base, base.wrapping_add(size)))
    }
}

pub fn log_line(text: &str) {
    crate::logf!("{text}");
}

fn call_int(handler: NativeHandler) -> i64 {
    let mut ret = [0u64; 4];
    let mut ctx = NativeContext {
        args: std::ptr::null_mut(),
        ret: ret.as_mut_ptr(),
        argc: 0,
        retc: 1,
    };
    if natives::invoke_handler(handler, &mut ctx).is_err() {
        return 0;
    }
    ret[0] as u32 as i32 as i64
}

unsafe extern "system" fn hk_player_ped_id(ctx: *mut NativeContext) {
    let Some(info) = TICK_INFO.get() else {
        return;
    };
    let argc = if ctx.is_null() { -1 } else { (*ctx).argc };
    if argc >= 0 && READY.load(Ordering::Acquire) {
        let app = app();
        if app
            .ticking
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            tick_guarded(*info);
            app.ticking.store(false, Ordering::Release);
        }
    }
    (info.original)(ctx);
}

fn flush_script_blobs(client: &mut ClientShell) {
    let pending: Vec<(u8, Vec<u8>)> = match app().script_out.lock() {
        Ok(mut q) => std::mem::take(&mut *q),
        Err(_) => return,
    };
    if pending.is_empty() {
        return;
    }
    let runtime = client.link.runtime_mut();
    for (kind, body) in pending {
        let _ = runtime.send_blob(kind, &body);
    }
}

static NODE_VERSION: AtomicU32 = AtomicU32::new(0);

pub fn push_node(net: u16, node: u8, data: &[u8]) {
    let version = NODE_VERSION.fetch_add(1, Ordering::Relaxed).wrapping_add(1) as u16;
    push_node_version(net, node, version, data);
}

pub fn push_node_version(net: u16, node: u8, version: u16, data: &[u8]) {
    if let Ok(mut q) = app().script_nodes.lock() {
        q.push((net, node, version, data.to_vec()));
    }
}

fn flush_script_nodes(client: &mut ClientShell) {
    let pending: Vec<(u16, u8, u16, Vec<u8>)> = match app().script_nodes.lock() {
        Ok(mut q) => std::mem::take(&mut *q),
        Err(_) => return,
    };
    if pending.is_empty() {
        return;
    }
    let runtime = client.link.runtime_mut();
    for (net, node, version, data) in pending {
        let _ = runtime.send_node(net, node, version, &data);
    }
}

pub fn push_claim(local: u16, entity_kind: u8) {
    if let Ok(mut q) = app().script_claims.lock() {
        q.push((local, entity_kind));
    }
}

fn flush_script_claims(client: &mut ClientShell) {
    let pending: Vec<(u16, u8)> = match app().script_claims.lock() {
        Ok(mut q) => std::mem::take(&mut *q),
        Err(_) => return,
    };
    if pending.is_empty() {
        return;
    }
    let runtime = client.link.runtime_mut();
    for (local, entity_kind) in pending {
        let _ = runtime.send_claim(local, entity_kind);
    }
}

fn sync_script_cache(app: &App, client: &ClientShell, now: u64) {
    let runtime = client.link.runtime();
    app.net_pending
        .store(runtime.net().reliable_pending(), Ordering::Relaxed);
    let id = runtime.player_id().map(i32::from).unwrap_or(-1);
    app.my_id.store(id, Ordering::Relaxed);
    crate::script_worker::sync_remote_world(id, runtime.world(), now);
    let endpoint = if id >= 0 {
        client.link.peer().map(|peer| peer.to_string()).unwrap_or_default()
    } else {
        String::new()
    };
    if let Ok(mut slot) = app.server_endpoint.lock() {
        *slot = endpoint;
    }
    app.clock_have.store(runtime.clock_have(), Ordering::Relaxed);
    let offset = if runtime.shown_have() {
        runtime.shown_offset().round() as i64
    } else {
        runtime.clock_offset()
    };
    app.clock_offset.store(offset, Ordering::Relaxed);
    let off = vimp_client::serverui::says(runtime.convar("vimp_nui_devtools")) == 0;
    app.devtools_off.store(off, Ordering::Relaxed);
}

fn sync_script_voice(app: &App, client: &ClientShell, now: u64) {
    if let Some(scripts) = client.link.runtime().scripts() {
        let sc = scripts.voice_scripted();
        if let Ok(mut guard) = app.voice.scripted.lock() {
            *guard = sc;
        }
    }
    let state = app.voice.state(&client.link.runtime().config, now);
    if let Ok(mut slot) = app.voice_state_now.lock() {
        *slot = Some(state);
    }
}

fn tick_guarded(info: TickInfo) {
    let app = app();
    let frame = call_int(info.frame);
    if frame == app.tick.lock().unwrap().last_frame {
        return;
    }
    let thread = call_int(info.thread);
    if thread <= 0 {
        return;
    }
    let now = unsafe { GetTickCount64() };
    {
        let mut gate = app.tick.lock().unwrap();
        if frame == gate.last_frame || !gate.election.observe(frame, thread) {
            return;
        }
        gate.last_frame = frame;
        if gate.reports < 6 {
            if gate.report_start == 0 {
                gate.report_start = now;
            }
            gate.report_ticks += 1;
            if now.saturating_sub(gate.report_start) >= 10_000 {
                crate::logf!(
                    "script ticks: {:.1} per second over 10 s, in game script thread {}",
                    gate.report_ticks as f64 / 10.0,
                    gate.election.chosen().unwrap_or(-1)
                );
                gate.report_ticks = 0;
                gate.report_start = now;
                gate.reports += 1;
            }
        }
    }
    {
        let frames = app.fps_frames.fetch_add(1, Ordering::Relaxed) + 1;
        let since = app.fps_since.load(Ordering::Relaxed);
        if since == 0 {
            app.fps_since.store(now, Ordering::Relaxed);
        } else if now.saturating_sub(since) >= 1000 {
            let fps = ((u64::from(frames) * 1000) / now.saturating_sub(since)) as u32;
            app.fps.store(fps, Ordering::Relaxed);
            app.fps_frames.store(0, Ordering::Relaxed);
            app.fps_since.store(now, Ordering::Relaxed);
        }
    }
    let tid = unsafe { GetCurrentThreadId() };
    app.tick_thread.store(tid, Ordering::Release);
    app.invoker.lock().unwrap().set_owner_thread(Some(tid));
    app.overlay.lock().unwrap().begin();
    let (edges, reload_key) = {
        let mut keys = app.key_state.lock().unwrap();
        let mut pads = app.pads.lock().unwrap();
        input::poll_edges(&mut keys.was_down, &mut pads)
    };
    let ctrl = input::ctrl_down();
    let shift = input::shift_down();
    let texts: Vec<String> = edges
        .iter()
        .map(|edge| {
            if edge.down && !ctrl && !edge.alt {
                input::key_text(edge.vk, edge.scan)
            } else {
                String::new()
            }
        })
        .collect();
    let mut quit = false;
    let mut blocked = false;
    let pass_edges;
    let offline;
    let aim_every;
    {
        let mut client = app.client.lock().unwrap();
        if let Ok(mut q) = app.notices.lock() {
            for (strong, rest, colour) in q.drain(..) {
                client.ui.notice(strong, rest, colour);
            }
        }
        let running: Vec<String> = client
            .link
            .runtime()
            .resources()
            .running()
            .keys()
            .cloned()
            .collect();
        let mut env = GameEnv::new(
            client.server.clone(),
            app.fps.load(Ordering::Relaxed) as i32,
            &app.invoker,
        )
        .with_pause(&app.pause)
        .with_profiler(&app.profiler, running)
        .with_voice(&app.voice.core, &app.voice.on, now);
        offline = client.lobby.on;
        let world_up = env.world_ready();
        client.lobby_frame(now, world_up);
        client.menu.voice_usable = client.link.runtime().player_id().is_none()
            || app
                .voice
                .scripted
                .lock()
                .map(|s| s.active)
                .unwrap_or(false);
        let mic_meter = |rms: f32| {
            if rms <= 0.0 {
                0.0
            } else {
                ((20.0 * rms.log10() + 54.0) / 48.0).clamp(0.0, 1.0)
            }
        };
        let meter = if app.voice.on.load(Ordering::Relaxed) {
            mic_meter(app.voice.core.mic_level())
        } else {
            0.0
        };
        let voice_mode = client.link.runtime().config.voice_mode;
        let vad = client.link.runtime().config.voice_vad;
        let mark = if voice_mode == Mode::Open {
            mic_meter(vad)
        } else {
            -1.0
        };
        client.menu.set_mic_level(meter, mark);
        let (menu_block, effects) = client.menu_tick(&edges, now);
        if effects.test_sound {
            app.voice.core.test_sound();
        }
        if let Some(value) = effects.hear_self {
            let allowed = client.link.runtime().config.voice_mode != Mode::Listen;
            app.voice.core.set_monitor(value && allowed);
        }
        let console_key = client.console_key_vk;
        let console_enabled = client.console_enabled;
        if offline {
            let mut pass = Vec::new();
            if menu_block {
                blocked = true;
            } else if console_enabled {
                present::feed_logs(&mut client.console, &app.log_cursor);
                let (console_tick, submits) = present::process_console_keys_host_key(
                    &mut client.console,
                    &edges,
                    &texts,
                    Mods {
                        ctrl,
                        shift,
                        alt: false,
                    },
                    console_key,
                );
                blocked |= console_tick.block;
                pass = console_tick.pass;
                for line in submits {
                    let outcome = client.submit_console(&line, now, &mut env);
                    quit |= outcome.quit;
                }
            } else {
                pass = edges.clone();
            }
            pass_edges = pass;
            let outcome = client.step_offline(now, &mut env);
            quit |= outcome.quit;
        } else {
            {
                let my_id = client
                    .link
                    .runtime()
                    .player_id()
                    .map(i32::from)
                    .unwrap_or(-1);
                let pause_cfg = &client.link.runtime().config;
                let ped_valid = env.ped_valid();
                let loadscreen = env.loadscreen();
                let game_base = app.game_base.load(Ordering::Acquire);
                let game_build = app.game_build.load(Ordering::Acquire);
                let mut keeper = app.pause.lock().unwrap();
                let mut log = |line: &str| crate::logf!("{line}");
                keeper.step(
                    &app.invoker,
                    pause_cfg,
                    my_id,
                    ped_valid,
                    loadscreen,
                    game_base,
                    game_build,
                    now,
                    &mut log,
                );
            }
            {
                let focused = crate::input::game_focused();
                let key_vk = client.link.runtime().config.voice_key_vk;
                let key_down = crate::input::raw_key_state(key_vk) < 0;
                let me_pos = env.player().map(|p| p.pos);
                let yaw = env.camera().map(|cam| cam.rot[2]).unwrap_or(0.0);
                let remotes: BTreeMap<u16, [f32; 3]> = client
                    .link
                    .runtime()
                    .world()
                    .players()
                    .filter(|player| player.spawned())
                    .filter_map(|player| player.last_pose().map(|pose| (player.net, pose.pos)))
                    .collect();
                voice_pump(
                    app,
                    &mut client,
                    now,
                    focused,
                    key_down,
                    me_pos,
                    yaw,
                    &remotes,
                );
            }
            sync_script_cache(app, &client, now);
            app.input_taken.store(
                client.chat.typing
                    || client.console.is_open()
                    || client.menu.active()
                    || client.menu.closing_key != 0,
                Ordering::Relaxed,
            );
            let outcome = client.step(now, &mut env);
            quit |= outcome.quit;
            app.typing.store(client.chat.typing, Ordering::Relaxed);
            app.menu_open.store(
                client.menu.active() || client.menu.closing_key != 0,
                Ordering::Relaxed,
            );
            flush_script_blobs(&mut client);
            flush_script_nodes(&mut client);
            flush_script_claims(&mut client);
            sync_script_cache(app, &client, now);
            sync_script_voice(app, &client, now);
            if let Ok(mut profiler) = app.profiler.lock() {
                for line in profiler.tick() {
                    client.console.output(&line);
                }
            }
            if let Some(line) = crate::pads::minute_report(now) {
                crate::logf!("{line}");
            }
            let mut pass = Vec::new();
            if menu_block {
                blocked = true;
            } else {
                for edge in &edges {
                    if edge.down {
                        client.handle_list_key(edge.vk, &env);
                    }
                }
                present::feed_logs(&mut client.console, &app.log_cursor);
                if console_enabled {
                    let (console_tick, submits) = present::process_console_keys_host_key(
                        &mut client.console,
                        &edges,
                        &texts,
                        Mods {
                            ctrl,
                            shift,
                            alt: false,
                        },
                        console_key,
                    );
                    blocked |= console_tick.block;
                    pass = console_tick.pass;
                    for line in submits {
                        let outcome = client.submit_console(&line, now, &mut env);
                        quit |= outcome.quit;
                    }
                } else {
                    pass = edges.clone();
                }
                if client.console.is_open() && client.chat.typing {
                    client.chat.cancel();
                }
                if !client.console.is_open() {
                    let chat_open_vk = client.menu.vk("chat_key", "Enter");
                    let mut chat_block = client.chat.typing;
                    for (index, edge) in edges.iter().enumerate() {
                        if console_enabled && edge.vk == console_key {
                            continue;
                        }
                        if !client.chat.typing {
                            if edge.down
                                && edge.vk == chat_open_vk
                                && !ctrl
                                && !edge.alt
                                && client.open_chat(now)
                            {
                                chat_block = true;
                            }
                            continue;
                        }
                        chat_block = true;
                        if !edge.down {
                            continue;
                        }
                        let cmods = ChatMods {
                            ctrl,
                            shift,
                            alt: edge.alt,
                        };
                        let key = chat_vk(edge.vk).or_else(|| {
                            (ctrl && !edge.alt && (edge.vk as u8).is_ascii_uppercase()).then_some(
                                ChatKey::Char((edge.vk as u8 as char).to_ascii_uppercase()),
                            )
                        });
                        if let Some(key) = key {
                            let outcome = client.chat_key(key, cmods, now, &mut env);
                            quit |= outcome.quit;
                        } else if !ctrl && !edge.alt {
                            if let Some(text) = texts.get(index) {
                                for ch in text.chars() {
                                    if ch >= '\u{20}' && ch != '\u{7f}' {
                                        let outcome =
                                            client.chat_key(ChatKey::Char(ch), cmods, now, &mut env);
                                        quit |= outcome.quit;
                                    }
                                }
                            }
                        }
                    }
                    if chat_block {
                        blocked = true;
                    }
                }
            }
            pass_edges = pass;
        }
        flush_script_blobs(&mut client);
        flush_script_nodes(&mut client);
        flush_script_claims(&mut client);
        let logs = client.take_logs();
        for line in logs {
            crate::logf!("{line}");
        }
        present::feed_logs(&mut client.console, &app.log_cursor);
        aim_every = vimp_client::syncrates::read(|name| client.link.runtime().convar(name).to_string())
            .every_ms(vimp_client::syncrates::AIM, 10);
    }
    {
        let base = app.game_base.load(Ordering::Acquire) as u64;
        let build = app.game_build.load(Ordering::Acquire);
        crate::frontend::step(&app.frontend, base, build);
        crate::slowmo::step(&app, base, now);
    }
    if quit {
        unsafe { TerminateProcess(GetCurrentProcess(), 0) };
    }
    if blocked {
        app.block.request(VH_BLOCK_KEYBOARD | VH_BLOCK_PAD_NAV);
    }
    if !blocked && !pass_edges.is_empty() {
        let handlers = app.keyboard.lock().unwrap().clone();
        for edge in pass_edges {
            let alt = i32::from(edge.alt);
            let up = i32::from(!edge.down);
            for &handler in &handlers {
                let _ = crate::natives::guard_call(move || unsafe {
                    handler(edge.vk, 1, edge.scan, 0, alt, up, up);
                });
            }
        }
    }
    if offline {
        crate::sign::left_server();
        crate::plate::left_server();
        crate::push_stage::reset();
        crate::crimesync::reset();
        crate::fuelsync::reset();
        crate::indoorsync::reset();
        crate::worldsync::reset();
        crate::towsync::reset();
        crate::emotesync::reset();
        crate::typingsync::reset();
        crate::ridesync::reset();
        crate::carry::reset();
        crate::gearsync::reset();
        crate::aimsync::reset();
        crate::lookat::reset();
        crate::grimesync::reset();
    } else {
        crate::sign::on_server();
        crate::plate::on_server();
        if reload_key {
            request_reload();
        }
        crate::script_worker::tick_pre(now);
        app.scripts.run_due(now);
        crate::script_worker::tick_post(now);
        crate::script_worker::tick_spawn(now);
        crate::push_stage::push_step(now);
        crate::crimesync::step(now);
        crate::fuelsync::step(now);
        crate::indoorsync::step(now);
        crate::worldsync::step(now);
        crate::typingsync::step(now);
        crate::emotesync::step(now);
        crate::towsync::step(now);
        crate::ridesync::step(now);
        crate::carry::step(now);
        crate::gearsync::step(now);
        crate::aimsync::set_aim_every_ms(aim_every);
        crate::aimsync::step(now);
        crate::lookat::step(now);
        crate::grimesync::step(now);
        if app.reload.swap(false, Ordering::AcqRel) {
            reload_plugins();
        }
    }
    crate::playerbones::tick();
    crate::body::step(now);
    let end_now = unsafe { GetTickCount64() };
    render_frame(app, end_now);
    input::end_frame(&app.block);
    app.tick_thread.store(0, Ordering::Release);
}

fn load_plugins() -> usize {
    let app = app();
    let dir = app.hook_dir.read().unwrap().clone();
    let shadow = app.shadow_root.read().unwrap().clone();
    let pid = unsafe { GetCurrentProcessId() };
    let generation = app.generation.fetch_add(1, Ordering::AcqRel) + 1;
    let prepared = plugin::prepare_with_shadow(&dir, shadow.as_deref(), pid, generation);
    if prepared.is_empty() {
        crate::logf!("no .asi plugins in {}", dir.display());
        return 0;
    }
    let mut loaded = Vec::new();
    for (name, path) in prepared {
        if let Some(plugin) = plugin::load_one(&name, &path) {
            crate::logf!("plugin {name} loaded");
            loaded.push(plugin);
        }
    }
    let count = loaded.len();
    app.plugins.lock().unwrap().extend(loaded);
    count
}

fn reload_plugins() {
    let app = app();
    let plugins = std::mem::take(&mut *app.plugins.lock().unwrap());
    let before = plugins.len();
    for plugin in &plugins {
        app.scripts.mark_module_dead(plugin.module as usize);
        app.keyboard.lock().unwrap().retain(|handler| {
            let address = *handler as usize;
            !(address >= plugin.lo && address < plugin.hi)
        });
    }
    app.scripts.purge_dead();
    for plugin in plugins {
        plugin::free_one(plugin);
    }
    crate::logf!("plugins unloaded ({before}), loading them again");
    let after = load_plugins();
    show_notification(&format!(
        "Plugins reloaded: {before} unloaded, {after} loaded"
    ));
}

#[derive(Debug, Clone)]
pub struct GameImage {
    pub base: usize,
    pub size: usize,
    pub name: String,
    pub build: u32,
}

pub fn names_game_pdb(image: &[u8]) -> bool {
    let Ok(pe) = PeImage::parse(image) else {
        return false;
    };
    let opt = pe.nt_offset() + 24;
    let dir_count = read_u32(image, opt + 108).unwrap_or(0) as usize;
    if DEBUG_DIRECTORY_INDEX >= dir_count {
        return false;
    }
    let dir = opt + 112 + DEBUG_DIRECTORY_INDEX * 8;
    let rva = read_u32(image, dir).unwrap_or(0) as usize;
    let size = read_u32(image, dir + 4).unwrap_or(0) as usize;
    if rva == 0 || size < DEBUG_DIR_ENTRY_SIZE {
        return false;
    }
    let Some(table) = image.get(rva..rva.saturating_add(size)) else {
        return false;
    };
    for entry in table.as_chunks::<DEBUG_DIR_ENTRY_SIZE>().0 {
        let kind = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]);
        let data_size = u32::from_le_bytes([entry[16], entry[17], entry[18], entry[19]]) as usize;
        let data_rva = u32::from_le_bytes([entry[20], entry[21], entry[22], entry[23]]) as usize;
        if kind != IMAGE_DEBUG_TYPE_CODEVIEW || data_size <= 24 || data_rva == 0 {
            continue;
        }
        let Some(data) = image.get(data_rva..data_rva.saturating_add(data_size)) else {
            continue;
        };
        if &data[..4] != b"RSDS" {
            continue;
        }
        let tail = &data[24..];
        let end = tail.iter().position(|&byte| byte == 0).unwrap_or(tail.len());
        let path = &tail[..end];
        if path.len() >= GAME_PDB.len()
            && path[path.len() - GAME_PDB.len()..].eq_ignore_ascii_case(GAME_PDB)
        {
            return true;
        }
    }
    false
}

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn module_name_matches(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    IMAGE_PREFIXES.iter().any(|prefix| lower.starts_with(prefix))
}

pub fn find_game_image_with(
    modules: &[(usize, usize, String)],
    pdb_check: impl Fn(usize, usize) -> bool,
) -> Option<GameImage> {
    let mut best: Option<GameImage> = None;
    for (base, size, name) in modules {
        if *base == 0 || *size == 0 {
            continue;
        }
        if !module_name_matches(name) && !pdb_check(*base, *size) {
            continue;
        }
        if best.as_ref().is_none_or(|current| *size > current.size) {
            best = Some(GameImage {
                base: *base,
                size: *size,
                name: name.clone(),
                build: 0,
            });
        }
    }
    best.filter(|image| image.size >= MIN_GAME_IMAGE)
}

fn find_game_image() -> Option<GameImage> {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, 0) };
    if snapshot.is_null() || snapshot == -1isize as *mut c_void {
        return None;
    }
    let mut entries = Vec::new();
    let mut entry: MODULEENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;
    let mut ok = unsafe { Module32FirstW(snapshot, &mut entry) };
    while ok != 0 {
        let end = entry.szModule.iter().position(|&unit| unit == 0).unwrap_or(entry.szModule.len());
        let name = String::from_utf16_lossy(&entry.szModule[..end]);
        entries.push((entry.modBaseAddr as usize, entry.modBaseSize as usize, name));
        ok = unsafe { Module32NextW(snapshot, &mut entry) };
    }
    unsafe { CloseHandle(snapshot) };
    let mut image = find_game_image_with(&entries, |base, size| {
        if base == 0 || size == 0 {
            return false;
        }
        let bytes = unsafe { std::slice::from_raw_parts(base as *const u8, size) };
        names_game_pdb(bytes)
    })?;
    let bytes = unsafe { std::slice::from_raw_parts(image.base as *const u8, image.size) };
    if let Ok(pe) = PeImage::parse(bytes) {
        image.build = pe.timestamp();
    }
    Some(image)
}

fn module_from_address(address: *const c_void) -> Option<HMODULE> {
    let mut module: HMODULE = std::ptr::null_mut();
    let ok = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            address as *const u16,
            &mut module,
        )
    };
    if ok == 0 || module.is_null() {
        None
    } else {
        Some(module)
    }
}

fn module_file_name(module: HMODULE) -> Option<PathBuf> {
    let mut buffer = vec![0u16; 260];
    loop {
        let written = unsafe { GetModuleFileNameW(module, buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
        if written == 0 {
            return None;
        }
        if written < buffer.len() {
            return Some(PathBuf::from(std::ffi::OsString::from_wide(&buffer[..written])));
        }
        if buffer.len() >= 32768 {
            return None;
        }
        buffer.resize(buffer.len() * 2, 0);
    }
}

fn start_inner() {
    let Some(self_module) = module_from_address(start_inner as *const c_void) else {
        return;
    };
    let Some(module_path) = module_file_name(self_module) else {
        return;
    };
    let hook_dir = module_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    if crate::log::open(&hook_dir.join("ViceHook.log")) {
        crate::lobby_os::write_session_marker(&hook_dir.join("ViceHook.log"));
    }
    crate::logf!(
        "vimp-hook {}.{}.{} (ViceHook SDK 0x{:06X})",
        HOOK_VERSION >> 16,
        (HOOK_VERSION >> 8) & 0xFF,
        HOOK_VERSION & 0xFF,
        HOOK_VERSION
    );
    *app().hook_dir.write().unwrap() = hook_dir.clone();
    let ini_path = hook_dir.join("vimp.ini");
    let options = ClientOptions::load(Some(&ini_path));
    {
        let mut choice = crate::pads::ALL;
        if crate::pads::parse(&options.pad, &mut choice) {
            crate::logf!("pads: {}", crate::pads::install_current(choice));
        } else {
            crate::logf!(
                "pads: off: pad={} is not all, none or 1 to 4: every controller, nothing changed",
                options.pad
            );
        }
    }
    let runtime_config = options.runtime_config();
    let offline = match std::env::var_os("VIMP_SERVER") {
        None => true,
        Some(value) => value.is_empty(),
    };
    let mut shell = if offline {
        ClientShell::offline(
            runtime_config,
            Box::new(app().metrics.clone()),
            Box::new(SystemClipboard),
        )
    } else {
        match ClientShell::open(
            &options.server,
            runtime_config.clone(),
            Box::new(app().metrics.clone()),
            Box::new(SystemClipboard),
        ) {
            Ok(shell) => {
                crate::logf!(
                    "client: {} as {} at {}",
                    options.server,
                    options.name,
                    shell.server
                );
                shell
            }
            Err(err) => {
                crate::logf!(
                    "client: cannot open {}: {err}; staying offline as {}",
                    options.server,
                    options.name
                );
                ClientShell::offline(
                    runtime_config,
                    Box::new(app().metrics.clone()),
                    Box::new(SystemClipboard),
                )
            }
        }
    };
    shell.hook_dir = hook_dir.clone();
    shell.ini_path = Some(ini_path.clone());
    shell.menu = Menu::new(Some(ini_path.clone()));
    shell.console_key_vk = shell.menu.vk("console_key", "F8");
    let ini = vimp_client::config::Ini::read(&ini_path);
    shell.console_enabled = vimp_client::config::option_value(ini.as_ref(), "console")
        .map(|value| value != "0")
        .unwrap_or(true);
    let scripts_enabled = vimp_client::config::option_value(ini.as_ref(), "scripts")
        .map(|value| value != "0")
        .unwrap_or(true);
    let world_sync = vimp_client::config::option_value(ini.as_ref(), "world_sync")
        .map(|value| value != "0")
        .unwrap_or(true);
    crate::worldsync::configure(world_sync);
    let look_sync = vimp_client::config::option_value(ini.as_ref(), "look_sync")
        .map(|value| value != "0")
        .unwrap_or(true);
    crate::lookat::configure(look_sync);
    let aim_sync = vimp_client::config::option_value(ini.as_ref(), "aim_sync")
        .map(|value| value != "0")
        .unwrap_or(true);
    let aim_extrap_ms = vimp_client::config::option_value(ini.as_ref(), "aim_extrap_ms")
        .and_then(|value| value.trim().parse::<i32>().ok())
        .unwrap_or(80);
    crate::aimsync::configure(aim_sync, aim_extrap_ms);
    let carry_sync = vimp_client::config::option_value(ini.as_ref(), "carry_sync")
        .map(|value| value != "0")
        .unwrap_or(true);
    crate::carry::configure(carry_sync);
    let body_weapons = vimp_client::config::option_value(ini.as_ref(), "body_weapons")
        .map(|value| value != "0")
        .unwrap_or(true);
    let body_points_all = vimp_client::config::option_value(ini.as_ref(), "body_points_all")
        .map(|value| value != "0")
        .unwrap_or(true);
    let point_key = vimp_client::config::option_value(ini.as_ref(), "point_key")
        .map(|value| vimp_ui::key_by_name(&value))
        .unwrap_or(i32::from(b'B'));
    crate::gearsync::configure(body_weapons, body_points_all, point_key);
    let js_enabled = vimp_client::config::option_value(ini.as_ref(), "js")
        .is_some_and(|value| value == "1");
    let cs_list = vimp_client::config::option_value(ini.as_ref(), "cs")
        .unwrap_or_else(|| "0".to_string());
    let nui_host = vimp_client::config::option_value(ini.as_ref(), "nui_host")
        .unwrap_or_default();
    let pending_guard = vimp_client::config::option_value(ini.as_ref(), "pending_guard")
        .unwrap_or_else(|| "1".to_string());
    let ped_guard = vimp_client::config::option_value(ini.as_ref(), "ped_guard")
        .unwrap_or_else(|| "1".to_string());
    crate::script_worker::configure(
        crate::script_worker::parse_pending_mode(&pending_guard),
        crate::script_worker::parse_ped_guard(&ped_guard),
    );
    let script_dir = hook_dir.to_string_lossy().into_owned();
    let script_env = Arc::new(crate::scriptenv::HookEnv::new(
        options.server.clone(),
        options.name.clone(),
        script_dir.clone(),
        js_enabled,
        cs_list,
        scripts_enabled,
        nui_host,
    ));
    let script_host = vimp_client::scripts::ScriptHost::new(script_env, &script_dir, scripts_enabled);
    shell.link.runtime_mut().attach_scripts(script_host);
    shell.lobby.on = offline;
    if offline {
        let key = shell.menu.value("menu_key");
        let key = if key.is_empty() { "F2" } else { key };
        crate::logf!(
            "lobby: no server given (the game was not started by vimp play): offline, {key} lists the servers"
        );
    }
    crate::logf!("{}", shell.menu.load_line());
    *app().client.lock().unwrap() = shell;
    let game = {
        let mut attempts = 0;
        loop {
            if let Some(image) = find_game_image() {
                break image;
            }
            if attempts == 6000 {
                crate::logf!(
                    "no game image (module named victory-image-* / darner-image-* / larp-image-* or a RSDS record for game_scarlett_master.pdb) after 10 minutes: staying off"
                );
                return;
            }
            unsafe { Sleep(100) };
            attempts += 1;
        }
    };
    crate::logf!(
        "game image at 0x{:X} ({}), build {}{}",
        game.base,
        game.name,
        game.build,
        if game.build == KNOWN_BUILD { " (Xbox Series 1.0.2.1)" } else { " (unknown build)" }
    );
    let image_bytes = unsafe { std::slice::from_raw_parts(game.base as *const u8, game.size) };
    let rvas = match natives::scan_native_handlers(image_bytes) {
        Ok(rvas) => rvas,
        Err(err) => {
            crate::logf!("native scan failed: {err}");
            return;
        }
    };
    let mut handlers: HashMap<u64, NativeHandler> = HashMap::with_capacity(rvas.len());
    for (id, rva) in &rvas {
        let address = game.base + *rva as usize;
        let handler: NativeHandler = unsafe { std::mem::transmute(address as *const u8) };
        handlers.insert(*id, handler);
    }
    crate::logf!("natives bound: {}", handlers.len());
    let (Some(&ped), Some(&frame), Some(&thread)) = (
        handlers.get(&PLAYER_PED_ID),
        handlers.get(&GET_FRAME_COUNT),
        handlers.get(&GET_ID_OF_THIS_THREAD),
    ) else {
        crate::logf!("PLAYER_PED_ID, GET_FRAME_COUNT or GET_ID_OF_THIS_THREAD missing: staying off");
        return;
    };
    {
        let mut invoker = app().invoker.lock().unwrap();
        invoker.register_scanned(handlers);
    }
    app().game_base.store(game.base, Ordering::Release);
    app().game_size.store(game.size, Ordering::Release);
    app().game_build.store(game.build, Ordering::Release);
    register_script(
        crate::script_worker::WORKER_MODULE_SPAWN,
        crate::script_worker::spawn_worker_main_entry(),
    );
    register_script(
        crate::script_worker::WORKER_MODULE_MAP,
        crate::script_worker::map_worker_main_entry(),
    );
    let target = ped as *const u8;
    let mut detour = match unsafe { RawDetour::new(target, hk_player_ped_id as *const u8) } {
        Ok(detour) => detour,
        Err(err) => {
            crate::logf!("hooking the tick failed: {err}");
            return;
        }
    };
    let original: NativeHandler = unsafe { std::mem::transmute(detour.trampoline()) };
    if TICK_INFO
        .set(TickInfo {
            frame,
            thread,
            original,
        })
        .is_err()
    {
        crate::logf!("tick hook was already installed");
        return;
    }
    if let Err(err) = detour.enable() {
        crate::logf!("enabling the tick hook failed: {err}");
        return;
    }
    *DETOUR.lock().unwrap() = Some(detour);
    crate::logf!(
        "tick on PLAYER_PED_ID at game+0x{:X}",
        (target as usize).saturating_sub(game.base)
    );
    input::start();
    let temp = std::env::temp_dir().join("ViceHook");
    if plugin::install_shadow_hook(&hook_dir, &temp) {
        plugin::sweep_shadows(&temp);
        *app().shadow_root.write().unwrap() = Some(temp);
    }
    plugin::add_search_directory(&hook_dir);
    load_plugins();
    READY.store(true, Ordering::Release);
    crate::logf!("ready: Insert reloads the plugins");
}

pub fn start() {
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    start_inner();
}

extern "system" fn start_thread(_param: *mut c_void) -> u32 {
    start();
    0
}

extern "C" fn init_constructor() {
    let Some(module) = module_from_address(init_constructor as *const c_void) else {
        return;
    };
    let main_module = unsafe { GetModuleHandleW(std::ptr::null()) };
    if module == main_module {
        return;
    }
    unsafe {
        let handle = CreateThread(
            std::ptr::null(),
            0,
            Some(start_thread),
            std::ptr::null(),
            0,
            std::ptr::null_mut(),
        );
        if !handle.is_null() {
            CloseHandle(handle);
        }
    }
}

#[used]
#[link_section = ".CRT$XCU"]
static INIT: extern "C" fn() = init_constructor;

#[cfg(test)]
mod tests {
    use super::*;

    fn pe_with_debug(pdb: &str) -> Vec<u8> {
        let mut data = vec![0u8; 0x4000];
        data[0..2].copy_from_slice(b"MZ");
        let nt = 0x80usize;
        data[0x3C..0x40].copy_from_slice(&(nt as u32).to_le_bytes());
        data[nt..nt + 4].copy_from_slice(b"PE\0\0");
        data[nt + 4..nt + 6].copy_from_slice(&0x8664u16.to_le_bytes());
        data[nt + 6..nt + 8].copy_from_slice(&1u16.to_le_bytes());
        data[nt + 8..nt + 12].copy_from_slice(&0x6AF783D4u32.to_le_bytes());
        data[nt + 20..nt + 22].copy_from_slice(&0xF0u16.to_le_bytes());
        let opt = nt + 24;
        data[opt..opt + 2].copy_from_slice(&0x20Bu16.to_le_bytes());
        data[opt + 56..opt + 60].copy_from_slice(&0x4000u32.to_le_bytes());
        data[opt + 108..opt + 112].copy_from_slice(&16u32.to_le_bytes());
        let debug_dir = opt + 112 + 6 * 8;
        data[debug_dir..debug_dir + 4].copy_from_slice(&0x2000u32.to_le_bytes());
        data[debug_dir + 4..debug_dir + 8].copy_from_slice(&(DEBUG_DIR_ENTRY_SIZE as u32).to_le_bytes());
        let section = opt + 0xF0;
        data[section..section + 8].copy_from_slice(b".text\0\0\0");
        data[section + 8..section + 12].copy_from_slice(&0x1000u32.to_le_bytes());
        data[section + 12..section + 16].copy_from_slice(&0x1000u32.to_le_bytes());
        let entry = 0x2000usize;
        data[entry + 12..entry + 16].copy_from_slice(&IMAGE_DEBUG_TYPE_CODEVIEW.to_le_bytes());
        let payload = 24 + pdb.len() + 1;
        data[entry + 16..entry + 20].copy_from_slice(&(payload as u32).to_le_bytes());
        data[entry + 20..entry + 24].copy_from_slice(&0x2400u32.to_le_bytes());
        data[0x2400..0x2404].copy_from_slice(b"RSDS");
        data[0x2418..0x2418 + pdb.len()].copy_from_slice(pdb.as_bytes());
        data
    }

    #[test]
    fn pdb_check_matches_case_insensitively_and_ignores_other_images() {
        let image = pe_with_debug("C:\\build\\game_scarlett_master.pdb");
        assert!(names_game_pdb(&image));
        let other = pe_with_debug("C:\\build\\other.pdb");
        assert!(!names_game_pdb(&other));
        assert!(!names_game_pdb(&[0u8; 8]));
        let mut not_rsds = pe_with_debug("C:\\build\\game_scarlett_master.pdb");
        not_rsds[0x2400] = b'X';
        assert!(!names_game_pdb(&not_rsds));
    }

    #[test]
    fn game_image_choice_prefers_largest_matching_module() {
        let modules = vec![
            (0x1000usize, 0x1000usize, "kernel32.dll".to_string()),
            (0x2000, 64 << 20, "victory-image-abc.dll".to_string()),
            (0x3000, 96 << 20, "renamed.dll".to_string()),
            (0x4000, 128 << 20, "larp-image-xyz.dll".to_string()),
            (0x5000, 200 << 20, "renamed-unrelated.dll".to_string()),
        ];
        let found = find_game_image_with(&modules, |base, _| base == 0x3000).unwrap();
        assert_eq!(found.base, 0x4000);
        assert_eq!(found.size, 128 << 20);
        let small = vec![(0x1000usize, 1 << 20, "victory-image-small.dll".to_string())];
        assert!(find_game_image_with(&small, |_, _| false).is_none());
    }

    #[test]
    fn helpers_report_versions_and_base_without_a_started_session() {
        assert_eq!(hook_version(), HOOK_VERSION);
        assert_eq!(game_version(), 0);
        assert!(game_base().is_null());
    }
}
