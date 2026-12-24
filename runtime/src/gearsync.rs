use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::arm;
use crate::gear;
use crate::wire::ENTITY_PLAYER;

pub type Ped = u64;

pub const K_GUID_AT_ATTACH_POINT: u64 = 0xA71A_DD9A_96D6_1DDE;
pub const K_SHOW_ATTACH_POINT: u64 = 0xA3F3_68F3_981D_E533;
pub const ATTACH_READ_MS: u64 = 1000;
pub const ATTACH_REPORT_MS: u64 = 30000;
pub const ATTACH_LINES: u32 = 200;

pub fn often(n: u32) -> bool {
    n <= 8 || (n & (n - 1)) == 0
}

pub fn loadout_on() -> bool {
    true
}

pub fn gadget_on() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remote {
    pub kind: u8,
    pub spawned: bool,
    pub stale: bool,
    pub dead: bool,
    pub ped: Ped,
    pub name: String,
    pub model: u64,
    pub weapon: u64,
    pub veh_net: u16,
}

impl Default for Remote {
    fn default() -> Self {
        Remote {
            kind: ENTITY_PLAYER,
            spawned: false,
            stale: false,
            dead: false,
            ped: 0,
            name: String::new(),
            model: 0,
            weapon: 0,
            veh_net: 0,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Theirs {
    pub stow: gear::Stow,
    pub gadget: gear::Copy,
    pub have_gadget: bool,
    pub point: gear::Pointing,
    pub point_wanted: bool,
    pub point_gave_up: bool,
    pub point_at: [f32; 3],
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn now_ms(&mut self) -> u64;
    fn log(&mut self, line: String);
    fn push_node(&mut self, to: u16, node: u8, data: Vec<u8>);

    fn body_weapons(&mut self) -> bool;
    fn body_points_all(&mut self) -> bool;
    fn point_key(&mut self) -> i32;
    fn game_in_front(&mut self) -> bool;
    fn ui_typing(&mut self) -> bool;
    fn menu_open(&mut self) -> bool;
    fn key_down(&mut self, vk: i32) -> bool;
    fn player_index(&mut self) -> i32;
    fn is_player_free_aiming(&mut self, player: i32) -> bool;
    fn aim_point(&mut self) -> [f32; 3];

    fn native_exists(&mut self, hash: u64) -> bool;
    fn ped_exists(&mut self, ped: Ped) -> bool;
    fn ped_valid(&mut self, ped: Ped) -> bool;
    fn entity_dead(&mut self, entity: Ped) -> bool;
    fn ped_in_any_vehicle(&mut self, ped: Ped) -> bool;
    fn ped_ragdoll(&mut self, ped: Ped) -> bool;
    fn model_of(&mut self, ped: Ped) -> u64;
    fn ped_id(&mut self, ped: Ped) -> u32;

    fn call_bool_ped(&mut self, hash: u64, ped: Ped) -> i32;
    fn weapon_object(&mut self, ped: Ped) -> Option<u64>;
    fn entity_valid(&mut self, entity: u64) -> bool;
    fn resolve_entity(&mut self, entity: u64) -> u64;
    fn light_read(&mut self, entity: u64) -> i32;
    fn light_write(&mut self, entity: u64, on: bool) -> bool;
    fn item_state(&mut self, ped: Ped) -> u32;
    fn item_running(&mut self, ped: Ped) -> i32;
    fn set_item_state(&mut self, ped: Ped, state: u32) -> bool;
    fn guarded_guid_at(&mut self, ped: Ped, point: i32, which: bool) -> Option<bool>;
    fn show_attach_point(&mut self, ped: Ped, point: i32) -> bool;
    fn request_dict(&mut self, dict: u32) -> bool;
    fn dict_loaded(&mut self, dict: u32) -> bool;
    fn play_scripted(&mut self, ped: Ped, block: &[u8; gear::K_POINT_BLOCK]) -> bool;
    fn playing_anim(&mut self, ped: Ped, dict: u32, clip: u32) -> i32;
    fn stop_anim(&mut self, ped: Ped, dict: u32, clip: u32) -> bool;
    fn arm_at(&mut self, ped: Ped, x: f32, y: f32, z: f32) -> bool;

    fn wsync_on(&mut self) -> bool;
    fn inventory_of(&mut self, ped_id: u32) -> u64;
    fn each_item_hashes(&mut self, inv: u64) -> Option<Vec<u32>>;
    fn weapon_exists(&mut self, hash: u32) -> bool;
    fn find_item(&mut self, inv: u64, hash: u32) -> bool;
    fn add_weapon_item(&mut self, inv: u64, hash: u32, ammo: u32) -> bool;
    fn remotes(&mut self) -> Vec<(u16, Remote)>;
}

pub fn mask_text(m: u32) -> String {
    let mut s = String::new();
    for i in 0..gear::ATTACH_POINTS {
        if (m & (1u32 << i as u32)) != 0 {
            if !s.is_empty() {
                s.push(',');
            }
            s.push_str(&i.to_string());
        }
    }
    if s.is_empty() {
        "none".to_string()
    } else {
        s
    }
}

pub fn hashes(w: &[u32]) -> String {
    if w.is_empty() {
        return "none".to_string();
    }
    w.iter()
        .map(|h| format!("0x{:08X}", h))
        .collect::<Vec<String>>()
        .join(" ")
}

pub fn attach_mask<H: Host>(host: &mut H, ped: Ped) -> Option<(u32, u32)> {
    let mut a = 0u32;
    let mut b = 0u32;
    for i in 0..gear::ATTACH_POINTS {
        let x = host.guarded_guid_at(ped, i, false)?;
        let y = host.guarded_guid_at(ped, i, true)?;
        if x {
            a |= 1u32 << i as u32;
        }
        if y {
            b |= 1u32 << i as u32;
        }
    }
    Some((a, b))
}

pub fn read_carried<H: Host>(host: &mut H, me: Ped) -> Option<Vec<u32>> {
    if !host.wsync_on() {
        return None;
    }
    let pid = host.ped_id(me);
    let inv = host.inventory_of(pid);
    if inv == 0 {
        return None;
    }
    let hashes = host.each_item_hashes(inv)?;
    let mut out = Vec::new();
    for h in hashes {
        if arm::normalize(h as u64) != 0 && host.weapon_exists(h) {
            out.push(h);
        }
    }
    Some(out)
}

#[derive(Debug, Clone)]
pub struct GearSync {
    pub theirs: BTreeMap<u16, Theirs>,
    pub loadout: gear::Sender,
    pub use_sent: gear::Use,
    pub use_sent_once: bool,
    pub use_read_at: u64,
    pub point_sent: gear::PointSender,
    pub my_point: gear::Pointing,
    pub key_held: bool,
    pub body_ok: i32,
    pub gives: u32,
    pub give_refused: u32,
    pub point_replays: u32,
    pub loadout_off_said: bool,
    pub drift_said: bool,
    pub item_said: bool,
    pub arm_fault_said: bool,
    pub attach_next: u64,
    pub attach_last_a: u32,
    pub attach_last_b: u32,
    pub attach_broken: bool,
    pub attach_lines: u32,
    pub attach_read_at: u64,
}

impl Default for GearSync {
    fn default() -> Self {
        Self::new()
    }
}

impl GearSync {
    pub fn new() -> Self {
        GearSync {
            theirs: BTreeMap::new(),
            loadout: gear::Sender::default(),
            use_sent: gear::Use::default(),
            use_sent_once: false,
            use_read_at: 0,
            point_sent: gear::PointSender::default(),
            my_point: gear::Pointing::default(),
            key_held: false,
            body_ok: -1,
            gives: 0,
            give_refused: 0,
            point_replays: 0,
            loadout_off_said: false,
            drift_said: false,
            item_said: false,
            arm_fault_said: false,
            attach_next: 0,
            attach_last_a: u32::MAX,
            attach_last_b: u32::MAX,
            attach_broken: false,
            attach_lines: 0,
            attach_read_at: 0,
        }
    }

    pub fn binoculars_up<H: Host>(&mut self, host: &mut H, me: Ped, weapon: u64) -> bool {
        gadget_on()
            && weapon as u32 == gear::K_BINOCULARS
            && host.call_bool_ped(gear::K_AIM_RAISED, me) == 1
    }

    pub fn loadout_ours<H: Host>(
        &mut self,
        host: &mut H,
        me: Ped,
        now: u64,
        connected: bool,
    ) {
        if !connected || !self.loadout.due(now) {
            return;
        }
        let w = read_carried(host, me);
        if w.is_none() && !self.loadout_off_said {
            self.loadout_off_said = true;
            host.log(
                "gear: our weapons cannot be read (this build's inventory is not the dump's): no LOADOUT sent"
                    .to_string(),
            );
        }
        if !self.loadout.read(now, w.as_deref()) {
            return;
        }
        let id = host.my_id() as u16;
        host.push_node(
            id,
            gear::NODE_LOADOUT,
            gear::write_loadout(&self.loadout.last),
        );
        host.log(format!(
            "gear: we carry {} weapons: {}; sent",
            self.loadout.last.len(),
            hashes(&self.loadout.last)
        ));
    }

    pub fn loadout_theirs<H: Host>(
        &mut self,
        host: &mut H,
        id: u16,
        rm: &Remote,
        t: &mut Theirs,
        now: u64,
    ) {
        if t.stow.gen == 0 || !host.wsync_on() {
            return;
        }
        let pid = host.ped_id(rm.ped);
        if pid == 0 {
            return;
        }
        t.stow.copy_is(pid as u64);
        let inv = host.inventory_of(pid);
        if inv == 0 {
            return;
        }
        let want = t.stow.want.clone();
        let mut which = 0usize;
        let host_cell = RefCell::new(host);
        let act = t
            .stow
            .step(now, |i| host_cell.borrow_mut().find_item(inv, want[i]), &mut which);
        let host = host_cell.into_inner();
        match act {
            gear::Act::Give => {
                let h = t.stow.want[which];
                let mut took = false;
                for k in 0..arm::GIVE_AMMO.len() {
                    if took {
                        break;
                    }
                    took = host.add_weapon_item(inv, h, arm::GIVE_AMMO[k]);
                }
                self.gives += 1;
                if !took {
                    self.give_refused += 1;
                }
                if often(self.gives) || !took {
                    host.log(format!(
                        "gear: player {} ({}): 0x{:08X} given to its copy to carry ({}; {} given, {} refused so far)",
                        id,
                        rm.name,
                        h,
                        if took {
                            "the inventory took it"
                        } else {
                            "the inventory refused it"
                        },
                        self.gives,
                        self.give_refused
                    ));
                }
            }
            gear::Act::Body => {
                if host.body_weapons() {
                    if self.body_ok < 0 {
                        self.body_ok = if host.native_exists(K_SHOW_ATTACH_POINT) {
                            1
                        } else {
                            0
                        };
                        if self.body_ok == 0 {
                            host.log(
                                "gear: _SET_PED_WEAPON_ATTACH_POINT_VISIBILITY is not in this game: carried weapons are not shown on the body"
                                    .to_string(),
                            );
                        }
                    }
                    if self.body_ok != 0 {
                        let mut made = 0i32;
                        let mut calls = 0i32;
                        if host.body_points_all() {
                            for p in 0..gear::ATTACH_POINTS {
                                calls += 1;
                                if host.show_attach_point(rm.ped, p) {
                                    made += 1;
                                }
                            }
                        } else {
                            for &p in gear::BODY_POINTS.iter() {
                                calls += 1;
                                if host.show_attach_point(rm.ped, p) {
                                    made += 1;
                                }
                            }
                        }
                        let read = attach_mask(host, rm.ped);
                        let text = match read {
                            Some((a, b)) => format!("{} / {}", mask_text(a), mask_text(b)),
                            None => "? / ?".to_string(),
                        };
                        host.log(format!(
                            "gear: player {} ({}): its copy's body attach points shown ({} of {} calls made); points holding a weapon: {}",
                            id, rm.name, made, calls, text
                        ));
                    }
                }
            }
            gear::Act::Done => {
                let failed = t.stow.failed();
                let extra = if failed != 0 {
                    format!(" but {} (the game would not take them)", failed)
                } else {
                    String::new()
                };
                host.log(format!(
                    "gear: player {} ({}): its copy carries its {} weapons{}",
                    id,
                    rm.name,
                    t.stow.want.len(),
                    extra
                ));
            }
            gear::Act::None => {}
        }
    }

    pub fn attach_report<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        if self.attach_broken || !host.body_weapons() || self.attach_lines >= ATTACH_LINES {
            return;
        }
        if now.wrapping_sub(self.attach_read_at) < ATTACH_READ_MS {
            return;
        }
        self.attach_read_at = now;
        let (a, b) = match attach_mask(host, me) {
            Some(m) => m,
            None => {
                self.attach_broken = true;
                host.log(
                    "gear: GET_PED_WEAPON_GUID_AT_ATTACH_POINT failed (guarded): attach points not reported"
                        .to_string(),
                );
                return;
            }
        };
        let changed = a != self.attach_last_a || b != self.attach_last_b;
        if !changed && now < self.attach_next {
            return;
        }
        self.attach_next = now + ATTACH_REPORT_MS;
        self.attach_last_a = a;
        self.attach_last_b = b;
        self.attach_lines += 1;
        let mut theirs = String::new();
        let mut remotes: BTreeMap<u16, Remote> = host.remotes().into_iter().collect();
        for (_, rm) in remotes.iter_mut() {
            if rm.kind != ENTITY_PLAYER || !rm.spawned || rm.stale || !host.ped_exists(rm.ped) {
                continue;
            }
            if let Some((ca, cb)) = attach_mask(host, rm.ped) {
                theirs.push_str(&format!(
                    "; {}'s copy {} / {}",
                    rm.name,
                    mask_text(ca),
                    mask_text(cb)
                ));
            }
        }
        host.log(format!(
            "gear: attach points holding a weapon (slot 0 / slot 1): ours {} / {}{}",
            mask_text(a),
            mask_text(b),
            theirs
        ));
    }

    pub fn gadget_ours<H: Host>(
        &mut self,
        host: &mut H,
        me: Ped,
        weapon: u64,
        now: u64,
        connected: bool,
    ) {
        if !connected || now.wrapping_sub(self.use_read_at) < gear::GADGET_READ_MS {
            return;
        }
        self.use_read_at = now;
        let mut u = gear::Use {
            weapon: weapon as u32,
            ..gear::Use::default()
        };
        if u.weapon == gear::K_FLASHLIGHT {
            if let Some(o) = host.weapon_object(me) {
                if host.entity_valid(o) {
                    u.light = host.light_read(o) == 1;
                }
            }
        }
        if u.weapon == gear::K_ROD {
            u.item_state = host.item_state(me);
        }
        let u = gear::sendable(&u);
        if self.use_sent_once && u == self.use_sent {
            return;
        }
        let id = host.my_id() as u16;
        host.push_node(id, gear::NODE_GADGET, gear::write_gadget(&u));
        if u.weapon != 0 || self.use_sent_once {
            let light = if u.weapon == gear::K_FLASHLIGHT {
                if u.light {
                    "lit"
                } else {
                    "dark"
                }
            } else {
                ""
            };
            let comma = if u.weapon == gear::K_FLASHLIGHT {
                ","
            } else {
                ""
            };
            host.log(format!(
                "gear: our {}: {}{}, item state 0x{:08X}; sent",
                gear::gadget_name(u.weapon),
                light,
                comma,
                u.item_state
            ));
        }
        self.use_sent = u;
        self.use_sent_once = true;
    }

    pub fn gadget_theirs<H: Host>(
        &mut self,
        host: &mut H,
        id: u16,
        rm: &Remote,
        t: &mut Theirs,
        now: u64,
    ) {
        if !t.have_gadget || !t.gadget.due(now) {
            return;
        }
        t.gadget.checked = now;
        if arm::normalize(rm.weapon) != t.gadget.want.weapon {
            return;
        }
        if t.gadget.want.weapon == gear::K_FLASHLIGHT {
            if let Some(o) = host.weapon_object(rm.ped) {
                if host.entity_valid(o) {
                    let key = host.resolve_entity(o);
                    let mut set = t.gadget.light_to_set(key);
                    if set < 0 && t.gadget.drifted(key, host.light_read(o)) {
                        set = if t.gadget.want.light { 1 } else { 0 };
                        if !self.drift_said {
                            self.drift_said = true;
                            host.log(
                                "gear: the game turned a copy's flashlight back: set again (said once)"
                                    .to_string(),
                            );
                        }
                    }
                    if set >= 0 && host.light_write(o, set == 1) {
                        t.gadget.light_set(key, set == 1);
                        host.log(format!(
                            "gear: player {} ({}): its copy's flashlight {}",
                            id,
                            rm.name,
                            if set != 0 { "lit" } else { "put out" }
                        ));
                    }
                }
            }
        }
        let item_pending = t.gadget.item_pending(now);
        if item_pending
            && host.item_running(rm.ped) == 1
            && host.set_item_state(rm.ped, t.gadget.want.item_state)
        {
            t.gadget.item_applied = t.gadget.want.item_state;
            host.log(format!(
                "gear: player {} ({}): its copy's {} set to item state 0x{:08X}",
                id,
                rm.name,
                gear::gadget_name(t.gadget.want.weapon),
                t.gadget.want.item_state
            ));
        } else if item_pending && !self.item_said {
            self.item_said = true;
            host.log(format!(
                "gear: a copy holding the {} runs no item interaction: its stage (0x{:08X}) waits (no way is known to start one; said once)",
                gear::gadget_name(t.gadget.want.weapon),
                t.gadget.want.item_state
            ));
        }
    }

    pub fn point_step<H: Host>(
        &mut self,
        host: &mut H,
        ped: Ped,
        p: &mut gear::Pointing,
        model: u64,
        now: u64,
        who: &str,
    ) -> bool {
        let pid = if host.ped_valid(ped) {
            host.ped_id(ped)
        } else {
            0
        };
        let loaded = p.dict != 0 && host.dict_loaded(p.dict);
        let act = p.step(now, if pid != 0 { pid as u64 } else { 1 }, loaded);
        match act {
            gear::PointAct::Request => {
                let c = gear::point_clip(model, host.call_bool_ped(gear::K_IS_MALE, ped) != 0);
                p.dict = gear::joaat(c.dict);
                p.clip = gear::joaat(c.clip);
                host.request_dict(p.dict);
            }
            gear::PointAct::Play => {
                let block = gear::point_params(p.dict, p.clip);
                host.play_scripted(ped, &block);
                host.log(format!(
                    "gear: {} points (gesture 0x{:08X}/0x{:08X})",
                    who, p.dict, p.clip
                ));
            }
            gear::PointAct::ReplayCheck => {
                if host.playing_anim(ped, p.dict, p.clip) == 0 {
                    let block = gear::point_params(p.dict, p.clip);
                    host.play_scripted(ped, &block);
                    self.point_replays += 1;
                    if self.point_replays == 1 {
                        host.log(
                            "gear: a pointing gesture stopped playing (a walk order, a weapon): played again (said once)"
                                .to_string(),
                        );
                    }
                }
            }
            gear::PointAct::Stop => {
                host.stop_anim(ped, p.dict, p.clip);
                host.log(format!("gear: {} stops pointing", who));
            }
            gear::PointAct::GiveUp => {
                host.log(format!(
                    "gear: the pointing gesture 0x{:08X} did not load in 8 s for {}: not played",
                    p.dict, who
                ));
                return false;
            }
            gear::PointAct::None => {}
        }
        if p.started && p.on && !host.arm_at(ped, p.at[0], p.at[1], p.at[2]) && !self.arm_fault_said
        {
            self.arm_fault_said = true;
            host.log(
                "gear: SET_IK_TARGET faulted (guarded): the pointing arm is not turned to the spot"
                    .to_string(),
            );
        }
        true
    }

    pub fn point_ours<H: Host>(&mut self, host: &mut H, me: Ped, now: u64, connected: bool) {
        let point_key = host.point_key();
        let point_on = point_key != 0;
        if !point_on && !self.my_point.started && !self.point_sent.sent_on {
            return;
        }
        let key = point_on
            && host.game_in_front()
            && !host.ui_typing()
            && !host.menu_open()
            && host.key_down(point_key);
        self.key_held = key && (self.key_held || (!host.ui_typing() && !host.menu_open()));
        let player = host.player_index();
        let may = self.key_held
            && host.ped_valid(me)
            && !host.entity_dead(me)
            && !host.ped_in_any_vehicle(me)
            && !host.ped_ragdoll(me)
            && !host.is_player_free_aiming(player);
        let mut at = [0.0f32; 3];
        if may {
            at = host.aim_point();
        }
        if !self.my_point.on && !may && !self.my_point.started && !self.point_sent.sent_on {
            return;
        }
        self.my_point.on = may;
        self.my_point.at = at;
        let model = host.model_of(me);
        let mut p = std::mem::take(&mut self.my_point);
        let ok = self.point_step(host, me, &mut p, model, now, "we");
        self.my_point = p;
        if !ok {
            self.my_point.on = false;
        }
        if connected && self.point_sent.due(self.my_point.on, at, now) {
            let id = host.my_id() as u16;
            host.push_node(id, gear::NODE_POINT, gear::write_point(self.my_point.on, at));
            self.point_sent.sent(self.my_point.on, at, now);
        }
    }

    pub fn point_theirs<H: Host>(
        &mut self,
        host: &mut H,
        id: u16,
        rm: &Remote,
        t: &mut Theirs,
        now: u64,
    ) {
        let on = t.point_wanted && !t.point_gave_up && rm.veh_net == 0 && !rm.dead;
        if !on && !t.point.started {
            t.point.on = false;
            return;
        }
        t.point.on = on;
        t.point.at = t.point_at;
        let who = format!("player {}'s copy", id);
        if !self.point_step(host, rm.ped, &mut t.point, rm.model, now, &who) {
            t.point_gave_up = true;
        }
    }

    pub fn on_node<H: Host>(&mut self, host: &mut H, from: u16, node: u8, d: &[u8]) -> bool {
        if node != gear::NODE_LOADOUT && node != gear::NODE_GADGET && node != gear::NODE_POINT {
            return false;
        }
        let t = self.theirs.entry(from).or_default();
        if node == gear::NODE_LOADOUT {
            if let Some(w) = gear::read_loadout(d) {
                if t.stow.set(&w) {
                    host.log(format!(
                        "gear: player {} carries {} weapons: {}{}",
                        from,
                        w.len(),
                        hashes(&w),
                        if loadout_on() {
                            ""
                        } else {
                            " (loadout_sync=0: not given)"
                        }
                    ));
                }
            }
        } else if node == gear::NODE_GADGET {
            if let Some(u) = gear::read_gadget(d) {
                if !t.have_gadget || u != t.gadget.want {
                    if u.weapon != 0 {
                        host.log(format!(
                            "gear: player {}'s {}: {} item state 0x{:08X}",
                            from,
                            gear::gadget_name(u.weapon),
                            if u.light { "lit," } else { "" },
                            u.item_state
                        ));
                    }
                }
                let now = host.now_ms();
                t.gadget.set(u, now);
                t.have_gadget = true;
            }
        } else if let Some((on, at)) = gear::read_point(d) {
            if on != t.point_wanted {
                t.point_gave_up = false;
            }
            t.point_wanted = on;
            if on {
                t.point_at = at;
            }
        }
        true
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: Ped, weapon: u64, now: u64) {
        let connected = host.my_id() >= 0;
        if loadout_on() {
            self.loadout_ours(host, me, now, connected);
        }
        if gadget_on() {
            self.gadget_ours(host, me, weapon, now, connected);
        }
        self.point_ours(host, me, now, connected);
        if loadout_on() {
            self.attach_report(host, me, now);
        }
        if self.theirs.is_empty() {
            return;
        }
        let remotes: BTreeMap<u16, Remote> = host.remotes().into_iter().collect();
        let ids: Vec<u16> = self.theirs.keys().copied().collect();
        for id in ids {
            let Some(rm) = remotes.get(&id) else {
                self.theirs.remove(&id);
                continue;
            };
            let Some(mut t) = self.theirs.remove(&id) else {
                continue;
            };
            let here = rm.kind == ENTITY_PLAYER
                && rm.spawned
                && !rm.stale
                && host.ped_exists(rm.ped);
            if here {
                if loadout_on() && !rm.dead {
                    self.loadout_theirs(host, id, rm, &mut t, now);
                }
                if gadget_on() && !rm.dead && rm.veh_net == 0 {
                    self.gadget_theirs(host, id, rm, &mut t, now);
                }
                self.point_theirs(host, id, rm, &mut t, now);
            }
            self.theirs.insert(id, t);
        }
    }

    pub fn hello(&mut self) {
        self.loadout.reset();
        self.use_sent = gear::Use::default();
        self.use_sent_once = false;
        self.point_sent.reset();
        self.theirs.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    const ME: Ped = 0x1000;

    struct Mock {
        id: i32,
        now: u64,
        logs: Vec<String>,
        nodes: Vec<(u16, u8, Vec<u8>)>,
        body_weapons: bool,
        body_points_all: bool,
        point_key: i32,
        game_in_front: bool,
        typing: bool,
        menu: bool,
        key_down: bool,
        player: i32,
        free_aiming: bool,
        aim: [f32; 3],
        player_index_calls: i32,
        aim_calls: i32,
        native: BTreeMap<u64, bool>,
        native_calls: Vec<u64>,
        exists: BTreeMap<Ped, bool>,
        valid: BTreeMap<Ped, bool>,
        dead: BTreeMap<Ped, bool>,
        in_veh: BTreeMap<Ped, bool>,
        ragdoll: BTreeMap<Ped, bool>,
        model: BTreeMap<Ped, u64>,
        model_calls: Vec<Ped>,
        ped_ids: BTreeMap<Ped, u32>,
        call_bool: BTreeMap<u64, i32>,
        weapon_obj: BTreeMap<Ped, Option<u64>>,
        weapon_obj_calls: Vec<Ped>,
        entity_valid: BTreeMap<u64, bool>,
        resolve: BTreeMap<u64, u64>,
        light_reads: BTreeMap<u64, i32>,
        light_writes: Vec<(u64, bool)>,
        light_write_ok: bool,
        item_states: BTreeMap<Ped, u32>,
        item_running: BTreeMap<Ped, i32>,
        set_item_ok: bool,
        set_item_calls: Vec<(Ped, u32)>,
        guid: BTreeMap<(Ped, i32, bool), bool>,
        guid_calls: Vec<(Ped, i32, bool)>,
        guid_fail: Option<(Ped, i32, bool)>,
        show_calls: Vec<(Ped, i32)>,
        show_fail: BTreeSet<(Ped, i32)>,
        request_dicts: Vec<u32>,
        dict_loaded: BTreeMap<u32, bool>,
        dict_loaded_calls: Vec<u32>,
        play_blocks: Vec<(Ped, Vec<u8>)>,
        playing: BTreeMap<(Ped, u32, u32), i32>,
        playing_calls: Vec<(Ped, u32, u32)>,
        stops: Vec<(Ped, u32, u32)>,
        arm_calls: Vec<(Ped, f32, f32, f32)>,
        arm_ok: bool,
        wsync_on: bool,
        inventory: BTreeMap<u32, u64>,
        inventory_calls: Vec<u32>,
        item_hashes: BTreeMap<u64, Option<Vec<u32>>>,
        weapon_exists: BTreeSet<u32>,
        weapon_exists_calls: Vec<u32>,
        found: BTreeSet<(u64, u32)>,
        find_calls: Vec<(u64, u32)>,
        add_calls: Vec<(u64, u32, u32)>,
        add_fail: BTreeSet<u32>,
        remotes: Vec<(u16, Remote)>,
        remotes_calls: u32,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                now: 0,
                logs: Vec::new(),
                nodes: Vec::new(),
                body_weapons: true,
                body_points_all: true,
                point_key: 0,
                game_in_front: true,
                typing: false,
                menu: false,
                key_down: false,
                player: 1,
                free_aiming: false,
                aim: [0.0; 3],
                player_index_calls: 0,
                aim_calls: 0,
                native: BTreeMap::new(),
                native_calls: Vec::new(),
                exists: BTreeMap::new(),
                valid: BTreeMap::new(),
                dead: BTreeMap::new(),
                in_veh: BTreeMap::new(),
                ragdoll: BTreeMap::new(),
                model: BTreeMap::new(),
                model_calls: Vec::new(),
                ped_ids: BTreeMap::new(),
                call_bool: BTreeMap::new(),
                weapon_obj: BTreeMap::new(),
                weapon_obj_calls: Vec::new(),
                entity_valid: BTreeMap::new(),
                resolve: BTreeMap::new(),
                light_reads: BTreeMap::new(),
                light_writes: Vec::new(),
                light_write_ok: true,
                item_states: BTreeMap::new(),
                item_running: BTreeMap::new(),
                set_item_ok: true,
                set_item_calls: Vec::new(),
                guid: BTreeMap::new(),
                guid_calls: Vec::new(),
                guid_fail: None,
                show_calls: Vec::new(),
                show_fail: BTreeSet::new(),
                request_dicts: Vec::new(),
                dict_loaded: BTreeMap::new(),
                dict_loaded_calls: Vec::new(),
                play_blocks: Vec::new(),
                playing: BTreeMap::new(),
                playing_calls: Vec::new(),
                stops: Vec::new(),
                arm_calls: Vec::new(),
                arm_ok: true,
                wsync_on: true,
                inventory: BTreeMap::new(),
                inventory_calls: Vec::new(),
                item_hashes: BTreeMap::new(),
                weapon_exists: BTreeSet::new(),
                weapon_exists_calls: Vec::new(),
                found: BTreeSet::new(),
                find_calls: Vec::new(),
                add_calls: Vec::new(),
                add_fail: BTreeSet::new(),
                remotes: Vec::new(),
                remotes_calls: 0,
            }
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.id
        }
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn push_node(&mut self, to: u16, node: u8, data: Vec<u8>) {
            self.nodes.push((to, node, data));
        }
        fn body_weapons(&mut self) -> bool {
            self.body_weapons
        }
        fn body_points_all(&mut self) -> bool {
            self.body_points_all
        }
        fn point_key(&mut self) -> i32 {
            self.point_key
        }
        fn game_in_front(&mut self) -> bool {
            self.game_in_front
        }
        fn ui_typing(&mut self) -> bool {
            self.typing
        }
        fn menu_open(&mut self) -> bool {
            self.menu
        }
        fn key_down(&mut self, _vk: i32) -> bool {
            self.key_down
        }
        fn player_index(&mut self) -> i32 {
            self.player_index_calls += 1;
            self.player
        }
        fn is_player_free_aiming(&mut self, _player: i32) -> bool {
            self.free_aiming
        }
        fn aim_point(&mut self) -> [f32; 3] {
            self.aim_calls += 1;
            self.aim
        }
        fn native_exists(&mut self, hash: u64) -> bool {
            self.native_calls.push(hash);
            self.native.get(&hash).copied().unwrap_or(false)
        }
        fn ped_exists(&mut self, ped: Ped) -> bool {
            self.exists.get(&ped).copied().unwrap_or(ped != 0)
        }
        fn ped_valid(&mut self, ped: Ped) -> bool {
            self.valid.get(&ped).copied().unwrap_or(ped != 0)
        }
        fn entity_dead(&mut self, entity: Ped) -> bool {
            self.dead.get(&entity).copied().unwrap_or(false)
        }
        fn ped_in_any_vehicle(&mut self, ped: Ped) -> bool {
            self.in_veh.get(&ped).copied().unwrap_or(false)
        }
        fn ped_ragdoll(&mut self, ped: Ped) -> bool {
            self.ragdoll.get(&ped).copied().unwrap_or(false)
        }
        fn model_of(&mut self, ped: Ped) -> u64 {
            self.model_calls.push(ped);
            self.model.get(&ped).copied().unwrap_or(0)
        }
        fn ped_id(&mut self, ped: Ped) -> u32 {
            self.ped_ids.get(&ped).copied().unwrap_or(0)
        }
        fn call_bool_ped(&mut self, hash: u64, _ped: Ped) -> i32 {
            self.call_bool.get(&hash).copied().unwrap_or(if hash == gear::K_IS_MALE {
                1
            } else {
                0
            })
        }
        fn weapon_object(&mut self, ped: Ped) -> Option<u64> {
            self.weapon_obj_calls.push(ped);
            self.weapon_obj.get(&ped).copied().flatten()
        }
        fn entity_valid(&mut self, entity: u64) -> bool {
            self.entity_valid
                .get(&entity)
                .copied()
                .unwrap_or(entity != 0)
        }
        fn resolve_entity(&mut self, entity: u64) -> u64 {
            self.resolve.get(&entity).copied().unwrap_or(entity)
        }
        fn light_read(&mut self, entity: u64) -> i32 {
            self.light_reads.get(&entity).copied().unwrap_or(0)
        }
        fn light_write(&mut self, entity: u64, on: bool) -> bool {
            self.light_writes.push((entity, on));
            self.light_write_ok
        }
        fn item_state(&mut self, ped: Ped) -> u32 {
            self.item_states.get(&ped).copied().unwrap_or(0)
        }
        fn item_running(&mut self, ped: Ped) -> i32 {
            self.item_running.get(&ped).copied().unwrap_or(0)
        }
        fn set_item_state(&mut self, ped: Ped, state: u32) -> bool {
            self.set_item_calls.push((ped, state));
            self.set_item_ok
        }
        fn guarded_guid_at(&mut self, ped: Ped, point: i32, which: bool) -> Option<bool> {
            let key = (ped, point, which);
            self.guid_calls.push(key);
            if self.guid_fail == Some(key) {
                return None;
            }
            Some(self.guid.get(&key).copied().unwrap_or(false))
        }
        fn show_attach_point(&mut self, ped: Ped, point: i32) -> bool {
            self.show_calls.push((ped, point));
            !self.show_fail.contains(&(ped, point))
        }
        fn request_dict(&mut self, dict: u32) -> bool {
            self.request_dicts.push(dict);
            true
        }
        fn dict_loaded(&mut self, dict: u32) -> bool {
            self.dict_loaded_calls.push(dict);
            self.dict_loaded.get(&dict).copied().unwrap_or(false)
        }
        fn play_scripted(&mut self, ped: Ped, block: &[u8; gear::K_POINT_BLOCK]) -> bool {
            self.play_blocks.push((ped, block.to_vec()));
            true
        }
        fn playing_anim(&mut self, ped: Ped, dict: u32, clip: u32) -> i32 {
            self.playing_calls.push((ped, dict, clip));
            self.playing.get(&(ped, dict, clip)).copied().unwrap_or(1)
        }
        fn stop_anim(&mut self, ped: Ped, dict: u32, clip: u32) -> bool {
            self.stops.push((ped, dict, clip));
            true
        }
        fn arm_at(&mut self, ped: Ped, x: f32, y: f32, z: f32) -> bool {
            self.arm_calls.push((ped, x, y, z));
            self.arm_ok
        }
        fn wsync_on(&mut self) -> bool {
            self.wsync_on
        }
        fn inventory_of(&mut self, ped_id: u32) -> u64 {
            self.inventory_calls.push(ped_id);
            if ped_id == 0 {
                0
            } else {
                self.inventory.get(&ped_id).copied().unwrap_or(0)
            }
        }
        fn each_item_hashes(&mut self, inv: u64) -> Option<Vec<u32>> {
            self.item_hashes
                .get(&inv)
                .cloned()
                .unwrap_or_else(|| Some(Vec::new()))
        }
        fn weapon_exists(&mut self, hash: u32) -> bool {
            self.weapon_exists_calls.push(hash);
            self.weapon_exists.contains(&hash)
        }
        fn find_item(&mut self, inv: u64, hash: u32) -> bool {
            self.find_calls.push((inv, hash));
            self.found.contains(&(inv, hash))
        }
        fn add_weapon_item(&mut self, inv: u64, hash: u32, ammo: u32) -> bool {
            self.add_calls.push((inv, hash, ammo));
            !self.add_fail.contains(&hash)
        }
        fn remotes(&mut self) -> Vec<(u16, Remote)> {
            self.remotes_calls += 1;
            self.remotes.clone()
        }
    }

    fn remote(id: u16, name: &str) -> Remote {
        let _ = id;
        Remote {
            kind: ENTITY_PLAYER,
            spawned: true,
            stale: false,
            dead: false,
            ped: 0x2000 + id as u64,
            name: name.to_string(),
            model: 0x1111,
            weapon: 0,
            veh_net: 0,
        }
    }

    fn set_attach(m: &mut Mock, ped: Ped, a: u32, b: u32) {
        for i in 0..gear::ATTACH_POINTS {
            let bit = 1u32 << i as u32;
            m.guid.insert((ped, i, false), (a & bit) != 0);
            m.guid.insert((ped, i, true), (b & bit) != 0);
        }
    }

    fn gadget(weapon: u32, light: bool, item_state: u32) -> gear::Use {
        gear::Use {
            weapon,
            light,
            item_state,
        }
    }

    fn ready_stow(t: &mut Theirs, want: &[u32]) {
        t.stow.set(want);
        t.stow.tries = vec![3; want.len()];
    }

    #[test]
    fn hashes_mask_text_and_often() {
        assert_eq!(hashes(&[]), "none");
        assert_eq!(hashes(&[7, 0x362C_337E]), "0x00000007 0x362C337E");
        assert_eq!(mask_text(0), "none");
        assert_eq!(mask_text(1 | (1 << 2) | (1 << 17)), "0,2,17");
        assert!(!mask_text(1u32 << 18).contains('0'));
        assert_eq!(mask_text(1u32 << 18), "none");
        for n in 1..=8 {
            assert!(often(n));
        }
        assert!(!often(9));
        assert!(!often(15));
        assert!(often(16));
        assert!(often(32));
        assert!(!often(33));
    }

    #[test]
    fn attach_mask_reads_both_slots_and_stops_on_fault() {
        let mut m = Mock::new();
        set_attach(&mut m, ME, 0b101, 1 << 17);
        assert_eq!(attach_mask(&mut m, ME), Some((0b101, 1 << 17)));
        assert_eq!(m.guid_calls.len(), gear::ATTACH_POINTS as usize * 2);
        assert_eq!(m.guid_calls[0], (ME, 0, false));
        assert_eq!(m.guid_calls[1], (ME, 0, true));

        let mut m = Mock::new();
        m.guid_fail = Some((ME, 0, true));
        assert_eq!(attach_mask(&mut m, ME), None);
        assert_eq!(m.guid_calls, vec![(ME, 0, false), (ME, 0, true)]);

        let mut m = Mock::new();
        m.guid_fail = Some((ME, 1, false));
        assert_eq!(attach_mask(&mut m, ME), None);
        assert_eq!(m.guid_calls.len(), 3);
    }

    #[test]
    fn binoculars_up_checks_gadget_weapon_and_aim() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        m.call_bool.insert(gear::K_AIM_RAISED, 1);
        assert!(g.binoculars_up(&mut m, ME, gear::K_BINOCULARS as u64));
        assert!(!g.binoculars_up(&mut m, ME, gear::K_FLASHLIGHT as u64));
        assert!(g.binoculars_up(&mut m, ME, gear::K_BINOCULARS as u64 + (1u64 << 32)));
        m.call_bool.insert(gear::K_AIM_RAISED, 0);
        assert!(!g.binoculars_up(&mut m, ME, gear::K_BINOCULARS as u64));
        m.call_bool.insert(gear::K_AIM_RAISED, -1);
        assert!(!g.binoculars_up(&mut m, ME, gear::K_BINOCULARS as u64));
    }

    #[test]
    fn read_carried_filters_and_reports_failures() {
        let mut m = Mock::new();
        m.wsync_on = false;
        assert!(read_carried(&mut m, ME).is_none());
        assert!(m.inventory_calls.is_empty());

        let mut m = Mock::new();
        m.ped_ids.insert(ME, 77);
        m.inventory.insert(77, 0xABC);
        m.item_hashes.insert(
            0xABC,
            Some(vec![
                0x111,
                arm::UNARMED,
                arm::HANDS,
                0x222,
                0x111,
                0x333,
            ]),
        );
        m.weapon_exists = [0x111, 0x333].into_iter().collect();
        let w = read_carried(&mut m, ME).unwrap();
        assert_eq!(w, vec![0x111, 0x111, 0x333]);
        assert_eq!(m.weapon_exists_calls, vec![0x111, 0x222, 0x111, 0x333]);
        assert_eq!(m.inventory_calls, vec![77]);

        let mut m = Mock::new();
        m.ped_ids.insert(ME, 77);
        assert!(read_carried(&mut m, ME).is_none());

        let mut m = Mock::new();
        m.ped_ids.insert(ME, 77);
        m.inventory.insert(77, 0xABC);
        m.item_hashes.insert(0xABC, None);
        assert!(read_carried(&mut m, ME).is_none());

        let mut m = Mock::new();
        m.ped_ids.insert(ME, 0);
        assert!(read_carried(&mut m, ME).is_none());
        assert_eq!(m.inventory_calls, vec![0]);
    }

    #[test]
    fn loadout_ours_sends_changes_and_latches_read_failure() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        m.ped_ids.insert(ME, 55);
        m.inventory.insert(55, 0xABC);
        m.item_hashes
            .insert(0xABC, Some(vec![0x111, 0x222, 0x111, 0x333]));
        m.weapon_exists = [0x111, 0x222, 0x333].into_iter().collect();
        g.loadout_ours(&mut m, ME, 0, false);
        assert!(m.nodes.is_empty());
        assert!(m.ped_ids.is_empty() || m.inventory_calls.is_empty());
        assert!(g.loadout.due(0));

        g.loadout_ours(&mut m, ME, 0, true);
        assert_eq!(m.nodes.len(), 1);
        let (to, node, data) = &m.nodes[0];
        assert_eq!(*to, 1);
        assert_eq!(*node, gear::NODE_LOADOUT);
        assert_eq!(*data, gear::write_loadout(&[0x111, 0x222, 0x333]));
        assert_eq!(
            m.logs.last().unwrap(),
            "gear: we carry 3 weapons: 0x00000111 0x00000222 0x00000333; sent"
        );
        assert!(!g.loadout.due(1999));
        assert!(g.loadout.due(2000));

        g.loadout_ours(&mut m, ME, 1999, true);
        assert_eq!(m.nodes.len(), 1);
        g.loadout_ours(&mut m, ME, 2000, true);
        assert_eq!(m.nodes.len(), 1);
        assert_eq!(m.logs.len(), 1);

        m.item_hashes
            .insert(0xABC, Some(vec![0x111, 0x222, 0x333, 0x444]));
        m.weapon_exists.insert(0x444);
        g.loadout_ours(&mut m, ME, 4000, true);
        assert_eq!(m.nodes.len(), 2);
        assert_eq!(
            m.logs.last().unwrap(),
            "gear: we carry 4 weapons: 0x00000111 0x00000222 0x00000333 0x00000444; sent"
        );

        let mut m = Mock::new();
        let mut g = GearSync::new();
        m.ped_ids.insert(ME, 55);
        g.loadout_ours(&mut m, ME, 0, true);
        assert_eq!(
            m.logs,
            vec!["gear: our weapons cannot be read (this build's inventory is not the dump's): no LOADOUT sent"]
        );
        assert!(m.nodes.is_empty());
        assert!(!g.loadout.due(1999));
        assert!(g.loadout.due(2000));
        g.loadout_ours(&mut m, ME, 2000, true);
        assert_eq!(m.logs.len(), 1);
        assert!(m.nodes.is_empty());

        m.inventory.insert(55, 0xABC);
        m.item_hashes.insert(0xABC, Some(vec![0x999]));
        m.weapon_exists.insert(0x999);
        g.loadout_ours(&mut m, ME, 4000, true);
        assert_eq!(m.nodes.len(), 1);
        assert_eq!(m.logs.len(), 2);
        assert_eq!(
            m.logs[1],
            "gear: we carry 1 weapons: 0x00000999; sent"
        );

        let mut m = Mock::new();
        let mut g = GearSync::new();
        m.ped_ids.insert(ME, 55);
        m.inventory.insert(55, 0xABC);
        m.wsync_on = false;
        g.loadout_ours(&mut m, ME, 0, true);
        assert_eq!(m.logs.len(), 1);
        assert!(m.inventory_calls.is_empty());
    }

    #[test]
    fn loadout_theirs_gates_and_copy_tracking() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        let rm = remote(5, "Ada");
        let mut t = Theirs::default();
        g.loadout_theirs(&mut m, 5, &rm, &mut t, 0);
        assert!(m.ped_ids.is_empty());

        t.stow.set(&[7]);
        m.wsync_on = false;
        g.loadout_theirs(&mut m, 5, &rm, &mut t, 0);
        assert!(m.ped_ids.is_empty());

        m.wsync_on = true;
        g.loadout_theirs(&mut m, 5, &rm, &mut t, 0);
        assert!(m.ped_ids.is_empty());

        m.ped_ids.insert(rm.ped, 77);
        m.inventory.insert(77, 0xABC);
        m.add_fail.insert(7);
        g.loadout_theirs(&mut m, 5, &rm, &mut t, 0);
        assert_eq!(t.stow.copy, 77);
        assert_eq!(m.inventory_calls, vec![77]);
        assert_eq!(m.add_calls.len(), 3);
        assert_eq!(t.stow.tries, vec![1]);
        assert_eq!(g.gives, 1);
        assert_eq!(g.give_refused, 1);
        assert_eq!(
            m.logs.last().unwrap(),
            "gear: player 5 (Ada): 0x00000007 given to its copy to carry (the inventory refused it; 1 given, 1 refused so far)"
        );
        assert_eq!(
            m.add_calls,
            vec![
                (0xABC, 7, arm::GIVE_AMMO[0]),
                (0xABC, 7, arm::GIVE_AMMO[1]),
                (0xABC, 7, arm::GIVE_AMMO[2])
            ]
        );
    }

    #[test]
    fn loadout_theirs_gives_body_and_done_with_failures() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        let mut rm = remote(5, "Ada");
        rm.ped = 0x555;
        m.ped_ids.insert(rm.ped, 77);
        m.inventory.insert(77, 0xABC);
        m.native.insert(K_SHOW_ATTACH_POINT, true);
        set_attach(&mut m, rm.ped, 1 << 1, 0);
        m.add_fail.insert(7);
        let mut t = Theirs::default();
        t.stow.set(&[7]);
        let mut now = 0u64;
        for step_i in 0..3 {
            g.loadout_theirs(&mut m, 5, &rm, &mut t, now);
            assert_eq!(t.stow.tries[0], step_i + 1);
            assert_eq!(m.add_calls.len(), (step_i as usize + 1) * 3);
            now += 200;
        }
        assert_eq!(g.gives, 3);
        assert_eq!(g.give_refused, 3);
        assert_eq!(m.logs.len(), 3);
        assert!(m.logs.iter().all(|l| l.contains("the inventory refused it")));
        g.loadout_theirs(&mut m, 5, &rm, &mut t, 800);
        assert_eq!(m.logs.len(), 3);
        assert_eq!(m.add_calls.len(), 9);

        m.find_calls.clear();
        g.loadout_theirs(&mut m, 5, &rm, &mut t, 1900);
        assert_eq!(m.logs.len(), 4);
        assert_eq!(
            m.logs.last().unwrap(),
            "gear: player 5 (Ada): its copy's body attach points shown (18 of 18 calls made); points holding a weapon: 1 / none"
        );
        assert_eq!(m.show_calls.len(), 18);
        assert_eq!(m.show_calls[0], (rm.ped, 0));
        assert_eq!(m.show_calls[17], (rm.ped, 17));
        assert_eq!(m.native_calls, vec![K_SHOW_ATTACH_POINT]);
        assert_eq!(g.body_ok, 1);

        g.loadout_theirs(&mut m, 5, &rm, &mut t, 2000);
        assert_eq!(m.logs.len(), 5);
        assert_eq!(
            m.logs.last().unwrap(),
            "gear: player 5 (Ada): its copy carries its 1 weapons but 1 (the game would not take them)"
        );
        g.loadout_theirs(&mut m, 5, &rm, &mut t, 2100);
        assert_eq!(m.logs.len(), 5);
    }

    #[test]
    fn loadout_theirs_give_success_often_and_body_points_subset() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        g.gives = 8;
        let rm = remote(6, "Bo");
        m.ped_ids.insert(rm.ped, 66);
        m.inventory.insert(66, 0x777);
        let mut t = Theirs::default();
        t.stow.set(&[9]);
        let old_gives = g.gives;
        g.loadout_theirs(&mut m, 6, &rm, &mut t, 0);
        assert_eq!(g.gives, old_gives + 1);
        assert_eq!(g.gives, 9);
        assert!(m.logs.is_empty());
        assert_eq!(m.add_calls, vec![(0x777, 9, arm::GIVE_AMMO[0])]);

        let mut t2 = Theirs::default();
        t2.stow.set(&[10]);
        m.add_fail.insert(10);
        g.loadout_theirs(&mut m, 6, &rm, &mut t2, 0);
        assert_eq!(g.give_refused, 1);
        assert!(m.logs.last().unwrap().contains("the inventory refused it"));
        assert!(m.logs.last().unwrap().contains("10 given, 1 refused so far"));

        let mut m = Mock::new();
        let mut g = GearSync::new();
        let mut rm = remote(7, "Cy");
        rm.ped = 0x777;
        m.ped_ids.insert(rm.ped, 88);
        m.inventory.insert(88, 0x888);
        m.native.insert(K_SHOW_ATTACH_POINT, true);
        m.body_points_all = false;
        m.show_fail.insert((rm.ped, 3));
        m.found.insert((0x888, 1));
        set_attach(&mut m, rm.ped, 0, 1 << 7);
        let mut t = Theirs::default();
        t.stow.set(&[1]);
        t.stow.copy = 88;
        m.found.insert((0x888, 1));
        g.loadout_theirs(&mut m, 7, &rm, &mut t, 0);
        assert_eq!(
            m.show_calls,
            vec![
                (rm.ped, 0),
                (rm.ped, 2),
                (rm.ped, 3),
                (rm.ped, 7),
                (rm.ped, 8),
                (rm.ped, 9),
                (rm.ped, 10)
            ]
        );
        assert_eq!(
            m.logs.last().unwrap(),
            "gear: player 7 (Cy): its copy's body attach points shown (6 of 7 calls made); points holding a weapon: none / 7"
        );
        g.loadout_theirs(&mut m, 7, &rm, &mut t, 1);
        assert_eq!(
            m.logs.last().unwrap(),
            "gear: player 7 (Cy): its copy carries its 1 weapons"
        );
    }

    #[test]
    fn loadout_theirs_native_missing_and_body_weapons_off() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        let rm = remote(8, "Di");
        m.ped_ids.insert(rm.ped, 99);
        m.inventory.insert(99, 0x999);
        let mut t = Theirs::default();
        ready_stow(&mut t, &[1]);
        t.stow.copy = 99;
        g.loadout_theirs(&mut m, 8, &rm, &mut t, 0);
        assert_eq!(
            m.logs,
            vec!["gear: _SET_PED_WEAPON_ATTACH_POINT_VISIBILITY is not in this game: carried weapons are not shown on the body"]
        );
        assert!(m.show_calls.is_empty());
        assert_eq!(g.body_ok, 0);
        assert!(m.guid_calls.is_empty());
        ready_stow(&mut t, &[2]);
        g.loadout_theirs(&mut m, 8, &rm, &mut t, 1);
        assert_eq!(m.logs.len(), 1);
        assert_eq!(m.native_calls.len(), 1);

        let mut m = Mock::new();
        let mut g = GearSync::new();
        let rm = remote(9, "Ed");
        m.ped_ids.insert(rm.ped, 100);
        m.inventory.insert(100, 0xAAA);
        m.body_weapons = false;
        let mut t = Theirs::default();
        t.stow.set(&[3]);
        t.stow.copy = 100;
        m.found.insert((0xAAA, 3));
        g.loadout_theirs(&mut m, 9, &rm, &mut t, 0);
        assert!(m.logs.is_empty());
        assert!(m.native_calls.is_empty());
        assert!(t.stow.body_shown);
        g.loadout_theirs(&mut m, 9, &rm, &mut t, 1);
        assert_eq!(
            m.logs,
            vec!["gear: player 9 (Ed): its copy carries its 1 weapons"]
        );
    }

    #[test]
    fn attach_report_rate_change_remotes_and_limits() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        set_attach(&mut m, ME, 0b101, 1 << 17);
        let mut a = remote(1, "A");
        a.ped = 0x101;
        let mut b = remote(2, "B");
        b.ped = 0x102;
        b.stale = true;
        let mut c = remote(3, "C");
        c.kind = crate::wire::ENTITY_VEHICLE;
        let mut d = remote(4, "D");
        d.ped = 0x104;
        m.exists.insert(d.ped, false);
        let mut e = remote(5, "E");
        e.ped = 0x105;
        m.guid_fail = Some((e.ped, 2, false));
        m.remotes = vec![(5, e), (1, a), (2, b), (3, c), (4, d)];
        set_attach(&mut m, 0x101, 0b10, 0);

        g.attach_report(&mut m, ME, 0);
        assert!(m.logs.is_empty());
        assert_eq!(m.guid_calls.len(), 0);
        g.attach_report(&mut m, ME, 1000);
        assert_eq!(m.logs.len(), 1);
        assert_eq!(
            m.logs[0],
            "gear: attach points holding a weapon (slot 0 / slot 1): ours 0,2 / 17; A's copy 1 / none"
        );
        assert_eq!(g.attach_lines, 1);
        let guid_before = m.guid_calls.len();
        g.attach_report(&mut m, ME, 2000);
        assert_eq!(m.logs.len(), 1);
        assert_eq!(m.guid_calls.len(), guid_before + 36);
        g.attach_report(&mut m, ME, 29999);
        assert_eq!(m.logs.len(), 1);
        g.attach_report(&mut m, ME, 31000);
        assert_eq!(m.logs.len(), 2);
        assert_eq!(m.logs[1], m.logs[0]);
        set_attach(&mut m, ME, 1 << 4, 0);
        g.attach_report(&mut m, ME, 32000);
        assert_eq!(m.logs.len(), 3);
        assert_eq!(
            m.logs[2],
            "gear: attach points holding a weapon (slot 0 / slot 1): ours 4 / none; A's copy 1 / none"
        );
        assert_eq!(g.attach_next, 62000);
        m.body_weapons = false;
        g.attach_report(&mut m, ME, 70000);
        assert_eq!(m.logs.len(), 3);
        m.body_weapons = true;
        g.attach_lines = ATTACH_LINES;
        g.attach_report(&mut m, ME, 100000);
        assert_eq!(m.logs.len(), 3);
    }

    #[test]
    fn attach_report_broken_latches_once() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        set_attach(&mut m, ME, 1, 0);
        m.guid_fail = Some((ME, 3, true));
        g.attach_report(&mut m, ME, 1000);
        assert!(g.attach_broken);
        assert_eq!(
            m.logs,
            vec!["gear: GET_PED_WEAPON_GUID_AT_ATTACH_POINT failed (guarded): attach points not reported"]
        );
        assert_eq!(m.guid_calls.len(), 8);
        let calls = m.guid_calls.len();
        m.guid_fail = None;
        g.attach_report(&mut m, ME, 5000);
        assert_eq!(m.logs.len(), 1);
        assert_eq!(m.guid_calls.len(), calls);
    }

    #[test]
    fn gadget_ours_rates_dedups_flashlight_rod_and_unknown() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        m.id = 3;
        m.weapon_obj.insert(ME, Some(0x900));
        m.light_reads.insert(0x900, 1);
        g.gadget_ours(&mut m, ME, gear::K_FLASHLIGHT as u64, 0, true);
        assert!(m.nodes.is_empty());
        assert_eq!(g.use_read_at, 0);
        g.gadget_ours(&mut m, ME, gear::K_FLASHLIGHT as u64, 99, true);
        assert!(m.nodes.is_empty());
        assert_eq!(g.use_read_at, 0);
        g.gadget_ours(&mut m, ME, gear::K_FLASHLIGHT as u64, 100, true);
        assert_eq!(m.nodes.len(), 1);
        assert_eq!(
            m.nodes[0],
            (
                3,
                gear::NODE_GADGET,
                gear::write_gadget(&gadget(gear::K_FLASHLIGHT, true, 0))
            )
        );
        assert_eq!(
            m.logs.last().unwrap(),
            "gear: our flashlight: lit,, item state 0x00000000; sent"
        );
        assert!(g.use_sent_once);
        g.gadget_ours(&mut m, ME, gear::K_FLASHLIGHT as u64, 200, true);
        assert_eq!(m.nodes.len(), 1);
        assert_eq!(m.logs.len(), 1);

        m.light_reads.insert(0x900, 0);
        g.gadget_ours(&mut m, ME, gear::K_FLASHLIGHT as u64, 300, true);
        assert_eq!(m.nodes.len(), 2);
        assert_eq!(
            m.nodes[1],
            (
                3,
                gear::NODE_GADGET,
                gear::write_gadget(&gadget(gear::K_FLASHLIGHT, false, 0))
            )
        );
        assert_eq!(
            m.logs.last().unwrap(),
            "gear: our flashlight: dark,, item state 0x00000000; sent"
        );

        m.item_states.insert(ME, 0x45F9_C754);
        g.gadget_ours(&mut m, ME, gear::K_ROD as u64, 400, true);
        assert_eq!(m.nodes.len(), 3);
        assert_eq!(
            m.nodes[2],
            (
                3,
                gear::NODE_GADGET,
                gear::write_gadget(&gadget(gear::K_ROD, false, 0x45F9_C754))
            )
        );
        assert_eq!(
            m.logs.last().unwrap(),
            "gear: our fishing rod: , item state 0x45F9C754; sent"
        );

        g.gadget_ours(&mut m, ME, gear::K_BINOCULARS as u64, 500, true);
        assert_eq!(m.nodes.len(), 4);
        assert_eq!(
            m.nodes[3],
            (
                3,
                gear::NODE_GADGET,
                gear::write_gadget(&gadget(gear::K_BINOCULARS, false, 0))
            )
        );
        assert_eq!(
            m.logs.last().unwrap(),
            "gear: our binoculars: , item state 0x00000000; sent"
        );

        g.gadget_ours(&mut m, ME, 0x1234, 600, true);
        assert_eq!(m.nodes.len(), 5);
        assert_eq!(
            m.nodes[4],
            (
                3,
                gear::NODE_GADGET,
                gear::write_gadget(&gadget(0, false, 0))
            )
        );
        assert_eq!(
            m.logs.last().unwrap(),
            "gear: our weapon: , item state 0x00000000; sent"
        );
        g.gadget_ours(&mut m, ME, 0x1234, 700, true);
        assert_eq!(m.nodes.len(), 5);

        let before = g.use_read_at;
        g.gadget_ours(&mut m, ME, gear::K_ROD as u64, 800, false);
        assert_eq!(m.nodes.len(), 5);
        assert_eq!(g.use_read_at, before);
    }

    #[test]
    fn gadget_ours_first_unknown_no_log_flashlight_faults_and_offline() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        m.weapon_obj.insert(ME, Some(0x900));
        m.entity_valid.insert(0x900, false);
        m.light_reads.insert(0x900, 1);
        g.gadget_ours(&mut m, ME, gear::K_FLASHLIGHT as u64, 100, true);
        assert_eq!(m.nodes.len(), 1);
        assert_eq!(
            m.nodes[0],
            (
                1,
                gear::NODE_GADGET,
                gear::write_gadget(&gadget(gear::K_FLASHLIGHT, false, 0))
            )
        );
        assert_eq!(
            m.logs,
            vec!["gear: our flashlight: dark,, item state 0x00000000; sent"]
        );

        let mut m = Mock::new();
        let mut g = GearSync::new();
        g.gadget_ours(&mut m, ME, 0x1234, 100, true);
        assert_eq!(m.nodes.len(), 1);
        assert!(m.logs.is_empty());
        assert!(g.use_sent_once);
        g.gadget_ours(&mut m, ME, 0x1234, 200, true);
        assert_eq!(m.nodes.len(), 1);
        assert!(m.logs.is_empty());

        let mut m = Mock::new();
        let mut g = GearSync::new();
        g.gadget_ours(&mut m, ME, gear::K_FLASHLIGHT as u64, 500, false);
        assert!(m.nodes.is_empty());
        assert_eq!(g.use_read_at, 0);
        assert!(!g.use_sent_once);
        g.gadget_ours(&mut m, ME, gear::K_FLASHLIGHT as u64, 500, true);
        assert_eq!(m.nodes.len(), 1);
        assert_eq!(g.use_read_at, 500);
    }

    #[test]
    fn gadget_theirs_flashlight_apply_drift_and_timing() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        let mut rm = remote(7, "Bob");
        rm.weapon = gear::K_FLASHLIGHT as u64;
        m.weapon_obj.insert(rm.ped, Some(0x900));
        m.light_reads.insert(0x900, 1);
        let mut t = Theirs {
            have_gadget: true,
            ..Theirs::default()
        };
        t.gadget.set(gadget(gear::K_FLASHLIGHT, true, 0), 0);

        g.gadget_theirs(&mut m, 7, &rm, &mut t, 10);
        assert_eq!(t.gadget.checked, 10);
        assert_eq!(m.light_writes, vec![(0x900, true)]);
        assert_eq!(
            m.logs,
            vec!["gear: player 7 (Bob): its copy's flashlight lit"]
        );
        assert_eq!(t.gadget.lit_on, 0x900);
        assert!(t.gadget.lit_to);

        g.gadget_theirs(&mut m, 7, &rm, &mut t, 259);
        assert_eq!(t.gadget.checked, 10);
        assert_eq!(m.light_writes.len(), 1);
        g.gadget_theirs(&mut m, 7, &rm, &mut t, 260);
        assert_eq!(t.gadget.checked, 260);
        assert_eq!(m.light_writes.len(), 1);
        assert_eq!(m.logs.len(), 1);

        m.light_reads.insert(0x900, 0);
        g.gadget_theirs(&mut m, 7, &rm, &mut t, 510);
        assert_eq!(
            m.logs,
            vec![
                "gear: player 7 (Bob): its copy's flashlight lit",
                "gear: the game turned a copy's flashlight back: set again (said once)",
                "gear: player 7 (Bob): its copy's flashlight lit",
            ]
        );
        assert_eq!(m.light_writes, vec![(0x900, true), (0x900, true)]);

        g.gadget_theirs(&mut m, 7, &rm, &mut t, 760);
        assert_eq!(m.logs.len(), 4);
        assert_eq!(
            m.logs[3],
            "gear: player 7 (Bob): its copy's flashlight lit"
        );
        assert_eq!(m.light_writes.len(), 3);

        m.light_reads.insert(0x900, -1);
        g.gadget_theirs(&mut m, 7, &rm, &mut t, 1010);
        assert_eq!(m.logs.len(), 4);
        assert_eq!(m.light_writes.len(), 3);

        t.gadget.set(gadget(gear::K_FLASHLIGHT, false, 0), 2000);
        m.light_reads.insert(0x900, 0);
        g.gadget_theirs(&mut m, 7, &rm, &mut t, 2010);
        assert_eq!(
            m.logs.last().unwrap(),
            "gear: player 7 (Bob): its copy's flashlight put out"
        );
        assert_eq!(m.light_writes.last(), Some(&(0x900, false)));
        assert_eq!(t.gadget.lit_on, 0x900);
        assert!(!t.gadget.lit_to);
        g.gadget_theirs(&mut m, 7, &rm, &mut t, 2510);
        assert_eq!(t.gadget.checked, 2510);
        assert_eq!(m.light_writes.len(), 4);
        assert_eq!(m.logs.len(), 5);
    }

    #[test]
    fn gadget_theirs_mismatch_and_item_states() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        let mut rm = remote(7, "Bob");
        rm.weapon = gear::K_BINOCULARS as u64;
        let mut t = Theirs {
            have_gadget: true,
            ..Theirs::default()
        };
        t.gadget.set(gadget(gear::K_FLASHLIGHT, true, 0), 0);
        g.gadget_theirs(&mut m, 7, &rm, &mut t, 10);
        assert_eq!(t.gadget.checked, 10);
        assert!(m.weapon_obj_calls.is_empty());
        g.gadget_theirs(&mut m, 7, &rm, &mut t, 259);
        assert_eq!(t.gadget.checked, 10);
        g.gadget_theirs(&mut m, 7, &rm, &mut t, 260);
        assert_eq!(t.gadget.checked, 260);
        assert!(m.weapon_obj_calls.is_empty());

        let mut m = Mock::new();
        let mut g = GearSync::new();
        let mut rm = remote(7, "Bob");
        rm.weapon = gear::K_ROD as u64;
        let mut t = Theirs {
            have_gadget: true,
            ..Theirs::default()
        };
        t.gadget.set(gadget(gear::K_ROD, false, 0x4C21_7567), 0);
        g.gadget_theirs(&mut m, 7, &rm, &mut t, 10);
        assert!(m.set_item_calls.is_empty());
        assert_eq!(
            m.logs,
            vec!["gear: a copy holding the fishing rod runs no item interaction: its stage (0x4C217567) waits (no way is known to start one; said once)"]
        );
        g.gadget_theirs(&mut m, 7, &rm, &mut t, 100);
        assert_eq!(m.logs.len(), 1);

        m.item_running.insert(rm.ped, 1);
        g.gadget_theirs(&mut m, 7, &rm, &mut t, 260);
        assert_eq!(m.set_item_calls, vec![(rm.ped, 0x4C21_7567)]);
        assert_eq!(t.gadget.item_applied, 0x4C21_7567);
        assert_eq!(
            m.logs.last().unwrap(),
            "gear: player 7 (Bob): its copy's fishing rod set to item state 0x4C217567"
        );
        g.gadget_theirs(&mut m, 7, &rm, &mut t, 510);
        assert_eq!(m.set_item_calls.len(), 1);
        assert_eq!(m.logs.len(), 2);

        let mut m = Mock::new();
        let mut g = GearSync::new();
        let mut rm = remote(7, "Bob");
        rm.weapon = gear::K_ROD as u64;
        let mut t = Theirs {
            have_gadget: true,
            ..Theirs::default()
        };
        t.gadget.set(gadget(gear::K_ROD, false, 0x111), 0);
        m.item_running.insert(rm.ped, 1);
        m.set_item_ok = false;
        g.gadget_theirs(&mut m, 7, &rm, &mut t, 10);
        assert_eq!(m.set_item_calls, vec![(rm.ped, 0x111)]);
        assert!(m.logs.last().unwrap().contains("runs no item interaction"));
        assert_eq!(t.gadget.item_applied, 0);
        m.set_item_ok = true;
        g.gadget_theirs(&mut m, 7, &rm, &mut t, 260);
        assert_eq!(t.gadget.item_applied, 0x111);
        assert!(m.logs.last().unwrap().contains("set to item state 0x00000111"));

        let mut m = Mock::new();
        let mut g = GearSync::new();
        let mut rm = remote(7, "Bob");
        rm.weapon = gear::K_ROD as u64;
        let mut t = Theirs {
            have_gadget: true,
            ..Theirs::default()
        };
        t.gadget.set(gadget(gear::K_ROD, false, 0x222), 0);
        m.item_running.insert(rm.ped, 1);
        g.gadget_theirs(&mut m, 7, &rm, &mut t, 5000);
        assert!(m.set_item_calls.is_empty());
        assert!(m.logs.is_empty());

        let mut t = Theirs {
            have_gadget: false,
            ..Theirs::default()
        };
        let mut m = Mock::new();
        g.gadget_theirs(&mut m, 7, &rm, &mut t, 10);
        assert_eq!(t.gadget.checked, 0);
        assert!(m.weapon_obj_calls.is_empty());
    }

    #[test]
    fn on_node_loadout_gadget_point_and_entry_rules() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        assert!(!g.on_node(&mut m, 9, 99, &[]));
        assert!(g.theirs.is_empty());

        let d = gear::write_loadout(&[20, 10, 10]);
        assert!(g.on_node(&mut m, 9, gear::NODE_LOADOUT, &d));
        assert_eq!(g.theirs[&9].stow.want, vec![10, 20]);
        assert_eq!(g.theirs[&9].stow.gen, 1);
        assert_eq!(
            m.logs,
            vec!["gear: player 9 carries 2 weapons: 0x0000000A 0x00000014"]
        );
        assert!(g.on_node(&mut m, 9, gear::NODE_LOADOUT, &d));
        assert_eq!(g.theirs[&9].stow.gen, 1);
        assert_eq!(m.logs.len(), 1);
        assert!(g.on_node(&mut m, 10, gear::NODE_LOADOUT, &[2, 0, 0, 0]));
        assert!(g.theirs.contains_key(&10));
        assert_eq!(m.logs.len(), 1);

        m.now = 555;
        let dg = gear::write_gadget(&gadget(gear::K_FLASHLIGHT, true, 0x1234));
        assert!(g.on_node(&mut m, 9, gear::NODE_GADGET, &dg));
        assert_eq!(
            m.logs.last().unwrap(),
            "gear: player 9's flashlight: lit, item state 0x00001234"
        );
        let t = &g.theirs[&9];
        assert!(t.have_gadget);
        assert_eq!(t.gadget.want, gadget(gear::K_FLASHLIGHT, true, 0x1234));
        assert_eq!(t.gadget.item_since, 555);
        assert_eq!(t.gadget.checked, 0);
        assert!(g.on_node(&mut m, 9, gear::NODE_GADGET, &dg));
        assert_eq!(m.logs.len(), 2);

        let dg2 = gear::write_gadget(&gadget(gear::K_FLASHLIGHT, false, 0x1234));
        assert!(g.on_node(&mut m, 9, gear::NODE_GADGET, &dg2));
        assert_eq!(
            m.logs.last().unwrap(),
            "gear: player 9's flashlight:  item state 0x00001234"
        );
        let logs = m.logs.len();
        assert!(g.on_node(&mut m, 9, gear::NODE_GADGET, &[1, 2, 3]));
        assert_eq!(m.logs.len(), logs);
        assert_eq!(
            g.theirs[&9].gadget.want,
            gadget(gear::K_FLASHLIGHT, false, 0x1234)
        );
        assert!(g.on_node(
            &mut m,
            11,
            gear::NODE_GADGET,
            &gear::write_gadget(&gadget(0, false, 7))
        ));
        assert!(g.theirs[&11].have_gadget);
        assert_eq!(m.logs.len(), logs);

        assert!(g.on_node(
            &mut m,
            9,
            gear::NODE_POINT,
            &gear::write_point(true, [1.0, 2.0, 3.0])
        ));
        let t = &g.theirs[&9];
        assert!(t.point_wanted);
        assert_eq!(t.point_at, [1.0, 2.0, 3.0]);
        assert!(g.on_node(
            &mut m,
            9,
            gear::NODE_POINT,
            &gear::write_point(false, [9.0, 9.0, 9.0])
        ));
        let t = &g.theirs[&9];
        assert!(!t.point_wanted);
        assert_eq!(t.point_at, [1.0, 2.0, 3.0]);
        assert!(g.on_node(&mut m, 9, gear::NODE_POINT, &[1, 0]));
        assert!(!g.theirs[&9].point_wanted);
        g.theirs.get_mut(&9).unwrap().point_gave_up = true;
        assert!(g.on_node(
            &mut m,
            9,
            gear::NODE_POINT,
            &gear::write_point(false, [0.0; 3])
        ));
        assert!(g.theirs[&9].point_gave_up);
        assert!(g.on_node(
            &mut m,
            9,
            gear::NODE_POINT,
            &gear::write_point(true, [4.0, 5.0, 6.0])
        ));
        let t = &g.theirs[&9];
        assert!(!t.point_gave_up);
        assert!(t.point_wanted);
        assert_eq!(t.point_at, [4.0, 5.0, 6.0]);
        assert!(g.on_node(&mut m, 12, gear::NODE_POINT, &[0]));
        assert!(g.theirs.contains_key(&12));
        assert!(!g.theirs[&12].point_wanted);
    }

    #[test]
    fn point_step_request_play_replay_stop_and_arm() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        m.ped_ids.insert(ME, 42);
        let mut p = gear::Pointing {
            on: true,
            at: [1.5, 2.5, 3.5],
            ..gear::Pointing::default()
        };
        assert!(g.point_step(&mut m, ME, &mut p, 0x1234, 0, "we"));
        let male = gear::point_clip(0x1234, true);
        let dict = gear::joaat(male.dict);
        let clip = gear::joaat(male.clip);
        assert_eq!(p.dict, dict);
        assert_eq!(p.clip, clip);
        assert_eq!(p.ped, 42);
        assert!(p.asked && !p.started);
        assert_eq!(m.request_dicts, vec![dict]);
        assert!(m.logs.is_empty());
        assert!(m.play_blocks.is_empty());
        assert!(m.arm_calls.is_empty());

        m.dict_loaded.insert(dict, true);
        assert!(g.point_step(&mut m, ME, &mut p, 0x1234, 250, "we"));
        assert!(p.started);
        assert_eq!(m.play_blocks.len(), 1);
        assert_eq!(
            m.play_blocks[0],
            (ME, gear::point_params(dict, clip).to_vec())
        );
        assert_eq!(
            m.logs,
            vec![format!(
                "gear: we points (gesture 0x{:08X}/0x{:08X})",
                dict, clip
            )]
        );
        assert_eq!(m.arm_calls, vec![(ME, 1.5, 2.5, 3.5)]);

        m.playing.insert((ME, dict, clip), 0);
        assert!(g.point_step(&mut m, ME, &mut p, 0x1234, 500, "we"));
        assert_eq!(m.play_blocks.len(), 2);
        assert_eq!(
            m.logs.last().unwrap(),
            "gear: a pointing gesture stopped playing (a walk order, a weapon): played again (said once)"
        );
        assert_eq!(g.point_replays, 1);
        m.playing.insert((ME, dict, clip), 1);
        assert!(g.point_step(&mut m, ME, &mut p, 0x1234, 750, "we"));
        assert_eq!(m.play_blocks.len(), 2);
        assert_eq!(m.logs.len(), 2);
        m.playing.insert((ME, dict, clip), 0);
        assert!(g.point_step(&mut m, ME, &mut p, 0x1234, 1000, "we"));
        assert_eq!(m.play_blocks.len(), 3);
        assert_eq!(g.point_replays, 2);
        assert_eq!(m.logs.len(), 2);

        p.on = false;
        assert!(g.point_step(&mut m, ME, &mut p, 0x1234, 1250, "we"));
        assert!(!p.started);
        assert_eq!(m.stops, vec![(ME, dict, clip)]);
        assert_eq!(m.logs.last().unwrap(), "gear: we stops pointing");
        assert_eq!(m.arm_calls.len(), 4);
        assert!(g.point_step(&mut m, ME, &mut p, 0x1234, 1500, "we"));
        assert_eq!(m.logs.len(), 3);
        assert!(m.request_dicts.len() == 1);
    }

    #[test]
    fn point_step_arm_fault_logs_once() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        m.ped_ids.insert(ME, 42);
        m.arm_ok = false;
        let mut p = gear::Pointing {
            on: true,
            at: [1.0, 2.0, 3.0],
            ..gear::Pointing::default()
        };
        assert!(g.point_step(&mut m, ME, &mut p, 0x1234, 0, "we"));
        let dict = p.dict;
        m.dict_loaded.insert(dict, true);
        assert!(g.point_step(&mut m, ME, &mut p, 0x1234, 250, "we"));
        assert_eq!(m.logs.len(), 2);
        assert_eq!(
            m.logs[1],
            "gear: SET_IK_TARGET faulted (guarded): the pointing arm is not turned to the spot"
        );
        assert!(g.arm_fault_said);
        m.playing.insert((ME, dict, p.clip), 0);
        assert!(g.point_step(&mut m, ME, &mut p, 0x1234, 500, "we"));
        assert_eq!(m.logs.len(), 3);
        assert!(m.logs[2].starts_with("gear: a pointing gesture stopped playing"));
        m.playing.insert((ME, dict, p.clip), 1);
        assert!(g.point_step(&mut m, ME, &mut p, 0x1234, 750, "we"));
        assert_eq!(m.logs.len(), 3);
        assert_eq!(m.arm_calls.len(), 3);
    }

    #[test]
    fn point_step_clip_models_invalid_ped_and_give_up() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        m.ped_ids.insert(ME, 42);
        m.call_bool.insert(gear::K_IS_MALE, 0);
        let mut p = gear::Pointing {
            on: true,
            ..gear::Pointing::default()
        };
        assert!(g.point_step(&mut m, ME, &mut p, 0x1234, 0, "we"));
        assert_eq!(
            p.dict,
            gear::joaat("gameplay@gestures@amb@female@common@silent@standing")
        );
        assert_eq!(p.clip, gear::joaat("f_cheer_point_fronthigh_r_001"));

        let mut p = gear::Pointing {
            on: true,
            ..gear::Pointing::default()
        };
        assert!(g.point_step(&mut m, ME, &mut p, gear::K_JASON, 0, "we"));
        assert_eq!(
            p.dict,
            gear::joaat("gameplay@gestures@amb@jason@standing")
        );
        assert_eq!(p.clip, gear::joaat("j_neutr_point_frontmid_r_001"));

        let mut p = gear::Pointing {
            on: true,
            ..gear::Pointing::default()
        };
        m.call_bool.insert(gear::K_IS_MALE, 1);
        assert!(g.point_step(&mut m, ME, &mut p, gear::K_LUCIA, 0, "we"));
        assert_eq!(
            p.dict,
            gear::joaat("gameplay@gestures@amb@lucia@standing")
        );
        assert_eq!(p.clip, gear::joaat("lu_neutr_point_frontmid_r_001"));

        let mut p = gear::Pointing {
            on: true,
            ..gear::Pointing::default()
        };
        m.call_bool.insert(gear::K_IS_MALE, -1);
        assert!(g.point_step(&mut m, ME, &mut p, 0x1234, 0, "we"));
        let male = gear::point_clip(0x1234, true);
        assert_eq!(p.dict, gear::joaat(male.dict));

        let mut m = Mock::new();
        let mut g = GearSync::new();
        m.ped_ids.insert(ME, 42);
        m.valid.insert(ME, false);
        let mut p = gear::Pointing {
            on: true,
            ..gear::Pointing::default()
        };
        assert!(g.point_step(&mut m, ME, &mut p, 0x1234, 0, "we"));
        assert_eq!(p.ped, 1);
        assert_eq!(m.request_dicts.len(), 1);

        let mut m = Mock::new();
        let mut g = GearSync::new();
        m.ped_ids.insert(ME, 42);
        let mut p = gear::Pointing {
            on: true,
            at: [1.0, 2.0, 3.0],
            ..gear::Pointing::default()
        };
        assert!(g.point_step(&mut m, ME, &mut p, 0x1234, 0, "player 7's copy"));
        let dict = p.dict;
        assert!(g.point_step(&mut m, ME, &mut p, 0x1234, 8000, "player 7's copy"));
        assert!(p.on);
        assert!(m.logs.is_empty());
        assert!(!g.point_step(&mut m, ME, &mut p, 0x1234, 8250, "player 7's copy"));
        assert!(!p.on);
        assert_eq!(
            m.logs,
            vec![format!(
                "gear: the pointing gesture 0x{:08X} did not load in 8 s for player 7's copy: not played",
                dict
            )]
        );
        assert!(g.point_step(&mut m, ME, &mut p, 0x1234, 9000, "player 7's copy"));
        assert_eq!(m.logs.len(), 1);
        assert!(m.arm_calls.is_empty());
    }

    #[test]
    fn point_ours_key_aim_node_due_and_gates() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        m.point_key = 'B' as i32;
        m.game_in_front = false;
        g.point_ours(&mut m, ME, 0, true);
        assert_eq!(m.player_index_calls, 1);
        assert_eq!(m.aim_calls, 0);
        assert!(m.nodes.is_empty());

        m.point_key = 0;
        g.point_ours(&mut m, ME, 0, true);
        assert_eq!(m.player_index_calls, 1);

        m.point_key = 'B' as i32;
        m.game_in_front = true;
        m.key_down = true;
        m.ped_ids.insert(ME, 42);
        m.model.insert(ME, 0x1234);
        m.aim = [1.0, 2.0, 3.0];
        m.dead.insert(ME, true);
        g.point_ours(&mut m, ME, 0, true);
        assert_eq!(m.player_index_calls, 2);
        assert!(g.key_held);
        assert_eq!(m.aim_calls, 0);
        assert!(m.model_calls.is_empty());
        assert!(m.nodes.is_empty());
        m.dead.remove(&ME);

        g.point_ours(&mut m, ME, 0, true);
        assert_eq!(m.aim_calls, 1);
        assert_eq!(m.model_calls, vec![ME]);
        assert!(g.my_point.on && g.my_point.asked);
        assert_eq!(m.nodes.len(), 1);
        assert_eq!(
            m.nodes[0],
            (
                1,
                gear::NODE_POINT,
                gear::write_point(true, [1.0, 2.0, 3.0])
            )
        );
        assert!(g.point_sent.sent_on);
        assert_eq!(g.point_sent.sent_at, [1.0, 2.0, 3.0]);
        assert_eq!(g.point_sent.sent_when, 0);
        let dict = g.my_point.dict;
        let clip = g.my_point.clip;

        g.point_ours(&mut m, ME, 100, true);
        assert_eq!(m.nodes.len(), 1);
        assert!(m.play_blocks.is_empty());
        assert!(m.arm_calls.is_empty());

        m.dict_loaded.insert(dict, true);
        g.point_ours(&mut m, ME, 250, true);
        assert_eq!(m.play_blocks.len(), 1);
        assert_eq!(m.arm_calls, vec![(ME, 1.0, 2.0, 3.0)]);
        assert_eq!(
            m.logs,
            vec![format!(
                "gear: we points (gesture 0x{:08X}/0x{:08X})",
                dict, clip
            )]
        );
        assert_eq!(m.nodes.len(), 1);

        m.aim = [4.0, 5.0, 6.0];
        g.point_ours(&mut m, ME, 300, true);
        assert_eq!(m.nodes.len(), 2);
        assert_eq!(
            m.nodes[1],
            (
                1,
                gear::NODE_POINT,
                gear::write_point(true, [4.0, 5.0, 6.0])
            )
        );
        assert_eq!(m.arm_calls.len(), 2);

        m.aim = [4.6, 5.0, 6.0];
        g.point_ours(&mut m, ME, 450, true);
        assert_eq!(m.nodes.len(), 2);
        g.point_ours(&mut m, ME, 500, true);
        assert_eq!(m.nodes.len(), 3);
        assert_eq!(
            m.nodes[2],
            (
                1,
                gear::NODE_POINT,
                gear::write_point(true, [4.6, 5.0, 6.0])
            )
        );

        m.free_aiming = true;
        g.point_ours(&mut m, ME, 600, true);
        assert!(!g.my_point.on && !g.my_point.started);
        assert_eq!(m.stops, vec![(ME, dict, clip)]);
        assert_eq!(m.logs.last().unwrap(), "gear: we stops pointing");
        assert_eq!(m.nodes.len(), 4);
        assert_eq!(
            m.nodes[3],
            (1, gear::NODE_POINT, gear::write_point(false, [0.0; 3]))
        );
        assert!(!g.point_sent.sent_on);
        let models = m.model_calls.len();
        g.point_ours(&mut m, ME, 700, true);
        assert_eq!(m.model_calls.len(), models);
        assert_eq!(m.nodes.len(), 4);
    }

    #[test]
    fn point_ours_input_gates_off_switch_and_offline() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        m.point_key = 'B' as i32;
        m.key_down = true;
        m.typing = true;
        m.ped_ids.insert(ME, 42);
        g.point_ours(&mut m, ME, 0, true);
        assert!(!g.key_held);
        assert!(m.nodes.is_empty());
        assert!(m.model_calls.is_empty());

        m.typing = false;
        m.menu = true;
        g.point_ours(&mut m, ME, 0, true);
        assert!(!g.key_held);
        assert!(m.nodes.is_empty());

        m.menu = false;
        m.key_down = false;
        g.point_ours(&mut m, ME, 0, true);
        assert!(!g.key_held);
        assert!(m.nodes.is_empty());

        m.key_down = true;
        m.valid.insert(ME, false);
        g.point_ours(&mut m, ME, 0, true);
        assert!(g.key_held);
        assert_eq!(m.aim_calls, 0);
        assert!(m.model_calls.is_empty());
        assert!(m.nodes.is_empty());

        let mut m = Mock::new();
        let mut g = GearSync::new();
        m.point_key = 0;
        m.ped_ids.insert(ME, 42);
        g.my_point.on = true;
        g.my_point.started = true;
        g.my_point.asked = true;
        g.my_point.ped = 42;
        g.my_point.dict = 0xAAAA;
        g.my_point.clip = 0xBBBB;
        g.point_sent.sent_on = true;
        g.point_sent.sent_at = [1.0, 2.0, 3.0];
        g.point_sent.sent_when = 10;
        g.point_ours(&mut m, ME, 1000, true);
        assert!(!g.my_point.on && !g.my_point.started);
        assert_eq!(m.stops, vec![(ME, 0xAAAA, 0xBBBB)]);
        assert_eq!(m.logs, vec!["gear: we stops pointing"]);
        assert_eq!(m.nodes.len(), 1);
        assert_eq!(m.nodes[0], (1, gear::NODE_POINT, vec![0]));
        assert!(!g.point_sent.sent_on);
        let calls = m.player_index_calls;
        g.point_ours(&mut m, ME, 1100, true);
        assert_eq!(m.player_index_calls, calls);
        assert_eq!(m.nodes.len(), 1);

        let mut m = Mock::new();
        let mut g = GearSync::new();
        m.id = -1;
        m.point_key = 'B' as i32;
        m.key_down = true;
        m.game_in_front = true;
        m.ped_ids.insert(ME, 42);
        m.model.insert(ME, 0x1234);
        g.point_ours(&mut m, ME, 0, false);
        assert!(g.my_point.on && g.my_point.asked);
        assert!(!g.point_sent.sent_on);
        assert!(m.nodes.is_empty());
        let dict = g.my_point.dict;
        assert_eq!(m.request_dicts, vec![dict]);
        m.dict_loaded.insert(dict, true);
        m.aim = [1.0, 2.0, 3.0];
        g.point_ours(&mut m, ME, 250, false);
        assert_eq!(m.play_blocks.len(), 1);
        assert_eq!(m.arm_calls, vec![(ME, 1.0, 2.0, 3.0)]);
        assert!(m.nodes.is_empty());
        assert!(!g.point_sent.sent_on);
        m.id = 2;
        g.point_ours(&mut m, ME, 500, true);
        assert_eq!(m.nodes.len(), 1);
        assert_eq!(
            m.nodes[0],
            (2, gear::NODE_POINT, gear::write_point(true, [1.0, 2.0, 3.0]))
        );
        assert!(g.point_sent.sent_on);
    }

    #[test]
    fn point_theirs_wants_stops_vehicle_dead_and_gives_up() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        let mut rm = remote(7, "Bob");
        rm.ped = 0x777;
        rm.model = gear::K_LUCIA;
        m.ped_ids.insert(rm.ped, 77);
        let mut t = Theirs {
            point_wanted: true,
            point_at: [1.0, 2.0, 3.0],
            ..Theirs::default()
        };
        g.point_theirs(&mut m, 7, &rm, &mut t, 0);
        let dict = gear::joaat("gameplay@gestures@amb@lucia@standing");
        let clip = gear::joaat("lu_neutr_point_frontmid_r_001");
        assert!(t.point.on && t.point.asked && t.point.ped == 77);
        assert_eq!(t.point.at, [1.0, 2.0, 3.0]);
        assert_eq!(t.point.dict, dict);
        assert_eq!(t.point.clip, clip);
        assert_eq!(m.request_dicts, vec![dict]);
        assert!(m.logs.is_empty());

        m.dict_loaded.insert(dict, true);
        g.point_theirs(&mut m, 7, &rm, &mut t, 250);
        assert_eq!(
            m.logs,
            vec![format!(
                "gear: player 7's copy points (gesture 0x{:08X}/0x{:08X})",
                dict, clip
            )]
        );
        assert_eq!(m.arm_calls, vec![(rm.ped, 1.0, 2.0, 3.0)]);

        rm.veh_net = 5;
        g.point_theirs(&mut m, 7, &rm, &mut t, 500);
        assert!(!t.point.on && !t.point.started);
        assert_eq!(m.stops, vec![(rm.ped, dict, clip)]);
        assert_eq!(m.logs.last().unwrap(), "gear: player 7's copy stops pointing");
        assert!(!t.point_gave_up);
        t.point_wanted = false;
        rm.veh_net = 0;
        let calls = m.dict_loaded_calls.len();
        g.point_theirs(&mut m, 7, &rm, &mut t, 600);
        assert_eq!(m.dict_loaded_calls.len(), calls);
        assert!(!t.point.on);

        let reqs = m.request_dicts.len();
        rm.dead = true;
        let mut t3 = Theirs {
            point_wanted: true,
            ..Theirs::default()
        };
        g.point_theirs(&mut m, 7, &rm, &mut t3, 0);
        assert_eq!(m.request_dicts.len(), reqs);
        assert!(!t3.point.on);
        rm.dead = false;
        rm.veh_net = 2;
        g.point_theirs(&mut m, 7, &rm, &mut t3, 0);
        assert_eq!(m.request_dicts.len(), reqs);
        assert!(!t3.point.on);
        rm.veh_net = 0;

        m.dict_loaded.clear();
        let mut t2 = Theirs {
            point_wanted: true,
            point_at: [4.0, 5.0, 6.0],
            ..Theirs::default()
        };
        g.point_theirs(&mut m, 7, &rm, &mut t2, 0);
        let dict2 = t2.point.dict;
        let reqs2 = m.request_dicts.len();
        g.point_theirs(&mut m, 7, &rm, &mut t2, 8001);
        assert!(t2.point_gave_up);
        assert!(!t2.point.on);
        assert_eq!(
            m.logs.last().unwrap(),
            &format!(
                "gear: the pointing gesture 0x{:08X} did not load in 8 s for player 7's copy: not played",
                dict2
            )
        );
        let logs = m.logs.len();
        g.point_theirs(&mut m, 7, &rm, &mut t2, 9000);
        assert_eq!(m.request_dicts.len(), reqs2);
        assert_eq!(m.logs.len(), logs);
    }

    #[test]
    fn step_runs_ours_and_theirs_cleanup() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        m.id = 4;
        m.body_weapons = false;
        m.ped_ids.insert(ME, 55);
        m.inventory.insert(55, 0xABC);
        m.item_hashes.insert(0xABC, Some(vec![0x111]));
        m.weapon_exists.insert(0x111);
        let mut r1 = remote(1, "R1");
        r1.ped = 0x201;
        r1.model = 0x1234;
        let mut r3 = remote(3, "R3");
        r3.ped = 0x203;
        r3.stale = true;
        let mut r6 = remote(6, "R6");
        r6.ped = 0x206;
        m.exists.insert(0x206, false);
        m.remotes = vec![(1, r1.clone()), (3, r3.clone()), (6, r6.clone())];
        m.ped_ids.insert(0x201, 66);
        m.inventory.insert(66, 0xDEF);
        assert!(g.on_node(
            &mut m,
            1,
            gear::NODE_LOADOUT,
            &gear::write_loadout(&[7])
        ));
        let logs = m.logs.len();
        assert!(g.on_node(
            &mut m,
            3,
            gear::NODE_LOADOUT,
            &gear::write_loadout(&[8])
        ));
        assert!(g.on_node(
            &mut m,
            2,
            gear::NODE_LOADOUT,
            &gear::write_loadout(&[9])
        ));
        g.theirs.get_mut(&3).unwrap().stow.tries = vec![3];
        g.theirs.get_mut(&3).unwrap().stow.copy = 0x203;
        g.theirs.insert(6, Theirs::default());
        let _ = logs;

        g.step(&mut m, ME, 0, 0);
        assert!(g.theirs.contains_key(&1));
        assert!(!g.theirs.contains_key(&2));
        assert!(g.theirs.contains_key(&3));
        assert!(g.theirs.contains_key(&6));
        assert_eq!(m.nodes.len(), 1);
        assert_eq!(m.nodes[0].0, 4);
        assert_eq!(m.nodes[0].1, gear::NODE_LOADOUT);
        assert_eq!(
            m.nodes[0].2,
            gear::write_loadout(&[0x111])
        );
        let gear_lines: Vec<&String> = m
            .logs
            .iter()
            .filter(|l| l.starts_with("gear:"))
            .collect();
        assert!(gear_lines.iter().any(|l| *l
            == "gear: we carry 1 weapons: 0x00000111; sent"));
        assert!(gear_lines.iter().any(|l| l.starts_with(
            "gear: player 1 (R1): 0x00000007 given to its copy to carry"
        )));
        assert!(!gear_lines.iter().any(|l| l.contains("R3")));
        assert!(!gear_lines.iter().any(|l| l.contains("R6")));
        assert_eq!(m.add_calls, vec![(0xDEF, 7, arm::GIVE_AMMO[0])]);
        assert!(!m.ped_ids.contains_key(&0x203));
        assert!(m.ped_ids.contains_key(&0x201));
    }

    #[test]
    fn step_theirs_skips_dead_and_vehicle_gadgets() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        m.body_weapons = false;
        let mut dead = remote(1, "Dead");
        dead.ped = 0x301;
        dead.dead = true;
        dead.weapon = gear::K_ROD as u64;
        let mut veh = remote(2, "Veh");
        veh.ped = 0x302;
        veh.veh_net = 3;
        veh.weapon = gear::K_ROD as u64;
        let mut live = remote(3, "Live");
        live.ped = 0x303;
        live.weapon = gear::K_ROD as u64;
        m.remotes = vec![
            (1, dead.clone()),
            (2, veh.clone()),
            (3, live.clone()),
        ];
        m.ped_ids.insert(0x301, 31);
        m.ped_ids.insert(0x302, 32);
        m.ped_ids.insert(0x303, 33);
        m.inventory.insert(31, 0xA1);
        m.inventory.insert(32, 0xA2);
        m.inventory.insert(33, 0xA3);
        m.item_running.insert(0x301, 1);
        m.item_running.insert(0x302, 1);
        m.item_running.insert(0x303, 1);
        for (id, pid) in [(1u16, 31u64), (2, 32), (3, 33)] {
            let mut t = Theirs::default();
            t.stow.set(&[7]);
            t.stow.copy = pid;
            t.have_gadget = true;
            t.gadget.set(gadget(gear::K_ROD, false, 0x55), 0);
            g.theirs.insert(id, t);
        }
        g.step(&mut m, ME, 0, 10);
        let gear_lines: Vec<String> = m
            .logs
            .iter()
            .filter(|l| l.starts_with("gear:"))
            .cloned()
            .collect();
        assert!(!gear_lines.iter().any(|l| l.contains("Dead")));
        assert!(gear_lines.iter().any(|l| l.starts_with("gear: player 2 (Veh): 0x00000007 given")));
        assert!(gear_lines.iter().any(|l| l.starts_with("gear: player 3 (Live): 0x00000007 given")));
        assert!(!m.add_calls.iter().any(|c| c.0 == 0xA1));
        assert!(m.add_calls.iter().any(|c| c.0 == 0xA2));
        assert!(m.add_calls.iter().any(|c| c.0 == 0xA3));
        assert_eq!(m.set_item_calls, vec![(0x303, 0x55)]);
        assert!(gear_lines.iter().any(|l| l
            == "gear: player 3 (Live): its copy's fishing rod set to item state 0x00000055"));
        assert!(!gear_lines.iter().any(|l| l.contains("Dead")));
        assert!(!m.find_calls.iter().any(|c| c.0 == 0xA1));
    }

    #[test]
    fn step_offline_keeps_pointing_without_nodes() {
        let mut m = Mock::new();
        let mut g = GearSync::new();
        m.id = -1;
        m.point_key = 'B' as i32;
        m.key_down = true;
        m.game_in_front = true;
        m.ped_ids.insert(ME, 42);
        m.model.insert(ME, 0x1234);
        m.aim = [1.0, 2.0, 3.0];
        g.step(&mut m, ME, gear::K_FLASHLIGHT as u64, 0);
        assert!(m.nodes.is_empty());
        assert!(g.my_point.on && g.my_point.asked);
        assert_eq!(m.request_dicts.len(), 1);
        let dict = g.my_point.dict;
        m.dict_loaded.insert(dict, true);
        g.step(&mut m, ME, gear::K_FLASHLIGHT as u64, 250);
        assert_eq!(m.play_blocks.len(), 1);
        assert_eq!(m.arm_calls, vec![(ME, 1.0, 2.0, 3.0)]);
        assert!(m.nodes.is_empty());
        assert!(m.inventory_calls.is_empty());
        assert!(m.weapon_obj_calls.is_empty());
    }

    #[test]
    fn hello_resets_wire_state_and_keeps_counters() {
        let mut g = GearSync::new();
        g.loadout.sent = true;
        g.loadout.last = vec![1, 2];
        g.loadout.next = 999;
        g.use_sent = gadget(gear::K_ROD, false, 5);
        g.use_sent_once = true;
        g.point_sent.sent_on = true;
        g.point_sent.sent_at = [1.0, 2.0, 3.0];
        g.point_sent.sent_when = 77;
        g.theirs.insert(1, Theirs::default());
        g.use_read_at = 6;
        g.my_point.on = true;
        g.my_point.dict = 9;
        g.key_held = true;
        g.body_ok = 1;
        g.gives = 5;
        g.give_refused = 2;
        g.point_replays = 4;
        g.loadout_off_said = true;
        g.drift_said = true;
        g.item_said = true;
        g.arm_fault_said = true;
        g.attach_next = 9;
        g.attach_last_a = 3;
        g.attach_last_b = 4;
        g.attach_broken = true;
        g.attach_lines = 4;
        g.attach_read_at = 8;
        g.hello();
        assert!(!g.loadout.sent);
        assert!(g.loadout.last.is_empty());
        assert_eq!(g.loadout.next, 0);
        assert_eq!(g.use_sent, gear::Use::default());
        assert!(!g.use_sent_once);
        assert!(!g.point_sent.sent_on);
        assert_eq!(g.point_sent.sent_at, [0.0, 0.0, 0.0]);
        assert_eq!(g.point_sent.sent_when, 0);
        assert!(g.theirs.is_empty());
        assert_eq!(g.use_read_at, 6);
        assert!(g.my_point.on);
        assert_eq!(g.my_point.dict, 9);
        assert!(g.key_held);
        assert_eq!(g.body_ok, 1);
        assert_eq!(g.gives, 5);
        assert_eq!(g.give_refused, 2);
        assert_eq!(g.point_replays, 4);
        assert!(g.loadout_off_said);
        assert!(g.drift_said);
        assert!(g.item_said);
        assert!(g.arm_fault_said);
        assert_eq!(g.attach_next, 9);
        assert_eq!(g.attach_last_a, 3);
        assert_eq!(g.attach_last_b, 4);
        assert!(g.attach_broken);
        assert_eq!(g.attach_lines, 4);
        assert_eq!(g.attach_read_at, 8);
    }
}
