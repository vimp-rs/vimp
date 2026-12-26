use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Entity {
    pub a: u64,
    pub b: u64,
}

impl Entity {
    pub fn valid(&self) -> bool {
        self.a != 0 || self.b != 0
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Remote {
    pub id: i32,
    pub name: String,
    pub ped: Entity,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Npc {
    pub net: u16,
    pub ped: Entity,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shared {
    pub entity: Entity,
    pub kind: u8,
    pub pos: [f32; 3],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attach {
    pub what: Entity,
    pub to: Entity,
    pub bone: i32,
    pub off: [f32; 3],
    pub rot: [f32; 3],
    pub bits: u8,
    pub order: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadedModel {
    pub key: u64,
    pub name_hash: u32,
    pub count: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorldMarkerSpec {
    pub kind: u32,
    pub colour: u32,
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub scale: [f32; 3],
    pub opacity: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Networked {
    pub entity: Entity,
    pub net: i32,
    pub owner: i32,
    pub vehicle: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BodyControl {
    pub id: u32,
    pub value: f32,
}

pub const MAX_BONES: usize = 4096;
pub const MAX_BONE_SLOTS: usize = 2048;
pub const MAX_BONE_EDITS: usize = 64;
pub const MAX_BONE_TAGS: usize = 128;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bone {
    pub slot: i32,
    pub parent: i32,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
}

#[derive(Clone, Debug, Default)]
pub struct BoneScan {
    pub count: i32,
    pub slots: i32,
    pub tag_count: i32,
    pub tags: Vec<u32>,
    pub indices: Vec<i32>,
    pub bones: Vec<Bone>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BoneEdit {
    pub bone: i32,
    pub delta: [f32; 3],
    pub scale: [f32; 3],
    pub rotation: [f32; 4],
}

#[derive(Clone, Debug, Default)]
pub struct BoneBatch {
    pub count: i32,
    pub rows: Vec<BoneEdit>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TuningSlot {
    pub hash: u32,
    pub item: u32,
    pub options: Vec<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TuningEquipment {
    pub model: u64,
    pub kit: u32,
    pub preset: u32,
    pub installed: Vec<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TuningSnapshot {
    pub equipment: TuningEquipment,
    pub pending: bool,
    pub linked_only: Vec<u32>,
    pub links_known: bool,
    pub slots: Vec<TuningSlot>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShotResult {
    pub id: u32,
    pub data: Vec<u8>,
    pub error: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NuiCall {
    pub resource: String,
    pub name: String,
    pub body: Vec<u8>,
    pub id: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NuiError {
    pub resource: String,
    pub text: String,
    pub line: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapEdit {
    pub action: i32,
    pub id: String,
    pub parent: String,
    pub text: String,
    pub icon: u64,
    pub handle: i32,
    pub visible: bool,
    pub marked: bool,
    pub icon_color: Option<u32>,
    pub highlight_color: Option<u32>,
}

pub trait ScriptEnv: Send + Sync {
    fn now_ms(&self) -> u64 {
        0
    }
    fn data_dir(&self) -> String {
        ".".to_string()
    }
    fn server_address(&self) -> String {
        String::new()
    }
    fn send_blob(&self, _kind: u8, _body: &[u8]) {}
    fn pending(&self) -> usize {
        0
    }
    fn log(&self, _line: &str) {}
    fn log_file(&self, _line: &str) {}
    fn my_server_id(&self) -> i32 {
        -1
    }
    fn my_name(&self) -> String {
        String::new()
    }
    fn server_endpoint(&self) -> String {
        String::new()
    }
    fn game_build(&self) -> u32 {
        0
    }
    fn quit(&self) {}
    fn remotes(&self) -> Vec<Remote> {
        Vec::new()
    }
    fn shared_npcs(&self) -> Vec<Npc> {
        Vec::new()
    }
    fn npc_outfit(
        &self,
        _net: u16,
        _hash: u32,
        _variant: u32,
        _category: u32,
        _rows: &mut Vec<[u32; 3]>,
    ) -> Option<String> {
        Some("not available".to_string())
    }
    fn shared(&self) -> Vec<Shared> {
        Vec::new()
    }
    fn keys_taken(&self) -> bool {
        false
    }
    fn ask_vehicle(&self, _resource: &str, _model: u64, _x: f32, _y: f32, _z: f32, _heading: f32) -> i32 {
        0
    }
    fn vehicle_result(&self, _resource: &str, _ticket: i32, _out: &mut Entity, _consume: bool) -> i32 {
        -1
    }
    fn get_deformation(&self, _vehicle: Entity, _out: &mut Vec<u8>) -> Option<String> {
        Some("not available".to_string())
    }
    fn set_deformation(&self, _vehicle: Entity, _data: &[u8]) -> Option<String> {
        Some("not available".to_string())
    }
    fn set_idle_cam_enabled(&self, _resource: &str, _enabled: bool) {}
    fn is_idle_cam_enabled(&self) -> bool {
        false
    }
    fn idle_cam_resource_stopped(&self, _resource: &str) {}
    fn get_tuning(&self, _vehicle: Entity, _out: &mut TuningSnapshot) -> Option<String> {
        Some("not available".to_string())
    }
    fn restore_tuning(&self, _vehicle: Entity, _saved: &TuningEquipment) -> Option<String> {
        Some("not available".to_string())
    }
    fn get_tuning_slot(&self, _vehicle: Entity, _slot: u32, _item: &mut u32) -> Option<String> {
        Some("not available".to_string())
    }
    fn set_tuning_part(&self, _vehicle: Entity, _slot: u32, _item: u32) -> Option<String> {
        Some("not available".to_string())
    }
    fn tuning_part_slot(&self, _item: u32) -> u32 {
        0
    }
    fn vehicle_jobs_resource_stopped(&self, _resource: &str) {}
    fn vehicle_plate(&self, _vehicle: Entity, _text: &str, _actual: &mut String, _pending: &mut bool) -> bool {
        false
    }
    fn vehicle_sign(&self, _vehicle: Entity, _text: &str, _actual: &mut String) -> bool {
        false
    }
    fn ask_ped(&self, _resource: &str, _model: u64, _x: f32, _y: f32, _z: f32, _heading: f32) -> i32 {
        0
    }
    fn peds_resource_stopped(&self, _resource: &str) {}
    fn delete_ped(&self, _ped: Entity) -> bool {
        false
    }
    fn play_ped_anim(&self, _ped: Entity, _dict: u32, _clip: u32, _duration_ms: i32) -> Option<String> {
        Some("not available".to_string())
    }
    fn ped_takes_orders(&self, _ped: Entity) -> bool {
        true
    }
    fn ask_object(&self, _model: u64, _x: f32, _y: f32, _z: f32, _dynamic: bool, _shared: bool) -> i32 {
        0
    }
    fn object_result(&self, _ticket: i32, _out: &mut Entity) -> i32 {
        -1
    }
    fn attached(&self, _attach: &Attach) {}
    fn map_load(&self, _resource: &str, _path: &str, _text: &[u8], _why: &mut String) -> bool {
        false
    }
    fn map_unload(&self, _resource: &str) {}
    fn model_name_hash(&self, _entity: Entity) -> u32 {
        0
    }
    fn loaded_vehicle_models(&self) -> Vec<LoadedModel> {
        Vec::new()
    }
    fn give_weapon(&self, _ped: Entity, _item: u32, _ammo: u32) -> i32 {
        -2
    }
    fn remove_weapon(&self, _ped: Entity, _item: u32) -> i32 {
        -2
    }
    fn marker_supported(&self) -> bool {
        false
    }
    fn create_marker(&self, _marker: &WorldMarkerSpec) -> i32 {
        -1
    }
    fn remove_marker(&self, _id: i32) -> bool {
        false
    }
    fn ask_player_model(&self, _model: u64) -> i32 {
        0
    }
    fn player_model_state(&self) -> i32 {
        0
    }
    fn set_outfit(&self, _items: &[u32], _variants: &[u32]) -> i32 {
        -1
    }
    fn set_outfit_piece(&self, _hash: u32, _variant: u32, _remove: bool) -> Option<String> {
        Some("not available".to_string())
    }
    fn replace_outfit_item(&self, _hash: u32, _variant: u32) -> Option<String> {
        Some("not available".to_string())
    }
    fn rebuild_outfit(&self) -> Option<String> {
        Some("not available".to_string())
    }
    fn read_outfit(&self, _components: bool, _rows: &mut Vec<[u32; 3]>) -> Option<String> {
        Some("unavailable".to_string())
    }
    fn my_outfit(&self) -> Vec<[u32; 3]> {
        Vec::new()
    }
    fn capture_outfit_refs(&self, _token: &mut String) -> Option<String> {
        Some("not available".to_string())
    }
    fn wear_outfit_refs(&self, _token: &str) -> Option<String> {
        Some("not available".to_string())
    }
    fn outfit_refs_state(&self) -> i32 {
        0
    }
    fn set_body_shape(&self, _ped: Entity, _offsets: &[BodyControl], _resource: &str) -> Option<String> {
        Some("unsupported".to_string())
    }
    fn body_shape(&self, _ped: Entity, _offsets: &mut Vec<BodyControl>) -> bool {
        false
    }
    fn body_controls(&self, _ped: Entity, _own: &mut Vec<BodyControl>) -> Option<String> {
        Some("unsupported".to_string())
    }
    fn set_body_scale(&self, _ped: Entity, _scale: f32, _resource: &str) -> Option<String> {
        Some("unsupported".to_string())
    }
    fn reset_body(&self, _ped: Entity) -> Option<String> {
        Some("unsupported".to_string())
    }
    fn scan_bones(&self, _resource: &str, _scan: &mut BoneScan) -> u32 {
        0
    }
    fn preview_bones(&self, _resource: &str, _token: u32, _batch: &BoneBatch, _frames: &mut u32) -> bool {
        false
    }
    fn clear_bones(&self, _resource: &str) {}
    fn body_resource_stopped(&self, _resource: &str) {}
    fn networked(&self) -> Vec<Networked> {
        Vec::new()
    }
    fn pool(&self, _kind: i32) -> Vec<Entity> {
        Vec::new()
    }
    fn ask_control(&self, _net: i32) {}
    fn nui_host(&self) -> String {
        String::new()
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
    fn devtools_off(&self) -> bool {
        false
    }
    fn client_convar(&self, _name: &str) -> String {
        String::new()
    }
    fn server_time(&self) -> Option<i64> {
        None
    }
    fn pause_menu(&self) -> bool {
        false
    }
    fn press_phone(&self) -> bool {
        false
    }
    fn press_key(&self, _vk: i32) -> bool {
        false
    }
    fn phone_pose(&self, _state: i32) -> Option<String> {
        Some("not supported by this client".to_string())
    }
    fn block_pause(&self) {}
    fn open_frontend(&self, _settings: bool) {}
    fn measure_resource_text(&self, _text: &str, _size: f32) -> Option<f32> {
        None
    }
    fn script_enabled(&self) -> bool {
        true
    }
    fn javascript(&self) -> bool {
        false
    }
    fn js_dir(&self) -> String {
        String::new()
    }
    fn csharp(&self) -> bool {
        false
    }
    fn cs_allowed(&self) -> bool {
        false
    }
    fn cs_dir(&self) -> String {
        String::new()
    }
    fn dotnet_dir(&self) -> String {
        String::new()
    }
    fn native_call(&self, _id: u64, _args: &[u64]) -> Option<Vec<u64>> {
        None
    }
    fn voice_talking(&self, _id: i32) -> bool {
        false
    }
    fn game_focused(&self) -> bool {
        false
    }
    fn pad_buttons(&self) -> Option<u16> {
        None
    }
    fn key_held(&self, _vk: i32) -> bool {
        false
    }
    fn env_var(&self, _name: &str) -> Option<String> {
        None
    }
    fn nui_message(&self, _resource: &str, _json: &str) {}
    fn nui_focus(&self, _resource: &str, _focus: bool, _cursor: bool) {}
    fn nui_keep_input(&self, _resource: &str, _keep: bool) {}
    fn nui_focused(&self) -> bool {
        false
    }
    fn nui_keeping_input(&self) -> bool {
        false
    }
    fn nui_cursor_pos(&self) -> (i32, i32) {
        (0, 0)
    }
    fn nui_set_cursor(&self, _x: f32, _y: f32) -> bool {
        false
    }
    fn nui_reply(&self, _id: u32, _text: &str) {}
    fn nui_has_page(&self, _resource: &str) -> bool {
        false
    }
    fn nui_page(&self, _resource: &str, _page: &str, _files: &BTreeMap<String, Vec<u8>>) {}
    fn nui_drop(&self, _resource: &str) {}
    fn nui_reset(&self, _keep: &str) {}
    fn nui_keyboard_taken(&self) -> bool {
        false
    }
    fn nui_helper_focused(&self) -> bool {
        false
    }
    fn nui_take_calls(&self) -> Vec<NuiCall> {
        Vec::new()
    }
    fn nui_take_errors(&self) -> Vec<NuiError> {
        Vec::new()
    }
    fn nui_flush(&self) {}
    fn screenshot_request(&self, _width: u32, _quality: f32, _error: String) -> u32 {
        0
    }
    fn screenshot_cancel(&self, _id: u32) {}
    fn take_shots(&self) -> Vec<ShotResult> {
        Vec::new()
    }
    fn presence_publish(&self, _activity: Option<&[String; 11]>) -> bool {
        true
    }
    fn key_motion(&self, _vk: i32) -> (bool, i64) {
        (false, 0)
    }
    fn clear_key_motion(&self) {}
    fn block_game_input(&self, _mask: u32) {}
    fn cursor_taken(&self) -> bool {
        false
    }
    fn resource_commands(&self) -> Vec<String> {
        Vec::new()
    }
    fn run_resource_command(&self, _line: &str) -> bool {
        false
    }
    fn profiler_command(&self, _words: &[String]) -> Vec<String> {
        Vec::new()
    }
    fn map_edit(&self, _resource: &str, _request: &MapEdit) -> Option<String> {
        Some("map_unavailable".to_string())
    }
    fn map_forget(&self, _resource: &str, _handle: i32) {}
    fn map_release(&self, _resource: &str) {}
    fn blip_tooltip(&self, _handle: i32, _text: &str, _icon: &str) -> Option<String> {
        Some("unsupported".to_string())
    }
    fn blip_forget(&self, _handle: i32) {}
    fn blip_legend(&self, _handle: i32, _visible: bool) -> Option<String> {
        Some("unsupported".to_string())
    }
    fn blip_scale(&self, _handle: i32, _factor: f32) -> Option<String> {
        Some("unsupported".to_string())
    }
    fn blip_custom_name(&self, _handle: i32, _text: Option<&[u8]>) -> Option<String> {
        Some("unsupported".to_string())
    }
    fn action_label_text(&self, _handle: i32, _text: Option<&[u8]>) -> Option<String> {
        Some("unsupported".to_string())
    }
    fn insert_list_menu_item(&self, _text: Option<&[u8]>, _b1: bool, _b2: bool, _b3: bool, _index: i32) -> Option<String> {
        Some("unsupported".to_string())
    }
    fn get_action_input(&self, _handle: i32) -> Option<(u16, u16)> {
        None
    }
    fn set_action_input(&self, _resource: &str, _handle: i32, _id1: u16, _id2: u16) -> Option<String> {
        Some("unsupported".to_string())
    }
    fn set_actions_by_name_hidden(&self, _resource: &str, _name_hash: u32, _hidden: bool) -> i32 {
        -1
    }
    fn interactions_resource_stopped(&self, _resource: &str) {}
    fn voice_state(&self) -> Option<crate::voice::State> {
        None
    }
    fn runtime_host(
        &self,
        _bridges: crate::scripts::runtimes::Bridges,
    ) -> Option<Box<dyn crate::scripts::runtimes::RuntimeHost>> {
        None
    }
}

pub struct NullEnv;

impl ScriptEnv for NullEnv {}
