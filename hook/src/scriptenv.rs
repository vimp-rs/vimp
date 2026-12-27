use std::sync::atomic::Ordering;
use std::sync::Mutex;

use vimp_client::pedactivity::{self, LocalPhone};
use vimp_client::scripts::env::{
    BodyControl, Entity, Remote, ScriptEnv, Shared as SharedEntity, TuningEquipment, TuningSnapshot,
    WorldMarkerSpec,
};
use vimp_client::script_env_core::LOGFILE_CUT;
use vimp_client::voice;

use crate::api::{Entity as NativeEntity, PLAYER_PED_ID};
use crate::natives::{Invoker, NATIVE_RET_CELLS};
use crate::session::app;

const VK_UP: i32 = 0x26;
const HAS_MODEL_LOADED: u64 = 0x622A_2E49_ED7C_4747;
const REQUEST_MODEL: u64 = 0x9DB9_03CF_05D7_01C5;

pub struct HookEnv {
    server_address: String,
    name: String,
    data_dir: String,
    js: bool,
    cs: String,
    scripts: bool,
    nui_host: String,
    phone_model_requested: Mutex<u64>,
}

impl HookEnv {
    pub fn new(
        server_address: String,
        name: String,
        data_dir: String,
        js: bool,
        cs: String,
        scripts: bool,
        nui_host: String,
    ) -> Self {
        HookEnv {
            server_address,
            name,
            data_dir,
            js,
            cs,
            scripts,
            nui_host,
            phone_model_requested: Mutex::new(0),
        }
    }

    fn rt_dir(&self, name: &str) -> String {
        let base = if self.data_dir.ends_with('\\') || self.data_dir.ends_with('/') {
            self.data_dir.clone()
        } else {
            format!("{}\\", self.data_dir)
        };
        let host = std::env::var("VIMP_NUI_HOST").ok();
        vimp_client::boot::runtime_dir_with(
            &base,
            host.as_deref(),
            |dir| std::path::Path::new(dir).exists(),
            name,
        )
    }

    fn csharp_on(&self) -> bool {
        self.cs != "0"
            && !self.cs.is_empty()
            && vimp_client::boot::csharp_for(&self.cs, &self.server_address)
    }
}

fn now_ms() -> u64 {
    unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
}


fn server_time_of(have: bool, offset: i64, now: u64) -> Option<i64> {
    if !have {
        return None;
    }
    Some(now as i64 + offset)
}

fn scale_text_width(
    metrics: &dyn vimp_ui::Metrics,
    text: &str,
    size: f32,
    unit: f32,
) -> Option<f32> {
    if !unit.is_finite() || unit <= 0.0 {
        return None;
    }
    Some(vimp_ui::plain_measure(metrics, text, (size * unit).round()) / unit)
}

struct HookPhone<'a> {
    inv: &'a mut Invoker,
    build: u32,
    me: Option<NativeEntity>,
}

impl HookPhone<'_> {
    fn call(&mut self, id: u64, args: &[u64]) -> Option<[u64; NATIVE_RET_CELLS]> {
        if !self.inv.native_exists(id) {
            return None;
        }
        let ret = self.inv.invoke(id, args);
        if self.inv.last_fault() != 0 {
            return None;
        }
        Some(ret)
    }

    fn entity_cells(&self) -> Option<[u64; 2]> {
        self.me.filter(NativeEntity::valid).map(|e| [e.a, e.b])
    }
}

impl LocalPhone for HookPhone<'_> {
    fn game_version(&mut self) -> u32 {
        self.build
    }

    fn tick_count(&mut self) -> u64 {
        now_ms()
    }

    fn player_ped(&mut self) -> u64 {
        let Some(ret) = self.call(PLAYER_PED_ID, &[]) else {
            self.me = None;
            return 0;
        };
        let entity = NativeEntity {
            a: ret[0],
            b: ret[1],
        };
        if entity.valid() {
            self.me = Some(entity);
            1
        } else {
            self.me = None;
            0
        }
    }

    fn ped_valid(&mut self, ped: u64) -> bool {
        ped != 0 && self.me.is_some_and(|e| e.valid())
    }

    fn read_phone(&mut self, _ped: u64) -> Option<i32> {
        let cells = self.entity_cells()?;
        let ret = self.call(pedactivity::K_READ_PHONE, &cells)?;
        Some(ret[0] as u32 as i32)
    }

    fn has_model(&mut self, model: u64) -> Option<bool> {
        let ret = self.call(HAS_MODEL_LOADED, &[model])?;
        Some(ret[0] != 0)
    }

    fn request_model(&mut self, model: u64) -> bool {
        self.call(REQUEST_MODEL, &[model, 0]).is_some()
    }

    fn release_model(&mut self, model: u64) -> bool {
        self.call(pedactivity::K_RELEASE_MODEL, &[model]).is_some()
    }

    fn create_phone(&mut self, _ped: u64, state: i32) -> bool {
        let Some(cells) = self.entity_cells() else {
            return false;
        };
        let args = [
            cells[0],
            cells[1],
            0,
            state as u32 as u64,
            0.0f32.to_bits() as u64,
            0,
            pedactivity::K_FREE_ROAM_PHONE,
            0,
        ];
        self.call(pedactivity::K_CREATE_PHONE, &args).is_some()
    }

    fn set_phone(&mut self, _ped: u64, state: i32) -> bool {
        let Some(cells) = self.entity_cells() else {
            return false;
        };
        let args = [cells[0], cells[1], state as u32 as u64];
        self.call(pedactivity::K_SET_PHONE, &args).is_some()
    }

    fn destroy_phone(&mut self, _ped: u64) -> bool {
        let Some(cells) = self.entity_cells() else {
            return false;
        };
        let args = [cells[0], cells[1], 0, 0];
        self.call(pedactivity::K_DESTROY_PHONE, &args).is_some()
    }
}

impl ScriptEnv for HookEnv {
    fn now_ms(&self) -> u64 {
        now_ms()
    }

    fn data_dir(&self) -> String {
        self.data_dir.clone()
    }

    fn server_address(&self) -> String {
        self.server_address.clone()
    }

    fn send_blob(&self, kind: u8, body: &[u8]) {
        if let Ok(mut out) = app().script_out.lock() {
            out.push((kind, body.to_vec()));
        }
    }

    fn pending(&self) -> usize {
        app().net_pending.load(Ordering::Relaxed)
    }

    fn log(&self, line: &str) {
        crate::logf!("{line}");
    }

    fn log_file(&self, line: &str) {
        crate::log::write_file(crate::log::cut_line(line, LOGFILE_CUT));
    }

    fn my_server_id(&self) -> i32 {
        app().my_id.load(Ordering::Relaxed)
    }

    fn server_endpoint(&self) -> String {
        app()
            .server_endpoint
            .lock()
            .map(|endpoint| endpoint.clone())
            .unwrap_or_default()
    }

    fn my_name(&self) -> String {
        self.name.clone()
    }

    fn game_build(&self) -> u32 {
        app().game_build.load(Ordering::Acquire)
    }

    fn quit(&self) {
        crate::logf!("scripts: quit (ExecuteCommand): the game closes");
        unsafe {
            windows_sys::Win32::System::Threading::TerminateProcess(
                windows_sys::Win32::System::Threading::GetCurrentProcess(),
                0,
            );
        }
    }

    fn remotes(&self) -> Vec<Remote> {
        crate::script_worker::env_remotes()
    }

    fn shared(&self) -> Vec<SharedEntity> {
        crate::script_worker::env_shared()
    }

    fn keys_taken(&self) -> bool {
        app().input_taken.load(Ordering::Relaxed)
    }

    fn client_convar(&self, _name: &str) -> String {
        String::new()
    }

    fn nui_host(&self) -> String {
        self.nui_host.clone()
    }

    fn nui_ingame(&self) -> bool {
        true
    }

    fn nui_cursor(&self) -> i32 {
        0
    }

    fn nui_frame(&self) -> bool {
        true
    }

    fn ask_control(&self, net: i32) {
        crate::push_stage::ask_control(net);
    }

    fn devtools_off(&self) -> bool {
        app().devtools_off.load(Ordering::Relaxed)
    }

    fn server_time(&self) -> Option<i64> {
        server_time_of(
            app().clock_have.load(Ordering::Relaxed),
            app().clock_offset.load(Ordering::Relaxed),
            now_ms(),
        )
    }

    fn pause_menu(&self) -> bool {
        app()
            .pause
            .lock()
            .map(|keeper| keeper.menu_up())
            .unwrap_or(false)
    }

    fn press_phone(&self) -> bool {
        crate::input::press(VK_UP, crate::input::PRESS_MS)
    }

    fn press_key(&self, vk: i32) -> bool {
        crate::input::press(vk, crate::input::PRESS_MS)
    }

    fn block_pause(&self) {
        if self.pause_menu() {
            return;
        }
        crate::input::block_pause();
    }

    fn open_frontend(&self, settings: bool) {
        if let Ok(mut front) = app().frontend.lock() {
            front.open(settings);
        }
    }

    fn phone_pose(&self, state: i32) -> Option<String> {
        let Ok(mut requested) = self.phone_model_requested.lock() else {
            return Some("the phone's state cannot be read".to_string());
        };
        let Ok(mut inv) = app().invoker.lock() else {
            return Some("the phone's state cannot be read".to_string());
        };
        let build = app().game_build.load(Ordering::Acquire);
        let mut host = HookPhone {
            inv: &mut inv,
            build,
            me: None,
        };
        pedactivity::local_phone(&mut host, &mut requested, state).map(str::to_string)
    }

    fn measure_resource_text(&self, text: &str, size: f32) -> Option<f32> {
        let unit = f32::from_bits(app().ui_unit.load(Ordering::Relaxed));
        scale_text_width(&app().metrics, text, size, unit)
    }

    fn script_enabled(&self) -> bool {
        self.scripts
    }

    fn native_call(&self, id: u64, args: &[u64]) -> Option<Vec<u64>> {
        let mut inv = app().invoker.lock().ok()?;
        if !inv.native_exists(id) {
            return None;
        }
        let ret = inv.invoke(id, args);
        if inv.last_fault() != 0 {
            return None;
        }
        Some(ret.to_vec())
    }

    fn voice_talking(&self, id: i32) -> bool {
        let out = app();
        out.voice.talking(id, out.my_id.load(Ordering::Relaxed), now_ms())
    }

    fn game_focused(&self) -> bool {
        crate::input::game_focused()
    }

    fn pad_buttons(&self) -> Option<u16> {
        let pads = app().pads.lock().ok()?;
        let (pad, any) = pads.merged();
        if any {
            Some(pad.buttons)
        } else {
            None
        }
    }

    fn key_held(&self, vk: i32) -> bool {
        crate::input::raw_key_state(vk) < 0
    }

    fn env_var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }

    fn block_game_input(&self, mask: u32) {
        app().block.request(mask);
    }

    fn presence_publish(&self, activity: Option<&[String; 11]>) -> bool {
        let Ok(mut mailbox) = app().presence.lock() else {
            return false;
        };
        crate::presence::publish(&mut mailbox, activity)
    }

    fn marker_supported(&self) -> bool {
        true
    }

    fn create_marker(&self, marker: &WorldMarkerSpec) -> i32 {
        let Ok(mut markers) = app().markers.lock() else {
            return -1;
        };
        let Ok(mut inv) = app().invoker.lock() else {
            return -1;
        };
        crate::marker::create(&mut inv, &mut markers, marker)
    }

    fn remove_marker(&self, id: i32) -> bool {
        let Ok(mut markers) = app().markers.lock() else {
            return false;
        };
        let Ok(mut inv) = app().invoker.lock() else {
            return false;
        };
        crate::marker::remove(&mut inv, &mut markers, id)
    }

    fn set_idle_cam_enabled(&self, resource: &str, enabled: bool) {
        if let Ok(mut state) = app().slowmo.lock() {
            vimp_client::script_env_slowmo::set_idle_cam_enabled(&mut state, resource, enabled);
        }
    }

    fn is_idle_cam_enabled(&self) -> bool {
        app()
            .slowmo
            .lock()
            .map(|state| vimp_client::script_env_slowmo::is_idle_cam_enabled(&state))
            .unwrap_or(false)
    }

    fn idle_cam_resource_stopped(&self, resource: &str) {
        if let Ok(mut state) = app().slowmo.lock() {
            vimp_client::script_env_slowmo::idle_cam_resource_stopped(&mut state, resource);
        }
    }

    fn ask_vehicle(&self, resource: &str, model: u64, x: f32, y: f32, z: f32, heading: f32) -> i32 {
        crate::script_worker::env_ask_vehicle(resource, model, x, y, z, heading)
    }

    fn vehicle_result(&self, resource: &str, ticket: i32, out: &mut Entity, consume: bool) -> i32 {
        let mut key = if out.valid() {
            crate::script_worker::key_of(*out)
        } else {
            0
        };
        let state = crate::script_worker::env_vehicle_result(resource, ticket, &mut key, consume);
        if key != 0 {
            *out = crate::script_worker::entity_of(key);
        }
        state
    }

    fn vehicle_jobs_resource_stopped(&self, resource: &str) {
        crate::script_worker::env_vehicle_jobs_resource_stopped(resource);
    }

    fn vehicle_sign(&self, vehicle: Entity, text: &str, actual: &mut String) -> bool {
        crate::sign::vehicle_sign(
            NativeEntity {
                a: vehicle.a,
                b: vehicle.b,
            },
            text,
            actual,
        )
    }

    fn vehicle_plate(
        &self,
        vehicle: Entity,
        text: &str,
        actual: &mut String,
        pending: &mut bool,
    ) -> bool {
        crate::plate::vehicle_plate(
            NativeEntity {
                a: vehicle.a,
                b: vehicle.b,
            },
            text,
            actual,
            pending,
        )
    }

    fn set_body_shape(
        &self,
        ped: Entity,
        offsets: &[BodyControl],
        resource: &str,
    ) -> Option<String> {
        let asked: Vec<vimp_client::bodyshape::Control> = offsets
            .iter()
            .map(|c| vimp_client::bodyshape::Control {
                id: c.id,
                value: c.value,
            })
            .collect();
        crate::body::set_shape(ped.a, ped.b, &asked, resource)
            .err()
            .map(str::to_string)
    }

    fn body_shape(&self, ped: Entity, offsets: &mut Vec<BodyControl>) -> bool {
        let mut rows = Vec::new();
        let ok = crate::body::shape(ped.a, ped.b, &mut rows);
        offsets.extend(rows.into_iter().map(|c| BodyControl {
            id: c.id,
            value: c.value,
        }));
        ok
    }

    fn body_controls(&self, ped: Entity, own: &mut Vec<BodyControl>) -> Option<String> {
        let mut rows = Vec::new();
        let why = crate::body::controls(ped.a, ped.b, &mut rows);
        own.extend(rows.into_iter().map(|c| BodyControl {
            id: c.id,
            value: c.value,
        }));
        why.err().map(str::to_string)
    }

    fn set_body_scale(&self, ped: Entity, scale: f32, resource: &str) -> Option<String> {
        crate::body::set_scale(ped.a, ped.b, scale, resource)
            .err()
            .map(str::to_string)
    }

    fn reset_body(&self, ped: Entity) -> Option<String> {
        crate::body::reset(ped.a, ped.b).err().map(str::to_string)
    }

    fn body_resource_stopped(&self, resource: &str) {
        crate::body::resource_stopped(resource);
    }

    fn scan_bones(&self, resource: &str, scan: &mut vimp_client::scripts::env::BoneScan) -> u32 {
        crate::playerbones::scan_bones(resource, scan)
    }

    fn preview_bones(
        &self,
        resource: &str,
        token: u32,
        batch: &vimp_client::scripts::env::BoneBatch,
        frames: &mut u32,
    ) -> bool {
        crate::playerbones::preview_bones(resource, token, batch, frames)
    }

    fn clear_bones(&self, resource: &str) {
        crate::playerbones::clear_bones(resource);
    }

    fn ask_ped(&self, resource: &str, model: u64, x: f32, y: f32, z: f32, heading: f32) -> i32 {
        crate::script_worker::env_ask_ped(resource, model, x, y, z, heading)
    }

    fn peds_resource_stopped(&self, resource: &str) {
        crate::script_worker::env_peds_resource_stopped(resource);
    }

    fn delete_ped(&self, ped: Entity) -> bool {
        let key = crate::script_worker::key_of(ped);
        key != 0 && crate::script_worker::env_delete_ped(key)
    }

    fn ped_takes_orders(&self, ped: Entity) -> bool {
        let key = crate::script_worker::key_of(ped);
        key != 0 && crate::script_worker::env_ped_takes_orders(key)
    }

    fn play_ped_anim(
        &self,
        ped: Entity,
        dict: u32,
        clip: u32,
        duration_ms: i32,
    ) -> Option<String> {
        let key = crate::script_worker::key_of(ped);
        if key != 0 && key == crate::script_worker::player_ped_key() {
            return crate::emotesync::play(dict, clip, duration_ms)
                .err()
                .map(str::to_string);
        }
        Some("not available".to_string())
    }

    fn ask_object(
        &self,
        model: u64,
        x: f32,
        y: f32,
        z: f32,
        dynamic: bool,
        shared: bool,
    ) -> i32 {
        crate::script_worker::env_ask_object(model, x, y, z, dynamic, shared)
    }

    fn object_result(&self, ticket: i32, out: &mut Entity) -> i32 {
        let mut key = 0u64;
        let state = crate::script_worker::env_object_result(ticket, &mut key);
        if key != 0 {
            *out = crate::script_worker::entity_of(key);
        }
        state
    }

    fn attached(&self, attach: &vimp_client::scripts::env::Attach) {
        crate::script_worker::env_attached(attach);
    }

    fn map_load(&self, resource: &str, path: &str, text: &[u8], why: &mut String) -> bool {
        crate::script_worker::env_map_load(resource, path, text, why)
    }

    fn map_unload(&self, resource: &str) {
        crate::script_worker::env_map_unload(resource);
    }

    fn model_name_hash(&self, entity: Entity) -> u32 {
        crate::script_worker::env_model_name_hash(entity)
    }

    fn loaded_vehicle_models(&self) -> Vec<vimp_client::scripts::env::LoadedModel> {
        crate::script_worker::env_loaded_vehicle_models()
    }

    fn ask_player_model(&self, model: u64) -> i32 {
        crate::script_worker::env_ask_player_model(model)
    }

    fn player_model_state(&self) -> i32 {
        crate::script_worker::env_player_model_state()
    }

    fn networked(&self) -> Vec<vimp_client::scripts::env::Networked> {
        crate::script_worker::env_networked()
    }

    fn pool(&self, kind: i32) -> Vec<Entity> {
        crate::script_worker::env_pool(kind)
    }

    fn give_weapon(&self, ped: Entity, item: u32, ammo: u32) -> i32 {
        crate::weaponsync::give_weapon(ped, item, ammo)
    }

    fn remove_weapon(&self, ped: Entity, item: u32) -> i32 {
        crate::weaponsync::remove_weapon(ped, item)
    }

    fn get_tuning(&self, vehicle: Entity, out: &mut TuningSnapshot) -> Option<String> {
        crate::vehicleshop::get_tuning(vehicle, out)
    }

    fn restore_tuning(&self, vehicle: Entity, saved: &TuningEquipment) -> Option<String> {
        crate::vehicleshop::restore_tuning(vehicle, saved)
    }

    fn get_tuning_slot(&self, vehicle: Entity, slot: u32, item: &mut u32) -> Option<String> {
        crate::vehicleshop::get_tuning_slot(vehicle, slot, item)
    }

    fn set_tuning_part(&self, vehicle: Entity, slot: u32, item: u32) -> Option<String> {
        crate::vehicleshop::set_tuning_part(vehicle, slot, item)
    }

    fn tuning_part_slot(&self, item: u32) -> u32 {
        crate::vehicleshop::tuning_part_slot(item)
    }

    fn get_deformation(&self, vehicle: Entity, out: &mut Vec<u8>) -> Option<String> {
        crate::deformation::get_deformation(vehicle, out)
    }

    fn set_deformation(&self, vehicle: Entity, data: &[u8]) -> Option<String> {
        crate::deformation::set_deformation(vehicle, data)
    }

    fn voice_state(&self) -> Option<voice::State> {
        app().voice_state_now.lock().ok().and_then(|g| g.clone())
    }

    fn javascript(&self) -> bool {
        self.js
    }

    fn js_dir(&self) -> String {
        self.rt_dir("v8")
    }

    fn csharp(&self) -> bool {
        self.csharp_on()
    }

    fn cs_allowed(&self) -> bool {
        self.csharp_on()
    }

    fn cs_dir(&self) -> String {
        self.rt_dir("cs")
    }

    fn dotnet_dir(&self) -> String {
        self.rt_dir("dotnet")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_flags_directories_and_allow_list_follow_config() {
        let env = HookEnv::new(
            "play.example.com:7788".to_string(),
            "tester".to_string(),
            "C:\\vimp".to_string(),
            true,
            "other:1, PLAY.EXAMPLE.COM:7788".to_string(),
            true,
            "ws://127.0.0.1:9222".to_string(),
        );
        assert!(env.javascript());
        assert!(env.csharp());
        assert!(env.cs_allowed());
        assert!(env.script_enabled());
        assert_eq!(env.nui_host(), "ws://127.0.0.1:9222");
        assert!(env.nui_ingame());
        assert_eq!(env.nui_cursor(), 0);
        assert!(env.nui_frame());
        assert_eq!(env.js_dir(), "C:\\vimp\\v8\\");
        assert_eq!(env.cs_dir(), "C:\\vimp\\cs\\");
        assert_eq!(env.dotnet_dir(), "C:\\vimp\\dotnet\\");
        let off = HookEnv::new(
            "play.example.com:7788".to_string(),
            "tester".to_string(),
            "C:\\vimp\\".to_string(),
            false,
            "0".to_string(),
            false,
            String::new(),
        );
        assert!(!off.javascript());
        assert!(!off.csharp());
        assert!(!off.cs_allowed());
        assert!(!off.script_enabled());
        assert_eq!(off.nui_host(), "");
        assert_eq!(off.js_dir(), "C:\\vimp\\v8\\");
        let other = HookEnv::new(
            "a:1".to_string(),
            "n".to_string(),
            "C:\\vimp\\".to_string(),
            false,
            "b:1".to_string(),
            true,
            String::new(),
        );
        assert!(!other.csharp());
        let any = HookEnv::new(
            "a:1".to_string(),
            "n".to_string(),
            "C:\\vimp\\".to_string(),
            false,
            "1".to_string(),
            true,
            String::new(),
        );
        assert!(any.csharp());
        assert!(any.cs_allowed());
    }

    #[test]
    fn open_frontend_sets_the_pending_app_on_the_shared_frontend() {
        let env = HookEnv::new(
            "a:1".to_string(),
            "n".to_string(),
            "C:\\vimp\\".to_string(),
            false,
            "0".to_string(),
            true,
            String::new(),
        );
        env.open_frontend(true);
        assert_eq!(
            app().frontend.lock().unwrap().state().ask,
            vimp_client::frontend::K_SETTINGS_APP
        );
        env.open_frontend(false);
        assert_eq!(
            app().frontend.lock().unwrap().state().ask,
            vimp_client::frontend::K_PAUSE_APP
        );
        let mut front = app().frontend.lock().unwrap();
        let mut open = vimp_client::frontend::Frontend::new();
        open.open(true);
        *front = open;
    }

    #[test]
    fn server_time_needs_clock_and_adds_offset() {
        assert_eq!(server_time_of(false, 1250, 1000), None);
        assert_eq!(server_time_of(true, 1250, 1000), Some(2250));
        assert_eq!(server_time_of(true, -500, 1000), Some(500));
        assert_eq!(server_time_of(true, 0, 42), Some(42));
    }

    #[test]
    fn resource_text_measures_in_design_units_and_rejects_bad_scale() {
        let m = vimp_ui::ApproxMetrics;
        assert_eq!(scale_text_width(&m, "hi", 12.0, 0.0), None);
        assert_eq!(scale_text_width(&m, "hi", 12.0, -1.0), None);
        assert_eq!(scale_text_width(&m, "hi", 12.0, f32::NAN), None);
        let unit = 2.0;
        let want = vimp_ui::plain_measure(&m, "hi", 24.0) / unit;
        assert_eq!(scale_text_width(&m, "hi", 12.0, unit), Some(want));
        let odd = vimp_ui::plain_measure(&m, "hi", 25.0) / unit;
        assert_eq!(scale_text_width(&m, "hi", 12.3, unit), Some(odd));
    }

    static PHONE_CALLS: Mutex<Vec<(u64, Vec<u64>)>> = Mutex::new(Vec::new());
    static PHONE_STATE: std::sync::atomic::AtomicI32 =
        std::sync::atomic::AtomicI32::new(-1);
    static PHONE_LOADED: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);

    fn record_call(ctx: *mut crate::natives::NativeContext) -> Vec<u64> {
        let ctx = unsafe { &*ctx };
        let args = (0..ctx.argc.max(0) as usize)
            .map(|i| unsafe { *ctx.args.add(i) })
            .collect::<Vec<_>>();
        args
    }

    unsafe extern "system" fn h_phone_ped(ctx: *mut crate::natives::NativeContext) {
        let ctx = &mut *ctx;
        *ctx.ret.add(0) = 0xA;
        *ctx.ret.add(1) = 0xB;
    }

    unsafe extern "system" fn h_phone_read(ctx: *mut crate::natives::NativeContext) {
        let args = record_call(ctx);
        PHONE_CALLS.lock().unwrap().push((pedactivity::K_READ_PHONE, args));
        let ctx = &mut *ctx;
        *ctx.ret.add(0) = PHONE_STATE.load(Ordering::Relaxed) as u32 as u64;
    }

    unsafe extern "system" fn h_phone_has(ctx: *mut crate::natives::NativeContext) {
        let args = record_call(ctx);
        PHONE_CALLS.lock().unwrap().push((HAS_MODEL_LOADED, args));
        let ctx = &mut *ctx;
        *ctx.ret.add(0) = u64::from(PHONE_LOADED.load(Ordering::Relaxed));
    }

    unsafe extern "system" fn h_phone_request(ctx: *mut crate::natives::NativeContext) {
        let args = record_call(ctx);
        PHONE_CALLS.lock().unwrap().push((REQUEST_MODEL, args));
    }

    unsafe extern "system" fn h_phone_release(ctx: *mut crate::natives::NativeContext) {
        let args = record_call(ctx);
        PHONE_CALLS
            .lock()
            .unwrap()
            .push((pedactivity::K_RELEASE_MODEL, args));
    }

    unsafe extern "system" fn h_phone_create(ctx: *mut crate::natives::NativeContext) {
        let args = record_call(ctx);
        let state = args.get(3).copied().unwrap_or(0) as u32 as i32;
        PHONE_CALLS
            .lock()
            .unwrap()
            .push((pedactivity::K_CREATE_PHONE, args));
        PHONE_STATE.store(state, Ordering::Relaxed);
    }

    unsafe extern "system" fn h_phone_set(ctx: *mut crate::natives::NativeContext) {
        let args = record_call(ctx);
        let state = args.get(2).copied().unwrap_or(0) as u32 as i32;
        PHONE_CALLS
            .lock()
            .unwrap()
            .push((pedactivity::K_SET_PHONE, args));
        PHONE_STATE.store(state, Ordering::Relaxed);
    }

    unsafe extern "system" fn h_phone_destroy(ctx: *mut crate::natives::NativeContext) {
        let args = record_call(ctx);
        PHONE_CALLS
            .lock()
            .unwrap()
            .push((pedactivity::K_DESTROY_PHONE, args));
        PHONE_STATE.store(-1, Ordering::Relaxed);
    }

    #[test]
    fn hook_phone_adapter_calls_model_and_phone_natives_with_entity_cells() {
        PHONE_CALLS.lock().unwrap().clear();
        PHONE_STATE.store(-1, Ordering::Relaxed);
        PHONE_LOADED.store(false, Ordering::Relaxed);
        let mut inv = Invoker::new(None);
        inv.register(PLAYER_PED_ID, h_phone_ped);
        inv.register(pedactivity::K_READ_PHONE, h_phone_read);
        inv.register(HAS_MODEL_LOADED, h_phone_has);
        inv.register(REQUEST_MODEL, h_phone_request);
        inv.register(pedactivity::K_RELEASE_MODEL, h_phone_release);
        inv.register(pedactivity::K_CREATE_PHONE, h_phone_create);
        inv.register(pedactivity::K_SET_PHONE, h_phone_set);
        inv.register(pedactivity::K_DESTROY_PHONE, h_phone_destroy);
        let mut requested = 0u64;
        let mut host = HookPhone {
            inv: &mut inv,
            build: pedactivity::K_HANDHELD_BUILD,
            me: None,
        };
        assert_eq!(
            pedactivity::local_phone(&mut host, &mut requested, 9),
            Some("loading")
        );
        assert!(requested > 0);
        PHONE_LOADED.store(true, Ordering::Relaxed);
        assert_eq!(pedactivity::local_phone(&mut host, &mut requested, 9), None);
        assert_eq!(pedactivity::local_phone(&mut host, &mut requested, 14), None);
        assert_eq!(
            pedactivity::local_phone(&mut host, &mut requested, pedactivity::K_MIRROR_ID as i32),
            Some("not a phone state")
        );
        assert_eq!(
            pedactivity::local_phone(&mut host, &mut requested, -1),
            None
        );
        assert_eq!(requested, 0);
        let calls = PHONE_CALLS.lock().unwrap().clone();
        let ids: Vec<u64> = calls.iter().map(|(id, _)| *id).collect();
        assert_eq!(
            ids,
            vec![
                pedactivity::K_READ_PHONE,
                HAS_MODEL_LOADED,
                REQUEST_MODEL,
                pedactivity::K_READ_PHONE,
                HAS_MODEL_LOADED,
                pedactivity::K_CREATE_PHONE,
                pedactivity::K_READ_PHONE,
                pedactivity::K_SET_PHONE,
                pedactivity::K_READ_PHONE,
                pedactivity::K_DESTROY_PHONE,
                pedactivity::K_RELEASE_MODEL,
            ]
        );
        assert_eq!(calls[2].1, vec![pedactivity::K_FREE_ROAM_PHONE, 0]);
        assert_eq!(
            calls[5].1,
            vec![
                0xA,
                0xB,
                0,
                9,
                0,
                0,
                pedactivity::K_FREE_ROAM_PHONE,
                0,
            ]
        );
        assert_eq!(calls[7].1, vec![0xA, 0xB, 14]);
        assert_eq!(calls[9].1, vec![0xA, 0xB, 0, 0]);
        assert_eq!(calls[10].1, vec![pedactivity::K_FREE_ROAM_PHONE]);
        let mut licensed = HookPhone {
            inv: &mut inv,
            build: 1,
            me: None,
        };
        assert_eq!(
            pedactivity::local_phone(&mut licensed, &mut requested, 9),
            Some("not this game build")
        );
    }

    static MARKER_ARGS: Mutex<Vec<(u64, u64)>> = Mutex::new(Vec::new());

    unsafe extern "system" fn h_marker_ped(ctx: *mut crate::natives::NativeContext) {
        let ctx = &mut *ctx;
        *ctx.ret.add(0) = 0x33;
        *ctx.ret.add(1) = 0x44;
    }

    unsafe extern "system" fn h_marker_create(ctx: *mut crate::natives::NativeContext) {
        let args = record_call(ctx);
        MARKER_ARGS
            .lock()
            .unwrap()
            .push((vimp_client::world_marker::K_CREATE, args[0]));
        let ctx = &mut *ctx;
        *ctx.ret.add(0) = 9;
    }

    unsafe extern "system" fn h_marker_remove(ctx: *mut crate::natives::NativeContext) {
        let args = record_call(ctx);
        MARKER_ARGS
            .lock()
            .unwrap()
            .push((vimp_client::world_marker::K_REMOVE, args[0]));
        let ctx = &mut *ctx;
        *ctx.ret.add(0) = 1;
    }

    #[test]
    fn marker_provider_calls_the_shared_invoker_and_tracks_made_and_removed() {
        let env = HookEnv::new(
            "a:1".to_string(),
            "n".to_string(),
            "C:\\vimp\\".to_string(),
            false,
            "0".to_string(),
            true,
            String::new(),
        );
        MARKER_ARGS.lock().unwrap().clear();
        *app().markers.lock().unwrap() =
            vimp_client::script_env_marker::EnvMarkerState::default();
        {
            let mut inv = app().invoker.lock().unwrap();
            inv.register(PLAYER_PED_ID, h_marker_ped);
            inv.register(vimp_client::world_marker::K_CREATE, h_marker_create);
            inv.register(vimp_client::world_marker::K_REMOVE, h_marker_remove);
        }
        assert!(env.marker_supported());
        let spec = WorldMarkerSpec {
            kind: 0x0C5B_4035,
            colour: 0x1122_3344,
            pos: [1.0, 2.0, 3.0],
            rot: [0.1, 0.2, 0.3],
            scale: [1.0, 2.0, 3.0],
            opacity: 0.5,
        };
        assert_eq!(env.create_marker(&spec), 9);
        assert!(env.remove_marker(21));
        let calls = MARKER_ARGS.lock().unwrap().clone();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].0, vimp_client::world_marker::K_CREATE);
        assert_ne!(calls[0].1, 0);
        assert_eq!(calls[0].1 % 16, 8);
        assert_eq!(calls[1], (vimp_client::world_marker::K_REMOVE, 21));
        let counters = app().markers.lock().unwrap().counters.clone();
        assert_eq!(counters.made, 1);
        assert_eq!(counters.removed, 1);
        assert_eq!(counters.failed, 0);
        *app().markers.lock().unwrap() =
            vimp_client::script_env_marker::EnvMarkerState::default();
        *app().invoker.lock().unwrap() = Invoker::new(None);
    }

    #[test]
    fn worker_providers_delegate_entity_and_ticket_calls() {
        let env = HookEnv::new(
            "a:1".to_string(),
            "n".to_string(),
            "C:\\vimp\\".to_string(),
            false,
            "0".to_string(),
            true,
            String::new(),
        );
        let ticket = env.ask_object(0x4321, 1.0, 2.0, 3.0, true, false);
        assert!(ticket > 0);
        let mut out = Entity::default();
        assert_eq!(env.object_result(ticket, &mut out), 0);
        assert!(!out.valid());
        assert_eq!(env.object_result(ticket + 5000, &mut out), -1);
        assert!(env.ask_player_model(0x55) <= 1);
        assert!(matches!(env.player_model_state(), -2..=0x55));
        let ped = env.ask_ped("test-res-hookenv-ped", 0x222, 0.0, 0.0, 0.0, 1.0);
        assert!(ped > 0);
        assert!(!env.delete_ped(Entity::default()));
        env.peds_resource_stopped("test-res-hookenv-ped");
        env.vehicle_jobs_resource_stopped("test-res-hookenv-car");
        env.map_unload("test-res-hookenv-map");
        let mut actual = String::new();
        assert!(!env.vehicle_sign(Entity::default(), "AB", &mut actual));
        assert!(actual.is_empty());
        assert!(env.networked().is_empty());
        assert!(env.pool(2).is_empty());
    }
    #[test]
    fn idle_cam_provider_tracks_the_owning_resource_on_the_shared_slowmo_state() {
        let env = HookEnv::new(
            "a:1".to_string(),
            "n".to_string(),
            "C:\\vimp\\".to_string(),
            false,
            "0".to_string(),
            true,
            String::new(),
        );
        *app().slowmo.lock().unwrap() = vimp_client::slowmo::State::new();
        assert!(!env.is_idle_cam_enabled());
        env.set_idle_cam_enabled("res-a", true);
        assert!(env.is_idle_cam_enabled());
        assert_eq!(app().slowmo.lock().unwrap().idle_cam_owner, "res-a");
        env.idle_cam_resource_stopped("res-b");
        assert!(env.is_idle_cam_enabled());
        env.set_idle_cam_enabled("res-b", true);
        assert_eq!(app().slowmo.lock().unwrap().idle_cam_owner, "res-b");
        env.idle_cam_resource_stopped("res-b");
        assert!(!env.is_idle_cam_enabled());
        assert_eq!(app().slowmo.lock().unwrap().idle_cam_owner, "");
        *app().slowmo.lock().unwrap() = vimp_client::slowmo::State::new();
    }

    #[test]
    fn body_provider_reports_unsupported_without_the_game_and_forwards_resource_stop() {
        crate::body::reset_for_tests();
        let env = HookEnv::new(
            "a:1".to_string(),
            "n".to_string(),
            "C:\\vimp\\".to_string(),
            false,
            "0".to_string(),
            true,
            String::new(),
        );
        let ped = Entity { a: 1, b: 2 };
        let mut out = Vec::new();
        assert!(!env.body_shape(ped, &mut out));
        assert!(out.is_empty());
        let offsets = [BodyControl { id: 7, value: 0.5 }];
        assert_eq!(
            env.set_body_shape(ped, &offsets, "res-a"),
            Some("unsupported".to_string())
        );
        assert_eq!(
            env.body_controls(ped, &mut out),
            Some("unsupported".to_string())
        );
        assert!(out.is_empty());
        assert_eq!(
            env.set_body_scale(ped, 1.05, "res-a"),
            Some("unsupported".to_string())
        );
        assert_eq!(env.reset_body(ped), Some("unsupported".to_string()));
        env.body_resource_stopped("res-a");
        crate::body::reset_for_tests();
    }

    #[test]
    fn bone_provider_reports_unsupported_without_the_game() {
        crate::playerbones::reset_for_tests();
        let env = HookEnv::new(
            "a:1".to_string(),
            "n".to_string(),
            "C:\\vimp\\".to_string(),
            false,
            "0".to_string(),
            true,
            String::new(),
        );
        let mut scan = vimp_client::scripts::env::BoneScan {
            tag_count: 2,
            tags: vec![10, 11],
            ..Default::default()
        };
        assert_eq!(env.scan_bones("res-a", &mut scan), 0);
        assert_eq!(scan.count, 0);
        assert_eq!(scan.tags, vec![10, 11]);
        assert!(scan.bones.is_empty());
        let batch = vimp_client::scripts::env::BoneBatch {
            count: 0,
            rows: Vec::new(),
        };
        let mut frames = 5;
        assert!(!env.preview_bones("res-a", 1, &batch, &mut frames));
        assert_eq!(frames, 5);
        env.clear_bones("res-a");
        crate::playerbones::reset_for_tests();
    }

    #[test]
    fn weapon_provider_reports_unsupported_without_the_game() {
        crate::weaponsync::reset_for_tests();
        let env = HookEnv::new(
            "a:1".to_string(),
            "n".to_string(),
            "C:\\vimp\\".to_string(),
            false,
            "0".to_string(),
            true,
            String::new(),
        );
        let other = Entity { a: 1, b: 2 };
        assert_eq!(env.give_weapon(other, 0x2A, 30), -2);
        assert_eq!(env.remove_weapon(other, 0x2A), -2);
        assert_eq!(env.give_weapon(Entity::default(), 0, 0), -2);
        assert_eq!(env.remove_weapon(Entity::default(), 0), -2);
        crate::weaponsync::reset_for_tests();
    }

    #[test]
    fn tuning_provider_reports_unsupported_without_the_game() {
        crate::vehicleshop::reset_for_tests();
        let env = HookEnv::new(
            "a:1".to_string(),
            "n".to_string(),
            "C:\\vimp\\".to_string(),
            false,
            "0".to_string(),
            true,
            String::new(),
        );
        let vehicle = Entity { a: 1, b: 2 };
        let mut out = TuningSnapshot::default();
        assert_eq!(
            env.get_tuning(vehicle, &mut out),
            Some("unverified game build".to_string())
        );
        let saved = TuningEquipment {
            model: 0x1234,
            kit: 1,
            preset: 2,
            installed: vec![3],
        };
        assert_eq!(
            env.restore_tuning(vehicle, &saved),
            Some("unverified game build".to_string())
        );
        let mut item = 77;
        assert_eq!(
            env.get_tuning_slot(vehicle, 3, &mut item),
            Some("unverified game build".to_string())
        );
        assert_eq!(item, 77);
        assert_eq!(
            env.set_tuning_part(vehicle, 3, 9),
            Some("unverified game build".to_string())
        );
        assert_eq!(env.tuning_part_slot(0), 0);
        assert_eq!(env.tuning_part_slot(0x1234), 0);
        crate::vehicleshop::reset_for_tests();
    }

    #[test]
    fn deformation_provider_reports_unsupported_without_the_game() {
        let _serial = crate::deformation::lock_tests();
        crate::deformation::reset_for_tests();
        let env = HookEnv::new(
            "a:1".to_string(),
            "n".to_string(),
            "C:\\vimp\\".to_string(),
            false,
            "0".to_string(),
            true,
            String::new(),
        );
        let vehicle = Entity { a: 1, b: 2 };
        let mut out = vec![9u8];
        assert_eq!(
            env.get_deformation(vehicle, &mut out),
            Some("unverified game build".to_string())
        );
        assert!(out.is_empty());
        assert_eq!(
            env.set_deformation(vehicle, &[1, 2, 3]),
            Some("unverified game build".to_string())
        );
        crate::deformation::reset_for_tests();
    }
}
