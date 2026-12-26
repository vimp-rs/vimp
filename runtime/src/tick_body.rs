use std::collections::BTreeMap;

use crate::diag_report::{DiagRemote, DiagState};
use crate::f4_scoreboard::{F4Remote, F4State};
use crate::jump_mirror::JumpTest;
use crate::loadscreen_close::UiCloseState;
use crate::own_pose::OwnPose;
use crate::pads_probe::PadsProbe;
use crate::pass_tick::PassState;
use crate::remote_state::MirrorStats;
use crate::server_apply::ServerSyncState;
use crate::serverkeys;
use crate::spawn_order::CopyRemote;
use crate::stale_remotes::SweepRemote;
use crate::tick_diag::Cfg as DiagCfg;
use crate::tick_head::HeadOutcome;
use crate::vehicle_grants::GrantState;
use crate::wire::{QuantDecoder, RelRecv, RelSend};
use crate::{
    tick_checks, tick_diag, tick_entities, tick_head, tick_lane, tick_net, tick_pose, tick_remotes,
    tick_sync_chain, tick_ui,
};

pub trait Host:
    tick_head::Host
    + tick_net::Host
    + tick_pose::Host
    + tick_lane::Host
    + tick_remotes::Host
    + tick_sync_chain::Host
    + tick_checks::Host
    + tick_diag::Host
    + tick_entities::Host
    + tick_ui::Host
{
}

pub struct BodyState {
    pub pose: OwnPose,
    pub sync: ServerSyncState,
    pub rel_send: RelSend,
    pub rel_recv: RelRecv,
    pub quant: QuantDecoder,
    pub sweep: BTreeMap<u16, SweepRemote>,
    pub copies: BTreeMap<u16, CopyRemote>,
    pub grants: GrantState,
    pub f4: F4State,
    pub f4_remotes: BTreeMap<u16, F4Remote>,
    pub pads: PadsProbe,
    pub diag: DiagState,
    pub diag_remotes: BTreeMap<u16, DiagRemote>,
    pub mirror: MirrorStats,
    pub mirror_line: String,
    pub jump: JumpTest,
    pub close: UiCloseState,
}

impl Default for BodyState {
    fn default() -> Self {
        BodyState {
            pose: OwnPose::default(),
            sync: ServerSyncState::default(),
            rel_send: RelSend::default(),
            rel_recv: RelRecv::default(),
            quant: QuantDecoder::default(),
            sweep: BTreeMap::new(),
            copies: BTreeMap::new(),
            grants: GrantState::default(),
            f4: F4State::default(),
            f4_remotes: BTreeMap::new(),
            pads: PadsProbe::default(),
            diag: DiagState::default(),
            diag_remotes: BTreeMap::new(),
            mirror: MirrorStats::default(),
            mirror_line: String::new(),
            jump: JumpTest::default(),
            close: UiCloseState::default(),
        }
    }
}

impl BodyState {
    pub fn new() -> Self {
        Self::default()
    }
}

pub struct BodyCfg<'a> {
    pub hello_name: &'a str,
    pub hello_password: &'a str,
    pub version: &'a str,
    pub keys: &'a serverkeys::Choice,
    pub discord_pass: &'a str,
    pub diag: DiagCfg,
    pub sync_scoreboard: bool,
    pub scoreboard_key: i32,
    pub pause_hide_hud: bool,
}

pub fn tick_body<H: Host>(
    host: &mut H,
    state: &mut PassState,
    body: &mut BodyState,
    cfg: &BodyCfg,
    me: Option<u64>,
    now: u64,
) -> HeadOutcome {
    if tick_head::tick_head(host, state, now) == HeadOutcome::Lobby {
        return HeadOutcome::Lobby;
    }
    tick_net::tick_net(
        host,
        now,
        cfg.hello_name,
        cfg.hello_password,
        cfg.version,
        cfg.keys,
        cfg.discord_pass,
    );
    tick_pose::tick_pose(host, state, &mut body.pose, &mut body.sync, me, now);
    tick_lane::tick_lane(
        host,
        &mut body.rel_send,
        &mut body.rel_recv,
        &mut body.quant,
        &mut body.sweep,
        now,
    );
    tick_remotes::tick_remotes(host, state, &mut body.copies, &mut body.grants, me, now);
    let raw_me = me.unwrap_or(0);
    tick_sync_chain::tick_sync_chain(host, state, raw_me, now);
    tick_checks::tick_checks(
        host,
        &mut body.f4,
        cfg.sync_scoreboard,
        cfg.scoreboard_key,
        &body.f4_remotes,
        &mut body.pads,
        raw_me,
        now,
    );
    tick_diag::tick_diag(
        host,
        &mut body.diag,
        &body.diag_remotes,
        &mut body.mirror,
        &mut body.mirror_line,
        &body.jump,
        &cfg.diag,
        me,
        now,
    );
    tick_entities::tick_entities(host, state, raw_me, now);
    tick_ui::tick_ui(
        host,
        state,
        &mut body.close,
        cfg.pause_hide_hud,
        raw_me,
        me.is_some(),
        now,
    );
    HeadOutcome::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::netlost;
    use crate::resource_draw::Command;
    use crate::wire::{Item, Pose};
    use crate::{
        diag_report, draw_commands, f4_scoreboard, hello_resend, integrity_send, jump_mirror,
        loadscreen_close, own_pose, pads_probe, reliable_tick, server_apply, server_rejoin,
        server_sync, spawn_order, stale_remotes, vehicle_grants,
    };

    struct Mock {
        events: Vec<String>,
        lobby_on: bool,
        lost: netlost::Watch,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                events: Vec::new(),
                lobby_on: false,
                lost: netlost::Watch::default(),
            }
        }

        fn note(&mut self, line: &str) {
            self.events.push(line.to_string());
        }
    }

    impl tick_head::Host for Mock {
        fn ui_prepare_frame(&mut self, _now: u64) {
            self.note("head:prepare");
        }
        fn scripts_begin_draw_frame(&mut self) {}
        fn player_ped(&mut self) -> u64 {
            55
        }
        fn world_ready(&mut self, _me: u64, _me_valid: bool) -> bool {
            true
        }
        fn lobby_step(&mut self, _world_up: bool, _now: u64) -> bool {
            self.lobby_on
        }
        fn pausekeep_menu_up(&mut self) -> bool {
            false
        }
        fn console_step(&mut self, _now: u64) {}
        fn lobby_draw(&mut self, _menu_up: bool) {
            self.note("head:lobby_draw");
        }
        fn settings_frame(&mut self, _now: u64) {
            self.note("head:settings");
        }
        fn console_frame(&mut self, _now: u64) {
            self.note("head:console");
        }
        fn pausekeep_step(&mut self, _me: u64, _now: u64) {}
        fn receive_all(&mut self, _now: u64) {}
        fn clock_have(&mut self) -> bool {
            false
        }
        fn clock_offset(&mut self) -> i64 {
            0
        }
        fn shown_clock_step(&mut self, _offset: i64, _now: u64) {}
        fn chat_queue_step(&mut self) {}
        fn freeroam_step(&mut self, _me: u64, _now: u64) {}
        fn game_hud_step(&mut self) {}
        fn phone_step(&mut self, _me: u64, _now: u64) {}
        fn nui_cursor_taken(&mut self) -> bool {
            false
        }
        fn scripts_mouse_blocked(&mut self) -> bool {
            false
        }
        fn mouseblock_step(&mut self, _under_page: bool, _by_scripts: bool, _now: u64) {}
        fn syscursor_step(&mut self, _now: u64) {}
        fn player_model_keep(&mut self, _me: u64, _now: u64) {}
        fn population_step(&mut self, _me: u64, _now: u64) {}
        fn clearworld_step(&mut self, _me: u64, _now: u64) {}
        fn mapreveal_step(&mut self, _me: u64, _now: u64) {}
        fn frontend_step(&mut self) {}
        fn npcsync_step(&mut self, _me: u64, _now: u64) {}
        fn carry_step(&mut self, _me: u64, _now: u64) {}
        fn gearsync_step(&mut self, _me: u64, _held: u64, _now: u64) {}
        fn held_item(&mut self) -> u64 {
            0
        }
        fn lookat_step(&mut self, _me: u64, _now: u64) {}
        fn grimesync_step(&mut self, _me: u64, _now: u64) {}
        fn typingsync_step(&mut self, _now: u64) {}
        fn ridesync_step(&mut self, _me: u64, _now: u64) {}
        fn emotesync_step(&mut self, _me: u64, _now: u64) {}
        fn indoorsync_step(&mut self, _me: u64, _now: u64) {}
        fn towsync_step(&mut self, _me: u64, _now: u64) {}
        fn fuelsync_step(&mut self, _now: u64) {}
        fn slowmo_step(&mut self, _me: u64, _now: u64) {}
        fn input_frame(&mut self, _me: u64, _now: u64) {}
        fn actionprobe_step(&mut self, _me: u64, _now: u64) {}
        fn gamescripts_step(&mut self, _me: u64, _now: u64) {}
        fn set_car_me(&mut self, _me: u64) {}
        fn scripts_tick(&mut self) {}
        fn playerbones_tick(&mut self) {}
        fn pedbody_step(&mut self, _now: u64) {}
        fn native_prompts_tick(&mut self) {}
        fn nui_ingame(&mut self) -> bool {
            true
        }
        fn game_in_front(&mut self) -> bool {
            true
        }
        fn nui_keyboard_taken(&mut self) -> bool {
            false
        }
        fn nui_focused(&mut self) -> bool {
            false
        }
        fn nui_keeping_input(&mut self) -> bool {
            false
        }
        fn nui_helper_focused(&mut self) -> bool {
            false
        }
        fn voice_frame(&mut self, _me: u64, _now: u64, _focused: bool) {}
        fn lips_frame(&mut self, _now: u64) {}
        fn personal_step(&mut self, _me: u64, _now: u64) {
            self.note("head:personal");
        }
    }

    impl server_rejoin::Host for Mock {
        fn log(&mut self, _line: String) {}
        fn my_id(&mut self) -> i32 {
            self.note("net:rejoin_my_id");
            5
        }
        fn last_from_server(&mut self) -> u64 {
            self.note("net:last_from_server");
            0
        }
        fn remotes(&mut self) -> Vec<(u16, u64)> {
            Vec::new()
        }
        fn delete_ped(&mut self, _ped: u64) {}
        fn erase_remote(&mut self, _net: u16) {}
        fn set_my_id(&mut self, _id: i32) {}
        fn set_srv_global_blips(&mut self, _on: bool) {}
        fn clear_global_blips(&mut self) {}
        fn set_last_from_server(&mut self, _at: u64) {}
        fn clear_lateness(&mut self) {}
        fn new_session(&mut self) {}
        fn reset_rel_send(&mut self) {}
        fn reset_rel_recv(&mut self) {}
        fn set_net_caps(&mut self, _caps: u8) {}
        fn set_session_token(&mut self, _token: u32) {}
        fn reset_quant_dec(&mut self) {}
        fn reset_vsync(&mut self) {}
        fn reset_platesync(&mut self) {}
        fn reset_signtext(&mut self) {}
        fn reset_objsync(&mut self) {}
        fn reset_movedsync(&mut self) {}
        fn reset_propsync(&mut self) {}
        fn reset_pedactivity(&mut self) {}
        fn reset_trafficsync(&mut self) {}
        fn reset_crimesync(&mut self) {}
        fn reset_polishsync(&mut self) {}
        fn reset_tuningsync(&mut self) {}
        fn reset_deformationsync(&mut self) {}
        fn clear_controls_version(&mut self) {}
    }

    impl hello_resend::Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.note("hello:my_id");
            5
        }
        fn refused_empty(&mut self) -> bool {
            true
        }
        fn lost_dropped(&mut self) -> bool {
            false
        }
        fn last_hello(&mut self) -> u64 {
            0
        }
        fn session(&mut self) -> u64 {
            0
        }
        fn set_session(&mut self, _session: u64) {}
        fn new_session(&mut self) -> u64 {
            1
        }
        fn send_msg(&mut self, _msg: Vec<u8>) {}
        fn set_last_hello(&mut self, _at: u64) {}
    }

    impl tick_net::Host for Mock {
        fn lost(&mut self) -> &mut netlost::Watch {
            &mut self.lost
        }
        fn last_heard(&mut self) -> u64 {
            0
        }
        fn ever_joined(&mut self) -> bool {
            false
        }
        fn conn_lost_after_ms(&mut self) -> u64 {
            3000
        }
        fn conn_lost_seconds(&mut self) -> u64 {
            15
        }
        fn net_disconnect(&mut self, _now: u64) {
            self.note("net:disconnect");
        }
    }

    impl server_sync::Host for Mock {
        fn server_convar(&mut self, _name: &str) -> String {
            String::new()
        }
        fn log(&mut self, _line: String) {}
    }

    impl server_apply::Host for Mock {
        fn voice_follow_resources(&mut self) {
            self.note("pose:apply");
        }
        fn empty_world(&mut self) {}
    }

    impl own_pose::Host for Mock {
        fn entity_coords(&mut self, _entity: u64) -> [f32; 3] {
            [1.0, 2.0, 3.0]
        }
        fn entity_heading(&mut self, _entity: u64) -> f32 {
            0.0
        }
        fn state_flags(&mut self, _me: u64) -> u8 {
            0
        }
        fn duck_watch(&mut self, _me: u64, _flags: u8, _now: u64) -> u8 {
            0
        }
        fn input_gait(&mut self, _flags: u8, _speed: f32, _now: u64) -> u8 {
            0
        }
        fn our_motion(&mut self, _me: u64, _flags: u8, _vz: f32, _now: u64) -> (u8, bool) {
            (0, false)
        }
        fn my_id(&mut self) -> i32 {
            5
        }
        fn shared_now(&mut self, now: u64) -> u32 {
            now as u32
        }
        fn push_item(&mut self, _item: Item) {}
        fn log(&mut self, _line: String) {}
        fn unsettle_jump(&mut self, _now: u64) {}
        fn send_msg(&mut self, _msg: Vec<u8>) {}
        fn model_of(&mut self, _me: u64) -> u64 {
            0
        }
        fn my_model_stale(&mut self) -> bool {
            false
        }
        fn clear_my_model_stale(&mut self) {}
        fn send_real_model(&mut self) -> bool {
            false
        }
        fn cfg_model(&mut self) -> u64 {
            0
        }
        fn sent_model(&mut self) -> u64 {
            0
        }
        fn set_sent_model(&mut self, _model: u64) {}
        fn next_node_version(&mut self) -> u16 {
            1
        }
        fn push_mirror_event(&mut self, _now: u32, _event: u8) {}
        fn send_stage2(&mut self, _me: u64, _now: u64) {}
        fn record_pose(&mut self, _now: u64, _pose: &Pose, _my_model: u64) {}
        fn feed_mirror(&mut self, _now: u64, _pose: &Pose, _my_model: u64) {}
    }

    impl tick_pose::Host for Mock {
        fn probe(&mut self, _me: u64, _now: u64) {
            self.note("pose:guards");
        }
        fn ped_guard_init(&mut self, _me: u64) {}
        fn melee_ours(&mut self, _me: u64, _now: u64) {}
        fn melee_guard(&mut self, _me: u64, _now: u64) {}
        fn melee_watch(&mut self, _me: u64, _now: u64) {}
        fn car_controls_ours(&mut self, _me: u64, _now: u64) {}
    }

    impl reliable_tick::Host for Mock {
        fn send_msg(&mut self, _msg: Vec<u8>) {}
    }

    impl stale_remotes::Host for Mock {
        fn log(&mut self, _line: String) {}
        fn suspend_phone(&mut self, _id: u16, _now: u64) {}
        fn delete_ped(&mut self, _id: u16) {}
        fn bump_player_occurrence(&mut self) -> u32 {
            1
        }
        fn csync_forget(&mut self, _id: u16) {}
    }

    impl tick_lane::Host for Mock {
        fn max_dgram_bytes(&mut self) -> i32 {
            self.note("lane:max");
            1200
        }
        fn my_id(&mut self) -> i32 {
            5
        }
        fn net_caps(&mut self) -> u8 {
            0
        }
    }

    impl spawn_order::Host for Mock {
        fn spawn_orphans(&mut self) {
            self.note("remotes:orphans");
        }
        fn entity_coords(&mut self, _me: u64) -> [f32; 3] {
            [10.0, 20.0, 3.0]
        }
        fn reset_order_budget(&mut self) {}
        fn delay_step(&mut self, _id: u16, _now: u64) {}
        fn now_ms(&mut self) -> u64 {
            4242
        }
        fn drive(&mut self, _id: u16, _now: u64, _mine: [f32; 3]) {}
        fn car_copies_max(&mut self) -> i32 {
            10
        }
        fn try_spawn(&mut self, _id: u16, _now: u64) -> bool {
            false
        }
    }

    impl vehicle_grants::Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.note("remotes:grants");
            5
        }
        fn entity_exists(&mut self, _entity: u64) -> bool {
            false
        }
        fn set_invincible(&mut self, _entity: u64, _invincible: bool) {}
        fn set_collision(&mut self, _entity: u64) {}
        fn trafficsync_on_owner(&mut self, _net: u16, _owner: u16) -> bool {
            false
        }
        fn log(&mut self, _line: String) {}
    }

    impl tick_remotes::Host for Mock {}

    impl tick_sync_chain::Host for Mock {
        fn blips_step(&mut self, _now: u64) {
            self.note("sync:blips");
        }
        fn newcars_step(&mut self, _now: u64) {
            self.note("sync:newcars");
        }
        fn tuningsync_step(&mut self, _now: u64) {
            self.note("sync:tuningsync");
        }
        fn deformationsync_step(&mut self, _now: u64) {
            self.note("sync:deformationsync");
        }
        fn vsync_step(&mut self, _me: u64, _now: u64) {
            self.note("sync:vsync");
        }
        fn platesync_step(&mut self, _now: u64) {
            self.note("sync:platesync");
        }
        fn boom_step(&mut self, _me: u64, _now: u64) {
            self.note("sync:boom");
        }
        fn wsync_step(&mut self, _now: u64) {
            self.note("sync:wsync");
        }
        fn objsync_step(&mut self, _me: u64, _now: u64) {
            self.note("sync:objsync");
        }
        fn movedsync_step(&mut self, _me: u64, _now: u64) {
            self.note("sync:moved");
        }
        fn propsync_step(&mut self, _me: u64, _now: u64) {
            self.note("sync:props");
        }
        fn pedactivity_step(&mut self, _me: u64, _now: u64) {
            self.note("sync:pedactivity");
        }
        fn speechlog_step(&mut self, _me: u64, _now: u64) {
            self.note("sync:speechlog");
        }
        fn trafficsync_step(&mut self, _me: u64, _now: u64) {
            self.note("sync:trafficsync");
        }
        fn crimesync_step(&mut self, _me: u64, _now: u64) {
            self.note("sync:crimesync");
        }
        fn polishsync_step(&mut self, _me: u64, _now: u64) {
            self.note("sync:polishsync");
        }
    }

    impl f4_scoreboard::Host for Mock {
        fn key_down(&mut self, _key: i32) -> bool {
            false
        }
        fn my_id(&mut self) -> i32 {
            5
        }
        fn rel_srtt(&mut self) -> f64 {
            0.0
        }
        fn mine_vehicles(&mut self) -> usize {
            0
        }
        fn npc_mine(&mut self) -> usize {
            0
        }
        fn traffic_mine(&mut self) -> usize {
            0
        }
        fn obj_remote(&mut self) -> usize {
            0
        }
        fn crime_states(&mut self) -> usize {
            0
        }
        fn log(&mut self, _line: String) {}
    }

    impl integrity_send::Host for Mock {
        fn integrity_take(&mut self) -> Option<(Vec<u8>, usize)> {
            self.note("checks:take");
            None
        }
        fn send_blob(&mut self, _kind: u8, _report: Vec<u8>) {}
        fn log(&mut self, _line: String) {}
    }

    impl pads_probe::Host for Mock {
        fn get_slot_ready(&mut self) -> bool {
            self.note("checks:pads");
            false
        }
        fn calls(&mut self) -> u32 {
            0
        }
        fn log(&mut self, _line: String) {}
    }

    impl tick_checks::Host for Mock {
        fn osync_step(&mut self, _me: u64, _now: u64) {
            self.note("checks:osync");
        }
        fn csync_step(&mut self, _me: u64, _now: u64) {
            self.note("checks:csync");
        }
        fn drops_step(&mut self, _me: u64, _now: u64) {
            self.note("checks:drops");
        }
        fn logsend_step(&mut self, _now: u64) {
            self.note("checks:logsend");
        }
    }

    impl diag_report::Host for Mock {
        fn entity_coords(&mut self, _entity: u64) -> [f32; 3] {
            [0.0; 3]
        }
        fn final_rendered_cam_coord(&mut self) -> [f32; 3] {
            [0.0; 3]
        }
        fn is_entity_visible(&mut self, _entity: u64) -> bool {
            false
        }
        fn is_entity_on_screen(&mut self, _entity: u64) -> bool {
            false
        }
        fn entity_alpha(&mut self, _entity: u64) -> i32 {
            255
        }
        fn does_entity_exist(&mut self, _entity: u64) -> bool {
            false
        }
        fn is_entity_dead(&mut self, _entity: u64) -> bool {
            false
        }
        fn world_to_screen(&mut self, _pos: [f32; 3]) -> Option<(f32, f32)> {
            None
        }
        fn tag_height(&mut self) -> f32 {
            1.0
        }
        fn log(&mut self, _line: String) {}
    }

    impl jump_mirror::Host for Mock {
        fn set_entity_velocity(&mut self, _ped: u64, _vel: [f32; 3]) {}
        fn clear_ped_tasks(&mut self, _ped: u64) {}
        fn task_climb(&mut self, _ped: u64) {}
        fn task_jump_2(&mut self, _ped: u64, _to: [f32; 3]) {}
        fn clear_ped_tasks_immediately(&mut self, _ped: u64) {}
        fn task_jump_4(&mut self, _ped: u64) {}
        fn task_jump(&mut self, _ped: u64, _force: bool) {}
        fn entity_heading(&mut self, _entity: u64) -> f32 {
            0.0
        }
        fn entity_coords(&mut self, _entity: u64) -> [f32; 3] {
            [0.0; 3]
        }
        fn state_flags(&mut self, _ped: u64) -> u8 {
            0
        }
        fn log(&mut self, _line: String) {}
    }

    impl tick_diag::Host for Mock {
        fn autotest_step(&mut self, _me: u64, _now: u64) {
            self.note("diag:autotest");
        }
        fn top_cam_step(&mut self, _me: u64, _now: u64) {
            self.note("diag:top_cam");
        }
        fn observe_step(&mut self, _me: u64, _now: u64) {
            self.note("diag:observe");
        }
        fn ped_in_any_vehicle(&mut self, _me: u64) -> bool {
            self.note("diag:vehicle");
            false
        }
        fn calibrate(&mut self, _me: u64, _now: u64) {
            self.note("diag:calibrate");
        }
        fn trace_sync_snapshot(&mut self, _me: u64, _now: u64) {
            self.note("diag:trace");
        }
        fn draw_debug(&mut self, _me: u64, _now: u64) {
            self.note("diag:draw");
        }
    }

    impl tick_entities::Host for Mock {
        fn ents_step(&mut self, _me: u64, _now: u64) {
            self.note("entities:ents");
        }
        fn passenger_step(&mut self, _me: u64, _now: u64) {
            self.note("entities:passenger");
        }
        fn paxtest_step(&mut self, _me: u64, _now: u64) {
            self.note("entities:paxtest");
        }
        fn jack_guard(&mut self, _me: u64, _now: u64) -> bool {
            self.note("entities:jack");
            false
        }
        fn seat_step(&mut self, _me: u64, _now: u64) {
            self.note("entities:seat");
        }
        fn push_step(&mut self, _me: u64, _now: u64) {
            self.note("entities:push");
        }
        fn mark_step(&mut self, _me: u64) {
            self.note("entities:mark");
        }
        fn chatcmds_step(&mut self, _me: u64, _now: u64) {
            self.note("entities:chatcmds");
        }
        fn diag_frame(&mut self, _me: u64, _now: u64) {
            self.note("entities:diag_frame");
        }
    }

    impl loadscreen_close::Host for Mock {
        fn menu_up(&mut self) -> bool {
            self.note("ui:menu_up");
            false
        }
        fn set_pause_hud(&mut self, on: bool) {
            self.events.push(format!("ui:set_pause {}", on));
        }
        fn loadscreen_up(&mut self) -> bool {
            false
        }
        fn join_screen_done(&mut self) -> bool {
            false
        }
        fn refused_not_empty(&mut self) -> bool {
            false
        }
        fn lost_dropped(&mut self) -> bool {
            false
        }
        fn nui_usable(&mut self) -> bool {
            true
        }
        fn loadscreen_manual(&mut self) -> bool {
            false
        }
        fn loadscreen_close(&mut self, _why: &'static str) {}
        fn set_loadscreen(&mut self, _on: bool) {}
        fn block_game_input(&mut self) {}
    }

    impl draw_commands::Host for Mock {
        fn draw_commands(&mut self) -> Vec<Command> {
            self.note("ui:commands");
            Vec::new()
        }
        fn unit(&mut self, v: f32) -> f32 {
            v
        }
        fn plain_measure(&mut self, _text: &str, _size: f32) -> f32 {
            0.0
        }
        fn rect(&mut self, _x: f32, _y: f32, _w: f32, _h: f32, _colour: u32, _alpha: f32) {}
        fn plain(&mut self, _text: &str, _x: f32, _y: f32, _size: f32, _colour: u32, _alpha: f32) {}
    }

    impl tick_ui::Host for Mock {
        fn pause_hud(&mut self) -> bool {
            self.note("ui:pause_hud");
            false
        }
        fn ui_draw(&mut self, me: u64, me_valid: bool, now: u64) {
            self.events.push(format!("ui:draw {} {} {}", me, me_valid, now));
        }
        fn settings_frame(&mut self, now: u64) {
            self.events.push(format!("ui:settings {}", now));
        }
        fn console_frame(&mut self, now: u64) {
            self.events.push(format!("ui:console {}", now));
        }
    }

    impl Host for Mock {}

    fn cfg<'a>(keys: &'a serverkeys::Choice) -> BodyCfg<'a> {
        BodyCfg {
            hello_name: "tester",
            hello_password: "",
            version: "1.0",
            keys,
            discord_pass: "",
            diag: DiagCfg::default(),
            sync_scoreboard: false,
            scoreboard_key: 0,
            pause_hide_hud: false,
        }
    }

    #[test]
    fn lobby_outcome_stops_before_network_and_world_slices() {
        let mut host = Mock::new();
        host.lobby_on = true;
        let mut state = PassState::default();
        let mut body = BodyState::new();
        let keys = serverkeys::Choice::default();
        let cfg = cfg(&keys);
        let out = tick_body(&mut host, &mut state, &mut body, &cfg, Some(55), 1000);
        assert_eq!(out, HeadOutcome::Lobby);
        assert_eq!(state.step, "lobby");
        assert_eq!(
            host.events,
            vec![
                "head:prepare".to_string(),
                "head:lobby_draw".to_string(),
                "head:settings".to_string(),
                "head:console".to_string(),
            ]
        );
    }

    #[test]
    fn continue_runs_every_body_slice_in_cpp_order() {
        let mut host = Mock::new();
        let mut state = PassState::default();
        let mut body = BodyState::new();
        let keys = serverkeys::Choice::default();
        let cfg = cfg(&keys);
        let out = tick_body(&mut host, &mut state, &mut body, &cfg, Some(55), 1000);
        assert_eq!(out, HeadOutcome::Continue);
        assert_eq!(state.step, "none: our pass had ended");
        let expected = vec![
            "head:prepare".to_string(),
            "head:personal".to_string(),
            "net:last_from_server".to_string(),
            "net:rejoin_my_id".to_string(),
            "hello:my_id".to_string(),
            "pose:apply".to_string(),
            "pose:guards".to_string(),
            "lane:max".to_string(),
            "remotes:orphans".to_string(),
            "remotes:grants".to_string(),
            "sync:blips".to_string(),
            "sync:newcars".to_string(),
            "sync:tuningsync".to_string(),
            "sync:deformationsync".to_string(),
            "sync:vsync".to_string(),
            "sync:platesync".to_string(),
            "sync:boom".to_string(),
            "sync:wsync".to_string(),
            "sync:objsync".to_string(),
            "sync:moved".to_string(),
            "sync:props".to_string(),
            "sync:pedactivity".to_string(),
            "sync:speechlog".to_string(),
            "sync:trafficsync".to_string(),
            "sync:crimesync".to_string(),
            "sync:polishsync".to_string(),
            "checks:osync".to_string(),
            "checks:csync".to_string(),
            "checks:drops".to_string(),
            "checks:logsend".to_string(),
            "checks:take".to_string(),
            "checks:pads".to_string(),
            "diag:vehicle".to_string(),
            "diag:calibrate".to_string(),
            "diag:trace".to_string(),
            "diag:draw".to_string(),
            "entities:ents".to_string(),
            "entities:passenger".to_string(),
            "entities:paxtest".to_string(),
            "entities:jack".to_string(),
            "entities:seat".to_string(),
            "entities:push".to_string(),
            "entities:mark".to_string(),
            "entities:chatcmds".to_string(),
            "entities:diag_frame".to_string(),
            "ui:set_pause false".to_string(),
            "ui:draw 55 true 1000".to_string(),
            "ui:pause_hud".to_string(),
            "ui:commands".to_string(),
            "ui:settings 1000".to_string(),
            "ui:console 1000".to_string(),
        ];
        assert_eq!(host.events, expected);
    }

    #[test]
    fn invalid_me_skips_guard_and_gated_diag_steps_but_keeps_entities_and_ui() {
        let mut host = Mock::new();
        let mut state = PassState::default();
        let mut body = BodyState::new();
        let keys = serverkeys::Choice::default();
        let mut cfg = cfg(&keys);
        cfg.diag = DiagCfg {
            mirror: false,
            observe: false,
            autotest: true,
            top_cam: 3,
        };
        let out = tick_body(&mut host, &mut state, &mut body, &cfg, None, 1000);
        assert_eq!(out, HeadOutcome::Continue);
        assert_eq!(state.step, "none: our pass had ended");
        assert!(!host.events.iter().any(|e| e == "pose:guards"));
        assert!(!host.events.iter().any(|e| e.starts_with("diag:")));
        assert!(host.events.contains(&"sync:blips".to_string()));
        assert!(host.events.contains(&"sync:polishsync".to_string()));
        assert!(host.events.contains(&"entities:ents".to_string()));
        assert!(host.events.contains(&"ui:draw 0 false 1000".to_string()));
        assert!(host.events.contains(&"ui:settings 1000".to_string()));
        assert!(host.events.contains(&"ui:console 1000".to_string()));
        assert!(host.events.contains(&"net:rejoin_my_id".to_string()));
    }
}
