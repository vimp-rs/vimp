use std::collections::BTreeMap;

use crate::{arm, combat, speclists};

pub const KIND_HELLO_DROPS: u8 = 20;
pub const KIND_DROP: u8 = 21;
pub const KIND_DROPPED: u8 = 22;
pub const KIND_PICKUP: u8 = 23;
pub const KIND_PICKED: u8 = 24;
pub const K_SHOW_M: f32 = 60.0;
pub const K_REACH_M: f32 = 1.5;
pub const K_ASK_COOLDOWN_MS: u64 = 1000;
pub const K_HELD_POLL_MS: u64 = 250;
pub const K_DROP_BYTES: usize = 22;
pub const K_DROPPED_BYTES: usize = 28;
pub const K_PICKED_BYTES: usize = 6;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ground {
    pub id: u32,
    pub by: u16,
    pub weapon: u64,
    pub ammo: u16,
    pub pos: [f32; 3],
    pub asked: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub sent: u32,
    pub seen: u32,
    pub picked: u32,
    pub given: u32,
    pub refused: u32,
    pub gone: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BlobOutcome {
    NotHandled,
    Hello,
    Seen { id: u32, should_log: bool },
    DroppedMalformed,
    PickedUs { id: u32 },
    Gone { id: u32, by: u16, we_asked: bool },
    PickedMalformed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OwnDrop {
    pub weapon: u64,
    pub packet: Vec<u8>,
    pub first_death_said: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroundTag {
    pub dist: f32,
    pub reach: bool,
    pub state: &'static str,
    pub fade: f32,
    pub at: [f32; 3],
    pub id: u32,
    pub weapon: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub srv: bool,
    pub ground: BTreeMap<u32, Ground>,
    pub held: u64,
    pub was_dead: bool,
    pub key_down: bool,
    pub drop_key_down: bool,
    pub last_look: u64,
    pub counts: Counts,
    pub my_id: i32,
    pub death_said: bool,
}

pub fn name_of(weapon: u64) -> String {
    match speclists::weapon_of_item(weapon as u32) {
        Some(s) => s.label.to_string(),
        None => format!("Weapon {:08X}", weapon as u32),
    }
}

pub fn encode_drop(weapon: u64, ammo: u16, at: [f32; 3]) -> Vec<u8> {
    let mut b = Vec::with_capacity(K_DROP_BYTES);
    b.extend_from_slice(&weapon.to_le_bytes());
    b.extend_from_slice(&ammo.to_le_bytes());
    for v in at {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b
}

pub fn parse_dropped(b: &[u8]) -> Option<Ground> {
    if b.len() < K_DROPPED_BYTES {
        return None;
    }
    let id = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let by = u16::from_le_bytes([b[4], b[5]]);
    let weapon = u64::from_le_bytes([b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13]]);
    let ammo = u16::from_le_bytes([b[14], b[15]]);
    let mut pos = [0f32; 3];
    for i in 0..3 {
        let at = 16 + i * 4;
        pos[i] = f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    }
    if !pos.iter().all(|v| v.is_finite()) {
        return None;
    }
    Some(Ground {
        id,
        by,
        weapon,
        ammo,
        pos,
        asked: 0,
    })
}

pub fn parse_picked(b: &[u8]) -> Option<(u32, u16)> {
    if b.len() < K_PICKED_BYTES {
        return None;
    }
    let id = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let by = u16::from_le_bytes([b[4], b[5]]);
    Some((id, by))
}

pub fn hello_log(drop_key_set: bool, pickup_key_set: bool) -> String {
    format!(
        "drops: the server keeps weapons on the ground (weapon_drop_key {}, weapon_pickup_key {})",
        if drop_key_set { "set" } else { "none" },
        if pickup_key_set { "set" } else { "none" }
    )
}

pub fn seen_log(g: &Ground, seen: u32) -> String {
    format!(
        "drops: #{} {} on the ground at {:.1} {:.1} {:.1}, dropped by player {} ({} seen so far)",
        g.id,
        name_of(g.weapon),
        g.pos[0],
        g.pos[1],
        g.pos[2],
        g.by,
        seen
    )
}

pub fn gone_line(id: u32, by: u16, we_asked: bool) -> Option<String> {
    if !we_asked {
        return None;
    }
    Some(if by == 0 {
        format!("drops: #{} went to no one (gone)", id)
    } else {
        format!("drops: #{} went to player {} before us", id, by)
    })
}

impl State {
    pub fn reset(&mut self) {
        self.srv = false;
        self.ground.clear();
        self.held = 0;
        self.was_dead = false;
    }

    pub fn hello(&mut self) -> Vec<u8> {
        self.reset();
        Vec::new()
    }

    pub fn send_drop(&mut self, weapon: u64, ammo: u16, at: [f32; 3]) -> Vec<u8> {
        let packet = encode_drop(weapon, ammo, at);
        self.counts.sent += 1;
        packet
    }

    pub fn drop_line(&self, weapon: u64, at: [f32; 3], why: &str) -> String {
        format!(
            "drops: we dropped {} (0x{:08X}) at {:.1} {:.1} {:.1} ({}; {} so far)",
            name_of(weapon),
            weapon as u32,
            at[0],
            at[1],
            at[2],
            why,
            self.counts.sent
        )
    }

    pub fn on_blob(&mut self, kind: u8, b: &[u8]) -> BlobOutcome {
        if kind == KIND_HELLO_DROPS {
            self.srv = true;
            return BlobOutcome::Hello;
        }
        if kind == KIND_DROPPED {
            let g = match parse_dropped(b) {
                Some(g) => g,
                None => return BlobOutcome::DroppedMalformed,
            };
            self.counts.seen += 1;
            let should_log = self.counts.seen <= 8
                || (self.counts.seen & (self.counts.seen - 1)) == 0;
            let id = g.id;
            self.ground.insert(id, g);
            return BlobOutcome::Seen { id, should_log };
        }
        if kind == KIND_PICKED {
            let (id, by) = match parse_picked(b) {
                Some(v) => v,
                None => return BlobOutcome::PickedMalformed,
            };
            let g = match self.ground.remove(&id) {
                Some(g) => g,
                None => return BlobOutcome::NotHandled,
            };
            if by != 0 && self.my_id >= 0 && by == self.my_id as u16 {
                self.counts.picked += 1;
                return BlobOutcome::PickedUs { id };
            }
            self.counts.gone += 1;
            return BlobOutcome::Gone {
                id,
                by,
                we_asked: g.asked != 0,
            };
        }
        BlobOutcome::NotHandled
    }

    pub fn note_held(&mut self, raw_weapon: u64) -> bool {
        let item = arm::normalize(raw_weapon);
        if item != 0 && !combat::is_melee(item) {
            self.held = raw_weapon;
            true
        } else {
            false
        }
    }

    pub fn poll_held<F: FnOnce() -> u64>(&mut self, now: u64, read: F) -> bool {
        if now.wrapping_sub(self.last_look) < K_HELD_POLL_MS {
            return false;
        }
        self.last_look = now;
        self.note_held(read())
    }

    pub fn set_dead(&mut self, dead: bool, at: [f32; 3]) -> Option<OwnDrop> {
        if dead && !self.was_dead {
            self.was_dead = true;
            let weapon = self.held;
            self.held = 0;
            if weapon == 0 {
                return None;
            }
            let first = !self.death_said;
            self.death_said = true;
            let packet = self.send_drop(weapon, 0, at);
            return Some(OwnDrop {
                weapon,
                packet,
                first_death_said: first,
            });
        }
        if !dead {
            self.was_dead = false;
        }
        None
    }

    pub fn best_pick(&self, pos: [f32; 3], now: u64) -> Option<u32> {
        let mut best = None;
        let mut best_d = K_REACH_M * K_REACH_M;
        for (&id, g) in &self.ground {
            let dx = g.pos[0] - pos[0];
            let dy = g.pos[1] - pos[1];
            let dz = g.pos[2] - pos[2];
            let d2 = dx * dx + dy * dy;
            if d2 <= best_d
                && dz.abs() < 2.0
                && (g.asked == 0 || now.wrapping_sub(g.asked) > K_ASK_COOLDOWN_MS)
            {
                best = Some(id);
                best_d = d2;
            }
        }
        best
    }

    pub fn ask_pick(&mut self, pos: [f32; 3], now: u64) -> Option<(u32, Vec<u8>)> {
        let id = self.best_pick(pos, now)?;
        let g = self.ground.get_mut(&id)?;
        g.asked = now;
        Some((id, id.to_le_bytes().to_vec()))
    }

    pub fn tag(&self, g: &Ground, me_pos: [f32; 3], pickup_enabled: bool) -> Option<GroundTag> {
        let dx = g.pos[0] - me_pos[0];
        let dy = g.pos[1] - me_pos[1];
        let dz = g.pos[2] - me_pos[2];
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        if dist > K_SHOW_M {
            return None;
        }
        let reach =
            dx * dx + dy * dy <= K_REACH_M * K_REACH_M && dz.abs() < 2.0;
        let fade = ((K_SHOW_M - dist) / (K_SHOW_M * 0.4)).clamp(0.0, 1.0);
        Some(GroundTag {
            dist,
            reach,
            state: if reach && pickup_enabled {
                "E: pick up"
            } else {
                "on the ground"
            },
            fade,
            at: [g.pos[0], g.pos[1], g.pos[2] + 0.3],
            id: g.id,
            weapon: g.weapon,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dropped(id: u32, by: u16, weapon: u64, ammo: u16, pos: [f32; 3]) -> Vec<u8> {
        let mut b = vec![0u8; 28];
        b[0..4].copy_from_slice(&id.to_le_bytes());
        b[4..6].copy_from_slice(&by.to_le_bytes());
        b[6..14].copy_from_slice(&weapon.to_le_bytes());
        b[14..16].copy_from_slice(&ammo.to_le_bytes());
        for i in 0..3 {
            let at = 16 + i * 4;
            b[at..at + 4].copy_from_slice(&pos[i].to_le_bytes());
        }
        b
    }

    fn picked(id: u32, by: u16) -> Vec<u8> {
        let mut b = vec![0u8; 6];
        b[0..4].copy_from_slice(&id.to_le_bytes());
        b[4..6].copy_from_slice(&by.to_le_bytes());
        b
    }

    #[test]
    fn codec_layout_bounds_and_names() {
        let p = encode_drop(0x1234_5678_9ABC_DEF0, 17, [1.5, -2.25, 3.0]);
        assert_eq!(p.len(), 22);
        assert_eq!(&p[0..8], &0x1234_5678_9ABC_DEF0u64.to_le_bytes());
        assert_eq!(&p[8..10], &17u16.to_le_bytes());
        assert_eq!(&p[10..14], &1.5f32.to_le_bytes());
        assert_eq!(&p[14..18], &(-2.25f32).to_le_bytes());
        assert_eq!(&p[18..22], &3.0f32.to_le_bytes());

        assert!(parse_dropped(&[0u8; 27]).is_none());
        let b = dropped(7, 3, 0xDEAD_BEEF_0000_1234, 9, [4.0, 5.0, 6.0]);
        let g = parse_dropped(&b).unwrap();
        assert_eq!(g.id, 7);
        assert_eq!(g.by, 3);
        assert_eq!(g.weapon, 0xDEAD_BEEF_0000_1234);
        assert_eq!(g.ammo, 9);
        assert_eq!(g.pos, [4.0, 5.0, 6.0]);
        assert_eq!(g.asked, 0);
        let mut nan = dropped(1, 0, 0, 0, [f32::NAN, 0.0, 0.0]);
        assert!(parse_dropped(&nan).is_none());
        nan[16..20].copy_from_slice(&0.0f32.to_le_bytes());
        nan[24..28].copy_from_slice(&f32::INFINITY.to_le_bytes());
        assert!(parse_dropped(&nan).is_none());

        assert!(parse_picked(&[0u8; 5]).is_none());
        assert_eq!(parse_picked(&picked(0x0A0B0C0D, 42)), Some((0x0A0B0C0D, 42)));

        assert_eq!(name_of(0xDEAD_BEEF), "Weapon DEADBEEF");
        let known = speclists::joaat(speclists::WEAPON_SPECS[0].spec);
        assert_eq!(name_of(u64::from(known)), speclists::WEAPON_SPECS[0].label);
        assert_eq!(
            hello_log(true, false),
            "drops: the server keeps weapons on the ground (weapon_drop_key set, weapon_pickup_key none)"
        );
    }

    #[test]
    fn blob_flow_ground_and_pick_ownership() {
        let mut st = State { my_id: 2, ..State::default() };
        let hello = st.hello();
        assert!(hello.is_empty());
        assert!(!st.srv);
        assert_eq!(st.on_blob(KIND_HELLO_DROPS, &[]), BlobOutcome::Hello);
        assert!(st.srv);
        assert_eq!(st.on_blob(99, &[]), BlobOutcome::NotHandled);

        for i in 1..=8u32 {
            let out = st.on_blob(KIND_DROPPED, &dropped(i, i as u16, i as u64, 1, [i as f32, 0.0, 0.0]));
            assert_eq!(out, BlobOutcome::Seen { id: i, should_log: true });
        }
        let out = st.on_blob(KIND_DROPPED, &dropped(9, 1, 9, 0, [0.0; 3]));
        assert_eq!(out, BlobOutcome::Seen { id: 9, should_log: false });
        assert_eq!(
            st.on_blob(KIND_DROPPED, &[0u8; 5]),
            BlobOutcome::DroppedMalformed
        );
        let out = st.on_blob(KIND_DROPPED, &dropped(10, 1, 10, 0, [0.0; 3]));
        assert_eq!(out, BlobOutcome::Seen { id: 10, should_log: false });
        assert_eq!(st.counts.seen, 10);
        assert!(st.ground.contains_key(&10));
        assert_eq!(st.ground.len(), 10);
        let line = seen_log(st.ground.get(&10).unwrap(), st.counts.seen);
        assert_eq!(
            line,
            "drops: #10 Weapon 0000000A on the ground at 0.0 0.0 0.0, dropped by player 1 (10 seen so far)"
        );

        for i in 11..=15u32 {
            let out = st.on_blob(KIND_DROPPED, &dropped(i, 1, i as u64, 0, [0.0; 3]));
            assert_eq!(out, BlobOutcome::Seen { id: i, should_log: false });
        }
        let out = st.on_blob(KIND_DROPPED, &dropped(16, 1, 16, 0, [0.0; 3]));
        assert_eq!(out, BlobOutcome::Seen { id: 16, should_log: true });

        assert_eq!(st.on_blob(KIND_PICKED, &picked(77, 1)), BlobOutcome::NotHandled);
        assert_eq!(st.on_blob(KIND_PICKED, &[0u8; 3]), BlobOutcome::PickedMalformed);

        st.ground.get_mut(&1).unwrap().asked = 100;
        let out = st.on_blob(KIND_PICKED, &picked(1, 0));
        assert_eq!(out, BlobOutcome::Gone { id: 1, by: 0, we_asked: true });
        assert!(st.ground.get(&1).is_none());
        assert_eq!(st.counts.gone, 1);
        assert_eq!(
            gone_line(1, 0, true).unwrap(),
            "drops: #1 went to no one (gone)"
        );
        assert!(gone_line(1, 5, false).is_none());
        assert_eq!(
            gone_line(1, 5, true).unwrap(),
            "drops: #1 went to player 5 before us"
        );

        let out = st.on_blob(KIND_PICKED, &picked(2, 2));
        assert_eq!(out, BlobOutcome::PickedUs { id: 2 });
        assert_eq!(st.counts.picked, 1);
        assert!(st.ground.get(&2).is_none());
        assert_eq!(st.counts.gone, 1);

        let mut other = State { my_id: -1, ..State::default() };
        other.ground.insert(5, parse_dropped(&dropped(5, 1, 1, 0, [0.0; 3])).unwrap());
        let out = other.on_blob(KIND_PICKED, &picked(5, 3));
        assert_eq!(out, BlobOutcome::Gone { id: 5, by: 3, we_asked: false });
        assert_eq!(other.counts.gone, 1);
        assert_eq!(other.counts.picked, 0);
    }

    #[test]
    fn held_poll_death_drop_and_edges() {
        let mut st = State::default();
        assert!(!st.note_held(0));
        assert!(!st.note_held(u64::from(arm::UNARMED)));
        let melee = combat::K_MELEE_WEAPONS[0];
        assert!(!st.note_held(u64::from(melee)));
        assert!(st.held == 0);
        let pistol = 0x1F52_A9C1u64;
        assert!(!st.poll_held(100, || pistol));
        assert_eq!(st.held, 0);
        assert!(st.poll_held(250, || pistol));
        assert_eq!(st.held, pistol);
        assert!(!st.poll_held(499, || 0));
        assert!(!st.poll_held(500, || 0));
        assert_eq!(st.held, pistol);

        assert!(st.set_dead(false, [0.0; 3]).is_none());
        let first = st.set_dead(true, [1.0, 2.0, 3.0]).unwrap();
        assert_eq!(first.weapon, pistol);
        assert!(first.first_death_said);
        assert_eq!(first.packet.len(), 22);
        assert_eq!(&first.packet[0..8], &pistol.to_le_bytes());
        assert_eq!(&first.packet[8..10], &0u16.to_le_bytes());
        assert_eq!(&first.packet[10..14], &1.0f32.to_le_bytes());
        assert_eq!(st.counts.sent, 1);
        assert_eq!(st.held, 0);
        assert!(st.set_dead(true, [1.0, 2.0, 3.0]).is_none());
        st.set_dead(false, [0.0; 3]);
        let out = st.set_dead(true, [0.0; 3]);
        assert!(out.is_none());
        st.set_dead(false, [0.0; 3]);
        st.note_held(0xABCD);
        let second = st.set_dead(true, [4.0, 5.0, 6.0]).unwrap();
        assert!(!second.first_death_said);
        assert_eq!(second.weapon, 0xABCD);
        let line = st.drop_line(0xABCD, [4.0, 5.0, 6.0], "we died");
        assert_eq!(
            line,
            "drops: we dropped Weapon 0000ABCD (0x0000ABCD) at 4.0 5.0 6.0 (we died; 2 so far)"
        );
    }

    #[test]
    fn nearest_pick_cooldown_and_tag_style() {
        let mut st = State { my_id: 1, ..State::default() };
        for (id, pos) in [
            (1u32, [3.0f32, 0.0, 0.0]),
            (2, [1.0, 0.0, 0.0]),
            (3, [0.0, 1.4, 0.0]),
            (4, [0.0, 0.0, 2.0]),
            (5, [0.0, 0.0, 0.5]),
        ] {
            st.ground.insert(id, Ground { id, weapon: 9, pos, ..Ground::default() });
        }
        assert_eq!(st.best_pick([0.0; 3], 100), Some(5));
        let (id, packet) = st.ask_pick([0.0; 3], 100).unwrap();
        assert_eq!(id, 5);
        assert_eq!(packet, 5u32.to_le_bytes().to_vec());
        assert_eq!(st.ground.get(&5).unwrap().asked, 100);
        assert_eq!(st.best_pick([0.0; 3], 100), Some(2));
        let (id2, _) = st.ask_pick([0.0; 3], 100).unwrap();
        assert_eq!(id2, 2);
        assert_eq!(st.ground.get(&2).unwrap().asked, 100);
        assert_eq!(st.best_pick([0.0; 3], 1100), Some(3));
        assert_eq!(st.best_pick([0.0; 3], 1101), Some(5));
        assert_eq!(st.best_pick([30.0; 3], 2000), None);

        let g = st.ground.get(&5).unwrap();
        let tag = st.tag(g, [0.0; 3], true).unwrap();
        assert!((tag.dist - 0.5).abs() < 1e-6);
        assert!(tag.reach);
        assert_eq!(tag.state, "E: pick up");
        assert_eq!(tag.fade, 1.0);
        assert_eq!(tag.at, [0.0, 0.0, 0.8]);
        assert_eq!(tag.id, 5);
        assert_eq!(tag.weapon, 9);
        let tag2 = st.tag(g, [0.0; 3], false).unwrap();
        assert_eq!(tag2.state, "on the ground");

        let far = Ground { id: 9, weapon: 1, pos: [50.0, 0.0, 0.0], ..Ground::default() };
        let ft = st.tag(&far, [0.0; 3], true).unwrap();
        assert!(!ft.reach);
        assert!((ft.fade - (10.0 / 24.0)).abs() < 1e-6);
        assert_eq!(ft.state, "on the ground");
        let too_far = Ground { pos: [60.1, 0.0, 0.0], ..Ground::default() };
        assert!(st.tag(&too_far, [0.0; 3], true).is_none());
        let high = Ground { pos: [0.0, 0.0, 2.0], ..Ground::default() };
        assert!(!st.tag(&high, [0.0; 3], true).unwrap().reach);
        let edge = Ground { pos: [1.5, 0.0, 0.0], ..Ground::default() };
        assert!(st.tag(&edge, [0.0; 3], true).unwrap().reach);
    }
}

