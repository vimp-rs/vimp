use crate::aim;
use crate::arm;
use crate::follow;
use crate::throwsync;

pub const K_TASK_SHOOT_WITH_WEAPON: u64 = 0xD675_188D_F755_6A17;
pub const K_GO_TO_WHILE_AIMING: u64 = 0xC7A4_753F_EECE_A54C;
pub const K_WEAPON_ENTITY: u64 = 0x650F_4A03_C4C6_F56C;
pub const K_BONE_INDEX_BY_NAME: u64 = 0x3893_EDB1_4535_7016;
pub const K_BONE_POSITION: u64 = 0xCB97_E35A_7D30_5AF1;
pub const K_IS_WEAPON_THROWABLE: u64 = 0xED25_7DEE_CF18_3E94;
pub const K_GUN_TASK: i32 = 0x152;
pub const K_SHOT_GUARD_MS: u64 = 700;

pub fn often(n: u32) -> bool {
    n <= 8 || (n & (n - 1)) == 0
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Counts {
    pub stand: u32,
    pub walk: u32,
    pub ended: u32,
    pub fired: u32,
    pub failed: u32,
    pub muzzle_bone: u32,
    pub muzzle_ahead: u32,
    pub muzzle_none: u32,
    pub checks: u32,
    pub misses: u32,
    pub reloads: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SyncCounts {
    pub aim_orders: u32,
    pub aim_failed: u32,
    pub aim_ends: u32,
    pub gun_misses: u32,
    pub aim_failed_new: u32,
    pub gun_miss: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Remote {
    pub name: String,
    pub ped: u64,
    pub weapon: u64,
    pub dead: bool,
    pub stance: u8,
    pub aiming: bool,
    pub aim_at: [f32; 3],
    pub aim_at_when: u64,
    pub aim_prev: [f32; 3],
    pub aim_prev_when: u64,
    pub shot_at: [f32; 3],
    pub shot_at_when: u64,
    pub aim_state: aim::State,
    pub aim_ped: u64,
    pub aim_check_at: u64,
    pub aim_walk_goal: [f32; 2],
    pub aim_walk_dir: [f32; 2],
    pub aim_walk_at: u64,
    pub aim_walk_class: u8,
    pub throw_ped: u64,
    pub throw_at: u64,
    pub reload_ped: u64,
    pub reload_at: u64,
    pub reload_took: i32,
    pub follow: follow::State,
    pub sync: SyncCounts,
}

impl Default for Remote {
    fn default() -> Self {
        Remote {
            name: String::new(),
            ped: 0,
            weapon: 0,
            dead: false,
            stance: 0,
            aiming: false,
            aim_at: [0.0; 3],
            aim_at_when: 0,
            aim_prev: [0.0; 3],
            aim_prev_when: 0,
            shot_at: [0.0; 3],
            shot_at_when: 0,
            aim_state: aim::State::default(),
            aim_ped: 0,
            aim_check_at: 0,
            aim_walk_goal: [0.0; 2],
            aim_walk_dir: [0.0; 2],
            aim_walk_at: 0,
            aim_walk_class: 0,
            throw_ped: 0,
            throw_at: 0,
            reload_ped: 0,
            reload_at: 0,
            reload_took: -1,
            follow: follow::State::default(),
            sync: SyncCounts::default(),
        }
    }
}

pub trait Host {
    fn aim_sync_on(&mut self) -> bool;
    fn aim_extrap_ms(&mut self) -> i32;
    fn aim_every_ms(&mut self) -> f64;
    fn native_exists(&mut self, hash: u64) -> bool;
    fn log(&mut self, line: &str);
    fn bb(&mut self, id: u16, what: &str, at: Option<[f32; 3]>, extra: f32);
    fn weapon_task_call(&mut self, ped: u64, block: &[u8; aim::BLOCK_SIZE]) -> bool;
    fn walk_aim_task_call(&mut self, ped: u64, goal: [f32; 3], at: [f32; 3], blend: f32) -> bool;
    fn clear_ped_tasks(&mut self, ped: u64) -> bool;
    fn gun_task_active(&mut self, ped: u64) -> i32;
    fn guarded_reloading(&mut self, ped: u64) -> Option<bool>;
    fn weapon_entity(&mut self, ped: u64) -> Option<u64>;
    fn entity_valid(&mut self, entity: u64) -> bool;
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn bone_index_by_name(&mut self, entity: u64, hash: u32) -> Option<i32>;
    fn bone_position(&mut self, entity: u64, bone: i32) -> Option<[f32; 3]>;
    fn entity_coords(&mut self, entity: u64) -> Option<[f32; 3]>;
    fn is_weapon_throwable(&mut self, hash: u32) -> Option<bool>;
    fn ped_in_any_vehicle(&mut self, ped: u64) -> bool;
    fn set_desired_move_blend_ratio(&mut self, ped: u64, ratio: f32);
    fn entity_speed(&mut self, entity: u64) -> f32;
    fn melee_guard_broken(&mut self) -> bool;
    fn melee_guard_until(&mut self) -> u64;
    fn set_melee_guard_until(&mut self, until: u64);
    fn refresh_melee_guard(&mut self, now: u64);
    fn melee_guard_on(&mut self) -> bool;
}

#[derive(Debug, Clone, PartialEq)]
pub struct AimSync {
    pub on_state: i32,
    pub have_weapon_task: bool,
    pub have_walk_aim: bool,
    pub have_muzzle: bool,
    pub counts: Counts,
    pub throw_it: u32,
}

impl Default for AimSync {
    fn default() -> Self {
        AimSync {
            on_state: -1,
            have_weapon_task: false,
            have_walk_aim: false,
            have_muzzle: false,
            counts: Counts::default(),
            throw_it: 0,
        }
    }
}

impl AimSync {
    pub fn new() -> Self {
        AimSync::default()
    }

    pub fn on<H: Host>(&mut self, host: &mut H) -> bool {
        if self.on_state >= 0 {
            return self.on_state == 1;
        }
        self.on_state = 0;
        if !host.aim_sync_on() {
            host.log("aim: off: aim_sync=0 (an aiming copy is only turned to its player's aim)");
            return false;
        }
        self.have_weapon_task = host.native_exists(K_TASK_SHOOT_WITH_WEAPON);
        self.have_walk_aim = host.native_exists(K_GO_TO_WHILE_AIMING);
        self.have_muzzle = host.native_exists(K_WEAPON_ENTITY)
            && host.native_exists(K_BONE_INDEX_BY_NAME)
            && host.native_exists(K_BONE_POSITION);
        if !self.have_weapon_task && !self.have_walk_aim {
            host.log("aim: off: this game has neither the weapon task nor the walk-while-aiming task");
            return false;
        }
        self.on_state = 1;
        host.log(&format!(
            "aim: on (aim_sync=1): an aiming copy raises its weapon at its player's aim (weapon task {}, walk-while-aiming task {}); bullets leave the weapon's muzzle: {}; a standing copy fires its own weapon",
            if self.have_weapon_task { "found" } else { "NOT in this game" },
            if self.have_walk_aim { "found" } else { "NOT in this game" },
            if self.have_muzzle { "yes" } else { "no (natives not in this game: from the gun hand)" }
        ));
        true
    }

    pub fn weapon_task<H: Host>(
        &mut self,
        host: &mut H,
        ped: u64,
        mode: u32,
        at: &[f32; 3],
        duration_ms: i32,
        pattern: u32,
    ) -> bool {
        if !self.have_weapon_task {
            return false;
        }
        let mut block = [0u8; aim::BLOCK_SIZE];
        aim::params(&mut block, mode, at, duration_ms, pattern);
        host.weapon_task_call(ped, &block)
    }

    pub fn walk_aim_task<H: Host>(
        &mut self,
        host: &mut H,
        ped: u64,
        goal: &[f32; 3],
        at: &[f32; 3],
        blend: f32,
    ) -> bool {
        if !self.have_walk_aim {
            return false;
        }
        host.walk_aim_task_call(ped, *goal, *at, blend)
    }

    pub fn clear_tasks<H: Host>(&mut self, host: &mut H, ped: u64) -> bool {
        host.clear_ped_tasks(ped)
    }

    pub fn gun_task_active<H: Host>(&mut self, host: &mut H, ped: u64) -> i32 {
        host.gun_task_active(ped)
    }

    pub fn guarded_reloading<H: Host>(&mut self, host: &mut H, ped: u64) -> Option<bool> {
        host.guarded_reloading(ped)
    }

    pub fn muzzle_read<H: Host>(
        &mut self,
        host: &mut H,
        ped: u64,
        out: &mut [f32; 3],
        obj: &mut u64,
    ) -> i32 {
        let Some(o) = host.weapon_entity(ped) else {
            return 0;
        };
        if !host.entity_valid(o) || !host.entity_exists(o) {
            return 0;
        }
        *obj = o;
        let Some(bone) = host.bone_index_by_name(o, aim::GUN_MUZZLE) else {
            return 0;
        };
        if bone >= 0 {
            let Some(b) = host.bone_position(o, bone) else {
                return 0;
            };
            if b[0].is_finite()
                && b[1].is_finite()
                && b[2].is_finite()
                && (b[0] != 0.0 || b[1] != 0.0 || b[2] != 0.0)
            {
                out[0] = b[0];
                out[1] = b[1];
                out[2] = b[2];
                return 1;
            }
        }
        let Some(c) = host.entity_coords(o) else {
            return 0;
        };
        out[0] = c[0];
        out[1] = c[1];
        out[2] = c[2];
        2
    }

    pub fn muzzle<H: Host>(
        &mut self,
        host: &mut H,
        ped: u64,
        copy: &[f32; 3],
        to: &[f32; 3],
        from: &mut [f32; 3],
        obj: &mut u64,
    ) -> bool {
        if !self.on(host) || !self.have_muzzle {
            return false;
        }
        let mut at = [0.0f32; 3];
        let mut o = 0u64;
        let how = self.muzzle_read(host, ped, &mut at, &mut o);
        if how == 2 {
            let origin = [at[0], at[1], at[2]];
            let mut ahead = [0.0f32; 3];
            aim::ahead_of(&origin, to, 0.3, &mut ahead);
            at = ahead;
        }
        let close_by = how != 0
            && at[0].is_finite()
            && at[1].is_finite()
            && at[2].is_finite()
            && (at[0] - copy[0]).abs() < 3.0
            && (at[1] - copy[1]).abs() < 3.0
            && (at[2] - copy[2]).abs() < 3.0;
        if !close_by {
            self.counts.muzzle_none += 1;
            if often(self.counts.muzzle_none) {
                host.log(&format!(
                    "aim: a copy's weapon object was not found: its bullet starts at the gun hand ({} so far)",
                    self.counts.muzzle_none
                ));
            }
            return false;
        }
        if how == 1 {
            self.counts.muzzle_bone += 1;
            if self.counts.muzzle_bone == 1 {
                host.log("aim: a copy's bullet leaves its weapon at the muzzle bone (gun_muzzle)");
            }
        } else {
            self.counts.muzzle_ahead += 1;
            if self.counts.muzzle_ahead == 1 {
                host.log("aim: a copy's bullet leaves its weapon 0.3 m ahead of the weapon (no muzzle bone)");
            }
        }
        from[0] = at[0];
        from[1] = at[1];
        from[2] = at[2];
        *obj = o;
        true
    }

    pub fn throwable<H: Host>(&mut self, host: &mut H, weapon: u32) -> bool {
        if weapon == 0 {
            return false;
        }
        host.is_weapon_throwable(weapon).unwrap_or(false)
    }

    pub fn throw_it<H: Host>(
        &mut self,
        host: &mut H,
        id: u16,
        rm: &mut Remote,
        at: &[f32; 3],
        now: u64,
    ) -> bool {
        if !self.on(host) || !self.have_weapon_task {
            return false;
        }
        if throwing(rm, now) {
            return true;
        }
        let standing = if rm.aim_state.on {
            !rm.aim_state.walking
        } else {
            rm.follow.standing
        };
        if !standing
            || rm.dead
            || rm.stance == 9
            || host.ped_in_any_vehicle(rm.ped)
            || !self.throwable(host, arm::normalize(rm.weapon))
        {
            return false;
        }
        if !self.weapon_task(
            host,
            rm.ped,
            aim::MODE_FIRE,
            at,
            aim::FIRE_MS,
            aim::SINGLE_SHOT,
        ) {
            return false;
        }
        rm.throw_ped = rm.ped;
        rm.throw_at = now;
        self.throw_it += 1;
        if often(self.throw_it) {
            host.log(&format!(
                "throw: player {} ({}): its copy throws ({} so far)",
                id, rm.name, self.throw_it
            ));
        }
        true
    }

    pub fn shot<H: Host>(
        &mut self,
        host: &mut H,
        id: u16,
        rm: &mut Remote,
        at: &[f32; 3],
        now: u64,
    ) -> bool {
        if !self.on(host) {
            return false;
        }
        rm.shot_at = *at;
        rm.shot_at_when = now;
        if self.throw_it(host, id, rm, at, now) {
            return true;
        }
        let standing = if rm.aim_state.on {
            !rm.aim_state.walking
        } else {
            rm.follow.standing
        };
        if !standing
            || rm.aim_ped != rm.ped
            || arm::normalize(rm.weapon) == 0
            || host.melee_guard_broken()
        {
            return false;
        }
        let until = now
            .wrapping_add(aim::FIRE_MS as u64)
            .wrapping_add(K_SHOT_GUARD_MS);
        if host.melee_guard_until() < until {
            host.set_melee_guard_until(until);
        }
        host.refresh_melee_guard(now);
        if !host.melee_guard_on() {
            return false;
        }
        if !self.weapon_task(
            host,
            rm.ped,
            aim::MODE_FIRE,
            at,
            aim::FIRE_MS,
            aim::SINGLE_SHOT,
        ) {
            return false;
        }
        rm.aim_state.fired = now;
        self.counts.fired += 1;
        if often(self.counts.fired) {
            host.log(&format!(
                "aim: player {} ({}): its copy fires its own weapon with the weapon task ({} so far)",
                id, rm.name, self.counts.fired
            ));
        }
        true
    }

    pub fn frame<H: Host>(
        &mut self,
        host: &mut H,
        id: u16,
        rm: &mut Remote,
        o: &follow::Step,
        cur: [f32; 3],
        pose: [f32; 3],
        now: u64,
        vel: [f32; 3],
        mbr: f32,
    ) -> bool {
        if !self.on(host) {
            return false;
        }
        if rm.aim_ped != rm.ped {
            rm.aim_ped = rm.ped;
            rm.aim_state = aim::State::default();
        }
        if rm.throw_at != 0 {
            let standing = if rm.aim_state.on {
                !rm.aim_state.walking
            } else {
                rm.follow.standing
            };
            if throwing(rm, now) && throwsync::throw_holds(now.wrapping_sub(rm.throw_at), standing)
            {
                return true;
            }
            rm.throw_at = 0;
        }
        if rm.reload_ped != rm.ped || rm.dead {
            rm.reload_at = 0;
        }
        if rm.reload_at != 0 {
            let since = now.wrapping_sub(rm.reload_at);
            let standing = if rm.aim_state.on {
                !rm.aim_state.walking
            } else {
                rm.follow.standing
            };
            let mut reloading = false;
            if since >= aim::RELOAD_CHECK_MS {
                if let Some(r) = self.guarded_reloading(host, rm.ped) {
                    reloading = r;
                }
                if rm.reload_took < 0 {
                    rm.reload_took = if reloading { 1 } else { 0 };
                    self.counts.reloads += 1;
                    if often(self.counts.reloads) {
                        host.log(&format!(
                            "aim: player {} ({}) reloads: its copy {} 400 ms on ({}; {} so far)",
                            id,
                            rm.name,
                            if reloading { "reloads" } else { "does NOT reload" },
                            if standing {
                                "standing, aim orders held"
                            } else {
                                "walking"
                            },
                            self.counts.reloads
                        ));
                    }
                }
            }
            if aim::reload_holds(since, standing, reloading) {
                return rm.aim_state.on;
            }
            rm.reload_at = 0;
        }
        let armed = arm::normalize(rm.weapon) != 0;
        let mut input = aim::Input::default();
        aim::input_from(
            armed,
            rm.aiming,
            &rm.aim_at,
            rm.aim_at_when,
            &rm.shot_at,
            rm.shot_at_when,
            &mut input,
        );
        let mut at = [0.0f32; 3];
        let aim_every = host.aim_every_ms();
        let aim_extrap = host.aim_extrap_ms();
        let mut want = aim::resolved_at(
            &input,
            &rm.aim_prev,
            rm.aim_prev_when,
            now,
            aim_extrap,
            aim_every,
            &pose,
            &mut at,
        );
        let moving = !rm.follow.standing && self.have_walk_aim;
        if want && !moving && !self.have_weapon_task {
            want = false;
        }
        if rm.aim_check_at != 0 && now >= rm.aim_check_at {
            rm.aim_check_at = 0;
            if rm.aim_state.on {
                let active = self.gun_task_active(host, rm.ped);
                self.counts.checks += 1;
                if often(self.counts.checks)
                    || (active == 0 && often(self.counts.misses + 1))
                {
                    host.log(&format!(
                        "aim: player {} ({}): gun task on its copy {} (1: it aims; {} order, {} checks so far)",
                        id,
                        rm.name,
                        active,
                        if rm.aim_state.walking {
                            "walking"
                        } else {
                            "standing"
                        },
                        self.counts.checks
                    ));
                }
                if active == 0 {
                    self.counts.misses += 1;
                    rm.sync.gun_misses += 1;
                    rm.sync.gun_miss = true;
                    rm.aim_state.given = 0;
                    host.bb(id, "aim-miss", None, 0.0);
                }
                rm.aim_check_at = now.wrapping_add(2000);
            }
        }
        let sp = (vel[0] * vel[0] + vel[1] * vel[1]).sqrt();
        let mut walk_order = o.task;
        let mut wgoal = [0.0f32; 3];
        let far_goal = moving && sp > aim::RUN_STILL_MPS;
        let mut aim_mbr = mbr;
        let mut cls = 0u8;
        if far_goal {
            let dx = vel[0] / sp;
            let dy = vel[1] / sp;
            cls = aim::move_class(sp);
            aim_mbr = aim::class_blend(cls);
            if rm.aim_state.on && rm.aim_state.walking {
                host.set_desired_move_blend_ratio(rm.ped, aim::held_blend(mbr));
            }
            wgoal[0] = pose[0] + dx * 4.0;
            wgoal[1] = pose[1] + dy * 4.0;
            wgoal[2] = pose[2];
            let cos_a = dx * rm.aim_walk_dir[0] + dy * rm.aim_walk_dir[1];
            let gx = rm.aim_walk_goal[0] - cur[0];
            let gy = rm.aim_walk_goal[1] - cur[1];
            let left = (gx * gx + gy * gy).sqrt();
            let since = now.wrapping_sub(rm.aim_walk_at);
            let stuck = since > 300 && host.entity_speed(rm.ped) < 0.3;
            walk_order = rm.aim_walk_at == 0
                || stuck
                || aim::run_order_due(cls, rm.aim_walk_class, cos_a, left < 2.0, since);
        }
        let was_on = rm.aim_state.on;
        let run_tune = moving;
        let action = aim::decide(
            &mut rm.aim_state,
            want,
            &at,
            moving,
            walk_order,
            &cur,
            now,
            if run_tune {
                aim::RUN_AIM_TURN
            } else {
                aim::RETASK_TURN
            },
            if run_tune {
                aim::RUN_MIN_MS
            } else {
                aim::RETASK_MIN_MS
            },
        );
        match action {
            aim::Action::AimStand => {
                rm.aim_walk_at = 0;
                host.bb(id, "aim-stand", Some(at), 0.0);
                let ok = self.weapon_task(host, rm.ped, aim::MODE_AIM, &at, -1, 0);
                rm.sync.aim_orders += 1;
                if !ok {
                    self.counts.failed += 1;
                    rm.sync.aim_failed += 1;
                    rm.sync.aim_failed_new += 1;
                }
                if !was_on {
                    rm.aim_check_at = now.wrapping_add(500);
                }
                self.counts.stand += 1;
                if often(self.counts.stand) {
                    host.log(&format!(
                        "aim: player {} ({}) aims at {:.1} {:.1} {:.1}, standing: weapon task {} ({} so far)",
                        id,
                        rm.name,
                        at[0],
                        at[1],
                        at[2],
                        if ok { "given" } else { "FAILED (guarded)" },
                        self.counts.stand
                    ));
                }
            }
            aim::Action::AimWalk => {
                let mut goal = [
                    if o.task { o.goal[0] } else { pose[0] },
                    if o.task { o.goal[1] } else { pose[1] },
                    if o.task { o.goal[2] } else { pose[2] },
                ];
                let mut blend = if o.task {
                    o.blend
                } else if rm.follow.last_blend > 0.0 {
                    rm.follow.last_blend
                } else {
                    1.0
                };
                let mut skip = false;
                if far_goal {
                    goal = wgoal;
                    blend = aim_mbr;
                    rm.aim_walk_goal[0] = wgoal[0];
                    rm.aim_walk_goal[1] = wgoal[1];
                    rm.aim_walk_dir[0] = vel[0] / sp;
                    rm.aim_walk_dir[1] = vel[1] / sp;
                    rm.aim_walk_class = cls;
                    rm.aim_walk_at = now;
                } else if !o.task && rm.follow.last_issued == 0 {
                    rm.aim_state.given = 0;
                    skip = true;
                }
                if !skip {
                    host.bb(id, "aim-walk", Some(goal), blend);
                    let ok = self.walk_aim_task(host, rm.ped, &goal, &at, blend);
                    rm.sync.aim_orders += 1;
                    if !ok {
                        self.counts.failed += 1;
                        rm.sync.aim_failed += 1;
                        rm.sync.aim_failed_new += 1;
                    }
                    if !was_on {
                        rm.aim_check_at = now.wrapping_add(500);
                    }
                    self.counts.walk += 1;
                    if often(self.counts.walk) {
                        host.log(&format!(
                            "aim: player {} ({}) aims at {:.1} {:.1} {:.1}, walking to {:.1} {:.1}: walk-while-aiming task {} ({} so far)",
                            id,
                            rm.name,
                            at[0],
                            at[1],
                            at[2],
                            goal[0],
                            goal[1],
                            if ok { "given" } else { "FAILED (guarded)" },
                            self.counts.walk
                        ));
                    }
                }
            }
            aim::Action::End => {
                rm.aim_walk_at = 0;
                host.bb(id, "aim-end", None, 0.0);
                rm.sync.aim_ends += 1;
                rm.aim_check_at = 0;
                self.clear_tasks(host, rm.ped);
                rm.follow.last_issued = 0;
                rm.follow.last_task = 0;
                rm.follow.standing = false;
                self.counts.ended += 1;
                if often(self.counts.ended) {
                    host.log(&format!(
                        "aim: player {} ({}) no longer aims: its copy's tasks cleared ({} so far)",
                        id, rm.name, self.counts.ended
                    ));
                }
                return false;
            }
            aim::Action::None => {}
        }
        rm.aim_state.on
    }
}

pub fn throwing(rm: &Remote, now: u64) -> bool {
    rm.throw_at != 0
        && rm.throw_ped == rm.ped
        && !rm.dead
        && now.wrapping_sub(rm.throw_at) < throwsync::K_THROW_MS
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    #[derive(Debug, Clone)]
    struct Mock {
        aim_sync: bool,
        extrap_ms: i32,
        aim_every: f64,
        natives: HashSet<u64>,
        logs: Vec<String>,
        bb_calls: Vec<(u16, String, Option<[f32; 3]>, f32)>,
        weapon_calls: Vec<(u64, Vec<u8>)>,
        weapon_ok: bool,
        walk_calls: Vec<(u64, [f32; 3], [f32; 3], f32)>,
        walk_ok: bool,
        clear_calls: Vec<u64>,
        clear_ok: bool,
        gun_active: i32,
        reloading: Option<bool>,
        reload_calls: Vec<u64>,
        weapon_obj: Option<u64>,
        invalid: HashSet<u64>,
        missing: HashSet<u64>,
        bones: HashMap<(u64, u32), i32>,
        bone_index_fault: HashSet<u64>,
        bone_pos: HashMap<(u64, i32), [f32; 3]>,
        coords: HashMap<u64, [f32; 3]>,
        throwable: HashSet<u32>,
        throwable_fault: bool,
        in_vehicle: HashSet<u64>,
        set_blends: Vec<(u64, f32)>,
        speeds: HashMap<u64, f32>,
        melee_broken: bool,
        melee_until: u64,
        melee_on: bool,
        set_guard_calls: Vec<u64>,
        refresh_calls: Vec<u64>,
    }

    impl Mock {
        fn new() -> Self {
            let mut natives = HashSet::new();
            for k in [
                K_TASK_SHOOT_WITH_WEAPON,
                K_GO_TO_WHILE_AIMING,
                K_WEAPON_ENTITY,
                K_BONE_INDEX_BY_NAME,
                K_BONE_POSITION,
            ] {
                natives.insert(k);
            }
            Mock {
                aim_sync: true,
                extrap_ms: 80,
                aim_every: 100.0,
                natives,
                logs: Vec::new(),
                bb_calls: Vec::new(),
                weapon_calls: Vec::new(),
                weapon_ok: true,
                walk_calls: Vec::new(),
                walk_ok: true,
                clear_calls: Vec::new(),
                clear_ok: true,
                gun_active: 1,
                reloading: Some(false),
                reload_calls: Vec::new(),
                weapon_obj: None,
                invalid: HashSet::new(),
                missing: HashSet::new(),
                bones: HashMap::new(),
                bone_index_fault: HashSet::new(),
                bone_pos: HashMap::new(),
                coords: HashMap::new(),
                throwable: HashSet::new(),
                throwable_fault: false,
                in_vehicle: HashSet::new(),
                set_blends: Vec::new(),
                speeds: HashMap::new(),
                melee_broken: false,
                melee_until: 0,
                melee_on: true,
                set_guard_calls: Vec::new(),
                refresh_calls: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn aim_sync_on(&mut self) -> bool {
            self.aim_sync
        }
        fn aim_extrap_ms(&mut self) -> i32 {
            self.extrap_ms
        }
        fn aim_every_ms(&mut self) -> f64 {
            self.aim_every
        }
        fn native_exists(&mut self, hash: u64) -> bool {
            self.natives.contains(&hash)
        }
        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
        fn bb(&mut self, id: u16, what: &str, at: Option<[f32; 3]>, extra: f32) {
            self.bb_calls.push((id, what.to_string(), at, extra));
        }
        fn weapon_task_call(&mut self, ped: u64, block: &[u8; aim::BLOCK_SIZE]) -> bool {
            self.weapon_calls.push((ped, block.to_vec()));
            self.weapon_ok
        }
        fn walk_aim_task_call(&mut self, ped: u64, goal: [f32; 3], at: [f32; 3], blend: f32) -> bool {
            self.walk_calls.push((ped, goal, at, blend));
            self.walk_ok
        }
        fn clear_ped_tasks(&mut self, ped: u64) -> bool {
            self.clear_calls.push(ped);
            self.clear_ok
        }
        fn gun_task_active(&mut self, _ped: u64) -> i32 {
            self.gun_active
        }
        fn guarded_reloading(&mut self, ped: u64) -> Option<bool> {
            self.reload_calls.push(ped);
            self.reloading
        }
        fn weapon_entity(&mut self, _ped: u64) -> Option<u64> {
            self.weapon_obj
        }
        fn entity_valid(&mut self, entity: u64) -> bool {
            !self.invalid.contains(&entity)
        }
        fn entity_exists(&mut self, entity: u64) -> bool {
            !self.missing.contains(&entity)
        }
        fn bone_index_by_name(&mut self, entity: u64, hash: u32) -> Option<i32> {
            if self.bone_index_fault.contains(&entity) {
                None
            } else {
                Some(self.bones.get(&(entity, hash)).copied().unwrap_or(-1))
            }
        }
        fn bone_position(&mut self, entity: u64, bone: i32) -> Option<[f32; 3]> {
            self.bone_pos.get(&(entity, bone)).copied()
        }
        fn entity_coords(&mut self, entity: u64) -> Option<[f32; 3]> {
            self.coords.get(&entity).copied()
        }
        fn is_weapon_throwable(&mut self, hash: u32) -> Option<bool> {
            if self.throwable_fault {
                None
            } else {
                Some(self.throwable.contains(&hash))
            }
        }
        fn ped_in_any_vehicle(&mut self, ped: u64) -> bool {
            self.in_vehicle.contains(&ped)
        }
        fn set_desired_move_blend_ratio(&mut self, ped: u64, ratio: f32) {
            self.set_blends.push((ped, ratio));
        }
        fn entity_speed(&mut self, entity: u64) -> f32 {
            self.speeds.get(&entity).copied().unwrap_or(0.0)
        }
        fn melee_guard_broken(&mut self) -> bool {
            self.melee_broken
        }
        fn melee_guard_until(&mut self) -> u64 {
            self.melee_until
        }
        fn set_melee_guard_until(&mut self, until: u64) {
            self.set_guard_calls.push(until);
            self.melee_until = until;
        }
        fn refresh_melee_guard(&mut self, now: u64) {
            self.refresh_calls.push(now);
        }
        fn melee_guard_on(&mut self) -> bool {
            self.melee_on
        }
    }

    fn u32_at(b: &[u8], off: usize) -> u32 {
        u32::from_le_bytes(b[off..off + 4].try_into().unwrap())
    }

    fn i32_at(b: &[u8], off: usize) -> i32 {
        i32::from_le_bytes(b[off..off + 4].try_into().unwrap())
    }

    fn f32_at(b: &[u8], off: usize) -> f32 {
        f32::from_le_bytes(b[off..off + 4].try_into().unwrap())
    }

    fn record_of(b: &[u8]) -> (u32, [f32; 3], i32, u32) {
        (
            u32_at(b, 0),
            [f32_at(b, 0x30), f32_at(b, 0x34), f32_at(b, 0x38)],
            i32_at(b, 0x40),
            u32_at(b, 0x44),
        )
    }

    fn armed(ped: u64) -> Remote {
        Remote {
            name: "alice".to_string(),
            ped,
            weapon: 0x1234,
            ..Remote::default()
        }
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn often_is_first_eight_then_powers_of_two() {
        for n in 0..=8u32 {
            assert!(often(n));
        }
        assert!(!often(9));
        assert!(often(16));
        assert!(!often(17));
        assert!(often(32));
        assert!(often(64));
    }

    #[test]
    fn on_reports_disabled_missing_natives_and_caches() {
        let mut h = Mock::new();
        h.aim_sync = false;
        let mut c = AimSync::new();
        assert!(!c.on(&mut h));
        assert_eq!(c.on_state, 0);
        assert_eq!(
            h.logs,
            vec!["aim: off: aim_sync=0 (an aiming copy is only turned to its player's aim)".to_string()]
        );
        h.aim_sync = true;
        h.logs.clear();
        assert!(!c.on(&mut h));
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        h.natives.clear();
        let mut c = AimSync::new();
        assert!(!c.on(&mut h));
        assert_eq!(c.on_state, 0);
        assert_eq!(
            h.logs,
            vec!["aim: off: this game has neither the weapon task nor the walk-while-aiming task".to_string()]
        );

        let mut h = Mock::new();
        h.natives.remove(&K_GO_TO_WHILE_AIMING);
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        assert_eq!(c.on_state, 1);
        assert_eq!(
            h.logs,
            vec!["aim: on (aim_sync=1): an aiming copy raises its weapon at its player's aim (weapon task found, walk-while-aiming task NOT in this game); bullets leave the weapon's muzzle: yes; a standing copy fires its own weapon".to_string()]
        );
        h.logs.clear();
        assert!(c.on(&mut h));
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        h.natives.remove(&K_TASK_SHOOT_WITH_WEAPON);
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        assert!(h.logs[0].contains("weapon task NOT in this game, walk-while-aiming task found"));

        let mut h = Mock::new();
        h.natives.remove(&K_WEAPON_ENTITY);
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        assert!(h.logs[0].contains("muzzle: no (natives not in this game: from the gun hand)"));
    }

    #[test]
    fn weapon_walk_clear_and_probe_calls_are_gated() {
        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(!c.weapon_task(&mut h, 100, aim::MODE_FIRE, &[1.5, -2.0, 3.25], aim::FIRE_MS, aim::SINGLE_SHOT));
        assert!(h.weapon_calls.is_empty());
        assert!(!c.walk_aim_task(&mut h, 100, &[1.0; 3], &[2.0; 3], 0.5));
        assert!(h.walk_calls.is_empty());

        assert!(c.on(&mut h));
        assert!(c.weapon_task(&mut h, 100, aim::MODE_FIRE, &[1.5, -2.0, 3.25], aim::FIRE_MS, aim::SINGLE_SHOT));
        let (ped, block) = &h.weapon_calls[0];
        assert_eq!(*ped, 100);
        let (mode, at, dur, pat) = record_of(block);
        assert_eq!(mode, aim::MODE_FIRE);
        assert_eq!(at, [1.5, -2.0, 3.25]);
        assert_eq!(dur, aim::FIRE_MS);
        assert_eq!(pat, aim::SINGLE_SHOT);
        assert_eq!(block.len(), aim::BLOCK_SIZE);
        assert_eq!(block[0x4C], 1);

        assert!(c.walk_aim_task(&mut h, 101, &[4.0, 5.0, 6.0], &[7.0, 8.0, 9.0], 0.75));
        assert_eq!(h.walk_calls[0], (101, [4.0, 5.0, 6.0], [7.0, 8.0, 9.0], 0.75));
        assert!(c.clear_tasks(&mut h, 102));
        assert_eq!(h.clear_calls, vec![102]);
        assert_eq!(c.gun_task_active(&mut h, 102), 1);
        assert_eq!(c.guarded_reloading(&mut h, 102), Some(false));
        assert_eq!(h.reload_calls, vec![102]);

        let mut h = Mock::new();
        h.natives.remove(&K_TASK_SHOOT_WITH_WEAPON);
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        assert!(!c.weapon_task(&mut h, 100, aim::MODE_AIM, &[0.0; 3], -1, 0));
        assert!(h.weapon_calls.is_empty());
        assert!(c.walk_aim_task(&mut h, 100, &[0.0; 3], &[0.0; 3], 1.0));
    }

    #[test]
    fn muzzle_read_prefers_nonzero_finite_bone_then_falls_back_to_coords() {
        let mut h = Mock::new();
        let mut c = AimSync::new();
        let mut out = [9.0f32; 3];
        let mut obj = 5u64;
        assert_eq!(c.muzzle_read(&mut h, 100, &mut out, &mut obj), 0);
        assert_eq!(out, [9.0; 3]);
        assert_eq!(obj, 5);

        h.weapon_obj = Some(500);
        h.invalid.insert(500);
        assert_eq!(c.muzzle_read(&mut h, 100, &mut out, &mut obj), 0);
        h.invalid.clear();
        h.missing.insert(500);
        assert_eq!(c.muzzle_read(&mut h, 100, &mut out, &mut obj), 0);
        h.missing.clear();
        assert_eq!(c.muzzle_read(&mut h, 100, &mut out, &mut obj), 0);

        h.coords.insert(500, [4.0, 5.0, 6.0]);
        assert_eq!(c.muzzle_read(&mut h, 100, &mut out, &mut obj), 2);
        assert_eq!(out, [4.0, 5.0, 6.0]);
        assert_eq!(obj, 500);

        h.bones.insert((500, aim::GUN_MUZZLE), -1);
        out = [0.0; 3];
        assert_eq!(c.muzzle_read(&mut h, 100, &mut out, &mut obj), 2);
        assert_eq!(out, [4.0, 5.0, 6.0]);

        h.bones.insert((500, aim::GUN_MUZZLE), 3);
        h.bone_pos.insert((500, 3), [0.0, 0.0, 0.0]);
        assert_eq!(c.muzzle_read(&mut h, 100, &mut out, &mut obj), 2);
        h.bone_pos.insert((500, 3), [f32::NAN, 1.0, 2.0]);
        assert_eq!(c.muzzle_read(&mut h, 100, &mut out, &mut obj), 2);
        h.bone_pos.insert((500, 3), [1.5, 2.5, 3.5]);
        assert_eq!(c.muzzle_read(&mut h, 100, &mut out, &mut obj), 1);
        assert_eq!(out, [1.5, 2.5, 3.5]);
        assert_eq!(obj, 500);

        h.bone_pos.remove(&(500, 3));
        assert_eq!(c.muzzle_read(&mut h, 100, &mut out, &mut obj), 0);
        h.bones.insert((500, aim::GUN_MUZZLE), -1);
        assert_eq!(c.muzzle_read(&mut h, 100, &mut out, &mut obj), 2);
        h.bone_index_fault.insert(500);
        assert_eq!(c.muzzle_read(&mut h, 100, &mut out, &mut obj), 0);
        h.bone_index_fault.clear();
        h.coords.remove(&500);
        assert_eq!(c.muzzle_read(&mut h, 100, &mut out, &mut obj), 0);
    }

    #[test]
    fn muzzle_uses_bone_or_steps_ahead_and_counts_first_exact_logs() {
        let mut h = Mock::new();
        h.aim_sync = false;
        let mut off = AimSync::new();
        let mut from = [7.0f32; 3];
        let mut obj = 0u64;
        assert!(!off.muzzle(&mut h, 100, &[10.0, 0.0, 0.0], &[30.0, 0.0, 0.0], &mut from, &mut obj));
        assert_eq!(from, [7.0; 3]);
        assert_eq!(off.counts.muzzle_none, 0);

        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        h.logs.clear();
        assert!(!c.muzzle(&mut h, 100, &[10.0, 0.0, 0.0], &[30.0, 0.0, 0.0], &mut from, &mut obj));
        assert_eq!(c.counts.muzzle_none, 1);
        assert_eq!(h.logs, vec!["aim: a copy's weapon object was not found: its bullet starts at the gun hand (1 so far)".to_string()]);

        h.weapon_obj = Some(500);
        h.bones.insert((500, aim::GUN_MUZZLE), 3);
        h.bone_pos.insert((500, 3), [10.0, 0.5, 0.0]);
        assert!(c.muzzle(&mut h, 100, &[10.0, 0.0, 0.0], &[30.0, 0.0, 0.0], &mut from, &mut obj));
        assert_eq!(from, [10.0, 0.5, 0.0]);
        assert_eq!(obj, 500);
        assert_eq!(c.counts.muzzle_bone, 1);
        assert_eq!(h.logs.len(), 2);
        assert_eq!(h.logs[1], "aim: a copy's bullet leaves its weapon at the muzzle bone (gun_muzzle)");
        assert!(c.muzzle(&mut h, 100, &[10.0, 0.0, 0.0], &[30.0, 0.0, 0.0], &mut from, &mut obj));
        assert_eq!(c.counts.muzzle_bone, 2);
        assert_eq!(h.logs.len(), 2);

        h.bones.insert((500, aim::GUN_MUZZLE), -1);
        h.coords.insert(500, [10.0, 2.0, 0.0]);
        from = [7.0; 3];
        obj = 0;
        assert!(c.muzzle(&mut h, 100, &[10.0, 2.0, 0.0], &[30.0, 2.0, 0.0], &mut from, &mut obj));
        assert!(close(from[0], 10.3));
        assert!(close(from[1], 2.0));
        assert!(close(from[2], 0.0));
        assert_eq!(obj, 500);
        assert_eq!(c.counts.muzzle_ahead, 1);
        assert_eq!(h.logs.len(), 3);
        assert_eq!(h.logs[2], "aim: a copy's bullet leaves its weapon 0.3 m ahead of the weapon (no muzzle bone)");

        let before = from;
        let mut fresh_obj = 0;
        assert!(!c.muzzle(&mut h, 100, &[20.0, 2.0, 0.0], &[30.0, 2.0, 0.0], &mut from, &mut fresh_obj));
        assert_eq!(from, before);
        assert_eq!(fresh_obj, 0);
        assert_eq!(c.counts.muzzle_none, 2);

        let mut h = Mock::new();
        h.natives.remove(&K_BONE_POSITION);
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        h.weapon_obj = Some(500);
        assert!(!c.muzzle(&mut h, 100, &[10.0, 0.0, 0.0], &[30.0, 0.0, 0.0], &mut from, &mut obj));
        assert_eq!(c.counts.muzzle_none, 0);
    }

    #[test]
    fn throw_it_requires_standing_on_foot_throwable_and_sets_throw_fields() {
        let mut h = Mock::new();
        h.aim_sync = false;
        let mut c = AimSync::new();
        let mut rm = armed(100);
        rm.follow.standing = true;
        assert!(!c.throw_it(&mut h, 7, &mut rm, &[1.0, 2.0, 3.0], 1000));
        assert_eq!(rm.throw_at, 0);

        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        h.logs.clear();
        let mut rm = armed(100);
        rm.throw_ped = 100;
        rm.throw_at = 900;
        assert!(c.throw_it(&mut h, 7, &mut rm, &[1.0, 2.0, 3.0], 1000));
        assert_eq!(c.throw_it, 0);
        assert_eq!(rm.throw_at, 900);
        assert!(h.weapon_calls.is_empty());

        rm.throw_at = 0;
        rm.follow.standing = true;
        assert!(!c.throw_it(&mut h, 7, &mut rm, &[1.0, 2.0, 3.0], 1000));
        assert_eq!(rm.throw_ped, 100);
        assert!(h.weapon_calls.is_empty());

        rm.throw_ped = 0;
        h.throwable.insert(0x1234);
        rm.dead = true;
        assert!(!c.throw_it(&mut h, 7, &mut rm, &[1.0, 2.0, 3.0], 1000));
        rm.dead = false;
        rm.stance = 9;
        assert!(!c.throw_it(&mut h, 7, &mut rm, &[1.0, 2.0, 3.0], 1000));
        rm.stance = 0;
        h.in_vehicle.insert(100);
        assert!(!c.throw_it(&mut h, 7, &mut rm, &[1.0, 2.0, 3.0], 1000));
        h.in_vehicle.remove(&100);
        rm.follow.standing = false;
        assert!(!c.throw_it(&mut h, 7, &mut rm, &[1.0, 2.0, 3.0], 1000));
        assert!(h.weapon_calls.is_empty());

        rm.aim_state.on = true;
        h.weapon_ok = false;
        assert!(!c.throw_it(&mut h, 7, &mut rm, &[1.0, 2.0, 3.0], 1000));
        assert_eq!(rm.throw_at, 0);
        assert_eq!(rm.throw_ped, 0);
        assert_eq!(c.throw_it, 0);
        assert_eq!(h.weapon_calls.len(), 1);
        assert!(h.logs.is_empty());

        h.weapon_ok = true;
        assert!(c.throw_it(&mut h, 7, &mut rm, &[1.0, 2.0, 3.0], 2000));
        assert_eq!(rm.throw_ped, 100);
        assert_eq!(rm.throw_at, 2000);
        assert_eq!(c.throw_it, 1);
        assert_eq!(h.weapon_calls.len(), 2);
        let (ped, block) = &h.weapon_calls[1];
        assert_eq!(*ped, 100);
        let (mode, at, dur, pat) = record_of(block);
        assert_eq!(mode, aim::MODE_FIRE);
        assert_eq!(at, [1.0, 2.0, 3.0]);
        assert_eq!(dur, aim::FIRE_MS);
        assert_eq!(pat, aim::SINGLE_SHOT);
        assert_eq!(h.logs, vec!["throw: player 7 (alice): its copy throws (1 so far)".to_string()]);

        assert!(c.throw_it(&mut h, 7, &mut rm, &[1.0, 2.0, 3.0], 2500));
        assert_eq!(c.throw_it, 1);
        assert_eq!(h.weapon_calls.len(), 2);

        rm.throw_at = 0;
        rm.throw_ped = 0;
        rm.aim_state.walking = true;
        assert!(!c.throw_it(&mut h, 7, &mut rm, &[1.0, 2.0, 3.0], 3000));
        assert_eq!(rm.throw_at, 0);
    }

    #[test]
    fn shot_sets_fields_guards_fires_once_per_call_and_logs() {
        let mut h = Mock::new();
        h.aim_sync = false;
        let mut c = AimSync::new();
        let mut rm = armed(100);
        assert!(!c.shot(&mut h, 7, &mut rm, &[3.0, 4.0, 5.0], 1000));
        assert_eq!(rm.shot_at, [0.0; 3]);
        assert_eq!(rm.shot_at_when, 0);

        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        let mut rm = armed(100);
        assert!(!c.shot(&mut h, 7, &mut rm, &[3.0, 4.0, 5.0], 1000));
        assert_eq!(rm.shot_at, [3.0, 4.0, 5.0]);
        assert_eq!(rm.shot_at_when, 1000);
        assert_eq!(rm.aim_state.fired, 0);
        assert!(h.weapon_calls.is_empty());

        rm.follow.standing = true;
        assert!(!c.shot(&mut h, 7, &mut rm, &[3.0, 4.0, 5.0], 1000));
        rm.aim_ped = 100;
        rm.weapon = arm::UNARMED as u64;
        assert!(!c.shot(&mut h, 7, &mut rm, &[3.0, 4.0, 5.0], 1000));
        rm.weapon = 0x1234;
        h.melee_broken = true;
        assert!(!c.shot(&mut h, 7, &mut rm, &[3.0, 4.0, 5.0], 1000));
        h.melee_broken = false;
        assert!(h.weapon_calls.is_empty());
        assert!(h.refresh_calls.is_empty());

        h.weapon_ok = false;
        assert!(!c.shot(&mut h, 7, &mut rm, &[3.0, 4.0, 5.0], 1000));
        assert_eq!(h.set_guard_calls, vec![2000]);
        assert_eq!(h.refresh_calls, vec![1000]);
        assert_eq!(h.weapon_calls.len(), 1);
        assert_eq!(rm.aim_state.fired, 0);
        assert_eq!(c.counts.fired, 0);

        h.weapon_ok = true;
        h.melee_on = false;
        assert!(!c.shot(&mut h, 7, &mut rm, &[3.0, 4.0, 5.0], 2000));
        assert_eq!(h.weapon_calls.len(), 1);
        assert_eq!(h.refresh_calls, vec![1000, 2000]);
        assert_eq!(h.set_guard_calls, vec![2000, 3000]);

        h.melee_on = true;
        h.melee_until = 50_000;
        h.set_guard_calls.clear();
        h.refresh_calls.clear();
        h.weapon_calls.clear();
        h.logs.clear();
        assert!(c.shot(&mut h, 7, &mut rm, &[3.0, 4.0, 5.0], 2000));
        assert!(h.set_guard_calls.is_empty());
        assert_eq!(h.melee_until, 50_000);
        assert_eq!(h.refresh_calls, vec![2000]);
        assert_eq!(rm.aim_state.fired, 2000);
        assert_eq!(c.counts.fired, 1);
        assert_eq!(h.logs, vec!["aim: player 7 (alice): its copy fires its own weapon with the weapon task (1 so far)".to_string()]);
        let (ped, block) = &h.weapon_calls[0];
        assert_eq!(*ped, 100);
        let (mode, at, dur, pat) = record_of(block);
        assert_eq!(mode, aim::MODE_FIRE);
        assert_eq!(at, [3.0, 4.0, 5.0]);
        assert_eq!(dur, aim::FIRE_MS);
        assert_eq!(pat, aim::SINGLE_SHOT);

        assert!(c.shot(&mut h, 7, &mut rm, &[3.0, 4.0, 5.0], 2100));
        assert_eq!(c.counts.fired, 2);
        assert_eq!(rm.aim_state.fired, 2100);
        assert_eq!(h.logs.len(), 2);
        assert_eq!(h.logs[1], "aim: player 7 (alice): its copy fires its own weapon with the weapon task (2 so far)");

        h.melee_until = 0;
        assert!(c.shot(&mut h, 7, &mut rm, &[3.0, 4.0, 5.0], 2200));
        assert_eq!(h.set_guard_calls, vec![3200]);
        assert_eq!(c.counts.fired, 3);

        h.throwable.insert(0x1234);
        rm.aim_state.fired = 0;
        h.weapon_calls.clear();
        h.refresh_calls.clear();
        assert!(c.shot(&mut h, 7, &mut rm, &[9.0, 8.0, 7.0], 3000));
        assert_eq!(rm.throw_ped, 100);
        assert_eq!(rm.throw_at, 3000);
        assert_eq!(rm.aim_state.fired, 0);
        assert_eq!(c.counts.fired, 3);
        assert_eq!(rm.shot_at, [9.0, 8.0, 7.0]);
        assert_eq!(rm.shot_at_when, 3000);
        assert_eq!(h.weapon_calls.len(), 1);
        assert!(h.refresh_calls.is_empty());
        assert!(h.logs.iter().any(|l| l.contains("its copy throws")));
    }

    #[test]
    fn throwable_reads_the_native_and_respects_faults() {
        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(!c.throwable(&mut h, 0));
        assert!(!c.throwable(&mut h, 0xAA));
        h.throwable.insert(0xAA);
        assert!(c.throwable(&mut h, 0xAA));
        h.throwable_fault = true;
        assert!(!c.throwable(&mut h, 0xAA));
    }

    #[test]
    fn frame_disabled_returns_false_without_touching_the_remote() {
        let mut h = Mock::new();
        h.aim_sync = false;
        let mut c = AimSync::new();
        let o = follow::Step::default();
        let mut rm = armed(10);
        rm.aim_ped = 99;
        assert!(!c.frame(
            &mut h,
            3,
            &mut rm,
            &o,
            [0.0; 3],
            [0.0; 3],
            1000,
            [0.0; 3],
            1.0
        ));
        assert_eq!(rm.aim_ped, 99);
        assert_eq!(c.counts, Counts::default());
        assert_eq!(
            h.logs,
            vec!["aim: off: aim_sync=0 (an aiming copy is only turned to its player's aim)".to_string()]
        );
    }

    #[test]
    fn frame_standing_aims_checks_gun_task_and_retasks() {
        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        h.logs.clear();
        let o = follow::Step::default();
        let cur = [0.0f32; 3];
        let pose = [0.0f32; 3];
        let vel = [0.0f32; 3];
        let mut rm = armed(10);
        rm.follow.standing = true;
        rm.aiming = true;
        rm.aim_at = [20.0, 0.0, 0.0];
        rm.aim_at_when = 900;
        assert!(c.frame(&mut h, 3, &mut rm, &o, cur, pose, 1000, vel, 1.0));
        assert_eq!(rm.aim_ped, 10);
        assert!(rm.aim_state.on);
        assert!(!rm.aim_state.walking);
        assert_eq!(rm.aim_state.given, 1000);
        assert_eq!(rm.aim_check_at, 1500);
        assert_eq!(c.counts.stand, 1);
        assert_eq!(rm.sync.aim_orders, 1);
        assert_eq!(h.weapon_calls.len(), 1);
        let (ped, block) = &h.weapon_calls[0];
        assert_eq!(*ped, 10);
        let (mode, at, dur, pat) = record_of(block);
        assert_eq!(mode, aim::MODE_AIM);
        assert_eq!(at, [20.0, 0.0, 0.0]);
        assert_eq!(dur, -1);
        assert_eq!(pat, 0);
        assert_eq!(h.bb_calls, vec![(3, "aim-stand".to_string(), Some([20.0, 0.0, 0.0]), 0.0)]);
        assert_eq!(
            h.logs,
            vec!["aim: player 3 (alice) aims at 20.0 0.0 0.0, standing: weapon task given (1 so far)".to_string()]
        );

        assert!(c.frame(&mut h, 3, &mut rm, &o, cur, pose, 1100, vel, 1.0));
        assert_eq!(h.weapon_calls.len(), 1);
        assert_eq!(h.bb_calls.len(), 1);
        assert_eq!(h.logs.len(), 1);

        assert!(c.frame(&mut h, 3, &mut rm, &o, cur, pose, 1500, vel, 1.0));
        assert_eq!(c.counts.checks, 1);
        assert_eq!(rm.aim_check_at, 3500);
        assert_eq!(h.weapon_calls.len(), 1);
        assert_eq!(h.logs.len(), 2);
        assert_eq!(
            h.logs[1],
            "aim: player 3 (alice): gun task on its copy 1 (1: it aims; standing order, 1 checks so far)"
        );

        rm.aim_at_when = 3900;
        assert!(c.frame(&mut h, 3, &mut rm, &o, cur, pose, 4000, vel, 1.0));
        assert_eq!(h.weapon_calls.len(), 2);
        assert_eq!(rm.aim_state.given, 4000);
        assert_eq!(c.counts.stand, 2);
        assert_eq!(c.counts.checks, 2);
        assert_eq!(rm.aim_check_at, 6000);
        assert_eq!(
            h.logs[2],
            "aim: player 3 (alice): gun task on its copy 1 (1: it aims; standing order, 2 checks so far)"
        );
        assert_eq!(
            h.logs[3],
            "aim: player 3 (alice) aims at 20.0 0.0 0.0, standing: weapon task given (2 so far)"
        );
    }

    #[test]
    fn frame_aim_check_miss_clears_given_and_retries() {
        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        let o = follow::Step::default();
        let cur = [0.0f32; 3];
        let pose = [0.0f32; 3];
        let vel = [0.0f32; 3];
        let mut rm = armed(10);
        rm.follow.standing = true;
        rm.aiming = true;
        rm.aim_at = [20.0, 0.0, 0.0];
        rm.aim_at_when = 900;
        assert!(c.frame(&mut h, 3, &mut rm, &o, cur, pose, 1000, vel, 1.0));
        h.logs.clear();
        h.bb_calls.clear();
        h.weapon_calls.clear();
        h.gun_active = 0;
        rm.aim_at_when = 1500;
        assert!(c.frame(&mut h, 3, &mut rm, &o, cur, pose, 1500, vel, 1.0));
        assert_eq!(c.counts.checks, 1);
        assert_eq!(c.counts.misses, 1);
        assert_eq!(c.counts.stand, 2);
        assert_eq!(rm.sync.aim_orders, 2);
        assert_eq!(rm.sync.gun_misses, 1);
        assert!(rm.sync.gun_miss);
        assert_eq!(rm.aim_check_at, 3500);
        assert_eq!(rm.aim_state.given, 1500);
        assert_eq!(
            h.bb_calls,
            vec![
                (3, "aim-miss".to_string(), None, 0.0),
                (3, "aim-stand".to_string(), Some([20.0, 0.0, 0.0]), 0.0),
            ]
        );
        assert_eq!(
            h.logs,
            vec![
                "aim: player 3 (alice): gun task on its copy 0 (1: it aims; standing order, 1 checks so far)".to_string(),
                "aim: player 3 (alice) aims at 20.0 0.0 0.0, standing: weapon task given (2 so far)".to_string(),
            ]
        );
        assert_eq!(h.weapon_calls.len(), 1);
    }

    #[test]
    fn frame_weapon_task_failure_counts_and_logs() {
        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        h.logs.clear();
        h.weapon_ok = false;
        let o = follow::Step::default();
        let mut rm = armed(10);
        rm.follow.standing = true;
        rm.aiming = true;
        rm.aim_at = [20.0, 0.0, 0.0];
        rm.aim_at_when = 900;
        assert!(c.frame(&mut h, 3, &mut rm, &o, [0.0; 3], [0.0; 3], 1000, [0.0; 3], 1.0));
        assert!(rm.aim_state.on);
        assert_eq!(c.counts.stand, 1);
        assert_eq!(c.counts.failed, 1);
        assert_eq!(rm.sync.aim_orders, 1);
        assert_eq!(rm.sync.aim_failed, 1);
        assert_eq!(rm.sync.aim_failed_new, 1);
        assert_eq!(
            h.logs,
            vec!["aim: player 3 (alice) aims at 20.0 0.0 0.0, standing: weapon task FAILED (guarded) (1 so far)".to_string()]
        );
    }

    #[test]
    fn frame_forwards_extrapolation_and_passed_pose_origin() {
        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        h.logs.clear();
        h.extrap_ms = 80;
        h.aim_every = 100.0;
        let o = follow::Step::default();
        let mut rm = armed(10);
        rm.weapon = 1;
        rm.follow.standing = true;
        rm.aiming = true;
        rm.aim_at = [10.0, 0.0, 0.0];
        rm.aim_at_when = 1000;
        rm.aim_prev = [5.0, 0.0, 0.0];
        rm.aim_prev_when = 900;
        assert!(c.frame(&mut h, 3, &mut rm, &o, [0.0; 3], [0.0; 3], 1100, [0.0; 3], 1.0));
        assert_eq!(h.weapon_calls.len(), 1);
        let (_, at, _, _) = record_of(&h.weapon_calls[0].1);
        assert!(close(at[0], 14.0));
        assert_eq!(at[1], 0.0);
        assert_eq!(at[2], 0.0);
        assert_eq!(h.bb_calls[0].2, Some([14.0, 0.0, 0.0]));
        assert_eq!(
            h.logs,
            vec!["aim: player 3 (alice) aims at 14.0 0.0 0.0, standing: weapon task given (1 so far)".to_string()]
        );
    }

    #[test]
    fn frame_standing_without_weapon_task_skips_aim_orders() {
        let mut h = Mock::new();
        h.natives.remove(&K_TASK_SHOOT_WITH_WEAPON);
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        h.logs.clear();
        let o = follow::Step::default();
        let mut rm = armed(10);
        rm.follow.standing = true;
        rm.aiming = true;
        rm.aim_at = [20.0, 0.0, 0.0];
        rm.aim_at_when = 900;
        assert!(!c.frame(&mut h, 3, &mut rm, &o, [0.0; 3], [0.0; 3], 1000, [0.0; 3], 1.0));
        assert!(!rm.aim_state.on);
        assert_eq!(rm.aim_ped, 10);
        assert!(h.weapon_calls.is_empty());
        assert!(h.walk_calls.is_empty());
        assert!(h.bb_calls.is_empty());
        assert!(h.logs.is_empty());
    }

    #[test]
    fn frame_far_goal_walks_with_class_blend_blend_hold_and_run_due() {
        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        h.logs.clear();
        let o = follow::Step::default();
        let cur = [0.0f32; 3];
        let pose = [1.0f32, 2.0, 3.0];
        let vel = [2.0f32, 0.0, 0.0];
        let mut rm = armed(10);
        rm.aiming = true;
        rm.aim_at = [20.0, 0.0, 0.0];
        rm.aim_at_when = 900;
        assert!(c.frame(&mut h, 3, &mut rm, &o, cur, pose, 1000, vel, 0.5));
        assert!(rm.aim_state.on);
        assert!(rm.aim_state.walking);
        assert_eq!(rm.aim_check_at, 1500);
        assert_eq!(rm.aim_walk_goal, [5.0, 2.0]);
        assert_eq!(rm.aim_walk_dir, [1.0, 0.0]);
        assert_eq!(rm.aim_walk_class, 1);
        assert_eq!(rm.aim_walk_at, 1000);
        assert_eq!(h.walk_calls, vec![(10, [5.0, 2.0, 3.0], [20.0, 0.0, 0.0], 1.0)]);
        assert_eq!(h.bb_calls, vec![(3, "aim-walk".to_string(), Some([5.0, 2.0, 3.0]), 1.0)]);
        assert_eq!(c.counts.walk, 1);
        assert_eq!(rm.sync.aim_orders, 1);
        assert_eq!(
            h.logs,
            vec!["aim: player 3 (alice) aims at 20.0 0.0 0.0, walking to 5.0 2.0: walk-while-aiming task given (1 so far)".to_string()]
        );
        assert!(h.set_blends.is_empty());

        h.speeds.insert(10, 1.0);
        rm.aim_at_when = 1000;
        assert!(c.frame(&mut h, 3, &mut rm, &o, cur, pose, 1100, vel, 0.75));
        assert_eq!(h.set_blends, vec![(10, 0.75)]);
        assert_eq!(h.walk_calls.len(), 1);
        assert_eq!(h.bb_calls.len(), 1);
        assert_eq!(c.counts.walk, 1);

        rm.aim_at_when = 3500;
        rm.aim_check_at = 0;
        assert!(c.frame(&mut h, 3, &mut rm, &o, cur, pose, 3600, vel, 0.75));
        assert_eq!(h.set_blends.len(), 2);
        assert_eq!(h.walk_calls.len(), 2);
        assert_eq!(rm.aim_walk_at, 3600);
        assert_eq!(rm.aim_state.given, 3600);
        assert_eq!(c.counts.walk, 2);
        assert_eq!(
            h.logs[1],
            "aim: player 3 (alice) aims at 20.0 0.0 0.0, walking to 5.0 2.0: walk-while-aiming task given (2 so far)"
        );

        h.speeds.insert(10, 0.2);
        rm.aim_at_when = 3910;
        assert!(c.frame(&mut h, 3, &mut rm, &o, cur, pose, 3920, vel, 0.75));
        assert_eq!(h.walk_calls.len(), 3);
        assert_eq!(rm.aim_walk_at, 3920);
        assert_eq!(c.counts.walk, 3);

        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        let mut rm = armed(10);
        rm.aiming = true;
        rm.aim_at = [20.0, 0.0, 0.0];
        rm.aim_at_when = 900;
        assert!(c.frame(&mut h, 3, &mut rm, &o, [0.0; 3], [1.0, 0.0, 0.0], 1000, [3.0, 0.0, 0.0], 0.5));
        assert_eq!(rm.aim_walk_class, 2);
        assert_eq!(h.walk_calls[0].1, [5.0, 0.0, 0.0]);
        assert_eq!(h.walk_calls[0].3, 2.0);
        assert_eq!(h.bb_calls[0].3, 2.0);
    }

    #[test]
    fn frame_between_walk_orders_uses_pose_last_blend_and_task_goal() {
        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        h.logs.clear();
        let o = follow::Step::default();
        let cur = [2.0f32, 2.0, 3.0];
        let pose = [1.0f32, 2.0, 3.0];
        let vel = [0.0f32; 3];
        let mut rm = armed(11);
        rm.aiming = true;
        rm.aim_at = [9.0, 0.0, 0.0];
        rm.aim_at_when = 900;
        rm.follow.standing = false;
        rm.follow.last_issued = 0;
        rm.follow.last_blend = 0.4;
        assert!(c.frame(&mut h, 3, &mut rm, &o, cur, pose, 1000, vel, 0.5));
        assert!(rm.aim_state.on);
        assert!(rm.aim_state.walking);
        assert_eq!(rm.aim_state.given, 0);
        assert_eq!(rm.aim_check_at, 0);
        assert!(h.walk_calls.is_empty());
        assert!(h.bb_calls.is_empty());
        assert_eq!(c.counts.walk, 0);
        assert_eq!(rm.sync.aim_orders, 0);

        rm.aim_at_when = 1000;
        rm.follow.last_issued = 1;
        assert!(c.frame(&mut h, 3, &mut rm, &o, cur, pose, 1100, vel, 0.5));
        assert_eq!(rm.aim_state.given, 1100);
        assert_eq!(h.walk_calls, vec![(11, [1.0, 2.0, 3.0], [9.0, 0.0, 0.0], 0.4)]);
        assert_eq!(h.bb_calls.len(), 1);
        assert_eq!(h.bb_calls[0], (3, "aim-walk".to_string(), Some([1.0, 2.0, 3.0]), 0.4));
        assert_eq!(c.counts.walk, 1);
        assert_eq!(h.logs.len(), 1);

        rm.aim_at_when = 1100;
        let mut task = follow::Step::default();
        task.task = true;
        task.goal = [7.0, 8.0, 9.0];
        task.blend = 0.8;
        assert!(c.frame(&mut h, 3, &mut rm, &task, cur, pose, 1200, vel, 0.5));
        assert_eq!(rm.aim_state.given, 1200);
        assert_eq!(h.walk_calls.len(), 2);
        assert_eq!(h.walk_calls[1], (11, [7.0, 8.0, 9.0], [9.0, 0.0, 0.0], 0.8));
        assert_eq!(h.bb_calls[1], (3, "aim-walk".to_string(), Some([7.0, 8.0, 9.0]), 0.8));
        assert_eq!(c.counts.walk, 2);

        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        let mut rm = armed(12);
        rm.aiming = true;
        rm.aim_at = [9.0, 0.0, 0.0];
        rm.aim_at_when = 900;
        rm.follow.standing = false;
        rm.follow.last_issued = 1;
        rm.follow.last_blend = 0.0;
        assert!(c.frame(&mut h, 3, &mut rm, &o, cur, pose, 1000, vel, 0.5));
        assert_eq!(h.walk_calls, vec![(12, [1.0, 2.0, 3.0], [9.0, 0.0, 0.0], 1.0)]);
    }

    #[test]
    fn frame_throw_hold_returns_early_or_clears_then_continues() {
        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        h.logs.clear();
        let o = follow::Step::default();
        let cur = [0.0f32; 3];
        let pose = [0.0f32; 3];
        let vel = [0.0f32; 3];
        let mut rm = armed(10);
        rm.aim_ped = 10;
        rm.throw_ped = 10;
        rm.throw_at = 500;
        rm.follow.standing = true;
        assert!(throwing(&rm, 1000));
        assert!(c.frame(&mut h, 3, &mut rm, &o, cur, pose, 1000, vel, 1.0));
        assert_eq!(rm.throw_at, 500);
        assert!(h.weapon_calls.is_empty());
        assert!(h.logs.is_empty());

        assert!(c.frame(&mut h, 3, &mut rm, &o, cur, pose, 1500, vel, 1.0));
        assert_eq!(rm.throw_at, 500);
        assert!(!c.frame(&mut h, 3, &mut rm, &o, cur, pose, 2400, vel, 1.0));
        assert_eq!(rm.throw_at, 0);
        assert!(!c.frame(&mut h, 3, &mut rm, &o, cur, pose, 2401, vel, 1.0));

        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        let mut rm = armed(10);
        rm.aim_ped = 10;
        rm.throw_ped = 10;
        rm.throw_at = 601;
        rm.follow.standing = false;
        assert!(c.frame(&mut h, 3, &mut rm, &o, cur, pose, 1500, vel, 1.0));
        assert_eq!(rm.throw_at, 601);
        rm.throw_at = 600;
        assert!(!c.frame(&mut h, 3, &mut rm, &o, cur, pose, 1500, vel, 1.0));
        assert_eq!(rm.throw_at, 0);
    }

    #[test]
    fn throwing_checks_ped_dead_and_window() {
        let mut rm = Remote::default();
        rm.ped = 10;
        rm.throw_ped = 10;
        rm.throw_at = 1000;
        assert!(throwing(&rm, 1000));
        assert!(throwing(&rm, 2399));
        assert!(!throwing(&rm, 2400));
        rm.dead = true;
        assert!(!throwing(&rm, 1100));
        rm.dead = false;
        rm.throw_ped = 11;
        assert!(!throwing(&rm, 1100));
        rm.throw_ped = 10;
        rm.throw_at = 0;
        assert!(!throwing(&rm, 0));
    }

    #[test]
    fn frame_reload_holds_standing_until_check_logs_then_clears() {
        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        h.logs.clear();
        let o = follow::Step::default();
        let cur = [0.0f32; 3];
        let pose = [0.0f32; 3];
        let vel = [0.0f32; 3];
        let mut rm = armed(10);
        rm.aim_ped = 10;
        rm.reload_ped = 10;
        rm.follow.standing = true;
        rm.reload_at = 1000;
        h.reloading = Some(true);
        assert!(!c.frame(&mut h, 3, &mut rm, &o, cur, pose, 2000, vel, 1.0));
        assert_eq!(rm.reload_at, 1000);
        assert_eq!(rm.reload_took, 1);
        assert_eq!(c.counts.reloads, 1);
        assert_eq!(h.reload_calls, vec![10]);
        assert_eq!(
            h.logs,
            vec!["aim: player 3 (alice) reloads: its copy reloads 400 ms on (standing, aim orders held; 1 so far)".to_string()]
        );
        assert_eq!(
            aim::reload_holds(2600 - 0, true, true),
            aim::reload_holds(2600, true, true)
        );
        assert!(aim::reload_holds(1000, true, true));

        assert!(!c.frame(&mut h, 3, &mut rm, &o, cur, pose, 3600, vel, 1.0));
        assert_eq!(rm.reload_at, 0);
        assert_eq!(rm.reload_took, 1);
        assert_eq!(h.reload_calls, vec![10, 10]);
        assert_eq!(c.counts.reloads, 1);
        assert_eq!(h.logs.len(), 1);

        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        let mut rm = armed(10);
        rm.aim_ped = 10;
        rm.reload_ped = 10;
        rm.reload_at = 1800;
        rm.follow.standing = true;
        assert!(!c.frame(&mut h, 3, &mut rm, &o, cur, pose, 2000, vel, 1.0));
        assert_eq!(rm.reload_at, 1800);
        assert_eq!(rm.reload_took, -1);
        assert!(h.reload_calls.is_empty());
        assert_eq!(c.counts.reloads, 0);
    }

    #[test]
    fn frame_reload_walking_fault_and_reset_rules() {
        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        h.logs.clear();
        let o = follow::Step::default();
        let cur = [0.0f32; 3];
        let pose = [0.0f32; 3];
        let vel = [0.0f32; 3];
        let mut rm = armed(10);
        rm.aim_ped = 10;
        rm.aim_state.on = true;
        rm.aim_state.walking = true;
        rm.reload_ped = 10;
        rm.reload_at = 1000;
        h.reloading = Some(false);
        assert!(!c.frame(&mut h, 3, &mut rm, &o, cur, pose, 2000, vel, 1.0));
        assert_eq!(rm.reload_took, 0);
        assert_eq!(rm.reload_at, 0);
        assert_eq!(c.counts.reloads, 1);
        assert!(h.logs[0].starts_with("aim: player 3 (alice) reloads: its copy does NOT reload 400 ms on (walking; 1 so far)"));

        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        h.logs.clear();
        let mut rm = armed(10);
        rm.aim_ped = 10;
        rm.reload_ped = 10;
        rm.reload_at = 1000;
        rm.follow.standing = true;
        h.reloading = None;
        assert!(!c.frame(&mut h, 3, &mut rm, &o, cur, pose, 2000, vel, 1.0));
        assert_eq!(rm.reload_took, 0);
        assert!(h.logs[0].contains("its copy does NOT reload"));

        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        let mut rm = armed(10);
        rm.reload_at = 1000;
        rm.reload_ped = 0;
        rm.follow.standing = true;
        assert!(!c.frame(&mut h, 3, &mut rm, &o, cur, pose, 2000, vel, 1.0));
        assert_eq!(rm.reload_at, 0);
        assert!(h.reload_calls.is_empty());

        rm.reload_at = 1000;
        rm.reload_ped = 10;
        rm.dead = true;
        assert!(!c.frame(&mut h, 3, &mut rm, &o, cur, pose, 2000, vel, 1.0));
        assert_eq!(rm.reload_at, 0);
        assert!(h.reload_calls.is_empty());
    }

    #[test]
    fn frame_end_clears_tasks_resets_follow_and_logs() {
        let mut h = Mock::new();
        let mut c = AimSync::new();
        assert!(c.on(&mut h));
        let o = follow::Step::default();
        let cur = [0.0f32; 3];
        let pose = [0.0f32; 3];
        let vel = [0.0f32; 3];
        let mut rm = armed(10);
        rm.follow.standing = true;
        rm.aiming = true;
        rm.aim_at = [20.0, 0.0, 0.0];
        rm.aim_at_when = 900;
        assert!(c.frame(&mut h, 3, &mut rm, &o, cur, pose, 1000, vel, 1.0));
        assert!(rm.aim_state.on);
        h.logs.clear();
        h.bb_calls.clear();
        h.clear_calls.clear();
        rm.aiming = false;
        rm.aim_check_at = 0;
        assert!(!c.frame(&mut h, 3, &mut rm, &o, cur, pose, 3000, vel, 1.0));
        assert!(!rm.aim_state.on);
        assert_eq!(rm.aim_state, aim::State::default());
        assert_eq!(rm.aim_check_at, 0);
        assert_eq!(rm.follow.last_issued, 0);
        assert_eq!(rm.follow.last_task, 0);
        assert!(!rm.follow.standing);
        assert_eq!(h.clear_calls, vec![10]);
        assert_eq!(h.bb_calls, vec![(3, "aim-end".to_string(), None, 0.0)]);
        assert_eq!(rm.sync.aim_ends, 1);
        assert_eq!(c.counts.ended, 1);
        assert_eq!(
            h.logs,
            vec!["aim: player 3 (alice) no longer aims: its copy's tasks cleared (1 so far)".to_string()]
        );

        h.logs.clear();
        h.bb_calls.clear();
        h.clear_calls.clear();
        assert!(!c.frame(&mut h, 3, &mut rm, &o, cur, pose, 3001, vel, 1.0));
        assert!(h.logs.is_empty());
        assert!(h.bb_calls.is_empty());
        assert!(h.clear_calls.is_empty());
        assert_eq!(c.counts.ended, 1);
    }
}
