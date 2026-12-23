use std::cell::RefCell;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use vimp_client::profiler::profile_dir;
use vimp_client::voice::Core as VoiceCore;
use vimp_client::{HostEnv, PlayerState, Profiler};
use vimp_ui::{Cam, Projection};

use crate::api::{Entity, PLAYER_PED_ID};
use crate::natives::{Invoker, NATIVE_RET_CELLS};
use crate::pause::Keeper;

const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
const GET_ENTITY_HEADING: u64 = 0x91D0_AAF8_3DCF_226A;
const GET_ENTITY_HEALTH: u64 = 0x158C_3F08_7DC9_7878;
const IS_ENTITY_DEAD: u64 = 0x18AF_B445_82A4_E077;
const GET_FINAL_RENDERED_CAM_COORD: u64 = 0x13D4_BE90_ACAD_1FDA;
const GET_FINAL_RENDERED_CAM_ROT: u64 = 0x7A22_D935_9FD9_7A42;
const GET_FINAL_RENDERED_CAM_FOV: u64 = 0xE1AF_7095_FB50_8868;
const GET_IS_LOADING_SCREEN_ACTIVE: u64 = 0x6F9A_64F3_8E2B_40A7;
const IS_SCREEN_FADED_IN: u64 = 0x0430_B50D_C806_5BD9;
const IS_SYSTEM_PAUSED: u64 = 0x720E_1FEE_B8C2_F549;
const GET_CLOCK_HOURS: u64 = 0x3D4E_6E66_37D3_0DF7;
const GET_CLOCK_MINUTES: u64 = 0x47DC_2440_B1E9_DDCE;
const SET_CLOCK_TIME: u64 = 0x04D2_1127_C5AD_3A60;
const SET_ENTITY_HEALTH: u64 = 0x7420_54EA_53D8_9812;
const CAM_ROT_INDEX: u64 = 2;
const HEALTH_MASK: i32 = 0xFFFF;
const HEALTH_DEAD_BIT: i32 = 1 << 16;

fn decode_entity(ret: &[u64; NATIVE_RET_CELLS]) -> Entity {
    Entity { a: ret[0], b: ret[1] }
}

fn decode_bool(ret: &[u64; NATIVE_RET_CELLS]) -> bool {
    ret[0] & 0xFF != 0
}

fn decode_i32(ret: &[u64; NATIVE_RET_CELLS]) -> i32 {
    ret[0] as u32 as i32
}

fn decode_f32(ret: &[u64; NATIVE_RET_CELLS]) -> f32 {
    f32::from_bits(ret[0] as u32)
}

fn decode_vec3(ret: &[u64; NATIVE_RET_CELLS]) -> [f32; 3] {
    [
        f32::from_bits(ret[0] as u32),
        f32::from_bits((ret[0] >> 32) as u32),
        f32::from_bits(ret[1] as u32),
    ]
}

fn entity_cells(entity: Entity) -> [u64; 2] {
    [entity.a, entity.b]
}

fn finite_vec3(value: [f32; 3]) -> [f32; 3] {
    if value.iter().all(|v| v.is_finite()) {
        value
    } else {
        [0.0; 3]
    }
}

#[cfg(windows)]
fn local_clock() -> Option<(i32, i32)> {
    let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st) };
    Some((i32::from(st.wHour), i32::from(st.wMinute)))
}

#[cfg(not(windows))]
fn local_clock() -> Option<(i32, i32)> {
    Some((0, 0))
}

#[derive(Default)]
struct TickCache {
    ped: Option<Option<Entity>>,
    dead: Option<bool>,
    player: Option<Option<PlayerState>>,
    health: Option<Option<i32>>,
    clock: Option<Option<(i32, i32)>>,
    camera: Option<Option<Cam>>,
    menu: Option<bool>,
    loadscreen: Option<bool>,
    faded_in: Option<bool>,
    world_ready: Option<bool>,
}

fn open_page(path: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let file: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let op: Vec<u16> = "open\0".encode_utf16().collect();
        std::thread::spawn(move || unsafe {
            let _ = ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            );
        });
    }
    #[cfg(not(windows))]
    let _ = path;
}

pub struct GameEnv<'a> {
    server: String,
    fps: i32,
    invoker: &'a Mutex<Invoker>,
    pause: Option<&'a Mutex<Keeper>>,
    profiler: Option<&'a Mutex<Profiler>>,
    running: Vec<String>,
    voice: Option<(&'a Arc<VoiceCore>, &'a AtomicBool)>,
    now: u64,
    cache: RefCell<TickCache>,
}

impl<'a> GameEnv<'a> {
    pub fn new(server: String, fps: i32, invoker: &'a Mutex<Invoker>) -> Self {
        GameEnv {
            server,
            fps,
            invoker,
            pause: None,
            profiler: None,
            running: Vec::new(),
            voice: None,
            now: 0,
            cache: RefCell::new(TickCache::default()),
        }
    }

    pub fn with_pause(mut self, pause: &'a Mutex<Keeper>) -> Self {
        self.pause = Some(pause);
        self
    }

    pub fn with_profiler(mut self, profiler: &'a Mutex<Profiler>, running: Vec<String>) -> Self {
        self.profiler = Some(profiler);
        self.running = running;
        self
    }

    pub fn with_voice(mut self, core: &'a Arc<VoiceCore>, on: &'a AtomicBool, now: u64) -> Self {
        self.voice = Some((core, on));
        self.now = now;
        self
    }

    pub fn ped_valid(&self) -> bool {
        self.ped().is_some()
    }

    fn call(&self, id: u64, args: &[u64]) -> Option<[u64; NATIVE_RET_CELLS]> {
        let mut invoker = self.invoker.lock().ok()?;
        if !invoker.native_exists(id) {
            return None;
        }
        let ret = invoker.invoke(id, args);
        if invoker.last_fault() != 0 {
            return None;
        }
        Some(ret)
    }

    fn ped(&self) -> Option<Entity> {
        if let Some(value) = self.cache.borrow().ped {
            return value;
        }
        let value = self
            .call(PLAYER_PED_ID, &[])
            .map(|ret| decode_entity(&ret))
            .filter(Entity::valid);
        self.cache.borrow_mut().ped = Some(value);
        value
    }

    fn dead(&self) -> bool {
        if let Some(value) = self.cache.borrow().dead {
            return value;
        }
        let value = self
            .ped()
            .and_then(|ped| self.call(IS_ENTITY_DEAD, &entity_cells(ped)))
            .is_some_and(|ret| decode_bool(&ret));
        self.cache.borrow_mut().dead = Some(value);
        value
    }

    fn read_player(&self) -> Option<PlayerState> {
        let ped = self.ped()?;
        let ret = self.call(GET_ENTITY_COORDS, &[ped.a, ped.b, 0])?;
        let pos = finite_vec3(decode_vec3(&ret));
        let heading = self
            .call(GET_ENTITY_HEADING, &entity_cells(ped))
            .map(|ret| decode_f32(&ret))
            .filter(|v| v.is_finite())
            .unwrap_or(0.0);
        Some(PlayerState {
            pos,
            heading_rad: heading,
            alive: !self.dead(),
        })
    }

    fn read_health(&self) -> Option<i32> {
        let ped = self.ped()?;
        let ret = self.call(GET_ENTITY_HEALTH, &entity_cells(ped))?;
        let hp = decode_i32(&ret);
        Some((hp & HEALTH_MASK) | if self.dead() { HEALTH_DEAD_BIT } else { 0 })
    }

    fn read_clock(&self) -> Option<(i32, i32)> {
        let hours = self.call(GET_CLOCK_HOURS, &[])?;
        let minutes = self.call(GET_CLOCK_MINUTES, &[])?;
        Some((decode_i32(&hours), decode_i32(&minutes)))
    }

    fn read_camera(&self) -> Option<Cam> {
        let pos = self
            .call(GET_FINAL_RENDERED_CAM_COORD, &[])
            .map(|ret| finite_vec3(decode_vec3(&ret)))
            .unwrap_or([0.0; 3]);
        let rot = self
            .call(GET_FINAL_RENDERED_CAM_ROT, &[CAM_ROT_INDEX])
            .map(|ret| finite_vec3(decode_vec3(&ret)))
            .unwrap_or([0.0; 3]);
        let fov = self
            .call(GET_FINAL_RENDERED_CAM_FOV, &[])
            .map(|ret| decode_f32(&ret))
            .unwrap_or(0.0);
        Some(Cam::new(pos, rot, fov))
    }

    fn faded_in(&self) -> bool {
        if let Some(value) = self.cache.borrow().faded_in {
            return value;
        }
        let value = self
            .call(IS_SCREEN_FADED_IN, &[])
            .is_some_and(|ret| decode_bool(&ret));
        self.cache.borrow_mut().faded_in = Some(value);
        value
    }
}

impl HostEnv for GameEnv<'_> {
    fn player(&self) -> Option<PlayerState> {
        if let Some(value) = self.cache.borrow().player {
            return value;
        }
        let value = self.read_player();
        self.cache.borrow_mut().player = Some(value);
        value
    }

    fn local_health(&self) -> Option<i32> {
        if let Some(value) = self.cache.borrow().health {
            return value;
        }
        let value = self.read_health();
        self.cache.borrow_mut().health = Some(value);
        value
    }

    fn camera(&self) -> Option<Cam> {
        if let Some(value) = self.cache.borrow().camera {
            return value;
        }
        let value = self.read_camera();
        self.cache.borrow_mut().camera = Some(value);
        value
    }

    fn projection(&self) -> Projection {
        Projection::default()
    }

    fn clock(&self) -> Option<(i32, i32)> {
        if let Some(value) = self.cache.borrow().clock {
            return value;
        }
        let value = self.read_clock().or_else(local_clock);
        self.cache.borrow_mut().clock = Some(value);
        value
    }

    fn set_clock(&mut self, hours: i32, minutes: i32) {
        let _ = self.call(
            SET_CLOCK_TIME,
            &[hours as u32 as u64, minutes as u32 as u64, 0, 0],
        );
        self.cache.borrow_mut().clock = None;
    }

    fn kill(&mut self) {
        let Some(ped) = self.ped() else {
            return;
        };
        let _ = self.call(SET_ENTITY_HEALTH, &[ped.a, ped.b, 0, 0, 0, 1, 1]);
        let mut cache = self.cache.borrow_mut();
        cache.player = None;
        cache.health = None;
        cache.dead = None;
    }

    fn menu_open(&self) -> bool {
        if let Some(value) = self.cache.borrow().menu {
            return value;
        }
        let paused = self
            .pause
            .and_then(|pause| pause.lock().ok().and_then(|keeper| keeper.menu_state()));
        let value = match paused {
            Some(value) => value,
            None => self
                .call(IS_SYSTEM_PAUSED, &[])
                .is_some_and(|ret| decode_bool(&ret)),
        };
        self.cache.borrow_mut().menu = Some(value);
        value
    }

    fn loadscreen(&self) -> bool {
        if let Some(value) = self.cache.borrow().loadscreen {
            return value;
        }
        let value = self
            .call(GET_IS_LOADING_SCREEN_ACTIVE, &[])
            .is_some_and(|ret| decode_bool(&ret));
        self.cache.borrow_mut().loadscreen = Some(value);
        value
    }

    fn world_ready(&self) -> bool {
        if let Some(value) = self.cache.borrow().world_ready {
            return value;
        }
        let value = self.ped().is_some() && !self.loadscreen() && self.faded_in();
        self.cache.borrow_mut().world_ready = Some(value);
        value
    }

    fn fps(&self) -> i32 {
        self.fps
    }

    fn server_name(&self) -> &str {
        &self.server
    }

    fn set_clipboard(&mut self, text: &str) -> bool {
        vimp_present::set_clipboard_text(text)
    }

    fn profiler(&mut self, args: &[String]) -> Vec<String> {
        let Some(profiler) = self.profiler else {
            return Vec::new();
        };
        let Ok(mut profiler) = profiler.lock() else {
            return Vec::new();
        };
        let dir = profile_dir().unwrap_or_default();
        let lines = profiler.command(args, &dir, &self.running);
        if let Some(path) = profiler.take_pending_open() {
            open_page(&path);
        }
        lines
    }

    fn voice_on(&self) -> bool {
        self.voice.is_some_and(|(_, on)| on.load(Ordering::Relaxed))
    }

    fn voice_talking(&self, id: u16) -> bool {
        self.voice
            .is_some_and(|(core, on)| on.load(Ordering::Relaxed) && core.talking(id, self.now))
    }

    fn voice_self_talking(&self) -> bool {
        self.voice
            .is_some_and(|(core, on)| on.load(Ordering::Relaxed) && core.self_talking(self.now))
    }

    fn voice_mute(&mut self, id: u16, name: &str) {
        if let Some((core, _)) = self.voice {
            core.mute_speaker(id, name);
        }
    }

    fn voice_unmute(&mut self, id: u16) {
        if let Some((core, _)) = self.voice {
            core.unmute_speaker(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::natives::NativeContext;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    fn bits(value: f32) -> u64 {
        u64::from(value.to_bits())
    }

    fn write_vec3(ret: *mut u64, x: f32, y: f32, z: f32) {
        unsafe {
            *ret.add(0) = bits(x) | (bits(y) << 32);
            *ret.add(1) = bits(z);
        }
    }

    unsafe extern "system" fn h_fault(_ctx: *mut NativeContext) {
        let _ = std::ptr::read_volatile(std::ptr::null::<u64>());
    }

    unsafe extern "system" fn h_zero_ped(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        *ctx.ret.add(0) = 0;
        *ctx.ret.add(1) = 0;
    }

    unsafe extern "system" fn h_ped(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        *ctx.ret.add(0) = 0x1001;
        *ctx.ret.add(1) = 0x2002;
    }

    unsafe extern "system" fn h_ped_other(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        *ctx.ret.add(0) = 0xAA;
        *ctx.ret.add(1) = 0xBB;
    }

    unsafe extern "system" fn h_ped_small(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        *ctx.ret.add(0) = 3;
        *ctx.ret.add(1) = 4;
    }

    static PED_CALLS: AtomicUsize = AtomicUsize::new(0);
    static COORDS_CALLS: AtomicUsize = AtomicUsize::new(0);
    static DEAD_CALLS: AtomicUsize = AtomicUsize::new(0);
    static CAM_FOV_CALLS: AtomicUsize = AtomicUsize::new(0);
    static LOADING_CALLS: AtomicUsize = AtomicUsize::new(0);
    static PAUSED_CALLS: AtomicUsize = AtomicUsize::new(0);
    static COORDS_ARGS_OK: AtomicBool = AtomicBool::new(false);
    static ROT_ARGS_OK: AtomicBool = AtomicBool::new(false);

    unsafe extern "system" fn h_ped_counted(ctx: *mut NativeContext) {
        PED_CALLS.fetch_add(1, Ordering::SeqCst);
        let ctx = &mut *ctx;
        *ctx.ret.add(0) = 0x1001;
        *ctx.ret.add(1) = 0x2002;
    }

    unsafe extern "system" fn h_coords(ctx: *mut NativeContext) {
        COORDS_CALLS.fetch_add(1, Ordering::SeqCst);
        let ctx = &mut *ctx;
        let args = std::slice::from_raw_parts(ctx.args, ctx.argc as usize);
        if args.len() == 3 && args[0] == 0x1001 && args[1] == 0x2002 && args[2] == 0 {
            COORDS_ARGS_OK.store(true, Ordering::SeqCst);
        }
        write_vec3(ctx.ret, 12.5, -3.25, 44.0);
    }

    unsafe extern "system" fn h_coords_zero(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        write_vec3(ctx.ret, 0.0, 0.0, 0.0);
    }

    unsafe extern "system" fn h_heading(ctx: *mut NativeContext) {
        *(*ctx).ret = bits(1.25);
    }

    unsafe extern "system" fn h_dead_false(ctx: *mut NativeContext) {
        DEAD_CALLS.fetch_add(1, Ordering::SeqCst);
        *(*ctx).ret = 0;
    }

    unsafe extern "system" fn h_dead_off(ctx: *mut NativeContext) {
        *(*ctx).ret = 0;
    }

    unsafe extern "system" fn h_dead_true(ctx: *mut NativeContext) {
        *(*ctx).ret = 1;
    }

    unsafe extern "system" fn h_health_83(ctx: *mut NativeContext) {
        *(*ctx).ret = 83;
    }

    unsafe extern "system" fn h_health_5(ctx: *mut NativeContext) {
        *(*ctx).ret = 5;
    }

    unsafe extern "system" fn h_cam_coord(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        write_vec3(ctx.ret, 1.0, 2.0, 3.0);
    }

    unsafe extern "system" fn h_cam_rot(ctx: *mut NativeContext) {
        let ctx = &mut *ctx;
        let args = std::slice::from_raw_parts(ctx.args, ctx.argc as usize);
        if args.len() == 1 && args[0] == 2 {
            ROT_ARGS_OK.store(true, Ordering::SeqCst);
        }
        write_vec3(ctx.ret, 0.5, 0.25, 1.5);
    }

    unsafe extern "system" fn h_cam_fov(ctx: *mut NativeContext) {
        CAM_FOV_CALLS.fetch_add(1, Ordering::SeqCst);
        *(*ctx).ret = bits(1.0);
    }

    unsafe extern "system" fn h_loading(ctx: *mut NativeContext) {
        LOADING_CALLS.fetch_add(1, Ordering::SeqCst);
        *(*ctx).ret = 1;
    }

    unsafe extern "system" fn h_paused(ctx: *mut NativeContext) {
        PAUSED_CALLS.fetch_add(1, Ordering::SeqCst);
        *(*ctx).ret = 1;
    }

    unsafe extern "system" fn h_loading_on(ctx: *mut NativeContext) {
        *(*ctx).ret = 1;
    }

    unsafe extern "system" fn h_loading_off(ctx: *mut NativeContext) {
        *(*ctx).ret = 0;
    }

    unsafe extern "system" fn h_faded_on(ctx: *mut NativeContext) {
        *(*ctx).ret = 1;
    }

    unsafe extern "system" fn h_faded_off(ctx: *mut NativeContext) {
        *(*ctx).ret = 0;
    }

    static CLOCK_HOUR_CALLS: AtomicUsize = AtomicUsize::new(0);
    static SET_CLOCK_ARGS: Mutex<Vec<u64>> = Mutex::new(Vec::new());
    static KILL_ARGS: Mutex<Vec<u64>> = Mutex::new(Vec::new());

    unsafe extern "system" fn h_clock_hours(ctx: *mut NativeContext) {
        CLOCK_HOUR_CALLS.fetch_add(1, Ordering::SeqCst);
        *(*ctx).ret = 14;
    }

    unsafe extern "system" fn h_clock_minutes(ctx: *mut NativeContext) {
        *(*ctx).ret = 30;
    }

    unsafe extern "system" fn h_set_clock(ctx: *mut NativeContext) {
        let ctx = &*ctx;
        let args = std::slice::from_raw_parts(ctx.args, ctx.argc as usize);
        *SET_CLOCK_ARGS.lock().unwrap() = args.to_vec();
    }

    unsafe extern "system" fn h_set_health(ctx: *mut NativeContext) {
        let ctx = &*ctx;
        let args = std::slice::from_raw_parts(ctx.args, ctx.argc as usize);
        *KILL_ARGS.lock().unwrap() = args.to_vec();
    }

    #[test]
    fn player_health_camera_and_flags_read_native_cells_once_per_tick() {
        let invoker = Mutex::new(Invoker::new(None));
        {
            let mut registered = invoker.lock().unwrap();
            registered.register(PLAYER_PED_ID, h_ped_counted);
            registered.register(GET_ENTITY_COORDS, h_coords);
            registered.register(GET_ENTITY_HEADING, h_heading);
            registered.register(GET_ENTITY_HEALTH, h_health_83);
            registered.register(IS_ENTITY_DEAD, h_dead_false);
            registered.register(GET_FINAL_RENDERED_CAM_COORD, h_cam_coord);
            registered.register(GET_FINAL_RENDERED_CAM_ROT, h_cam_rot);
            registered.register(GET_FINAL_RENDERED_CAM_FOV, h_cam_fov);
            registered.register(GET_IS_LOADING_SCREEN_ACTIVE, h_loading);
            registered.register(IS_SYSTEM_PAUSED, h_paused);
        }
        let env = GameEnv::new("Vice Beach".to_string(), 72, &invoker);
        assert_eq!(env.server_name(), "Vice Beach");
        assert_eq!(env.fps(), 72);
        let expected = PlayerState {
            pos: [12.5, -3.25, 44.0],
            heading_rad: 1.25,
            alive: true,
        };
        assert_eq!(env.player(), Some(expected));
        assert_eq!(env.player(), Some(expected));
        assert_eq!(env.local_health(), Some(83));
        assert_eq!(env.local_health(), Some(83));
        let cam = env.camera().unwrap();
        assert_eq!(cam.pos, [1.0, 2.0, 3.0]);
        assert_eq!(cam.rot, [0.5, 0.25, 1.5]);
        assert!((cam.fov - 57.295_78).abs() < 1e-3);
        assert_eq!(env.camera(), Some(cam));
        assert_eq!(env.projection(), Projection::default());
        assert!(env.loadscreen());
        assert!(env.loadscreen());
        assert!(env.menu_open());
        assert!(env.menu_open());
        assert_eq!(PED_CALLS.load(Ordering::SeqCst), 1);
        assert_eq!(COORDS_CALLS.load(Ordering::SeqCst), 1);
        assert_eq!(DEAD_CALLS.load(Ordering::SeqCst), 1);
        assert_eq!(CAM_FOV_CALLS.load(Ordering::SeqCst), 1);
        assert_eq!(LOADING_CALLS.load(Ordering::SeqCst), 1);
        assert_eq!(PAUSED_CALLS.load(Ordering::SeqCst), 1);
        assert!(COORDS_ARGS_OK.load(Ordering::SeqCst));
        assert!(ROT_ARGS_OK.load(Ordering::SeqCst));
    }

    #[test]
    fn dead_ped_packs_health_bit_and_reports_not_alive() {
        let invoker = Mutex::new(Invoker::new(None));
        {
            let mut registered = invoker.lock().unwrap();
            registered.register(PLAYER_PED_ID, h_ped_small);
            registered.register(GET_ENTITY_COORDS, h_coords_zero);
            registered.register(IS_ENTITY_DEAD, h_dead_true);
            registered.register(GET_ENTITY_HEALTH, h_health_5);
        }
        let env = GameEnv::new("Vice".to_string(), 60, &invoker);
        assert_eq!(
            env.player(),
            Some(PlayerState { pos: [0.0, 0.0, 0.0], heading_rad: 0.0, alive: false })
        );
        assert_eq!(env.local_health(), Some((5 & 0xFFFF) | (1 << 16)));
    }

    #[test]
    fn clock_set_clock_and_kill_send_exact_argument_cells() {
        let invoker = Mutex::new(Invoker::new(None));
        {
            let mut registered = invoker.lock().unwrap();
            registered.register(PLAYER_PED_ID, h_ped_other);
            registered.register(GET_CLOCK_HOURS, h_clock_hours);
            registered.register(GET_CLOCK_MINUTES, h_clock_minutes);
            registered.register(SET_CLOCK_TIME, h_set_clock);
            registered.register(SET_ENTITY_HEALTH, h_set_health);
        }
        let mut env = GameEnv::new("Vice".to_string(), 60, &invoker);
        assert_eq!(env.clock(), Some((14, 30)));
        assert_eq!(env.clock(), Some((14, 30)));
        assert_eq!(CLOCK_HOUR_CALLS.load(Ordering::SeqCst), 1);
        env.set_clock(7, 45);
        assert_eq!(*SET_CLOCK_ARGS.lock().unwrap(), vec![7, 45, 0, 0]);
        assert_eq!(env.clock(), Some((14, 30)));
        assert_eq!(CLOCK_HOUR_CALLS.load(Ordering::SeqCst), 2);
        env.kill();
        assert_eq!(*KILL_ARGS.lock().unwrap(), vec![0xAA, 0xBB, 0, 0, 0, 1, 1]);
    }

    #[test]
    fn invalid_ped_and_missing_natives_fall_back_cleanly() {
        let zero = Mutex::new(Invoker::new(None));
        zero.lock().unwrap().register(PLAYER_PED_ID, h_zero_ped);
        let mut env = GameEnv::new("Vice".to_string(), 30, &zero);
        assert_eq!(env.player(), None);
        assert_eq!(env.local_health(), None);
        env.kill();
        assert_eq!(env.camera(), Some(Cam::default()));
        let (hours, minutes) = env.clock().unwrap();
        assert!((0..24).contains(&hours));
        assert!((0..60).contains(&minutes));

        let empty = Mutex::new(Invoker::new(None));
        let mut env = GameEnv::new("Vice".to_string(), 30, &empty);
        assert_eq!(env.player(), None);
        assert_eq!(env.local_health(), None);
        assert_eq!(env.camera(), Some(Cam::default()));
        assert!(!env.loadscreen());
        assert!(!env.menu_open());
        assert_eq!(env.projection(), Projection::default());
        env.set_clock(1, 2);
        env.kill();
    }

    #[test]
    fn world_ready_needs_valid_ped_no_loading_screen_and_faded_in() {
        let ready = Mutex::new(Invoker::new(None));
        {
            let mut registered = ready.lock().unwrap();
            registered.register(PLAYER_PED_ID, h_ped);
            registered.register(GET_IS_LOADING_SCREEN_ACTIVE, h_loading_off);
            registered.register(IS_SCREEN_FADED_IN, h_faded_on);
        }
        let env = GameEnv::new("Vice".to_string(), 60, &ready);
        assert!(env.world_ready());
        assert!(env.world_ready());
        assert!(!env.loadscreen());

        let loading = Mutex::new(Invoker::new(None));
        {
            let mut registered = loading.lock().unwrap();
            registered.register(PLAYER_PED_ID, h_ped);
            registered.register(GET_IS_LOADING_SCREEN_ACTIVE, h_loading_on);
            registered.register(IS_SCREEN_FADED_IN, h_faded_on);
        }
        assert!(!GameEnv::new("Vice".to_string(), 60, &loading).world_ready());

        let faded = Mutex::new(Invoker::new(None));
        {
            let mut registered = faded.lock().unwrap();
            registered.register(PLAYER_PED_ID, h_ped);
            registered.register(GET_IS_LOADING_SCREEN_ACTIVE, h_loading_off);
            registered.register(IS_SCREEN_FADED_IN, h_faded_off);
        }
        assert!(!GameEnv::new("Vice".to_string(), 60, &faded).world_ready());

        let no_ped = Mutex::new(Invoker::new(None));
        {
            let mut registered = no_ped.lock().unwrap();
            registered.register(PLAYER_PED_ID, h_zero_ped);
            registered.register(GET_IS_LOADING_SCREEN_ACTIVE, h_loading_off);
            registered.register(IS_SCREEN_FADED_IN, h_faded_on);
        }
        assert!(!GameEnv::new("Vice".to_string(), 60, &no_ped).world_ready());

        let no_fade_native = Mutex::new(Invoker::new(None));
        {
            let mut registered = no_fade_native.lock().unwrap();
            registered.register(PLAYER_PED_ID, h_ped);
            registered.register(GET_IS_LOADING_SCREEN_ACTIVE, h_loading_off);
        }
        assert!(!GameEnv::new("Vice".to_string(), 60, &no_fade_native).world_ready());

        let empty = Mutex::new(Invoker::new(None));
        assert!(!GameEnv::new("Vice".to_string(), 60, &empty).world_ready());
    }

    #[test]
    fn pause_keeper_menu_state_overrides_system_paused_native_per_tick() {
        unsafe extern "system" fn h_paused_two(ctx: *mut NativeContext) {
            *(*ctx).ret = 1;
        }
        let invoker = Mutex::new(Invoker::new(None));
        invoker
            .lock()
            .unwrap()
            .register(IS_SYSTEM_PAUSED, h_paused_two);
        let pause = Mutex::new(Keeper::default());
        pause.lock().unwrap().force_block_for_test(true, false);
        let env = GameEnv::new("Vice".to_string(), 60, &invoker).with_pause(&pause);
        assert!(!env.menu_open());

        pause.lock().unwrap().force_block_for_test(true, true);
        let env = GameEnv::new("Vice".to_string(), 60, &invoker).with_pause(&pause);
        assert!(env.menu_open());

        pause.lock().unwrap().force_block_for_test(false, true);
        let env = GameEnv::new("Vice".to_string(), 60, &invoker).with_pause(&pause);
        assert!(env.menu_open());
    }

    #[cfg(windows)]
    #[test]
    fn faulting_native_falls_back_without_poisoning_later_calls() {
        let invoker = Mutex::new(Invoker::new(None));
        {
            let mut registered = invoker.lock().unwrap();
            registered.register(PLAYER_PED_ID, h_ped);
            registered.register(GET_ENTITY_COORDS, h_fault);
            registered.register(IS_ENTITY_DEAD, h_dead_off);
        }
        let env = GameEnv::new("Vice".to_string(), 30, &invoker);
        assert_eq!(env.player(), None);
        assert_eq!(env.local_health(), None);
        assert_eq!(env.camera(), Some(Cam::default()));
        assert!(!env.loadscreen());
        assert!(!env.menu_open());

        invoker
            .lock()
            .unwrap()
            .register(GET_ENTITY_COORDS, h_coords_zero);
        invoker.lock().unwrap().register(GET_ENTITY_HEALTH, h_health_83);
        let env = GameEnv::new("Vice".to_string(), 30, &invoker);
        assert_eq!(
            env.player(),
            Some(PlayerState { pos: [0.0, 0.0, 0.0], heading_rad: 0.0, alive: true })
        );
        assert_eq!(env.local_health(), Some(83));
    }

    #[test]
    fn profiler_provider_runs_commands_against_shared_recorder() {
        let invoker = Mutex::new(Invoker::new(None));
        let profiler = Mutex::new(Profiler::new());
        let mut env = GameEnv::new("Vice".to_string(), 60, &invoker)
            .with_profiler(&profiler, vec!["chat".to_string()]);
        let args = |line: &str| {
            line.split_whitespace()
                .map(str::to_string)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            env.profiler(&args("profiler resource nope 2")),
            ["no resource nope runs here"]
        );
        assert_eq!(
            env.profiler(&args("profiler record 2")),
            ["Started recording 2 frames"]
        );
        assert!(profiler.lock().unwrap().on());
        assert_eq!(
            env.profiler(&args("profiler status")),
            ["Recording: Yes (2 frames left)", "Buffer: 0 events over 0 frames"]
        );
        assert_eq!(
            env.profiler(&args("profiler record stop")),
            ["Stopped the recording: profiler view, or profiler save <name>"]
        );
    }

    #[test]
    fn voice_provider_reads_shared_voice_state_and_mutes_speakers() {
        let invoker = Mutex::new(Invoker::new(None));
        let core = Arc::new(VoiceCore::new());
        let on = AtomicBool::new(false);
        core.on_from(7, 1, 10.0, &[0x78, 0x01, 0x02], 1_000);
        assert!(core.talking(7, 1_000));
        let mut env = GameEnv::new("Vice".to_string(), 60, &invoker).with_voice(&core, &on, 1_000);
        assert!(!env.voice_on());
        assert!(!env.voice_self_talking());
        assert!(!env.voice_talking(7));
        on.store(true, Ordering::Relaxed);
        assert!(env.voice_on());
        assert!(env.voice_talking(7));
        assert!(!env.voice_self_talking());
        let tone = [0i16; vimp_client::voice::FRAME];
        core.transmit_for(1_000, 40);
        core.capture(&tone, 1_000);
        assert!(env.voice_self_talking());
        env.voice_mute(7, "Bob");
        assert!(!env.voice_talking(7));
        assert!(core.speakers().is_empty());
        env.voice_unmute(7);
        core.on_from(7, 2, 10.0, &[0x78, 0x01, 0x02], 1_000);
        assert!(env.voice_talking(7));
        let _ = core.take_outgoing();
    }
}
