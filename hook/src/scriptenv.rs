use std::sync::atomic::Ordering;

use vimp_client::scripts::env::{Entity, ScriptEnv, Shared as SharedEntity};
use vimp_client::voice;

use crate::api::PLAYER_PED_ID;
use crate::natives::NATIVE_RET_CELLS;
use crate::session::app;

const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;

pub struct HookEnv {
    server_address: String,
    name: String,
    data_dir: String,
    js: bool,
    cs: String,
}

impl HookEnv {
    pub fn new(server_address: String, name: String, data_dir: String, js: bool, cs: String) -> Self {
        HookEnv {
            server_address,
            name,
            data_dir,
            js,
            cs,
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

fn decode_entity(ret: &[u64; NATIVE_RET_CELLS]) -> Entity {
    Entity { a: ret[0], b: ret[1] }
}

fn decode_vec3(ret: &[u64; NATIVE_RET_CELLS]) -> [f32; 3] {
    [
        f32::from_bits(ret[0] as u32),
        f32::from_bits((ret[0] >> 32) as u32),
        f32::from_bits(ret[1] as u32),
    ]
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

    fn log(&self, line: &str) {
        crate::logf!("{line}");
    }

    fn log_file(&self, line: &str) {
        crate::logf!("{line}");
    }

    fn my_server_id(&self) -> i32 {
        app().my_id.load(Ordering::Relaxed)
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

    fn shared(&self) -> Vec<SharedEntity> {
        let mut inv = match app().invoker.lock() {
            Ok(g) => g,
            Err(_) => return Vec::new(),
        };
        if !inv.native_exists(PLAYER_PED_ID) {
            return Vec::new();
        }
        let ped = decode_entity(&inv.invoke(PLAYER_PED_ID, &[]));
        if !ped.valid() {
            return Vec::new();
        }
        let args = [ped.a, ped.b, 0];
        if !inv.native_exists(GET_ENTITY_COORDS) {
            return Vec::new();
        }
        let coords = inv.invoke(GET_ENTITY_COORDS, &args);
        if inv.last_fault() != 0 {
            return Vec::new();
        }
        let mut pos = decode_vec3(&coords);
        if !pos.iter().all(|v| v.is_finite()) {
            pos = [0.0; 3];
        }
        vec![SharedEntity { entity: ped, kind: 1, pos }]
    }

    fn keys_taken(&self) -> bool {
        app().input_taken.load(Ordering::Relaxed)
    }

    fn client_convar(&self, _name: &str) -> String {
        String::new()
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
        );
        assert!(env.javascript());
        assert!(env.csharp());
        assert!(env.cs_allowed());
        assert_eq!(env.js_dir(), "C:\\vimp\\v8\\");
        assert_eq!(env.cs_dir(), "C:\\vimp\\cs\\");
        assert_eq!(env.dotnet_dir(), "C:\\vimp\\dotnet\\");
        let off = HookEnv::new(
            "play.example.com:7788".to_string(),
            "tester".to_string(),
            "C:\\vimp\\".to_string(),
            false,
            "0".to_string(),
        );
        assert!(!off.javascript());
        assert!(!off.csharp());
        assert!(!off.cs_allowed());
        assert_eq!(off.js_dir(), "C:\\vimp\\v8\\");
        let other = HookEnv::new(
            "a:1".to_string(),
            "n".to_string(),
            "C:\\vimp\\".to_string(),
            false,
            "b:1".to_string(),
        );
        assert!(!other.csharp());
        let any = HookEnv::new(
            "a:1".to_string(),
            "n".to_string(),
            "C:\\vimp\\".to_string(),
            false,
            "1".to_string(),
        );
        assert!(any.csharp());
        assert!(any.cs_allowed());
    }
}
