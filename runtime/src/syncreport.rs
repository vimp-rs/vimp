use std::collections::BTreeMap;

pub const KIND_SYNC_REPORT: u8 = 19;
pub const K_VERSION: u8 = 1;
pub const K_SPAWNED: u8 = 1;
pub const K_COMPARABLE: u8 = 2;
pub const K_WEAPON_FAILED: u8 = 4;
pub const K_PLAYER_AIMS: u8 = 8;
pub const K_AIM_ON: u8 = 16;
pub const K_GUN_TASK_MISS: u8 = 32;
pub const K_EVERY_MS: u64 = 5000;
pub const K_SUMMARY_MS: u64 = 30000;
pub const K_MIRROR_ID: u16 = 0xFFFF;
pub const K_ENTITY_PLAYER: u8 = 1;
pub const K_EVENT_SHOOT: u8 = 4;
pub const K_UNARMED: u32 = 0xA271_9263;
pub const K_HANDS: u32 = 0x5595_784F;
pub const K_AIM_FRESH_MS: u64 = 1000;
pub const K_AIM_LINGER_MS: u64 = 600;
pub const K_SHOT_AIM_MS: u64 = 800;
pub const SKIP_N: usize = 7;
pub const K_SHOT_SKIP_NAME: [&str; SKIP_N] = [
    "shot_sync off",
    "no copy here",
    "copy dead",
    "copy in a vehicle",
    "bad target",
    "under 40 ms after the last",
    "over 2 s late",
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncCounts {
    pub got: u32,
    pub shown: u32,
    pub skipped: u32,
    pub from_hand: u32,
    pub skip_why: [u32; SKIP_N],
    pub got_new: u32,
    pub shown_new: u32,
    pub skipped_new: u32,
    pub outfit_want: u32,
    pub outfit_have: u32,
    pub outfit_miss: u32,
    pub shot_t: u32,
    pub last_shot_t: u32,
    pub aim_orders: u32,
    pub aim_failed: u32,
    pub aim_ends: u32,
    pub gun_misses: u32,
    pub aim_failed_new: u32,
    pub gun_miss: bool,
    pub held: u32,
    pub compared: bool,
    pub said: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Remote {
    pub name: String,
    pub kind: u8,
    pub left: bool,
    pub spawned: bool,
    pub ped: u32,
    pub veh_net: u16,
    pub dead: bool,
    pub guard_blocked: bool,
    pub weapon: u64,
    pub aiming: bool,
    pub aim_at: [f32; 3],
    pub aim_at_when: u64,
    pub shot_at: [f32; 3],
    pub shot_at_when: u64,
    pub arm_ped: u32,
    pub arm_arming: bool,
    pub arm_check_at: bool,
    pub arm_failed: bool,
    pub arm_unknown: bool,
    pub arm_stuck: bool,
    pub aim_state_on: bool,
    pub aim_ped: u32,
    pub events: Vec<u8>,
    pub sync: SyncCounts,
}

impl Remote {
    fn arm_wrong(&self) -> bool {
        self.arm_failed || self.arm_unknown || self.arm_stuck
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OwnShots {
    pub sent: u32,
    pub sent_new: u32,
    pub capped: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    pub my_id: i32,
    pub wsync_on: u8,
    pub report_at: u64,
    pub summary_at: u64,
    pub own_said: u64,
    pub reports: u32,
    pub own_shots: OwnShots,
    pub own_aim_blips: u32,
}

impl Default for Remote {
    fn default() -> Self {
        Remote {
            name: String::new(),
            kind: K_ENTITY_PLAYER,
            left: false,
            spawned: false,
            ped: 0,
            veh_net: 0,
            dead: false,
            guard_blocked: false,
            weapon: 0,
            aiming: false,
            aim_at: [0.0; 3],
            aim_at_when: 0,
            shot_at: [0.0; 3],
            shot_at_when: 0,
            arm_ped: 0,
            arm_arming: false,
            arm_check_at: false,
            arm_failed: false,
            arm_unknown: false,
            arm_stuck: false,
            aim_state_on: false,
            aim_ped: 0,
            events: Vec::new(),
            sync: SyncCounts::default(),
        }
    }
}

pub fn clamp16(v: u32) -> u16 {
    if v > 0xFFFF {
        0xFFFF
    } else {
        v as u16
    }
}

pub fn normalize(weapon: u64) -> u32 {
    let h = weapon as u32;
    if h == K_UNARMED || h == K_HANDS {
        0
    } else {
        h
    }
}

pub fn counted(id: u16, rm: &Remote, my_id: i32) -> bool {
    id != K_MIRROR_ID && i32::from(id) != my_id && rm.kind == K_ENTITY_PLAYER && !rm.left
}

pub fn comparable(rm: &Remote, wsync_on: u8) -> bool {
    rm.spawned
        && rm.veh_net == 0
        && !rm.dead
        && !rm.guard_blocked
        && wsync_on == 1
        && rm.arm_ped == rm.ped
        && !rm.arm_arming
        && !rm.arm_check_at
}

pub fn wants_aim(rm: &Remote, now: u64) -> bool {
    let armed = normalize(rm.weapon) != 0;
    if !armed {
        return false;
    }
    let aim_fresh = rm.aim_at_when != 0
        && now.wrapping_sub(rm.aim_at_when)
            < if rm.aiming {
                K_AIM_FRESH_MS
            } else {
                K_AIM_LINGER_MS
            };
    let shot_fresh = rm.shot_at_when != 0 && now.wrapping_sub(rm.shot_at_when) < K_SHOT_AIM_MS;
    if !aim_fresh && !shot_fresh {
        return false;
    }
    let at = if aim_fresh && (!shot_fresh || rm.aim_at_when >= rm.shot_at_when) {
        &rm.aim_at
    } else {
        &rm.shot_at
    };
    at[0].is_finite() && at[1].is_finite() && at[2].is_finite()
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FrameOut {
    pub report: Option<Vec<u8>>,
    pub logs: Vec<String>,
}

impl State {
    pub fn report<F: FnMut(u32) -> u32>(
        &mut self,
        remotes: &mut BTreeMap<u16, Remote>,
        now: u64,
        mut held_item: F,
    ) -> (Vec<u8>, Option<String>) {
        let _ = now;
        let mut b = Vec::new();
        b.push(K_VERSION);
        b.extend_from_slice(&self.own_shots.sent_new.to_le_bytes());
        b.extend_from_slice(&0u16.to_le_bytes());
        let mut n: u16 = 0;
        for (&id, rm) in remotes.iter_mut() {
            if !counted(id, rm, self.my_id) || n == 0xFFFF {
                continue;
            }
            let comp = comparable(rm, self.wsync_on);
            let ped = rm.ped;
            let held = if comp { held_item(ped) } else { 0 };
            let mut flags = 0u8;
            if rm.spawned {
                flags |= K_SPAWNED;
            }
            if comp {
                flags |= K_COMPARABLE;
            }
            if rm.arm_ped == rm.ped && rm.arm_wrong() {
                flags |= K_WEAPON_FAILED;
            }
            if wants_aim(rm, now) {
                flags |= K_PLAYER_AIMS;
            }
            if rm.aim_state_on && rm.aim_ped == rm.ped {
                flags |= K_AIM_ON;
            }
            if rm.sync.gun_miss {
                flags |= K_GUN_TASK_MISS;
            }
            let s = &mut rm.sync;
            s.compared = comp;
            s.held = held;
            b.extend_from_slice(&id.to_le_bytes());
            b.extend_from_slice(&clamp16(s.got_new).to_le_bytes());
            b.extend_from_slice(&clamp16(s.shown_new).to_le_bytes());
            b.extend_from_slice(&clamp16(s.skipped_new).to_le_bytes());
            b.extend_from_slice(&s.held.to_le_bytes());
            b.push(flags);
            b.push(if s.aim_failed_new > 255 {
                255
            } else {
                s.aim_failed_new as u8
            });
            s.got_new = 0;
            s.shown_new = 0;
            s.skipped_new = 0;
            s.aim_failed_new = 0;
            s.gun_miss = false;
            n += 1;
        }
        let nbytes = n.to_le_bytes();
        b[5] = nbytes[0];
        b[6] = nbytes[1];
        self.own_shots.sent_new = 0;
        self.reports += 1;
        let log = if self.reports == 1 {
            Some(format!(
                "sync: on: every 5 s the server is told what we sent and what we drew of the others ({n} players now); it logs what does not match"
            ))
        } else {
            None
        };
        (b, log)
    }

    pub fn summary(&mut self, remotes: &mut BTreeMap<u16, Remote>) -> Vec<String> {
        let mut out = Vec::new();
        let own = (u64::from(self.own_shots.sent) << 40)
            ^ (u64::from(self.own_shots.capped) << 20)
            ^ u64::from(self.own_aim_blips);
        if own != self.own_said {
            self.own_said = own;
            out.push(format!(
                "sync: ours: {} shots sent, {} more fired under 120 ms after one, counted in the next SHOOT (at most 8 a second go out); aim flag: {} drops of the game's held over (not sent)",
                self.own_shots.sent, self.own_shots.capped, self.own_aim_blips
            ));
        }
        for (&id, rm) in remotes.iter_mut() {
            if !counted(id, rm, self.my_id) {
                continue;
            }
            let want = normalize(rm.weapon);
            let arm_wrong = rm.arm_wrong();
            let s = &mut rm.sync;
            let wrong_weapon = s.compared && s.held != want;
            let sig = (u64::from(s.got) << 44)
                ^ (u64::from(s.shown) << 28)
                ^ (u64::from(s.skipped) << 16)
                ^ (u64::from(s.aim_orders) << 36)
                ^ (u64::from(s.aim_failed + s.gun_misses) << 8)
                ^ (u64::from(want) * 31u64)
                ^ u64::from(s.held)
                ^ if wrong_weapon { 1u64 << 63 } else { 0 }
                ^ if arm_wrong { 1u64 << 62 } else { 0 };
            if sig == s.said {
                continue;
            }
            s.said = sig;
            let mut why = String::new();
            for i in 0..SKIP_N {
                if s.skip_why[i] != 0 {
                    if !why.is_empty() {
                        why.push_str(", ");
                    } else {
                        why.push_str(" (");
                    }
                    why.push_str(&format!("{} {}", s.skip_why[i], K_SHOT_SKIP_NAME[i]));
                }
            }
            if !why.is_empty() {
                why.push(')');
            }
            let queued = rm
                .events
                .iter()
                .filter(|&&k| k == K_EVENT_SHOOT)
                .count();
            let weapon = if !s.compared {
                format!(
                    "its player holds 0x{:08X}, copy not compared ({})",
                    want,
                    if !rm.spawned {
                        "no copy"
                    } else if rm.veh_net != 0 {
                        "in a vehicle"
                    } else if rm.dead {
                        "dead"
                    } else {
                        "being armed"
                    }
                )
            } else {
                let status = if !wrong_weapon {
                    "ok"
                } else if arm_wrong {
                    "WRONG (could not be given or drawn)"
                } else {
                    "WRONG"
                };
                if s.outfit_want != 0 && s.outfit_miss != 0 {
                    format!(
                        "its player holds 0x{:08X}, its copy 0x{:08X}: {}; outfit {}/{} items ({} missing)",
                        want, s.held, status, s.outfit_have, s.outfit_want, s.outfit_miss
                    )
                } else {
                    format!(
                        "its player holds 0x{:08X}, its copy 0x{:08X}: {}",
                        want, s.held, status
                    )
                }
            };
            out.push(format!(
                "sync: player {} ({}): shots {} arrived, {} shown ({} from the gun hand), {} NOT shown{}, {} waiting; weapon: {}; aim: {} orders, {} refused, {} times not aiming with an order (given again), {} ends",
                id,
                rm.name,
                s.got,
                s.shown,
                s.from_hand,
                s.skipped,
                why,
                queued,
                weapon,
                s.aim_orders,
                s.aim_failed,
                s.gun_misses,
                s.aim_ends
            ));
        }
        out
    }

    pub fn frame<F: FnMut(u32) -> u32>(
        &mut self,
        remotes: &mut BTreeMap<u16, Remote>,
        now: u64,
        connected: bool,
        held_item: F,
    ) -> FrameOut {
        let mut out = FrameOut::default();
        if !connected {
            return out;
        }
        if now.wrapping_sub(self.report_at) >= K_EVERY_MS {
            self.report_at = now;
            let (packet, log) = self.report(remotes, now, held_item);
            out.report = Some(packet);
            if let Some(line) = log {
                out.logs.push(line);
            }
        }
        if now.wrapping_sub(self.summary_at) >= K_SUMMARY_MS {
            self.summary_at = now;
            out.logs.extend(self.summary(remotes));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(name: &str) -> Remote {
        Remote {
            name: name.to_string(),
            spawned: true,
            ped: 100,
            arm_ped: 100,
            aim_ped: 100,
            ..Remote::default()
        }
    }

    #[test]
    fn report_filters_flags_clamps_and_resets() {
        let mut st = State {
            my_id: 5,
            wsync_on: 1,
            own_shots: OwnShots { sent: 3, sent_new: 7, capped: 0 },
            ..State::default()
        };
        let mut remotes = BTreeMap::new();
        let mut me = player("me");
        me.kind = K_ENTITY_PLAYER;
        remotes.insert(5, me);
        let mirror = player("mirror");
        remotes.insert(K_MIRROR_ID, mirror);
        let mut ped = player("ped");
        ped.kind = 3;
        remotes.insert(6, ped);
        let mut left = player("left");
        left.left = true;
        remotes.insert(7, left);

        let mut r = player("bob");
        r.spawned = true;
        r.ped = 100;
        r.arm_ped = 100;
        r.aim_ped = 100;
        r.weapon = 0x1F52_A9C1_0000_0001;
        r.aiming = true;
        r.aim_at = [1.0, 2.0, 3.0];
        r.aim_at_when = 5000;
        r.aim_state_on = true;
        r.arm_failed = true;
        r.sync.got_new = 70000;
        r.sync.shown_new = 2;
        r.sync.skipped_new = 3;
        r.sync.aim_failed_new = 300;
        r.sync.gun_miss = true;
        remotes.insert(9, r);

        let mut held_calls = 0;
        let (packet, log) = st.report(&mut remotes, 5000, |ped| {
            held_calls += 1;
            assert_eq!(ped, 100);
            0x1F52_A9C1
        });
        assert_eq!(held_calls, 1);
        assert_eq!(packet[0], K_VERSION);
        assert_eq!(&packet[1..5], &7u32.to_le_bytes());
        assert_eq!(&packet[5..7], &1u16.to_le_bytes());
        assert_eq!(packet.len(), 7 + 14);
        let entry = &packet[7..];
        assert_eq!(&entry[0..2], &9u16.to_le_bytes());
        assert_eq!(&entry[2..4], &0xFFFFu16.to_le_bytes());
        assert_eq!(&entry[4..6], &2u16.to_le_bytes());
        assert_eq!(&entry[6..8], &3u16.to_le_bytes());
        assert_eq!(&entry[8..12], &0x1F52_A9C1u32.to_le_bytes());
        assert_eq!(
            entry[12],
            K_SPAWNED | K_COMPARABLE | K_WEAPON_FAILED | K_PLAYER_AIMS | K_AIM_ON | K_GUN_TASK_MISS
        );
        assert_eq!(entry[13], 255);
        assert_eq!(st.own_shots.sent_new, 0);
        assert_eq!(st.reports, 1);
        assert!(log.unwrap().contains("(1 players now)"));
        let bob = remotes.get(&9).unwrap();
        assert!(bob.sync.compared);
        assert_eq!(bob.sync.held, 0x1F52_A9C1);
        assert_eq!(bob.sync.got_new, 0);
        assert_eq!(bob.sync.shown_new, 0);
        assert_eq!(bob.sync.skipped_new, 0);
        assert_eq!(bob.sync.aim_failed_new, 0);
        assert!(!bob.sync.gun_miss);

        let (packet2, log2) = st.report(&mut remotes, 10000, |_| 0);
        assert!(log2.is_none());
        assert_eq!(&packet2[5..7], &1u16.to_le_bytes());
        assert_eq!(&packet2[7], &9u8);
        assert_eq!(packet2[8], 0);
        assert_eq!(packet2[9], 0);

        let mut not_comp = player("car");
        not_comp.veh_net = 4;
        not_comp.arm_failed = true;
        not_comp.sync.got_new = 1;
        remotes.insert(10, not_comp);
        let (packet3, _) = st.report(&mut remotes, 15000, |_| 99);
        assert_eq!(&packet3[5..7], &2u16.to_le_bytes());
        let car = remotes.get(&10).unwrap();
        assert!(!car.sync.compared);
        assert_eq!(car.sync.held, 0);
        let e2 = &packet3[7 + 14..];
        assert_eq!(e2[12], K_SPAWNED | K_WEAPON_FAILED);
        assert_eq!(&e2[8..12], &0u32.to_le_bytes()[..]);

        assert_eq!(clamp16(65536), 65535);
        assert_eq!(clamp16(42), 42);
    }

    #[test]
    fn comparability_and_aim_edges() {
        let base = player("x");
        assert!(comparable(&base, 1));
        let mut r = base.clone();
        r.veh_net = 1;
        assert!(!comparable(&r, 1));
        r.veh_net = 0;
        r.dead = true;
        assert!(!comparable(&r, 1));
        r.dead = false;
        r.guard_blocked = true;
        assert!(!comparable(&r, 1));
        r.guard_blocked = false;
        r.arm_arming = true;
        assert!(!comparable(&r, 1));
        r.arm_arming = false;
        r.arm_check_at = true;
        assert!(!comparable(&r, 1));
        r.arm_check_at = false;
        r.arm_ped = 7;
        assert!(!comparable(&r, 1));
        r.arm_ped = r.ped;
        assert!(!comparable(&r, 0));
        assert!(comparable(&r, 1));

        let mut a = player("a");
        a.weapon = u64::from(K_UNARMED);
        a.aim_at_when = 100;
        a.aim_at = [1.0; 3];
        assert!(!wants_aim(&a, 100));
        a.weapon = 0x1234;
        a.aim_at_when = 0;
        assert!(!wants_aim(&a, 100));
        a.aiming = true;
        a.aim_at_when = 1000;
        assert!(wants_aim(&a, 1999));
        assert!(!wants_aim(&a, 2000));
        a.aiming = false;
        a.aim_at_when = 1000;
        assert!(wants_aim(&a, 1599));
        assert!(!wants_aim(&a, 1600));
        a.aim_at_when = 0;
        a.shot_at_when = 2000;
        a.shot_at = [0.0, 1.0, 2.0];
        assert!(wants_aim(&a, 2799));
        assert!(!wants_aim(&a, 2800));
        a.shot_at[1] = f32::NAN;
        assert!(!wants_aim(&a, 2000));
        a.shot_at = [0.0; 3];
        a.aiming = true;
        a.aim_at = [0.0; 3];
        a.aim_at_when = 300;
        a.shot_at_when = 200;
        a.shot_at = [3.0; 3];
        assert!(wants_aim(&a, 300));
        a.aim_at[0] = f32::INFINITY;
        assert!(!wants_aim(&a, 300));
        a.aim_at[0] = f32::NAN;
        assert!(!wants_aim(&a, 300));
        assert_eq!(normalize(u64::from(K_HANDS)), 0);
        assert_eq!(normalize(0x1234_0000_0001), 0x0000_0001);
    }

    #[test]
    fn summary_lines_and_dedupe() {
        let mut st = State {
            my_id: 5,
            wsync_on: 1,
            own_shots: OwnShots { sent: 4, sent_new: 0, capped: 2 },
            own_aim_blips: 1,
            ..State::default()
        };
        let mut remotes = BTreeMap::new();
        let mut r = player("bob");
        r.weapon = 0xABCD_EF01_0000_0001;
        r.sync.compared = true;
        r.sync.held = 1;
        r.sync.got = 9;
        r.sync.shown = 8;
        r.sync.from_hand = 6;
        r.sync.skipped = 1;
        r.sync.skip_why[0] = 2;
        r.sync.skip_why[6] = 1;
        r.sync.aim_orders = 3;
        r.sync.aim_failed = 1;
        r.sync.gun_misses = 2;
        r.sync.aim_ends = 4;
        r.events = vec![K_EVENT_SHOOT, 1, K_EVENT_SHOOT];
        remotes.insert(9, r);

        let lines = st.summary(&mut remotes);
        assert_eq!(lines.len(), 2);
        assert_eq!(
            lines[0],
            "sync: ours: 4 shots sent, 2 more fired under 120 ms after one, counted in the next SHOOT (at most 8 a second go out); aim flag: 1 drops of the game's held over (not sent)"
        );
        assert_eq!(
            lines[1],
            "sync: player 9 (bob): shots 9 arrived, 8 shown (6 from the gun hand), 1 NOT shown (2 shot_sync off, 1 over 2 s late), 2 waiting; weapon: its player holds 0x00000001, its copy 0x00000001: ok; aim: 3 orders, 1 refused, 2 times not aiming with an order (given again), 4 ends"
        );
        assert!(st.summary(&mut remotes).is_empty());

        remotes.get_mut(&9).unwrap().sync.held = 0x22;
        let lines = st.summary(&mut remotes);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains(
            "its player holds 0x00000001, its copy 0x00000022: WRONG; aim:"
        ));
        let mut bob = remotes.remove(&9).unwrap();
        bob.arm_failed = true;
        remotes.insert(9, bob);
        let lines = st.summary(&mut remotes);
        assert!(lines[0].contains(
            "its copy 0x00000022: WRONG (could not be given or drawn); aim:"
        ));

        let mut car = player("car");
        car.spawned = false;
        car.sync.compared = false;
        car.sync.got = 1;
        remotes.insert(11, car);
        let lines = st.summary(&mut remotes);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("copy not compared (no copy)"));

        let mut car2 = player("car2");
        car2.veh_net = 3;
        car2.sync.got = 2;
        remotes.insert(12, car2);
        let lines = st.summary(&mut remotes);
        assert!(lines[0].contains("copy not compared (in a vehicle)"));
        remotes.get_mut(&12).unwrap().veh_net = 0;
        remotes.get_mut(&12).unwrap().dead = true;
        remotes.get_mut(&12).unwrap().sync.got = 3;
        let lines = st.summary(&mut remotes);
        assert!(lines[0].contains("copy not compared (dead)"));
        remotes.get_mut(&12).unwrap().dead = false;
        remotes.get_mut(&12).unwrap().guard_blocked = true;
        remotes.get_mut(&12).unwrap().sync.got = 4;
        let lines = st.summary(&mut remotes);
        assert!(lines[0].contains("copy not compared (being armed)"));

        let mut outfit = player("outfit");
        outfit.weapon = 7;
        outfit.sync.compared = true;
        outfit.sync.held = 7;
        outfit.sync.outfit_want = 5;
        outfit.sync.outfit_have = 4;
        outfit.sync.outfit_miss = 1;
        outfit.sync.got = 6;
        remotes.insert(13, outfit);
        let lines = st.summary(&mut remotes);
        let line = lines.iter().find(|l| l.contains("(outfit)")).unwrap();
        assert!(line.contains(
            "its player holds 0x00000007, its copy 0x00000007: ok; outfit 4/5 items (1 missing); aim:"
        ));
    }

    #[test]
    fn frame_intervals_and_disconnect() {
        let mut st = State {
            wsync_on: 1,
            own_shots: OwnShots { sent: 1, sent_new: 0, capped: 0 },
            ..State::default()
        };
        let mut remotes = BTreeMap::new();
        let out = st.frame(&mut remotes, 30000, false, |_| 0);
        assert!(out.report.is_none() && out.logs.is_empty());
        let out = st.frame(&mut remotes, 4999, true, |_| 0);
        assert!(out.report.is_none());
        let out = st.frame(&mut remotes, 5000, true, |_| 0);
        let p = out.report.unwrap();
        assert_eq!(p[0], 1);
        assert_eq!(out.logs.len(), 1);
        assert_eq!(st.report_at, 5000);
        let out = st.frame(&mut remotes, 30000, true, |_| 0);
        let p = out.report.unwrap();
        assert_eq!(p.len(), 7);
        assert_eq!(st.report_at, 30000);
        assert_eq!(st.summary_at, 30000);
        assert_eq!(out.logs.len(), 1);
        assert!(out.logs[0].contains("sync: ours:"));
        let out = st.frame(&mut remotes, 34999, true, |_| 0);
        assert!(out.report.is_none() && out.logs.is_empty());
    }
}

