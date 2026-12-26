use std::collections::BTreeMap;

use crate::activity_choice;
use crate::handheld::{self, Action, Copy};
use crate::wire::ENTITY_PLAYER;

pub const NODE_ACTIVITY: u8 = 14;
pub const ACT_NONE: u8 = 0;
pub const ACT_SCENARIO: u8 = 1;
pub const ACT_PHONE: u8 = 2;
pub const ACT_CONVERSE: u8 = 3;
pub const K_IS_USING_ANY_SCENARIO: u64 = 0x7F07_AEBC_A854_B5CF;
pub const K_TASK_START_SCENARIO_HASH: u64 = 0xEDD6_EAB0_ADB4_ABC9;
pub const K_SCENARIO_TYPE_PED_IS_USING: u64 = 0xAA78_625D_D2FA_8E44;
pub const K_IS_USING_SCENARIO_HASH: u64 = 0xA837_DD93_CB29_53EE;
pub const K_NO_SCENARIO_TYPE: u32 = 0x6C85_55B7;
pub const K_HANDHELD_BUILD: u32 = 1_794_606_036;
pub const K_FREE_ROAM_PHONE: u64 = 0x27FF_07A6_69B1_98F4;
pub const K_READ_PHONE: u64 = 0xA056_7FFC_02A3_0D36;
pub const K_CREATE_PHONE: u64 = 0x2EFD_EBB5_CEDC_5AA1;
pub const K_SET_PHONE: u64 = 0xC0E4_642E_6547_8112;
pub const K_DESTROY_PHONE: u64 = 0x90BB_F180_2913_0F9D;
pub const K_PHONE_MODEL: u64 = 0xC9C4_698B_3094_82AE;
pub const K_RELEASE_MODEL: u64 = 0xD742_B065_B526_9106;
pub const K_MIRROR_ID: u16 = 0xFFFF;
pub const K_MODEL_RETRY_MS: u64 = 10_000;

pub type Ped = u64;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rec {
    pub kind: u8,
    pub scenario: u32,
    pub target: u16,
    pub flags: u8,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScenarioAsk {
    pub ped: Ped,
    pub hash: u32,
    pub seq: u32,
}

#[derive(Debug, Clone)]
pub struct Remote {
    pub kind: u8,
    pub owner: u16,
    pub left: bool,
    pub ped: Ped,
    pub veh_net: u16,
    pub phone_copy: Copy,
}

impl Default for Remote {
    fn default() -> Self {
        Remote {
            kind: ENTITY_PLAYER,
            owner: 0,
            left: false,
            ped: 0,
            veh_net: 0,
            phone_copy: Copy::default(),
        }
    }
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn log(&mut self, line: &str);
    fn push_node(&mut self, net: u16, node: u8, data: Vec<u8>);
    fn game_version(&mut self) -> u32;
    fn tick_count(&mut self) -> u64;
    fn player_ped_id(&mut self) -> Ped;
    fn ped_valid(&mut self, ped: Ped) -> bool;
    fn ped_orders_ok(&mut self, ped: Ped) -> bool;
    fn entity_dead(&mut self, ped: Ped) -> bool;
    fn ped_in_any_vehicle(&mut self, ped: Ped) -> bool;
    fn is_using_any_scenario(&mut self, ped: Ped) -> Option<bool>;
    fn using_scenario_hash(&mut self, ped: Ped, hash: u32) -> Option<bool>;
    fn scenario_type_ped_is_using(&mut self, ped: Ped) -> Option<u32>;
    fn start_scenario_hash(&mut self, ped: Ped, hash: u32) -> bool;
    fn release_model(&mut self, model: u64) -> bool;
    fn has_model(&mut self, model: u64) -> Option<bool>;
    fn request_model(&mut self, model: u64) -> bool;
    fn read_phone(&mut self, ped: Ped) -> Option<i32>;
    fn read_phone_model(&mut self, ped: Ped) -> Option<u64>;
    fn create_phone(&mut self, ped: Ped, state: i32) -> bool;
    fn set_phone(&mut self, ped: Ped, state: i32) -> bool;
    fn destroy_phone(&mut self, ped: Ped) -> bool;
    fn last_scenario_ask(&mut self) -> ScenarioAsk;
}

pub fn encode(r: &Rec) -> Vec<u8> {
    let mut d = vec![0u8; 8];
    d[0] = r.kind;
    d[1..5].copy_from_slice(&r.scenario.to_le_bytes());
    d[5..7].copy_from_slice(&r.target.to_le_bytes());
    d[7] = r.flags;
    d
}

pub fn decode(d: &[u8]) -> Option<Rec> {
    if d.len() < 8 {
        return None;
    }
    let r = Rec {
        kind: d[0],
        scenario: u32::from_le_bytes(d[1..5].try_into().unwrap()),
        target: u16::from_le_bytes(d[5..7].try_into().unwrap()),
        flags: d[7],
    };
    if r.kind != ACT_PHONE
        || (d.len() == 8
            && r.scenario == 0
            && r.target == 0
            && handheld::from_flag(r.flags) != handheld::AWAY)
    {
        Some(r)
    } else {
        None
    }
}

fn write_phone<H: Host>(host: &mut H, ped: Ped, action: Action, state: i32) -> bool {
    match action {
        Action::Make => host.create_phone(ped, state),
        Action::Change => host.set_phone(ped, state),
        Action::Drop => host.destroy_phone(ped),
        Action::None => true,
    }
}

pub trait LocalPhone {
    fn game_version(&mut self) -> u32;
    fn tick_count(&mut self) -> u64;
    fn player_ped(&mut self) -> Ped;
    fn ped_valid(&mut self, ped: Ped) -> bool;
    fn read_phone(&mut self, ped: Ped) -> Option<i32>;
    fn has_model(&mut self, model: u64) -> Option<bool>;
    fn request_model(&mut self, model: u64) -> bool;
    fn release_model(&mut self, model: u64) -> bool;
    fn create_phone(&mut self, ped: Ped, state: i32) -> bool;
    fn set_phone(&mut self, ped: Ped, state: i32) -> bool;
    fn destroy_phone(&mut self, ped: Ped) -> bool;
}

fn write_local_phone<H: LocalPhone + ?Sized>(host: &mut H, ped: Ped, action: Action, state: i32) -> bool {
    match action {
        Action::Make => host.create_phone(ped, state),
        Action::Change => host.set_phone(ped, state),
        Action::Drop => host.destroy_phone(ped),
        Action::None => true,
    }
}

pub fn local_phone<H: LocalPhone + ?Sized>(
    host: &mut H,
    model_requested: &mut u64,
    state: i32,
) -> Option<&'static str> {
    if host.game_version() != K_HANDHELD_BUILD {
        return Some("not this game build");
    }
    if state != handheld::AWAY && handheld::known(state) == handheld::AWAY {
        return Some("not a phone state");
    }
    let me = host.player_ped();
    if !host.ped_valid(me) {
        return Some("no ped");
    }
    let Some(actual) = host.read_phone(me) else {
        return Some("the phone's state cannot be read");
    };
    if state == handheld::AWAY {
        if actual != handheld::AWAY && !write_local_phone(host, me, Action::Drop, handheld::AWAY) {
            return Some("the game refused");
        }
        if *model_requested != 0 {
            let _ = host.release_model(K_FREE_ROAM_PHONE);
            *model_requested = 0;
        }
        return None;
    }
    if actual == state {
        return None;
    }
    if actual == handheld::AWAY {
        let Some(loaded) = host.has_model(K_FREE_ROAM_PHONE) else {
            return Some("the model cannot be checked");
        };
        if !loaded {
            if *model_requested == 0 && !host.request_model(K_FREE_ROAM_PHONE) {
                return Some("the model cannot be asked for");
            }
            if *model_requested == 0 {
                *model_requested = host.tick_count();
            }
            return Some("loading");
        }
        return if write_local_phone(host, me, Action::Make, state) {
            None
        } else {
            Some("the game refused")
        };
    }
    if write_local_phone(host, me, Action::Change, state) {
        None
    } else {
        Some("the game refused")
    }
}

struct ActivityPhone<'a, H: Host> {
    host: &'a mut H,
    release_failed: bool,
}

impl<H: Host> LocalPhone for ActivityPhone<'_, H> {
    fn game_version(&mut self) -> u32 {
        self.host.game_version()
    }
    fn tick_count(&mut self) -> u64 {
        self.host.tick_count()
    }
    fn player_ped(&mut self) -> Ped {
        self.host.player_ped_id()
    }
    fn ped_valid(&mut self, ped: Ped) -> bool {
        self.host.ped_valid(ped)
    }
    fn read_phone(&mut self, ped: Ped) -> Option<i32> {
        self.host.read_phone(ped)
    }
    fn has_model(&mut self, model: u64) -> Option<bool> {
        self.host.has_model(model)
    }
    fn request_model(&mut self, model: u64) -> bool {
        self.host.request_model(model)
    }
    fn release_model(&mut self, model: u64) -> bool {
        let ok = self.host.release_model(model);
        if !ok {
            self.release_failed = true;
        }
        ok
    }
    fn create_phone(&mut self, ped: Ped, state: i32) -> bool {
        self.host.create_phone(ped, state)
    }
    fn set_phone(&mut self, ped: Ped, state: i32) -> bool {
        self.host.set_phone(ped, state)
    }
    fn destroy_phone(&mut self, ped: Ped) -> bool {
        self.host.destroy_phone(ped)
    }
}

#[derive(Debug, Clone, Default)]
pub struct PedActivity {
    pub handheld_enabled: bool,
    pub broken: bool,
    pub phone_read_fault: bool,
    pub phone_write_fault: bool,
    pub sent: BTreeMap<u16, Rec>,
    pub want: BTreeMap<u16, Rec>,
    pub applied: BTreeMap<u16, Rec>,
    pub step_at: u64,
    pub sum_at: u64,
    pub model_requested: u64,
    pub retry_model_after: u64,
    pub session_start_ask_seq: u32,
    pub tx_count: u32,
    pub rx_count: u32,
    pub apply_count: u32,
    pub err_count: u32,
}

impl PedActivity {
    pub fn new() -> Self {
        PedActivity::default()
    }

    pub fn with_handheld(enabled: bool) -> Self {
        PedActivity {
            handheld_enabled: enabled,
            ..PedActivity::default()
        }
    }

    pub fn release_model<H: Host>(&mut self, host: &mut H) {
        if self.model_requested == 0 {
            return;
        }
        if !host.release_model(K_FREE_ROAM_PHONE) {
            self.err_count += 1;
        }
        self.model_requested = 0;
    }

    pub fn reset<H: Host>(&mut self, host: &mut H) {
        self.release_model(host);
        self.retry_model_after = 0;
        self.session_start_ask_seq = host.last_scenario_ask().seq;
        self.phone_read_fault = false;
        self.phone_write_fault = false;
        self.sent.clear();
        self.want.clear();
        self.applied.clear();
    }

    pub fn forget(&mut self, net: u16) {
        self.sent.remove(&net);
        self.want.remove(&net);
        self.applied.remove(&net);
    }

    pub fn on_node(&mut self, net: u16, d: &[u8]) {
        let Some(r) = decode(d) else {
            return;
        };
        self.want.insert(net, r);
        self.rx_count += 1;
    }

    pub fn is_using_scenario<H: Host>(host: &mut H, ped: Ped) -> Option<bool> {
        host.is_using_any_scenario(ped)
    }

    pub fn using_scenario_hash<H: Host>(host: &mut H, me: Ped, hash: u32) -> bool {
        host.using_scenario_hash(me, hash).unwrap_or(false)
    }

    pub fn game_scenario<H: Host>(host: &mut H, me: Ped) -> u32 {
        let Some(h) = host.scenario_type_ped_is_using(me) else {
            return 0;
        };
        if h == 0 || h == K_NO_SCENARIO_TYPE {
            return 0;
        }
        if Self::using_scenario_hash(host, me, h) {
            h
        } else {
            0
        }
    }

    pub fn start_scenario<H: Host>(host: &mut H, ped: Ped, hash: u32) -> bool {
        if hash != 0 && !host.start_scenario_hash(ped, hash) {
            return false;
        }
        true
    }

    pub fn scenario_for(&self, net: u16) -> u32 {
        if self.broken {
            return 0;
        }
        match self.want.get(&net) {
            Some(r) if r.kind == ACT_SCENARIO => r.scenario,
            _ => 0,
        }
    }

    pub fn start<H: Host>(&mut self, host: &mut H, copy: Ped, hash: u32) -> bool {
        if Self::start_scenario(host, copy, hash) {
            self.apply_count += 1;
            true
        } else {
            self.broken = true;
            self.err_count += 1;
            host.log("activity: off: TASK_START_SCENARIO_IN_PLACE_HASH failed (guarded)");
            false
        }
    }

    pub fn local_phone<H: Host>(&mut self, host: &mut H, state: i32) -> Option<&'static str> {
        let (out, release_failed) = {
            let mut adapter = ActivityPhone {
                host,
                release_failed: false,
            };
            let out = local_phone(&mut adapter, &mut self.model_requested, state);
            (out, adapter.release_failed)
        };
        if release_failed {
            self.err_count += 1;
        }
        out
    }

    fn phone_fault<H: Host>(&mut self, host: &mut H, step: &str) {
        self.err_count += 1;
        self.phone_write_fault = true;
        host.log(&format!(
            "activity: remote phone {} failed; updates stopped for this session",
            step
        ));
    }

    fn phone_eligible<H: Host>(&self, host: &mut H, rm: &Remote) -> bool {
        self.handheld_enabled
            && rm.kind == ENTITY_PLAYER
            && host.game_version() == K_HANDHELD_BUILD
            && rm.ped != host.player_ped_id()
    }

    fn read_copy_phone<H: Host>(
        &mut self,
        host: &mut H,
        rm: &Remote,
        actual: &mut i32,
    ) -> Option<bool> {
        let Some(state) = host.read_phone(rm.ped) else {
            self.phone_fault(host, "state/model read");
            return None;
        };
        *actual = state;
        let mut model = 0u64;
        if rm.phone_copy.ours {
            let Some(m) = host.read_phone_model(rm.ped) else {
                self.phone_fault(host, "state/model read");
                return None;
            };
            model = m;
        }
        Some(model == K_FREE_ROAM_PHONE)
    }

    pub fn release_phone<H: Host>(&mut self, host: &mut H, rm: &mut Remote, now: u64) {
        rm.phone_copy.desire(handheld::AWAY);
        if !rm.phone_copy.ours
            || (now != 0 && now < rm.phone_copy.next)
            || !self.phone_eligible(host, rm)
            || !host.ped_orders_ok(rm.ped)
        {
            return;
        }
        let mut actual = handheld::AWAY;
        let Some(same_model) = self.read_copy_phone(host, rm, &mut actual) else {
            rm.phone_copy = Copy::default();
            return;
        };
        if now != 0 && actual == handheld::AWAY && !rm.phone_copy.confirmed && !same_model {
            if rm.phone_copy.cleanup_since == 0 {
                rm.phone_copy.cleanup_since = now;
            }
            if now.wrapping_sub(rm.phone_copy.cleanup_since) < K_MODEL_RETRY_MS {
                rm.phone_copy.next = now + 500;
                return;
            }
        }
        if rm.phone_copy.decide(now, actual, same_model) == Action::Drop
            && !write_phone(host, rm.ped, Action::Drop, handheld::AWAY)
        {
            self.phone_fault(host, "cleanup");
        }
        rm.phone_copy = Copy::default();
    }

    pub fn suspend_phone<H: Host>(
        &mut self,
        host: &mut H,
        id: u16,
        rm: &mut Remote,
        now: u64,
    ) {
        if !self.handheld_enabled || rm.kind != ENTITY_PLAYER {
            return;
        }
        if matches!(self.want.get(&id), Some(r) if r.kind == ACT_PHONE) {
            self.want.remove(&id);
        }
        self.release_phone(host, rm, now);
    }

    pub fn phone_remote<H: Host>(&mut self, host: &mut H, id: u16, rm: &mut Remote, now: u64) {
        if !self.handheld_enabled
            || rm.kind != ENTITY_PLAYER
            || id == K_MIRROR_ID
            || i32::from(id) == host.my_id()
        {
            return;
        }
        let want = match self.want.get(&id) {
            Some(r) if r.kind == ACT_PHONE => handheld::from_flag(r.flags),
            _ => handheld::AWAY,
        };
        if want == handheld::AWAY
            && !rm.phone_copy.ours
            && rm.phone_copy.desired == handheld::AWAY
        {
            return;
        }
        if !self.phone_eligible(host, rm) {
            return;
        }
        if rm.owner != id
            || rm.left
            || rm.veh_net != 0
            || host.ped_in_any_vehicle(rm.ped)
            || host.entity_dead(rm.ped)
            || self.phone_write_fault
        {
            self.suspend_phone(host, id, rm, now);
            return;
        }
        if want == handheld::AWAY {
            self.release_phone(host, rm, now);
            return;
        }
        rm.phone_copy.desire(want);
        if !rm.phone_copy.due(now) {
            return;
        }
        let mut actual = handheld::AWAY;
        let Some(same_model) = self.read_copy_phone(host, rm, &mut actual) else {
            return;
        };
        if actual == handheld::AWAY
            && !rm.phone_copy.confirmed
            && !handheld::closing(rm.phone_copy.desired)
            && rm.phone_copy.attempts < 4
        {
            let Some(loaded) = host.has_model(K_FREE_ROAM_PHONE) else {
                self.phone_write_fault = true;
                self.err_count += 1;
                return;
            };
            if !loaded {
                if self.model_requested == 0 && now >= self.retry_model_after {
                    if !host.request_model(K_FREE_ROAM_PHONE) {
                        self.phone_write_fault = true;
                        self.err_count += 1;
                        return;
                    }
                    self.model_requested = now;
                }
                rm.phone_copy.next = now + 500;
                return;
            }
        }
        let action = rm.phone_copy.decide(now, actual, same_model);
        if action == Action::None {
            return;
        }
        if !write_phone(host, rm.ped, action, rm.phone_copy.desired) {
            self.phone_fault(host, "update");
            return;
        }
        rm.phone_copy.submitted(action, actual);
        if action == Action::Make {
            self.release_model(host);
        }
        self.apply_count += 1;
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        if self.model_requested != 0
            && now.wrapping_sub(self.model_requested) >= K_MODEL_RETRY_MS
        {
            self.release_model(host);
            self.retry_model_after = now + K_MODEL_RETRY_MS;
        }
        if self.broken {
            return;
        }
        let my_id = host.my_id();
        if my_id < 0 {
            return;
        }
        if now.wrapping_sub(self.sum_at) >= 60_000 {
            if self.sum_at != 0
                && (self.tx_count != 0
                    || self.rx_count != 0
                    || self.apply_count != 0
                    || self.err_count != 0)
            {
                host.log(&format!(
                    "activity: sent {}, recv {}, applied {}, err {}",
                    self.tx_count, self.rx_count, self.apply_count, self.err_count
                ));
            }
            self.sum_at = now;
        }
        if now.wrapping_sub(self.step_at) < 500 {
            return;
        }
        self.step_at = now;
        let mut using_scen = false;
        if host.ped_valid(me) {
            match host.is_using_any_scenario(me) {
                Some(v) => using_scen = v,
                None => {
                    self.broken = true;
                    self.err_count += 1;
                    host.log("activity: off: IS_PED_USING_ANY_SCENARIO failed (guarded)");
                    return;
                }
            }
        }
        let ask = host.last_scenario_ask();
        let hint = activity_choice::hint(
            ask.hash,
            ask.ped == me,
            ask.seq,
            self.session_start_ask_seq,
        );
        let scenario = if !using_scen {
            activity_choice::Scenario::default()
        } else {
            let active = Self::game_scenario(host, me);
            if active != 0 {
                activity_choice::Scenario {
                    hash: active,
                    used_hint: false,
                }
            } else if hint != 0 && Self::using_scenario_hash(host, me, hint) {
                activity_choice::Scenario {
                    hash: hint,
                    used_hint: true,
                }
            } else {
                activity_choice::Scenario::default()
            }
        };
        let mut mine = Rec::default();
        if using_scen {
            mine.kind = ACT_SCENARIO;
            mine.scenario = scenario.hash;
        } else if self.handheld_enabled
            && host.ped_valid(me)
            && !self.phone_read_fault
            && host.game_version() == K_HANDHELD_BUILD
            && !host.entity_dead(me)
            && !host.ped_in_any_vehicle(me)
        {
            match host.read_phone(me) {
                None => {
                    self.err_count += 1;
                    self.phone_read_fault = true;
                    host.log("activity: local phone state read failed; phone capture stopped for this session");
                }
                Some(state) if handheld::known(state) != handheld::AWAY => {
                    mine.kind = ACT_PHONE;
                    mine.flags = (state + 1) as u8;
                }
                Some(_) => {}
            }
        }
        let my_net = my_id as u16;
        let prev = *self.sent.entry(my_net).or_insert(Rec::default());
        if prev != mine {
            self.sent.insert(my_net, mine);
            host.push_node(my_net, NODE_ACTIVITY, encode(&mine));
            self.tx_count += 1;
            if mine.scenario != 0 {
                host.log(&format!(
                    "activity: ours: scenario 0x{:08X} ({})",
                    mine.scenario,
                    if scenario.used_hint {
                        "confirmed the resource request"
                    } else {
                        "read active type"
                    }
                ));
            } else if using_scen {
                host.log("activity: ours: active type not confirmed: sent as hash 0");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, HashSet};

    struct Mock {
        id: i32,
        my_id_calls: u32,
        logs: Vec<String>,
        nodes: Vec<(u16, u8, Vec<u8>)>,
        version: u32,
        version_calls: u32,
        tick: u64,
        tick_calls: u32,
        local_ped: Ped,
        local_ped_calls: u32,
        invalid: HashSet<Ped>,
        ped_valid_calls: Vec<Ped>,
        orders: BTreeMap<Ped, bool>,
        orders_calls: Vec<Ped>,
        dead: BTreeMap<Ped, bool>,
        dead_calls: Vec<Ped>,
        in_veh: BTreeMap<Ped, bool>,
        in_veh_calls: Vec<Ped>,
        using_any: BTreeMap<Ped, Option<bool>>,
        using_any_calls: Vec<Ped>,
        using_hash: BTreeMap<(Ped, u32), Option<bool>>,
        using_hash_calls: Vec<(Ped, u32)>,
        scenario_type: BTreeMap<Ped, Option<u32>>,
        scenario_type_calls: Vec<Ped>,
        start_ok: bool,
        start_calls: Vec<(Ped, u32)>,
        release_ok: bool,
        release_calls: Vec<u64>,
        has_model: Option<bool>,
        has_model_calls: Vec<u64>,
        request_ok: bool,
        request_calls: Vec<u64>,
        phone: BTreeMap<Ped, Option<i32>>,
        read_phone_calls: Vec<Ped>,
        phone_model: BTreeMap<Ped, Option<u64>>,
        read_model_calls: Vec<Ped>,
        create_ok: bool,
        create_calls: Vec<(Ped, i32)>,
        set_ok: bool,
        set_calls: Vec<(Ped, i32)>,
        destroy_ok: bool,
        destroy_calls: Vec<Ped>,
        ask: ScenarioAsk,
        ask_calls: u32,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                my_id_calls: 0,
                logs: Vec::new(),
                nodes: Vec::new(),
                version: K_HANDHELD_BUILD,
                version_calls: 0,
                tick: 7777,
                tick_calls: 0,
                local_ped: 1,
                local_ped_calls: 0,
                invalid: HashSet::new(),
                ped_valid_calls: Vec::new(),
                orders: BTreeMap::new(),
                orders_calls: Vec::new(),
                dead: BTreeMap::new(),
                dead_calls: Vec::new(),
                in_veh: BTreeMap::new(),
                in_veh_calls: Vec::new(),
                using_any: BTreeMap::new(),
                using_any_calls: Vec::new(),
                using_hash: BTreeMap::new(),
                using_hash_calls: Vec::new(),
                scenario_type: BTreeMap::new(),
                scenario_type_calls: Vec::new(),
                start_ok: true,
                start_calls: Vec::new(),
                release_ok: true,
                release_calls: Vec::new(),
                has_model: Some(true),
                has_model_calls: Vec::new(),
                request_ok: true,
                request_calls: Vec::new(),
                phone: BTreeMap::new(),
                read_phone_calls: Vec::new(),
                phone_model: BTreeMap::new(),
                read_model_calls: Vec::new(),
                create_ok: true,
                create_calls: Vec::new(),
                set_ok: true,
                set_calls: Vec::new(),
                destroy_ok: true,
                destroy_calls: Vec::new(),
                ask: ScenarioAsk::default(),
                ask_calls: 0,
            }
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.my_id_calls += 1;
            self.id
        }
        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
        fn push_node(&mut self, net: u16, node: u8, data: Vec<u8>) {
            self.nodes.push((net, node, data));
        }
        fn game_version(&mut self) -> u32 {
            self.version_calls += 1;
            self.version
        }
        fn tick_count(&mut self) -> u64 {
            self.tick_calls += 1;
            self.tick
        }
        fn player_ped_id(&mut self) -> Ped {
            self.local_ped_calls += 1;
            self.local_ped
        }
        fn ped_valid(&mut self, ped: Ped) -> bool {
            self.ped_valid_calls.push(ped);
            ped != 0 && !self.invalid.contains(&ped)
        }
        fn ped_orders_ok(&mut self, ped: Ped) -> bool {
            self.orders_calls.push(ped);
            self.orders.get(&ped).copied().unwrap_or(true)
        }
        fn entity_dead(&mut self, ped: Ped) -> bool {
            self.dead_calls.push(ped);
            self.dead.get(&ped).copied().unwrap_or(false)
        }
        fn ped_in_any_vehicle(&mut self, ped: Ped) -> bool {
            self.in_veh_calls.push(ped);
            self.in_veh.get(&ped).copied().unwrap_or(false)
        }
        fn is_using_any_scenario(&mut self, ped: Ped) -> Option<bool> {
            self.using_any_calls.push(ped);
            self.using_any.get(&ped).copied().unwrap_or(Some(false))
        }
        fn using_scenario_hash(&mut self, ped: Ped, hash: u32) -> Option<bool> {
            self.using_hash_calls.push((ped, hash));
            self.using_hash
                .get(&(ped, hash))
                .copied()
                .unwrap_or(Some(false))
        }
        fn scenario_type_ped_is_using(&mut self, ped: Ped) -> Option<u32> {
            self.scenario_type_calls.push(ped);
            self.scenario_type.get(&ped).copied().unwrap_or(Some(0))
        }
        fn start_scenario_hash(&mut self, ped: Ped, hash: u32) -> bool {
            self.start_calls.push((ped, hash));
            self.start_ok
        }
        fn release_model(&mut self, model: u64) -> bool {
            self.release_calls.push(model);
            self.release_ok
        }
        fn has_model(&mut self, model: u64) -> Option<bool> {
            self.has_model_calls.push(model);
            self.has_model
        }
        fn request_model(&mut self, model: u64) -> bool {
            self.request_calls.push(model);
            self.request_ok
        }
        fn read_phone(&mut self, ped: Ped) -> Option<i32> {
            self.read_phone_calls.push(ped);
            match self.phone.get(&ped) {
                Some(v) => *v,
                None => Some(handheld::AWAY),
            }
        }
        fn read_phone_model(&mut self, ped: Ped) -> Option<u64> {
            self.read_model_calls.push(ped);
            match self.phone_model.get(&ped) {
                Some(v) => *v,
                None => Some(0),
            }
        }
        fn create_phone(&mut self, ped: Ped, state: i32) -> bool {
            self.create_calls.push((ped, state));
            if self.create_ok {
                self.phone.insert(ped, Some(state));
                self.phone_model.insert(ped, Some(K_FREE_ROAM_PHONE));
            }
            self.create_ok
        }
        fn set_phone(&mut self, ped: Ped, state: i32) -> bool {
            self.set_calls.push((ped, state));
            if self.set_ok {
                self.phone.insert(ped, Some(state));
            }
            self.set_ok
        }
        fn destroy_phone(&mut self, ped: Ped) -> bool {
            self.destroy_calls.push(ped);
            if self.destroy_ok {
                self.phone.insert(ped, Some(handheld::AWAY));
                self.phone_model.insert(ped, Some(0));
            }
            self.destroy_ok
        }
        fn last_scenario_ask(&mut self) -> ScenarioAsk {
            self.ask_calls += 1;
            self.ask
        }
    }

    fn scenario_rec(hash: u32) -> Rec {
        Rec {
            kind: ACT_SCENARIO,
            scenario: hash,
            ..Rec::default()
        }
    }

    fn phone_rec(flags: u8) -> Rec {
        Rec {
            kind: ACT_PHONE,
            flags,
            ..Rec::default()
        }
    }

    #[test]
    fn encode_decode_checks_phone_reserved_and_flags() {
        let r = Rec {
            kind: ACT_SCENARIO,
            scenario: 0x1122_3344,
            target: 0x5566,
            flags: 0x77,
        };
        let d = encode(&r);
        assert_eq!(d, vec![1, 0x44, 0x33, 0x22, 0x11, 0x66, 0x55, 0x77]);
        assert_eq!(decode(&d), Some(r));
        assert_eq!(decode(&d[..7]), None);
        let mut extra = d.clone();
        extra.push(9);
        assert_eq!(decode(&extra), Some(r));

        let unknown = Rec {
            kind: 99,
            scenario: 5,
            target: 7,
            flags: 8,
        };
        assert_eq!(decode(&encode(&unknown)), Some(unknown));

        for flags in [1u8, 5, 6, 10, 14, 15] {
            let p = phone_rec(flags);
            let b = encode(&p);
            assert_eq!(decode(&b), Some(p));
            let mut long = b.clone();
            long.push(0);
            assert_eq!(decode(&long), None);
        }
        for flags in [0u8, 2, 3, 4, 7, 8, 9, 11, 12, 13, 16, 255] {
            assert_eq!(decode(&encode(&phone_rec(flags))), None, "flags {flags}");
        }
        for (scenario, target) in [(1u32, 0u16), (0, 1)] {
            let p = Rec {
                kind: ACT_PHONE,
                scenario,
                target,
                flags: 10,
            };
            assert_eq!(decode(&encode(&p)), None);
        }
    }

    #[test]
    fn on_node_filters_short_and_malformed_and_forget_clears_maps() {
        let mut s = PedActivity::new();
        s.on_node(2, &[0u8; 7]);
        assert!(s.want.is_empty());
        assert_eq!(s.rx_count, 0);

        let scen = scenario_rec(0xABC);
        s.on_node(2, &encode(&scen));
        assert_eq!(s.want.get(&2), Some(&scen));
        assert_eq!(s.rx_count, 1);
        assert_eq!(s.scenario_for(2), 0xABC);

        let phone = phone_rec(10);
        let mut malformed = encode(&phone);
        malformed[5] = 99;
        s.on_node(2, &malformed);
        assert_eq!(s.want.get(&2), Some(&scen));
        assert_eq!(s.rx_count, 1);

        s.on_node(2, &encode(&phone));
        assert_eq!(s.want.get(&2), Some(&phone));
        assert_eq!(s.rx_count, 2);
        assert_eq!(s.scenario_for(2), 0);

        let converse = Rec {
            kind: ACT_CONVERSE,
            scenario: 7,
            target: 8,
            flags: 9,
        };
        let mut long = encode(&converse);
        long.push(1);
        s.on_node(3, &long);
        assert_eq!(s.want.get(&3), Some(&converse));
        assert_eq!(s.scenario_for(3), 0);
        assert_eq!(s.rx_count, 3);

        s.on_node(3, &encode(&phone_rec(0)));
        assert_eq!(s.want.get(&3), Some(&converse));
        assert_eq!(s.rx_count, 3);

        s.broken = true;
        assert_eq!(s.scenario_for(2), 0);
        s.sent.insert(2, scen);
        s.applied.insert(2, scen);
        s.forget(2);
        assert!(!s.sent.contains_key(&2));
        assert!(!s.want.contains_key(&2));
        assert!(!s.applied.contains_key(&2));
        assert!(s.want.contains_key(&3));
        s.forget(99);
    }

    #[test]
    fn start_scenario_and_start_latch_fault_with_exact_log() {
        let mut h = Mock::new();
        assert!(PedActivity::start_scenario(&mut h, 100, 0));
        assert!(h.start_calls.is_empty());
        assert!(PedActivity::start_scenario(&mut h, 100, 0x55));
        assert_eq!(h.start_calls, vec![(100, 0x55)]);
        h.start_ok = false;
        assert!(!PedActivity::start_scenario(&mut h, 100, 0x66));
        assert_eq!(h.start_calls, vec![(100, 0x55), (100, 0x66)]);

        let mut h = Mock::new();
        let mut s = PedActivity::new();
        assert!(s.start(&mut h, 100, 0));
        assert_eq!(s.apply_count, 1);
        assert!(h.start_calls.is_empty());
        assert!(s.start(&mut h, 100, 0xABC));
        assert_eq!(s.apply_count, 2);
        assert_eq!(h.start_calls, vec![(100, 0xABC)]);
        assert!(!s.broken);
        assert_eq!(s.err_count, 0);
        assert!(h.logs.is_empty());

        h.start_ok = false;
        assert!(!s.start(&mut h, 100, 0xDEF));
        assert!(s.broken);
        assert_eq!(s.err_count, 1);
        assert_eq!(s.apply_count, 2);
        assert_eq!(
            h.logs,
            vec!["activity: off: TASK_START_SCENARIO_IN_PLACE_HASH failed (guarded)".to_string()]
        );
        assert!(s.start(&mut h, 100, 0));
        assert_eq!(s.apply_count, 3);
        assert!(s.broken);
    }

    #[test]
    fn model_release_and_reset_preserve_counters_and_latch_state() {
        let mut h = Mock::new();
        let mut s = PedActivity::new();
        s.release_model(&mut h);
        assert!(h.release_calls.is_empty());
        s.model_requested = 10;
        h.release_ok = false;
        s.release_model(&mut h);
        assert_eq!(s.model_requested, 0);
        assert_eq!(s.err_count, 1);
        s.model_requested = 20;
        h.release_ok = true;
        s.release_model(&mut h);
        assert_eq!(h.release_calls, vec![K_FREE_ROAM_PHONE, K_FREE_ROAM_PHONE]);
        assert_eq!(s.err_count, 1);
        assert_eq!(s.model_requested, 0);

        let mut h = Mock::new();
        let mut s = PedActivity {
            handheld_enabled: true,
            broken: true,
            phone_read_fault: true,
            phone_write_fault: true,
            sent: BTreeMap::from([(1, scenario_rec(1))]),
            want: BTreeMap::from([(2, phone_rec(10))]),
            applied: BTreeMap::from([(3, scenario_rec(3))]),
            step_at: 11,
            sum_at: 12,
            model_requested: 500,
            retry_model_after: 77,
            session_start_ask_seq: 3,
            tx_count: 1,
            rx_count: 2,
            apply_count: 3,
            err_count: 4,
        };
        h.ask = ScenarioAsk {
            ped: 9,
            hash: 8,
            seq: 42,
        };
        h.release_ok = false;
        s.reset(&mut h);
        assert_eq!(h.release_calls, vec![K_FREE_ROAM_PHONE]);
        assert_eq!(s.model_requested, 0);
        assert_eq!(s.err_count, 5);
        assert_eq!(s.retry_model_after, 0);
        assert_eq!(s.session_start_ask_seq, 42);
        assert!(!s.phone_read_fault);
        assert!(!s.phone_write_fault);
        assert!(s.sent.is_empty());
        assert!(s.want.is_empty());
        assert!(s.applied.is_empty());
        assert!(s.broken);
        assert!(s.handheld_enabled);
        assert_eq!((s.step_at, s.sum_at), (11, 12));
        assert_eq!((s.tx_count, s.rx_count, s.apply_count, s.err_count), (1, 2, 3, 5));
        assert_eq!(h.ask_calls, 1);

        h.release_ok = true;
        h.ask.seq = 99;
        s.reset(&mut h);
        assert_eq!(h.release_calls, vec![K_FREE_ROAM_PHONE]);
        assert_eq!(h.ask_calls, 2);
        assert_eq!(s.session_start_ask_seq, 99);
        assert_eq!(s.err_count, 5);
    }

    #[test]
    fn game_scenario_rejects_unknown_type_and_unconfirmed_hash() {
        let mut h = Mock::new();
        h.scenario_type.insert(10, Some(0));
        assert_eq!(PedActivity::game_scenario(&mut h, 10), 0);
        assert_eq!(h.scenario_type_calls, vec![10]);
        assert!(h.using_hash_calls.is_empty());

        h.scenario_type.insert(10, Some(K_NO_SCENARIO_TYPE));
        assert_eq!(PedActivity::game_scenario(&mut h, 10), 0);
        assert!(h.using_hash_calls.is_empty());

        h.scenario_type.insert(10, None);
        assert_eq!(PedActivity::game_scenario(&mut h, 10), 0);
        assert!(h.using_hash_calls.is_empty());

        let live = 0x1234_5678;
        h.scenario_type.insert(10, Some(live));
        h.using_hash.insert((10, live), Some(false));
        assert_eq!(PedActivity::game_scenario(&mut h, 10), 0);
        h.using_hash.insert((10, live), None);
        assert_eq!(PedActivity::game_scenario(&mut h, 10), 0);
        h.using_hash.insert((10, live), Some(true));
        assert_eq!(PedActivity::game_scenario(&mut h, 10), live);
        assert_eq!(
            h.using_hash_calls,
            vec![(10, live), (10, live), (10, live)]
        );
        assert_eq!(h.scenario_type_calls, vec![10, 10, 10, 10, 10, 10]);
    }

    #[test]
    fn local_phone_guards_build_state_and_phone_read() {
        let mut h = Mock::new();
        let mut s = PedActivity::new();
        h.version = 123;
        assert_eq!(
            s.local_phone(&mut h, handheld::AWAY),
            Some("not this game build")
        );
        assert_eq!(h.version_calls, 1);
        assert_eq!(h.local_ped_calls, 0);

        h.version = K_HANDHELD_BUILD;
        assert_eq!(s.local_phone(&mut h, 1), Some("not a phone state"));
        assert_eq!(s.local_phone(&mut h, -2), Some("not a phone state"));
        assert_eq!(s.local_phone(&mut h, 999), Some("not a phone state"));
        assert_eq!(h.local_ped_calls, 0);

        h.local_ped = 0;
        assert_eq!(s.local_phone(&mut h, handheld::AWAY), Some("no ped"));
        assert_eq!(h.local_ped_calls, 1);
        assert!(h.read_phone_calls.is_empty());

        h.local_ped = 5;
        h.phone.insert(5, None);
        assert_eq!(
            s.local_phone(&mut h, handheld::AWAY),
            Some("the phone's state cannot be read")
        );
        assert_eq!(h.read_phone_calls, vec![5]);
        assert!(h.release_calls.is_empty());
        assert_eq!(s.model_requested, 0);
    }

    #[test]
    fn local_phone_away_reads_drops_and_releases_model() {
        let mut h = Mock::new();
        let mut s = PedActivity::new();
        h.local_ped = 5;
        assert_eq!(s.local_phone(&mut h, handheld::AWAY), None);
        assert!(h.destroy_calls.is_empty());
        assert!(h.release_calls.is_empty());

        h.phone.insert(5, Some(9));
        s.model_requested = 123;
        assert_eq!(s.local_phone(&mut h, handheld::AWAY), None);
        assert_eq!(h.destroy_calls, vec![5]);
        assert_eq!(h.release_calls, vec![K_FREE_ROAM_PHONE]);
        assert_eq!(s.model_requested, 0);
        assert_eq!(h.phone.get(&5), Some(&Some(handheld::AWAY)));

        let mut h = Mock::new();
        let mut s = PedActivity::new();
        h.local_ped = 5;
        h.phone.insert(5, Some(9));
        h.destroy_ok = false;
        s.model_requested = 55;
        assert_eq!(
            s.local_phone(&mut h, handheld::AWAY),
            Some("the game refused")
        );
        assert_eq!(h.destroy_calls, vec![5]);
        assert!(h.release_calls.is_empty());
        assert_eq!(s.model_requested, 55);
        assert_eq!(h.phone.get(&5), Some(&Some(9)));
    }

    #[test]
    fn local_phone_same_change_and_refusals() {
        let mut h = Mock::new();
        let mut s = PedActivity::new();
        h.local_ped = 5;
        h.phone.insert(5, Some(9));
        assert_eq!(s.local_phone(&mut h, 9), None);
        assert!(h.set_calls.is_empty());
        assert!(h.create_calls.is_empty());
        assert!(h.destroy_calls.is_empty());
        assert!(h.has_model_calls.is_empty());

        let mut h = Mock::new();
        let mut s = PedActivity::new();
        h.local_ped = 5;
        h.phone.insert(5, Some(4));
        assert_eq!(s.local_phone(&mut h, 9), None);
        assert_eq!(h.set_calls, vec![(5, 9)]);
        assert!(h.create_calls.is_empty());
        assert_eq!(h.phone.get(&5), Some(&Some(9)));
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        let mut s = PedActivity::new();
        h.local_ped = 5;
        h.phone.insert(5, Some(4));
        h.set_ok = false;
        assert_eq!(
            s.local_phone(&mut h, 9),
            Some("the game refused")
        );
        assert_eq!(h.set_calls, vec![(5, 9)]);
        assert!(h.create_calls.is_empty());
        assert_eq!(s.err_count, 0);
    }

    #[test]
    fn local_phone_model_check_loading_and_create() {
        let mut h = Mock::new();
        let mut s = PedActivity::new();
        h.local_ped = 5;
        h.has_model = None;
        assert_eq!(
            s.local_phone(&mut h, 9),
            Some("the model cannot be checked")
        );
        assert_eq!(h.has_model_calls, vec![K_FREE_ROAM_PHONE]);
        assert!(h.request_calls.is_empty());
        assert!(h.create_calls.is_empty());
        assert_eq!(h.tick_calls, 0);
        assert_eq!(s.model_requested, 0);

        let mut h = Mock::new();
        let mut s = PedActivity::new();
        h.local_ped = 5;
        h.has_model = Some(false);
        h.request_ok = false;
        assert_eq!(
            s.local_phone(&mut h, 9),
            Some("the model cannot be asked for")
        );
        assert_eq!(h.request_calls, vec![K_FREE_ROAM_PHONE]);
        assert_eq!(h.tick_calls, 0);
        assert_eq!(s.model_requested, 0);
        assert_eq!(s.err_count, 0);
        assert!(h.create_calls.is_empty());

        let mut h = Mock::new();
        let mut s = PedActivity::new();
        h.local_ped = 5;
        h.has_model = Some(false);
        h.tick = 4321;
        assert_eq!(s.local_phone(&mut h, 9), Some("loading"));
        assert_eq!(h.request_calls, vec![K_FREE_ROAM_PHONE]);
        assert_eq!(h.tick_calls, 1);
        assert_eq!(s.model_requested, 4321);
        assert_eq!(s.local_phone(&mut h, 9), Some("loading"));
        assert_eq!(h.request_calls.len(), 1);
        assert_eq!(h.tick_calls, 1);
        assert!(h.create_calls.is_empty());

        let mut h = Mock::new();
        let mut s = PedActivity::new();
        h.local_ped = 5;
        assert_eq!(s.local_phone(&mut h, 9), None);
        assert_eq!(h.create_calls, vec![(5, 9)]);
        assert_eq!(h.phone.get(&5), Some(&Some(9)));
        assert_eq!(s.model_requested, 0);
        assert!(h.release_calls.is_empty());

        let mut h = Mock::new();
        let mut s = PedActivity::new();
        h.local_ped = 5;
        h.create_ok = false;
        assert_eq!(s.local_phone(&mut h, 9), Some("the game refused"));
        assert_eq!(h.create_calls, vec![(5, 9)]);
        assert_eq!(h.phone.get(&5), None);
        assert!(h.release_calls.is_empty());
        assert_eq!(s.err_count, 0);
    }

    fn remote_for(id: u16, ped: Ped) -> Remote {
        Remote {
            kind: ENTITY_PLAYER,
            owner: id,
            ped,
            ..Remote::default()
        }
    }

    #[test]
    fn release_phone_guards_read_faults_and_delayed_cleanup() {
        let mut h = Mock::new();
        let mut s = PedActivity::new();
        let mut rm = Remote {
            phone_copy: Copy {
                desired: 9,
                ..Copy::default()
            },
            ..remote_for(2, 5)
        };
        s.release_phone(&mut h, &mut rm, 1000);
        assert_eq!(rm.phone_copy.desired, handheld::AWAY);
        assert!(!rm.phone_copy.ours);
        assert_eq!(rm.phone_copy.next, 0);
        assert_eq!(rm.phone_copy.attempts, 0);
        assert!(h.orders_calls.is_empty());
        assert!(h.read_phone_calls.is_empty());

        let mut h = Mock::new();
        let mut s = PedActivity::new();
        let mut rm = Remote {
            phone_copy: Copy {
                ours: true,
                desired: handheld::AWAY,
                next: 1000,
                ..Copy::default()
            },
            ..remote_for(2, 5)
        };
        s.release_phone(&mut h, &mut rm, 500);
        assert!(rm.phone_copy.ours);
        assert_eq!(rm.phone_copy.next, 1000);
        assert!(h.orders_calls.is_empty());

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        let mut rm = Remote {
            phone_copy: Copy {
                ours: true,
                desired: handheld::AWAY,
                next: 1000,
                ..Copy::default()
            },
            ..remote_for(2, 5)
        };
        s.release_phone(&mut h, &mut rm, 0);
        assert!(!rm.phone_copy.ours);
        assert_eq!(rm.phone_copy.desired, handheld::AWAY);
        assert_eq!(rm.phone_copy.next, 0);
        assert_eq!(h.orders_calls, vec![5]);
        assert_eq!(h.read_phone_calls, vec![5]);
        assert_eq!(h.read_model_calls, vec![5]);
        assert!(h.destroy_calls.is_empty());
        assert_eq!(s.err_count, 0);
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        let mut s = PedActivity::new();
        let mut rm = Remote {
            phone_copy: Copy {
                ours: true,
                desired: handheld::AWAY,
                ..Copy::default()
            },
            ..remote_for(2, 5)
        };
        s.release_phone(&mut h, &mut rm, 1000);
        assert!(rm.phone_copy.ours);
        assert!(h.orders_calls.is_empty());

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        h.version = 1;
        let mut rm = Remote {
            phone_copy: Copy {
                ours: true,
                desired: handheld::AWAY,
                ..Copy::default()
            },
            ..remote_for(2, 5)
        };
        s.release_phone(&mut h, &mut rm, 1000);
        assert!(rm.phone_copy.ours);
        assert!(h.orders_calls.is_empty());
        assert_eq!(h.local_ped_calls, 0);

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        let mut rm = Remote {
            phone_copy: Copy {
                ours: true,
                desired: handheld::AWAY,
                ..Copy::default()
            },
            ..remote_for(2, 5)
        };
        h.local_ped = 5;
        s.release_phone(&mut h, &mut rm, 1000);
        assert!(rm.phone_copy.ours);
        assert_eq!(h.local_ped_calls, 1);
        assert!(h.orders_calls.is_empty());

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        let mut rm = Remote {
            phone_copy: Copy {
                ours: true,
                desired: handheld::AWAY,
                ..Copy::default()
            },
            ..remote_for(2, 5)
        };
        h.orders.insert(5, false);
        s.release_phone(&mut h, &mut rm, 1000);
        assert!(rm.phone_copy.ours);
        assert_eq!(h.orders_calls, vec![5]);
        assert!(h.read_phone_calls.is_empty());

        for model_fault in [false, true] {
            let mut h = Mock::new();
            let mut s = PedActivity::with_handheld(true);
            let mut rm = Remote {
                phone_copy: Copy {
                    ours: true,
                    desired: handheld::AWAY,
                    ..Copy::default()
                },
                ..remote_for(2, 5)
            };
            if model_fault {
                h.phone.insert(5, Some(9));
                h.phone_model.insert(5, None);
            } else {
                h.phone.insert(5, None);
            }
            s.release_phone(&mut h, &mut rm, 1000);
            assert!(!rm.phone_copy.ours);
            assert_eq!(rm.phone_copy.desired, handheld::AWAY);
            assert_eq!(rm.phone_copy.confirmed, false);
            assert_eq!(h.read_phone_calls, vec![5]);
            if model_fault {
                assert_eq!(h.read_model_calls, vec![5]);
            } else {
                assert!(h.read_model_calls.is_empty());
            }
            assert_eq!(s.err_count, 1);
            assert!(s.phone_write_fault);
            assert_eq!(
                h.logs,
                vec!["activity: remote phone state/model read failed; updates stopped for this session".to_string()]
            );
        }

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        let mut rm = Remote {
            phone_copy: Copy {
                ours: true,
                confirmed: false,
                desired: handheld::AWAY,
                ..Copy::default()
            },
            ..remote_for(2, 5)
        };
        s.release_phone(&mut h, &mut rm, 1000);
        assert_eq!(rm.phone_copy.cleanup_since, 1000);
        assert_eq!(rm.phone_copy.next, 1500);
        assert!(rm.phone_copy.ours);
        assert!(!rm.phone_copy.confirmed);
        assert_eq!(rm.phone_copy.desired, handheld::AWAY);
        assert_eq!(rm.phone_copy.attempts, 0);
        assert_eq!(s.err_count, 0);
        assert!(h.logs.is_empty());

        s.release_phone(&mut h, &mut rm, 1500);
        assert_eq!(rm.phone_copy.cleanup_since, 1000);
        assert_eq!(rm.phone_copy.next, 2000);
        assert!(rm.phone_copy.ours);

        s.release_phone(&mut h, &mut rm, 11_000);
        assert!(!rm.phone_copy.ours);
        assert_eq!(rm.phone_copy.next, 0);
        assert_eq!(rm.phone_copy.cleanup_since, 0);
        assert!(h.destroy_calls.is_empty());
        assert_eq!(s.err_count, 0);
        assert_eq!(h.read_phone_calls.len(), 3);
        assert_eq!(h.read_model_calls.len(), 3);
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        h.phone.insert(5, Some(handheld::AWAY));
        h.phone_model.insert(5, Some(K_FREE_ROAM_PHONE));
        let mut rm = Remote {
            phone_copy: Copy {
                ours: true,
                confirmed: false,
                desired: handheld::AWAY,
                ..Copy::default()
            },
            ..remote_for(2, 5)
        };
        s.release_phone(&mut h, &mut rm, 1000);
        assert_eq!(h.destroy_calls, vec![5]);
        assert!(!rm.phone_copy.ours);
        assert_eq!(rm.phone_copy.desired, handheld::AWAY);
        assert_eq!(rm.phone_copy.put, handheld::AWAY);
        assert_eq!(s.err_count, 0);
        assert!(h.logs.is_empty());
        assert_eq!(s.apply_count, 0);

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        h.phone.insert(5, Some(handheld::AWAY));
        h.phone_model.insert(5, Some(K_FREE_ROAM_PHONE));
        h.destroy_ok = false;
        let mut rm = Remote {
            phone_copy: Copy {
                ours: true,
                confirmed: false,
                desired: handheld::AWAY,
                ..Copy::default()
            },
            ..remote_for(2, 5)
        };
        s.release_phone(&mut h, &mut rm, 1000);
        assert_eq!(h.destroy_calls, vec![5]);
        assert!(!rm.phone_copy.ours);
        assert_eq!(rm.phone_copy.desired, handheld::AWAY);
        assert_eq!(s.err_count, 1);
        assert!(s.phone_write_fault);
        assert_eq!(
            h.logs,
            vec!["activity: remote phone cleanup failed; updates stopped for this session".to_string()]
        );

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        h.phone.insert(5, Some(handheld::AWAY));
        h.phone_model.insert(5, Some(K_FREE_ROAM_PHONE));
        let mut rm = Remote {
            phone_copy: Copy {
                ours: true,
                confirmed: true,
                desired: handheld::AWAY,
                ..Copy::default()
            },
            ..remote_for(2, 5)
        };
        s.release_phone(&mut h, &mut rm, 1000);
        assert!(!rm.phone_copy.ours);
        assert!(h.destroy_calls.is_empty());
        assert_eq!(s.err_count, 0);
    }

    #[test]
    fn suspend_phone_gates_kind_erases_only_phone_wants_and_defers() {
        let mut h = Mock::new();
        let mut s = PedActivity::new();
        s.want.insert(4, phone_rec(10));
        let mut rm = Remote {
            phone_copy: Copy {
                desired: 9,
                ..Copy::default()
            },
            ..remote_for(4, 5)
        };
        s.suspend_phone(&mut h, 4, &mut rm, 1000);
        assert_eq!(s.want.get(&4), Some(&phone_rec(10)));
        assert_eq!(rm.phone_copy.desired, 9);
        assert!(h.orders_calls.is_empty());

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        s.want.insert(4, phone_rec(10));
        let mut rm = Remote {
            kind: crate::wire::ENTITY_VEHICLE,
            phone_copy: Copy {
                desired: 9,
                ..Copy::default()
            },
            ..remote_for(4, 5)
        };
        s.suspend_phone(&mut h, 4, &mut rm, 1000);
        assert_eq!(s.want.get(&4), Some(&phone_rec(10)));
        assert_eq!(rm.phone_copy.desired, 9);
        assert!(h.orders_calls.is_empty());

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        s.want.insert(4, phone_rec(10));
        s.want.insert(5, scenario_rec(0xAA));
        let mut rm = Remote {
            phone_copy: Copy {
                desired: 9,
                ..Copy::default()
            },
            ..remote_for(4, 5)
        };
        s.suspend_phone(&mut h, 4, &mut rm, 1000);
        assert!(!s.want.contains_key(&4));
        assert_eq!(s.want.get(&5), Some(&scenario_rec(0xAA)));
        assert_eq!(rm.phone_copy.desired, handheld::AWAY);
        assert!(h.orders_calls.is_empty());

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        s.want.insert(5, scenario_rec(0xAA));
        let mut rm = Remote {
            phone_copy: Copy {
                desired: 9,
                ..Copy::default()
            },
            ..remote_for(4, 5)
        };
        s.suspend_phone(&mut h, 5, &mut rm, 1000);
        assert_eq!(s.want.get(&5), Some(&scenario_rec(0xAA)));
        assert_eq!(rm.phone_copy.desired, handheld::AWAY);

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        s.want.insert(4, phone_rec(10));
        h.orders.insert(5, false);
        let mut rm = Remote {
            phone_copy: Copy {
                ours: true,
                desired: handheld::AWAY,
                ..Copy::default()
            },
            ..remote_for(4, 5)
        };
        s.suspend_phone(&mut h, 4, &mut rm, 1000);
        assert!(!s.want.contains_key(&4));
        assert!(rm.phone_copy.ours);
        assert_eq!(h.orders_calls, vec![5]);
        assert!(h.read_phone_calls.is_empty());
        assert_eq!(s.err_count, 0);
        assert!(h.logs.is_empty());

        h.orders.insert(5, true);
        h.phone.insert(5, Some(handheld::AWAY));
        h.phone_model.insert(5, Some(K_FREE_ROAM_PHONE));
        s.suspend_phone(&mut h, 4, &mut rm, 2000);
        assert_eq!(h.destroy_calls, vec![5]);
        assert!(!rm.phone_copy.ours);
        assert_eq!(rm.phone_copy.desired, handheld::AWAY);
    }

    #[test]
    fn phone_remote_initial_gates_conditions_and_away_release() {
        let mut h = Mock::new();
        let mut s = PedActivity::new();
        s.want.insert(2, phone_rec(10));
        let mut rm = Remote {
            phone_copy: Copy {
                desired: 9,
                ..Copy::default()
            },
            ..remote_for(2, 20)
        };
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert_eq!(s.want.get(&2), Some(&phone_rec(10)));
        assert_eq!(rm.phone_copy.desired, 9);
        assert_eq!(h.my_id_calls, 0);
        assert_eq!(h.version_calls, 0);

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        s.want.insert(2, phone_rec(10));
        let mut rm = Remote {
            kind: crate::wire::ENTITY_VEHICLE,
            phone_copy: Copy {
                desired: 9,
                ..Copy::default()
            },
            ..remote_for(2, 20)
        };
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert_eq!(s.want.get(&2), Some(&phone_rec(10)));
        assert_eq!(rm.phone_copy.desired, 9);
        assert_eq!(h.my_id_calls, 0);

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        let mut rm = Remote {
            phone_copy: Copy {
                desired: 9,
                ..Copy::default()
            },
            ..remote_for(2, 20)
        };
        s.phone_remote(&mut h, K_MIRROR_ID, &mut rm, 1000);
        assert_eq!(h.my_id_calls, 0);
        assert_eq!(rm.phone_copy.desired, 9);

        h.id = 2;
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert_eq!(h.my_id_calls, 1);
        assert_eq!(rm.phone_copy.desired, 9);

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        let mut rm = remote_for(2, 20);
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert_eq!(h.version_calls, 0);
        assert_eq!(h.local_ped_calls, 0);
        assert!(h.read_phone_calls.is_empty());
        assert_eq!(rm.phone_copy.desired, handheld::AWAY);

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        s.want.insert(2, phone_rec(10));
        let mut rm = Remote {
            phone_copy: Copy {
                desired: 9,
                ..Copy::default()
            },
            ..remote_for(2, 20)
        };
        h.version = 1;
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert_eq!(h.version_calls, 1);
        assert_eq!(h.local_ped_calls, 0);
        assert_eq!(rm.phone_copy.desired, 9);
        assert_eq!(s.want.get(&2), Some(&phone_rec(10)));

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        s.want.insert(2, phone_rec(10));
        let mut rm = Remote {
            phone_copy: Copy {
                desired: 9,
                ..Copy::default()
            },
            ..remote_for(2, 20)
        };
        h.local_ped = 20;
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert_eq!(h.local_ped_calls, 1);
        assert_eq!(rm.phone_copy.desired, 9);
        assert_eq!(s.want.get(&2), Some(&phone_rec(10)));

        for kind in 0..6 {
            let mut h = Mock::new();
            let mut s = PedActivity::with_handheld(true);
            s.want.insert(2, phone_rec(10));
            let mut rm = Remote {
                phone_copy: Copy {
                    desired: 9,
                    ..Copy::default()
                },
                ..remote_for(2, 20)
            };
            match kind {
                0 => rm.owner = 1,
                1 => rm.left = true,
                2 => rm.veh_net = 3,
                3 => {
                    h.in_veh.insert(20, true);
                }
                4 => {
                    h.dead.insert(20, true);
                }
                _ => s.phone_write_fault = true,
            }
            s.phone_remote(&mut h, 2, &mut rm, 1000);
            assert!(!s.want.contains_key(&2), "kind {kind}");
            assert_eq!(rm.phone_copy.desired, handheld::AWAY, "kind {kind}");
            assert!(!rm.phone_copy.ours, "kind {kind}");
            assert!(h.create_calls.is_empty(), "kind {kind}");
            assert!(h.set_calls.is_empty(), "kind {kind}");
            assert!(h.destroy_calls.is_empty(), "kind {kind}");
            assert_eq!(s.err_count, 0, "kind {kind}");
            assert!(h.logs.is_empty(), "kind {kind}");
        }

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        let mut rm = Remote {
            phone_copy: Copy {
                ours: true,
                confirmed: false,
                desired: handheld::AWAY,
                ..Copy::default()
            },
            ..remote_for(2, 20)
        };
        h.phone.insert(20, Some(handheld::AWAY));
        h.phone_model.insert(20, Some(K_FREE_ROAM_PHONE));
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert_eq!(h.destroy_calls, vec![20]);
        assert!(!rm.phone_copy.ours);
        assert_eq!(rm.phone_copy.desired, handheld::AWAY);
        assert_eq!(s.apply_count, 0);
        assert_eq!(s.err_count, 0);
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        let mut rm = Remote {
            phone_copy: Copy {
                desired: 9,
                ..Copy::default()
            },
            ..remote_for(2, 20)
        };
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert_eq!(rm.phone_copy.desired, handheld::AWAY);
        assert!(h.orders_calls.is_empty());
        assert!(h.read_phone_calls.is_empty());
    }

    #[test]
    fn phone_remote_makes_changes_tracks_due_and_logs_update_fault() {
        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        s.want.insert(2, phone_rec(10));
        let mut rm = remote_for(2, 20);
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert_eq!(h.read_phone_calls, vec![20]);
        assert!(h.read_model_calls.is_empty());
        assert_eq!(h.has_model_calls, vec![K_FREE_ROAM_PHONE]);
        assert!(h.request_calls.is_empty());
        assert_eq!(h.create_calls, vec![(20, 9)]);
        assert!(h.set_calls.is_empty());
        assert!(h.destroy_calls.is_empty());
        assert_eq!(h.phone.get(&20), Some(&Some(9)));
        assert_eq!(h.phone_model.get(&20), Some(&Some(K_FREE_ROAM_PHONE)));
        assert!(rm.phone_copy.ours);
        assert!(!rm.phone_copy.confirmed);
        assert!(!rm.phone_copy.contested);
        assert_eq!(rm.phone_copy.desired, 9);
        assert_eq!(rm.phone_copy.put, 9);
        assert_eq!(rm.phone_copy.prior, handheld::AWAY);
        assert_eq!(rm.phone_copy.attempts, 1);
        assert_eq!(rm.phone_copy.next, 2000);
        assert_eq!(s.apply_count, 1);
        assert_eq!(s.model_requested, 0);
        assert!(h.release_calls.is_empty());
        assert_eq!(s.err_count, 0);
        assert!(h.logs.is_empty());

        s.want.insert(2, phone_rec(14));
        s.phone_remote(&mut h, 2, &mut rm, 2000);
        assert_eq!(h.read_phone_calls, vec![20, 20]);
        assert_eq!(h.read_model_calls, vec![20]);
        assert_eq!(h.has_model_calls, vec![K_FREE_ROAM_PHONE]);
        assert_eq!(h.create_calls, vec![(20, 9)]);
        assert_eq!(h.set_calls, vec![(20, 13)]);
        assert_eq!(h.phone.get(&20), Some(&Some(13)));
        assert!(rm.phone_copy.ours);
        assert!(!rm.phone_copy.confirmed);
        assert_eq!(rm.phone_copy.desired, 13);
        assert_eq!(rm.phone_copy.put, 13);
        assert_eq!(rm.phone_copy.prior, 9);
        assert_eq!(rm.phone_copy.attempts, 1);
        assert_eq!(rm.phone_copy.next, 3000);
        assert_eq!(s.apply_count, 2);
        assert!(h.release_calls.is_empty());
        assert!(h.logs.is_empty());

        s.phone_remote(&mut h, 2, &mut rm, 2500);
        assert_eq!(h.read_phone_calls.len(), 2);
        assert_eq!(h.set_calls.len(), 1);
        assert_eq!(s.apply_count, 2);

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        s.want.insert(2, phone_rec(5));
        s.retry_model_after = 5000;
        h.has_model = Some(false);
        let mut rm = remote_for(2, 20);
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert_eq!(h.read_phone_calls, vec![20]);
        assert!(h.read_model_calls.is_empty());
        assert_eq!(h.has_model_calls, vec![K_FREE_ROAM_PHONE]);
        assert!(h.request_calls.is_empty());
        assert_eq!(s.model_requested, 0);
        assert!(!s.phone_write_fault);
        assert!(!rm.phone_copy.ours);
        assert_eq!(rm.phone_copy.desired, 4);
        assert_eq!(rm.phone_copy.attempts, 0);
        assert_eq!(rm.phone_copy.next, 1500);
        assert!(h.create_calls.is_empty());
        assert_eq!(s.apply_count, 0);
        assert_eq!(s.err_count, 0);

        s.phone_remote(&mut h, 2, &mut rm, 5000);
        assert_eq!(h.read_phone_calls, vec![20, 20]);
        assert_eq!(h.has_model_calls, vec![K_FREE_ROAM_PHONE, K_FREE_ROAM_PHONE]);
        assert_eq!(h.request_calls, vec![K_FREE_ROAM_PHONE]);
        assert_eq!(s.model_requested, 5000);
        assert_eq!(rm.phone_copy.next, 5500);
        assert!(!s.phone_write_fault);
        assert!(h.create_calls.is_empty());
        assert_eq!(s.apply_count, 0);
        assert_eq!(s.err_count, 0);
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        s.want.insert(2, phone_rec(5));
        h.has_model = Some(false);
        h.request_ok = false;
        let mut rm = remote_for(2, 20);
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert_eq!(h.has_model_calls, vec![K_FREE_ROAM_PHONE]);
        assert_eq!(h.request_calls, vec![K_FREE_ROAM_PHONE]);
        assert!(s.phone_write_fault);
        assert_eq!(s.err_count, 1);
        assert_eq!(s.model_requested, 0);
        assert_eq!(rm.phone_copy.desired, 4);
        assert_eq!(rm.phone_copy.attempts, 0);
        assert_eq!(rm.phone_copy.next, 0);
        assert!(h.create_calls.is_empty());
        assert_eq!(s.apply_count, 0);
        assert!(h.logs.is_empty());
        assert_eq!(h.read_phone_calls, vec![20]);
        assert!(h.read_model_calls.is_empty());

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        s.want.insert(2, phone_rec(5));
        h.has_model = None;
        let mut rm = remote_for(2, 20);
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert_eq!(h.has_model_calls, vec![K_FREE_ROAM_PHONE]);
        assert!(h.request_calls.is_empty());
        assert!(s.phone_write_fault);
        assert_eq!(s.err_count, 1);
        assert_eq!(s.model_requested, 0);
        assert_eq!(rm.phone_copy.next, 0);
        assert_eq!(rm.phone_copy.desired, 4);
        assert!(h.create_calls.is_empty());
        assert_eq!(s.apply_count, 0);
        assert!(h.logs.is_empty());

        for release_ok in [true, false] {
            let mut h = Mock::new();
            let mut s = PedActivity::with_handheld(true);
            s.want.insert(2, phone_rec(5));
            s.model_requested = 900;
            h.has_model = Some(true);
            h.release_ok = release_ok;
            let mut rm = remote_for(2, 20);
            s.phone_remote(&mut h, 2, &mut rm, 1000);
            assert_eq!(h.read_phone_calls, vec![20]);
            assert!(h.read_model_calls.is_empty());
            assert_eq!(h.has_model_calls, vec![K_FREE_ROAM_PHONE]);
            assert!(h.request_calls.is_empty());
            assert_eq!(h.create_calls, vec![(20, 4)]);
            assert_eq!(h.release_calls, vec![K_FREE_ROAM_PHONE]);
            assert_eq!(s.model_requested, 0);
            assert_eq!(s.apply_count, 1);
            assert_eq!(s.err_count, if release_ok { 0 } else { 1 });
            assert!(!s.phone_write_fault);
            assert!(rm.phone_copy.ours);
            assert_eq!(rm.phone_copy.put, 4);
            assert_eq!(rm.phone_copy.attempts, 1);
            assert_eq!(rm.phone_copy.next, 2000);
            assert!(h.logs.is_empty());
        }

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        s.want.insert(2, phone_rec(5));
        s.model_requested = 900;
        h.has_model = Some(false);
        let mut rm = remote_for(2, 20);
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert_eq!(h.read_phone_calls, vec![20]);
        assert_eq!(h.has_model_calls, vec![K_FREE_ROAM_PHONE]);
        assert!(h.request_calls.is_empty());
        assert_eq!(s.model_requested, 900);
        assert_eq!(rm.phone_copy.next, 1500);
        assert_eq!(rm.phone_copy.desired, 4);
        assert!(h.create_calls.is_empty());
        assert_eq!(s.apply_count, 0);
        assert_eq!(s.err_count, 0);
        assert!(!s.phone_write_fault);

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        s.want.insert(2, phone_rec(10));
        h.create_ok = false;
        let mut rm = remote_for(2, 20);
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert_eq!(h.create_calls, vec![(20, 9)]);
        assert_eq!(h.read_phone_calls, vec![20]);
        assert!(h.read_model_calls.is_empty());
        assert_eq!(h.has_model_calls, vec![K_FREE_ROAM_PHONE]);
        assert_eq!(s.apply_count, 0);
        assert_eq!(s.err_count, 1);
        assert!(s.phone_write_fault);
        assert_eq!(
            h.logs,
            vec!["activity: remote phone update failed; updates stopped for this session".to_string()]
        );
        assert!(!rm.phone_copy.ours);
        assert!(!rm.phone_copy.confirmed);
        assert!(!rm.phone_copy.contested);
        assert_eq!(rm.phone_copy.desired, 9);
        assert_eq!(rm.phone_copy.put, handheld::AWAY);
        assert_eq!(rm.phone_copy.prior, handheld::AWAY);
        assert_eq!(rm.phone_copy.attempts, 1);
        assert_eq!(rm.phone_copy.next, 2000);
        assert_eq!(rm.phone_copy.cleanup_since, 0);

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        s.want.insert(2, phone_rec(6));
        let mut rm = remote_for(2, 20);
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert_eq!(h.read_phone_calls, vec![20]);
        assert!(h.read_model_calls.is_empty());
        assert!(h.has_model_calls.is_empty());
        assert!(h.request_calls.is_empty());
        assert!(h.create_calls.is_empty());
        assert!(h.set_calls.is_empty());
        assert!(h.destroy_calls.is_empty());
        assert_eq!(s.apply_count, 0);
        assert_eq!(s.err_count, 0);
        assert!(h.logs.is_empty());
        assert_eq!(rm.phone_copy.desired, 5);
        assert_eq!(rm.phone_copy.attempts, 0);
        assert_eq!(rm.phone_copy.next, 2000);
        assert!(!rm.phone_copy.ours);

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        s.want.insert(2, phone_rec(10));
        h.phone.insert(20, None);
        let mut rm = remote_for(2, 20);
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert_eq!(h.read_phone_calls, vec![20]);
        assert!(h.read_model_calls.is_empty());
        assert!(h.has_model_calls.is_empty());
        assert!(h.create_calls.is_empty());
        assert_eq!(s.err_count, 1);
        assert!(s.phone_write_fault);
        assert_eq!(
            h.logs,
            vec!["activity: remote phone state/model read failed; updates stopped for this session".to_string()]
        );
        assert_eq!(rm.phone_copy.desired, 9);
        assert!(!rm.phone_copy.ours);
        assert_eq!(rm.phone_copy.attempts, 0);
        assert_eq!(rm.phone_copy.next, 0);

        let mut h = Mock::new();
        let mut s = PedActivity::with_handheld(true);
        s.want.insert(2, phone_rec(10));
        h.phone.insert(20, Some(handheld::AWAY));
        h.phone_model.insert(20, None);
        let mut rm = Remote {
            phone_copy: Copy {
                ours: true,
                desired: 9,
                ..Copy::default()
            },
            ..remote_for(2, 20)
        };
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert_eq!(h.read_phone_calls, vec![20]);
        assert_eq!(h.read_model_calls, vec![20]);
        assert!(h.has_model_calls.is_empty());
        assert!(h.create_calls.is_empty());
        assert_eq!(s.err_count, 1);
        assert!(s.phone_write_fault);
        assert_eq!(
            h.logs,
            vec!["activity: remote phone state/model read failed; updates stopped for this session".to_string()]
        );
        assert_eq!(rm.phone_copy.desired, 9);
        assert!(rm.phone_copy.ours);
        assert_eq!(rm.phone_copy.attempts, 0);
        assert_eq!(rm.phone_copy.next, 0);
    }

    #[test]
    fn step_model_age_release_summary_and_early_gates() {
        let mut h = Mock::new();
        let mut s = PedActivity::new();
        s.broken = true;
        s.model_requested = 1000;
        s.tx_count = 1;
        s.step(&mut h, 100, 10_999);
        assert!(h.release_calls.is_empty());
        assert_eq!(s.model_requested, 1000);
        assert_eq!(s.retry_model_after, 0);
        assert_eq!(h.my_id_calls, 0);
        assert!(h.logs.is_empty());

        s.step(&mut h, 100, 11_000);
        assert_eq!(h.release_calls, vec![K_FREE_ROAM_PHONE]);
        assert_eq!(s.model_requested, 0);
        assert_eq!(s.retry_model_after, 21_000);
        assert_eq!(s.err_count, 0);
        assert_eq!(h.my_id_calls, 0);
        assert!(h.logs.is_empty());
        assert_eq!(s.sum_at, 0);

        let mut h = Mock::new();
        let mut s = PedActivity::new();
        s.broken = true;
        s.model_requested = 1000;
        h.release_ok = false;
        s.step(&mut h, 100, 11_000);
        assert_eq!(h.release_calls, vec![K_FREE_ROAM_PHONE]);
        assert_eq!(s.model_requested, 0);
        assert_eq!(s.retry_model_after, 21_000);
        assert_eq!(s.err_count, 1);
        assert_eq!(h.my_id_calls, 0);
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        let mut s = PedActivity::new();
        s.broken = true;
        s.tx_count = 2;
        s.step(&mut h, 100, 60_000);
        assert_eq!(h.my_id_calls, 0);
        assert_eq!(s.sum_at, 0);
        assert!(h.logs.is_empty());
        assert!(h.nodes.is_empty());

        let mut h = Mock::new();
        h.id = -1;
        let mut s = PedActivity::new();
        s.tx_count = 2;
        s.step(&mut h, 100, 60_000);
        assert_eq!(h.my_id_calls, 1);
        assert_eq!(s.sum_at, 0);
        assert!(h.logs.is_empty());
        assert!(h.nodes.is_empty());
        assert_eq!(h.ask_calls, 0);
        assert_eq!(s.step_at, 0);

        let mut h = Mock::new();
        h.id = 5;
        let mut s = PedActivity::new();
        s.sum_at = 60_000;
        s.step_at = 120_000;
        s.tx_count = 1;
        s.rx_count = 2;
        s.apply_count = 3;
        s.err_count = 4;
        s.step(&mut h, 100, 120_000);
        assert_eq!(h.my_id_calls, 1);
        assert_eq!(h.logs, vec!["activity: sent 1, recv 2, applied 3, err 4"]);
        assert_eq!(s.sum_at, 120_000);
        assert!(h.nodes.is_empty());
        assert_eq!(h.ask_calls, 0);
        assert_eq!(s.step_at, 120_000);

        h.logs.clear();
        s.tx_count = 0;
        s.rx_count = 0;
        s.apply_count = 0;
        s.err_count = 0;
        s.step_at = 180_000;
        s.step(&mut h, 100, 180_000);
        assert!(h.logs.is_empty());
        assert_eq!(s.sum_at, 180_000);

        let mut h = Mock::new();
        h.id = 5;
        let mut s = PedActivity::new();
        s.step_at = 60_000;
        s.tx_count = 9;
        s.step(&mut h, 100, 60_000);
        assert!(h.logs.is_empty());
        assert_eq!(s.sum_at, 60_000);
        assert!(h.nodes.is_empty());

        let mut h = Mock::new();
        h.id = 5;
        let mut s = PedActivity::new();
        s.sum_at = 100_000;
        s.step_at = 150_000;
        s.tx_count = 9;
        s.step(&mut h, 100, 150_000);
        assert!(h.logs.is_empty());
        assert_eq!(s.sum_at, 100_000);
        assert!(h.nodes.is_empty());

        let mut h = Mock::new();
        h.id = 1;
        let mut s = PedActivity::new();
        s.sum_at = 1000;
        s.step_at = 900;
        s.step(&mut h, 100, 1000);
        assert!(h.nodes.is_empty());
        assert!(h.using_any_calls.is_empty());
        assert_eq!(h.ask_calls, 0);

        s.sum_at = 1400;
        s.step(&mut h, 100, 1400);
        assert_eq!(h.using_any_calls, vec![100]);
        assert_eq!(h.ask_calls, 1);
        assert!(h.nodes.is_empty());
        assert_eq!(s.sent.get(&1), Some(&Rec::default()));
        assert_eq!(s.tx_count, 0);
    }

    #[test]
    fn step_invalid_ped_is_using_fault_and_sends_zero_once() {
        let mut h = Mock::new();
        h.id = 1;
        let mut s = PedActivity::new();
        s.step(&mut h, 0, 500);
        assert_eq!(h.ped_valid_calls, vec![0]);
        assert!(h.using_any_calls.is_empty());
        assert_eq!(h.ask_calls, 1);
        assert!(h.scenario_type_calls.is_empty());
        assert!(h.using_hash_calls.is_empty());
        assert!(h.read_phone_calls.is_empty());
        assert_eq!(s.sent.get(&1), Some(&Rec::default()));
        assert!(h.nodes.is_empty());
        assert_eq!(s.tx_count, 0);
        assert_eq!(s.step_at, 500);
        assert!(h.logs.is_empty());

        s.step(&mut h, 0, 999);
        assert_eq!(s.step_at, 500);
        assert_eq!(h.ask_calls, 1);
        assert!(h.nodes.is_empty());
        assert_eq!(h.my_id_calls, 2);

        s.step(&mut h, 0, 1000);
        assert_eq!(s.step_at, 1000);
        assert_eq!(h.ask_calls, 2);
        assert_eq!(h.ped_valid_calls, vec![0, 0]);
        assert!(h.nodes.is_empty());
        assert_eq!(s.tx_count, 0);
        assert_eq!(h.my_id_calls, 3);

        let mut h = Mock::new();
        h.id = 1;
        h.using_any.insert(100, None);
        let mut s = PedActivity::new();
        s.step(&mut h, 100, 500);
        assert_eq!(h.ped_valid_calls, vec![100]);
        assert_eq!(h.using_any_calls, vec![100]);
        assert_eq!(h.ask_calls, 0);
        assert!(s.broken);
        assert_eq!(s.err_count, 1);
        assert_eq!(
            h.logs,
            vec!["activity: off: IS_PED_USING_ANY_SCENARIO failed (guarded)".to_string()]
        );
        assert!(h.nodes.is_empty());
        assert_eq!(s.tx_count, 0);
        assert_eq!(s.step_at, 500);

        s.step(&mut h, 100, 1000);
        assert_eq!(h.my_id_calls, 1);
        assert_eq!(h.ask_calls, 0);
        assert_eq!(h.ped_valid_calls, vec![100]);
        assert_eq!(s.err_count, 1);
        assert!(h.nodes.is_empty());
    }

    #[test]
    fn step_phone_capture_states_faults_and_gates() {
        for state in [0i32, 4, 5, 9, 13, 14] {
            let mut h = Mock::new();
            h.id = 1;
            h.phone.insert(100, Some(state));
            let mut s = PedActivity::with_handheld(true);
            s.step(&mut h, 100, 500);
            let rec = Rec {
                kind: ACT_PHONE,
                flags: (state + 1) as u8,
                ..Rec::default()
            };
            assert_eq!(h.read_phone_calls, vec![100]);
            assert_eq!(s.sent.get(&1), Some(&rec));
            assert_eq!(s.tx_count, 1);
            assert_eq!(h.nodes, vec![(1, NODE_ACTIVITY, encode(&rec))]);
            assert_eq!(s.err_count, 0);
            assert!(h.logs.is_empty());
            assert_eq!(s.apply_count, 0);
            assert_eq!(h.using_any_calls, vec![100]);
            assert_eq!(h.ask_calls, 1);
            assert_eq!(h.version_calls, 1);
            assert_eq!(h.dead_calls, vec![100]);
            assert_eq!(h.in_veh_calls, vec![100]);
            if state == 0 {
                assert_eq!(h.ped_valid_calls, vec![100, 100]);
            }
        }

        let mut h = Mock::new();
        h.id = 1;
        h.phone.insert(100, Some(7));
        let mut s = PedActivity::with_handheld(true);
        s.step(&mut h, 100, 500);
        assert_eq!(h.read_phone_calls, vec![100]);
        assert_eq!(s.sent.get(&1), Some(&Rec::default()));
        assert!(h.nodes.is_empty());
        assert_eq!(s.tx_count, 0);
        assert!(h.logs.is_empty());
        assert_eq!(s.err_count, 0);

        let mut h = Mock::new();
        h.id = 1;
        h.phone.insert(100, None);
        let mut s = PedActivity::with_handheld(true);
        s.step(&mut h, 100, 500);
        assert_eq!(h.read_phone_calls, vec![100]);
        assert_eq!(s.err_count, 1);
        assert!(s.phone_read_fault);
        assert_eq!(
            h.logs,
            vec!["activity: local phone state read failed; phone capture stopped for this session".to_string()]
        );
        assert_eq!(s.sent.get(&1), Some(&Rec::default()));
        assert_eq!(s.tx_count, 0);
        assert!(h.nodes.is_empty());

        s.step(&mut h, 100, 1000);
        assert_eq!(h.read_phone_calls.len(), 1);
        assert_eq!(s.err_count, 1);
        assert_eq!(h.logs.len(), 1);
        assert!(h.nodes.is_empty());
        assert_eq!(s.tx_count, 0);
        assert_eq!(h.version_calls, 1);
        assert_eq!(h.ask_calls, 2);
        assert_eq!(h.dead_calls, vec![100]);
        assert_eq!(h.in_veh_calls, vec![100]);

        for kind in 0..5 {
            let mut h = Mock::new();
            h.id = 1;
            h.phone.insert(100, None);
            let mut s = if kind == 0 {
                PedActivity::new()
            } else {
                PedActivity::with_handheld(true)
            };
            if kind == 1 {
                s.phone_read_fault = true;
            }
            if kind == 2 {
                h.version = 1;
            }
            if kind == 3 {
                h.dead.insert(100, true);
            }
            if kind == 4 {
                h.in_veh.insert(100, true);
            }
            s.step(&mut h, 100, 500);
            assert!(h.read_phone_calls.is_empty(), "kind {kind}");
            assert_eq!(s.sent.get(&1), Some(&Rec::default()), "kind {kind}");
            assert_eq!(s.tx_count, 0, "kind {kind}");
            assert!(h.nodes.is_empty(), "kind {kind}");
            assert!(h.logs.is_empty(), "kind {kind}");
            assert_eq!(s.err_count, 0, "kind {kind}");
            assert_eq!(h.using_any_calls, vec![100], "kind {kind}");
            assert_eq!(h.ask_calls, 1, "kind {kind}");
            if kind == 0 {
                assert_eq!(h.version_calls, 0);
                assert!(h.dead_calls.is_empty());
                assert_eq!(h.ped_valid_calls, vec![100]);
            } else if kind == 1 {
                assert_eq!(h.version_calls, 0);
                assert!(h.dead_calls.is_empty());
                assert_eq!(h.ped_valid_calls, vec![100, 100]);
            } else if kind == 2 {
                assert_eq!(h.version_calls, 1);
                assert!(h.dead_calls.is_empty());
                assert!(h.in_veh_calls.is_empty());
                assert_eq!(h.ped_valid_calls, vec![100, 100]);
            } else if kind == 3 {
                assert_eq!(h.version_calls, 1);
                assert_eq!(h.dead_calls, vec![100]);
                assert_eq!(h.ped_valid_calls, vec![100, 100]);
                assert!(h.in_veh_calls.is_empty());
            } else {
                assert_eq!(h.version_calls, 1);
                assert_eq!(h.dead_calls, vec![100]);
                assert_eq!(h.ped_valid_calls, vec![100, 100]);
                assert_eq!(h.in_veh_calls, vec![100]);
            }
        }
    }

    #[test]
    fn step_scenario_active_hint_confirmation_and_dedup() {
        let mut h = Mock::new();
        h.id = 1;
        h.using_any.insert(100, Some(true));
        let active = 0x1234_5678u32;
        h.scenario_type.insert(100, Some(active));
        h.using_hash.insert((100, active), Some(true));
        h.phone.insert(100, Some(9));
        h.ask = ScenarioAsk {
            ped: 100,
            hash: 0xABCD,
            seq: 6,
        };
        let mut s = PedActivity::with_handheld(true);
        s.session_start_ask_seq = 5;
        s.step(&mut h, 100, 500);
        assert_eq!(h.using_any_calls, vec![100]);
        assert_eq!(h.ask_calls, 1);
        assert_eq!(h.scenario_type_calls, vec![100]);
        assert_eq!(h.using_hash_calls, vec![(100, active)]);
        assert!(h.read_phone_calls.is_empty());
        assert_eq!(h.phone.get(&100), Some(&Some(9)));
        assert_eq!(s.sent.get(&1), Some(&scenario_rec(active)));
        assert_eq!(h.nodes, vec![(1, NODE_ACTIVITY, encode(&scenario_rec(active)))]);
        assert_eq!(s.tx_count, 1);
        assert_eq!(s.rx_count, 0);
        assert_eq!(s.apply_count, 0);
        assert_eq!(s.err_count, 0);
        assert_eq!(h.logs, vec!["activity: ours: scenario 0x12345678 (read active type)"]);

        let active2 = 0x9ABC_DEF0u32;
        h.scenario_type.insert(100, Some(active2));
        h.using_hash.clear();
        h.using_hash.insert((100, active2), Some(true));
        s.step(&mut h, 100, 1000);
        assert_eq!(s.sent.get(&1), Some(&scenario_rec(active2)));
        assert_eq!(s.tx_count, 2);
        assert_eq!(h.nodes.len(), 2);
        assert_eq!(h.nodes[1], (1, NODE_ACTIVITY, encode(&scenario_rec(active2))));
        assert_eq!(h.logs.len(), 2);
        assert_eq!(h.logs[1], "activity: ours: scenario 0x9ABCDEF0 (read active type)");
        assert!(h.read_phone_calls.is_empty());

        s.step(&mut h, 100, 1500);
        assert_eq!(s.tx_count, 2);
        assert_eq!(h.nodes.len(), 2);
        assert_eq!(h.logs.len(), 2);
        assert_eq!(h.scenario_type_calls.len(), 3);

        let mut h = Mock::new();
        h.id = 1;
        h.using_any.insert(100, Some(true));
        h.scenario_type.insert(100, Some(0));
        let hint = 0xABCD_EF01u32;
        h.using_hash.insert((100, hint), Some(true));
        h.phone.insert(100, Some(9));
        h.ask = ScenarioAsk {
            ped: 100,
            hash: hint,
            seq: 6,
        };
        let mut s = PedActivity::with_handheld(true);
        s.session_start_ask_seq = 5;
        s.step(&mut h, 100, 500);
        assert_eq!(h.scenario_type_calls, vec![100]);
        assert_eq!(h.using_hash_calls, vec![(100, hint)]);
        assert!(h.read_phone_calls.is_empty());
        assert_eq!(s.sent.get(&1), Some(&scenario_rec(hint)));
        assert_eq!(h.nodes, vec![(1, NODE_ACTIVITY, encode(&scenario_rec(hint)))]);
        assert_eq!(h.logs, vec!["activity: ours: scenario 0xABCDEF01 (confirmed the resource request)"]);
        assert_eq!(s.tx_count, 1);

        let mut h = Mock::new();
        h.id = 1;
        h.using_any.insert(100, Some(true));
        let dead_active = 0xDEAD_BEEF;
        let hint = 0xCAFE_BABE;
        h.scenario_type.insert(100, Some(dead_active));
        h.using_hash.insert((100, dead_active), Some(false));
        h.using_hash.insert((100, hint), Some(true));
        h.ask = ScenarioAsk {
            ped: 100,
            hash: hint,
            seq: 6,
        };
        let mut s = PedActivity::with_handheld(true);
        s.session_start_ask_seq = 5;
        s.step(&mut h, 100, 500);
        assert_eq!(
            h.using_hash_calls,
            vec![(100, dead_active), (100, hint)]
        );
        assert_eq!(s.sent.get(&1), Some(&scenario_rec(hint)));
        assert_eq!(h.logs, vec!["activity: ours: scenario 0xCAFEBABE (confirmed the resource request)"]);
        assert_eq!(s.tx_count, 1);

        for scenario_kind in [0u32, K_NO_SCENARIO_TYPE] {
            for verdict in [Some(false), None] {
                let mut h = Mock::new();
                h.id = 1;
                h.using_any.insert(100, Some(true));
                h.scenario_type.insert(100, Some(scenario_kind));
                let hint = 0x1020_3040u32;
                h.using_hash.insert((100, hint), verdict);
                h.ask = ScenarioAsk {
                    ped: 100,
                    hash: hint,
                    seq: 6,
                };
                let mut s = PedActivity::with_handheld(true);
                s.session_start_ask_seq = 5;
                s.step(&mut h, 100, 500);
                assert_eq!(h.using_hash_calls, vec![(100, hint)]);
                assert_eq!(s.sent.get(&1), Some(&scenario_rec(0)));
                assert_eq!(h.nodes, vec![(1, NODE_ACTIVITY, vec![1, 0, 0, 0, 0, 0, 0, 0])]);
                assert_eq!(s.tx_count, 1);
                assert_eq!(
                    h.logs,
                    vec!["activity: ours: active type not confirmed: sent as hash 0"]
                );
            }
        }

        let mut h = Mock::new();
        h.id = 1;
        h.using_any.insert(100, Some(true));
        h.scenario_type.insert(100, Some(0));
        let hint = 0x1020_3040u32;
        h.using_hash.insert((100, hint), Some(true));
        h.ask = ScenarioAsk {
            ped: 100,
            hash: hint,
            seq: 6,
        };
        let mut s = PedActivity::with_handheld(true);
        s.session_start_ask_seq = 6;
        s.step(&mut h, 100, 500);
        assert!(h.using_hash_calls.is_empty());
        assert_eq!(s.sent.get(&1), Some(&scenario_rec(0)));
        assert_eq!(h.nodes, vec![(1, NODE_ACTIVITY, vec![1, 0, 0, 0, 0, 0, 0, 0])]);
        assert_eq!(s.tx_count, 1);
        assert_eq!(
            h.logs,
            vec!["activity: ours: active type not confirmed: sent as hash 0"]
        );

        let mut h = Mock::new();
        h.id = 1;
        h.using_any.insert(100, Some(true));
        h.scenario_type.insert(100, Some(0));
        let hint = 0x1020_3040u32;
        h.using_hash.insert((100, hint), Some(true));
        h.ask = ScenarioAsk {
            ped: 101,
            hash: hint,
            seq: 6,
        };
        let mut s = PedActivity::with_handheld(true);
        s.session_start_ask_seq = 5;
        s.step(&mut h, 100, 500);
        assert!(h.using_hash_calls.is_empty());
        assert_eq!(s.sent.get(&1), Some(&scenario_rec(0)));
        assert_eq!(s.tx_count, 1);
        assert_eq!(
            h.logs,
            vec!["activity: ours: active type not confirmed: sent as hash 0"]
        );

        let mut h = Mock::new();
        h.id = 1;
        h.using_any.insert(100, Some(false));
        h.ask = ScenarioAsk {
            ped: 100,
            hash: 0xABCD,
            seq: 6,
        };
        h.scenario_type.insert(100, Some(0x9999));
        let mut s = PedActivity::new();
        s.session_start_ask_seq = 5;
        s.step(&mut h, 100, 500);
        assert_eq!(h.using_any_calls, vec![100]);
        assert_eq!(h.ask_calls, 1);
        assert!(h.scenario_type_calls.is_empty());
        assert!(h.using_hash_calls.is_empty());
        assert!(h.read_phone_calls.is_empty());
        assert_eq!(s.sent.get(&1), Some(&Rec::default()));
        assert!(h.nodes.is_empty());
        assert_eq!(s.tx_count, 0);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn standard_off_and_reference_handheld_runtime_flow() {
        let phone = phone_rec(10);
        let mut h = Mock::new();
        h.id = 1;
        let mut s = PedActivity::new();
        let mut rm = Remote {
            owner: 2,
            ped: 2,
            ..Remote::default()
        };
        s.on_node(2, &encode(&phone));
        s.step(&mut h, 1, 1000);
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert!(h.read_phone_calls.is_empty());
        assert!(h.create_calls.is_empty());
        assert!(h.set_calls.is_empty());
        assert!(h.destroy_calls.is_empty());
        assert!(h.nodes.is_empty());
        assert_eq!(s.tx_count, 0);
        assert_eq!(s.apply_count, 0);
        assert_eq!(s.err_count, 0);
        assert_eq!(h.version_calls, 0);
        assert!(h.logs.is_empty());
        assert_eq!(rm.phone_copy.desired, handheld::AWAY);

        let mut h = Mock::new();
        h.id = 1;
        h.phone.insert(1, Some(9));
        let mut s = PedActivity::with_handheld(true);
        let mut rm = Remote {
            owner: 2,
            ped: 2,
            ..Remote::default()
        };
        s.on_node(2, &encode(&phone));
        s.step(&mut h, 1, 1000);
        assert_eq!(h.nodes, vec![(1, NODE_ACTIVITY, encode(&phone))]);
        assert_eq!(s.tx_count, 1);
        s.phone_remote(&mut h, 2, &mut rm, 1000);
        assert_eq!(h.create_calls, vec![(2, 9)]);
        assert_eq!(h.phone.get(&2), Some(&Some(9)));
        assert_eq!(h.read_phone_calls, vec![1, 2]);
        assert_eq!(s.apply_count, 1);
        assert_eq!(s.err_count, 0);
        assert!(h.logs.is_empty());
        assert!(rm.phone_copy.ours);

        let mut malformed = encode(&phone);
        malformed[5] = 99;
        s.on_node(2, &malformed);
        assert_eq!(s.want.get(&2), Some(&phone));
        assert_eq!(s.rx_count, 1);

        s.on_node(2, &encode(&phone_rec(14)));
        s.phone_remote(&mut h, 2, &mut rm, 1100);
        assert_eq!(h.set_calls, vec![(2, 13)]);
        assert_eq!(h.phone.get(&2), Some(&Some(13)));
        assert_eq!(h.create_calls.len(), 1);
        assert_eq!(s.apply_count, 2);
        assert_eq!(h.read_model_calls, vec![2]);
        assert!(rm.phone_copy.ours);

        h.in_veh.insert(2, true);
        s.phone_remote(&mut h, 2, &mut rm, 1110);
        assert_eq!(h.destroy_calls, vec![2]);
        assert!(!rm.phone_copy.ours);
        assert!(!s.want.contains_key(&2));
        assert_eq!(h.phone.get(&2), Some(&Some(handheld::AWAY)));
        assert_eq!(s.apply_count, 2);
        assert_eq!(s.err_count, 0);

        h.in_veh.insert(2, false);
        s.phone_remote(&mut h, 2, &mut rm, 1120);
        assert_eq!(h.create_calls.len(), 1);
        assert_eq!(h.destroy_calls.len(), 1);
        assert!(h.logs.is_empty());

        s.on_node(2, &encode(&phone));
        s.phone_remote(&mut h, 2, &mut rm, 2000);
        assert_eq!(h.create_calls, vec![(2, 9), (2, 9)]);
        assert_eq!(h.read_phone_calls, vec![1, 2, 2, 2, 2]);
        assert_eq!(h.read_model_calls, vec![2, 2]);
        assert!(rm.phone_copy.ours);
        assert_eq!(rm.phone_copy.next, 3000);

        let reads_before_suspend = h.read_phone_calls.len();
        h.orders.insert(2, false);
        s.suspend_phone(&mut h, 2, &mut rm, 2010);
        assert_eq!(h.destroy_calls.len(), 1);
        assert!(rm.phone_copy.ours);
        assert!(!s.want.contains_key(&2));
        assert_eq!(h.read_phone_calls.len(), reads_before_suspend);

        h.orders.insert(2, true);
        s.suspend_phone(&mut h, 2, &mut rm, 2020);
        assert_eq!(h.destroy_calls, vec![2, 2]);
        assert!(!rm.phone_copy.ours);
        assert_eq!(h.phone.get(&2), Some(&Some(handheld::AWAY)));
        assert_eq!(h.read_phone_calls.len(), reads_before_suspend + 1);

        let creates_before = h.create_calls.len();
        s.phone_remote(&mut h, 2, &mut rm, 2030);
        assert_eq!(h.create_calls.len(), creates_before);
        assert_eq!(s.apply_count, 3);

        s.on_node(2, &encode(&phone));
        s.phone_remote(&mut h, 2, &mut rm, 3000);
        assert_eq!(h.create_calls, vec![(2, 9), (2, 9), (2, 9)]);
        assert_eq!(h.phone.get(&2), Some(&Some(9)));
        assert!(rm.phone_copy.ours);

        h.phone.insert(2, Some(4));
        h.phone_model.insert(2, Some(K_FREE_ROAM_PHONE));
        s.release_phone(&mut h, &mut rm, 3010);
        assert_eq!(h.destroy_calls, vec![2, 2]);
        assert_eq!(h.phone.get(&2), Some(&Some(4)));
        assert!(!rm.phone_copy.ours);
        assert_eq!(s.err_count, 0);

        h.phone.insert(2, Some(handheld::AWAY));
        h.phone_model.insert(2, Some(0));
        h.version = 0;
        s.phone_remote(&mut h, 2, &mut rm, 4000);
        assert_eq!(h.create_calls.len(), 3);
        assert_eq!(s.err_count, 0);
        assert!(h.logs.is_empty());
    }

    struct LocalMock {
        version: u32,
        ped: Ped,
        phone: Option<i32>,
        loaded: Option<bool>,
        has_calls: Vec<u64>,
        request_calls: Vec<u64>,
        release_calls: Vec<u64>,
        created: Vec<(Ped, i32)>,
        changed: Vec<(Ped, i32)>,
        dropped: Vec<Ped>,
    }

    impl LocalMock {
        fn new() -> Self {
            LocalMock {
                version: K_HANDHELD_BUILD,
                ped: 9,
                phone: Some(handheld::AWAY),
                loaded: Some(false),
                has_calls: Vec::new(),
                request_calls: Vec::new(),
                release_calls: Vec::new(),
                created: Vec::new(),
                changed: Vec::new(),
                dropped: Vec::new(),
            }
        }
    }

    impl LocalPhone for LocalMock {
        fn game_version(&mut self) -> u32 {
            self.version
        }
        fn tick_count(&mut self) -> u64 {
            4444
        }
        fn player_ped(&mut self) -> Ped {
            self.ped
        }
        fn ped_valid(&mut self, ped: Ped) -> bool {
            ped != 0
        }
        fn read_phone(&mut self, _ped: Ped) -> Option<i32> {
            self.phone
        }
        fn has_model(&mut self, model: u64) -> Option<bool> {
            self.has_calls.push(model);
            self.loaded
        }
        fn request_model(&mut self, model: u64) -> bool {
            self.request_calls.push(model);
            true
        }
        fn release_model(&mut self, model: u64) -> bool {
            self.release_calls.push(model);
            true
        }
        fn create_phone(&mut self, ped: Ped, state: i32) -> bool {
            self.created.push((ped, state));
            self.phone = Some(state);
            true
        }
        fn set_phone(&mut self, ped: Ped, state: i32) -> bool {
            self.changed.push((ped, state));
            self.phone = Some(state);
            true
        }
        fn destroy_phone(&mut self, ped: Ped) -> bool {
            self.dropped.push(ped);
            self.phone = Some(handheld::AWAY);
            true
        }
    }

    #[test]
    fn free_local_phone_loads_model_then_makes_changes_and_drops() {
        let mut h = LocalMock::new();
        let mut requested = 0;
        assert_eq!(local_phone(&mut h, &mut requested, 9), Some("loading"));
        assert_eq!(h.has_calls, vec![K_FREE_ROAM_PHONE]);
        assert_eq!(h.request_calls, vec![K_FREE_ROAM_PHONE]);
        assert_eq!(requested, 4444);
        assert_eq!(local_phone(&mut h, &mut requested, 9), Some("loading"));
        assert_eq!(h.request_calls.len(), 1);
        h.loaded = Some(true);
        assert_eq!(local_phone(&mut h, &mut requested, 9), None);
        assert_eq!(h.created, vec![(9, 9)]);
        assert_eq!(local_phone(&mut h, &mut requested, 9), None);
        assert_eq!(local_phone(&mut h, &mut requested, 14), None);
        assert_eq!(h.changed, vec![(9, 14)]);
        assert_eq!(local_phone(&mut h, &mut requested, handheld::AWAY), None);
        assert_eq!(h.dropped, vec![9]);
        assert_eq!(h.release_calls, vec![K_FREE_ROAM_PHONE]);
        assert_eq!(requested, 0);
        h.loaded = None;
        h.phone = Some(handheld::AWAY);
        assert_eq!(
            local_phone(&mut h, &mut requested, 9),
            Some("the model cannot be checked")
        );
        h.ped = 0;
        assert_eq!(local_phone(&mut h, &mut requested, 9), Some("no ped"));
    }
}
