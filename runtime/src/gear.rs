pub const NODE_LOADOUT: u8 = 21;
pub const NODE_GADGET: u8 = 22;
pub const NODE_POINT: u8 = 23;

pub const MAX_LOADOUT: usize = 48;
pub const LOADOUT_READ_MS: u64 = 2000;
pub const GIVE_EVERY_MS: u64 = 200;
pub const GIVE_TRIES: i32 = 3;
pub const BODY_AFTER_MS: u64 = 1500;
pub const BODY_POINTS: [i32; 7] = [0, 2, 3, 7, 8, 9, 10];
pub const ATTACH_POINTS: i32 = 18;

pub fn canonical(mut v: Vec<u32>) -> Vec<u32> {
    v.retain(|&x| x != 0);
    v.sort_unstable();
    v.dedup();
    v.truncate(MAX_LOADOUT);
    v
}

pub fn write_loadout(weapons: &[u32]) -> Vec<u8> {
    let w = canonical(weapons.to_vec());
    let mut d = vec![0u8; 4 + w.len() * 4];
    d[0] = 1;
    d[1] = w.len() as u8;
    for (i, x) in w.iter().enumerate() {
        d[4 + i * 4..8 + i * 4].copy_from_slice(&x.to_le_bytes());
    }
    d
}

pub fn read_loadout(d: &[u8]) -> Option<Vec<u32>> {
    if d.len() < 4 || d[0] != 1 {
        return None;
    }
    let n = d[1] as usize;
    if n > MAX_LOADOUT || d.len() < 4 + n * 4 {
        return None;
    }
    let mut w = Vec::with_capacity(n);
    for i in 0..n {
        w.push(u32::from_le_bytes(d[4 + i * 4..8 + i * 4].try_into().unwrap()));
    }
    Some(canonical(w))
}

#[derive(Debug, Clone, Default)]
pub struct Sender {
    pub sent: bool,
    pub last: Vec<u32>,
    pub next: u64,
}

impl Sender {
    pub fn due(&self, now: u64) -> bool {
        now >= self.next
    }

    pub fn read(&mut self, now: u64, w: Option<&[u32]>) -> bool {
        self.next = now + LOADOUT_READ_MS;
        let Some(w) = w else { return false };
        let c = canonical(w.to_vec());
        if self.sent && c == self.last {
            return false;
        }
        self.last = c;
        self.sent = true;
        true
    }

    pub fn reset(&mut self) {
        *self = Sender::default();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    None,
    Give,
    Body,
    Done,
}

#[derive(Debug, Clone, Default)]
pub struct Stow {
    pub want: Vec<u32>,
    pub gen: u32,
    pub done_gen: u32,
    pub copy: u64,
    pub tries: Vec<i32>,
    pub next_give: u64,
    pub last_give: u64,
    pub body_shown: bool,
}

impl Stow {
    pub fn set(&mut self, w: &[u32]) -> bool {
        let c = canonical(w.to_vec());
        if self.gen != 0 && c == self.want {
            return false;
        }
        self.want = c;
        self.gen += 1;
        self.tries = vec![0; self.want.len()];
        self.body_shown = false;
        true
    }

    pub fn copy_is(&mut self, id: u64) {
        if id == self.copy {
            return;
        }
        self.copy = id;
        self.done_gen = 0;
        self.tries = vec![0; self.want.len()];
        self.body_shown = false;
        self.last_give = 0;
    }

    pub fn step(&mut self, now: u64, has: impl Fn(usize) -> bool, which: &mut usize) -> Act {
        if self.gen == 0 || self.done_gen == self.gen {
            return Act::None;
        }
        if now < self.next_give {
            return Act::None;
        }
        for i in 0..self.want.len() {
            if self.tries[i] >= GIVE_TRIES || has(i) {
                continue;
            }
            self.tries[i] += 1;
            self.next_give = now + GIVE_EVERY_MS;
            self.last_give = now;
            *which = i;
            return Act::Give;
        }
        if !self.body_shown {
            if self.last_give != 0 && now - self.last_give < BODY_AFTER_MS {
                return Act::None;
            }
            self.body_shown = true;
            return Act::Body;
        }
        self.done_gen = self.gen;
        Act::Done
    }

    pub fn failed(&self) -> i32 {
        self.tries.iter().filter(|&&t| t >= GIVE_TRIES).count() as i32
    }
}

pub const K_ROD: u32 = 0xCCCA_787D;
pub const K_BINOCULARS: u32 = 0xA120_AF7B;
pub const K_FLASHLIGHT: u32 = 0xEBA4_BBDE;

pub fn is_gadget(w: u32) -> bool {
    w == K_ROD || w == K_BINOCULARS || w == K_FLASHLIGHT
}

pub fn gadget_name(w: u32) -> &'static str {
    if w == K_ROD {
        "fishing rod"
    } else if w == K_BINOCULARS {
        "binoculars"
    } else if w == K_FLASHLIGHT {
        "flashlight"
    } else {
        "weapon"
    }
}

pub const K_AIM_RAISED: u64 = 0x4A30_2195_3243_129D;
pub const K_WEAPON_ENTITY: u64 = 0x650F_4A03_C4C6_F56C;
pub const K_LIGHT_ON: u64 = 0x0EDA_F24C_4F42_011D;
pub const K_SET_LIGHT: u64 = 0xF293_FF17_8DF6_CD4B;
pub const K_ITEM_STATE: u64 = 0x390A_1492_955C_235D;
pub const K_ITEM_RUNNING: u64 = 0x0742_F412_1381_B7F0;
pub const K_SET_ITEM_STATE: u64 = 0xCAC6_6A34_4CAC_8F2A;
pub const K_ITEM_BLEND: f32 = 0.25;
pub const GADGET_READ_MS: u64 = 100;
pub const GADGET_APPLY_MS: u64 = 250;
pub const ITEM_TRY_MS: u64 = 5000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Use {
    pub weapon: u32,
    pub light: bool,
    pub item_state: u32,
}

pub fn write_gadget(u: &Use) -> Vec<u8> {
    let mut d = vec![0u8; 9];
    d[0..4].copy_from_slice(&u.weapon.to_le_bytes());
    d[4] = if u.light { 1 } else { 0 };
    d[5..9].copy_from_slice(&u.item_state.to_le_bytes());
    d
}

pub fn read_gadget(d: &[u8]) -> Option<Use> {
    if d.len() < 9 {
        return None;
    }
    Some(Use {
        weapon: u32::from_le_bytes(d[0..4].try_into().unwrap()),
        light: (d[4] & 1) != 0,
        item_state: u32::from_le_bytes(d[5..9].try_into().unwrap()),
    })
}

pub fn sendable(u: &Use) -> Use {
    if !is_gadget(u.weapon) {
        return Use::default();
    }
    let mut s = *u;
    if s.weapon != K_FLASHLIGHT {
        s.light = false;
    }
    s
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Copy {
    pub want: Use,
    pub lit_on: u64,
    pub lit_to: bool,
    pub item_applied: u32,
    pub item_since: u64,
    pub checked: u64,
    pub drift_told: bool,
}

impl Copy {
    pub fn set(&mut self, u: Use, now: u64) {
        if u.weapon != self.want.weapon {
            self.lit_on = 0;
        }
        if u.item_state != self.want.item_state {
            self.item_since = now;
            self.item_applied = 0;
        }
        self.want = u;
        self.checked = 0;
    }

    pub fn due(&self, now: u64) -> bool {
        self.checked == 0 || now.wrapping_sub(self.checked) >= GADGET_APPLY_MS
    }

    pub fn light_to_set(&self, object: u64) -> i32 {
        if self.want.weapon != K_FLASHLIGHT || object == 0 {
            return -1;
        }
        if self.lit_on == object && self.lit_to == self.want.light {
            return -1;
        }
        if self.lit_on != object && !self.want.light {
            return -1;
        }
        if self.want.light { 1 } else { 0 }
    }

    pub fn light_set(&mut self, object: u64, on: bool) {
        self.lit_on = object;
        self.lit_to = on;
    }

    pub fn drifted(&self, object: u64, reads: i32) -> bool {
        self.want.weapon == K_FLASHLIGHT
            && self.lit_on == object
            && self.lit_to == self.want.light
            && reads >= 0
            && (reads == 1) != self.want.light
    }

    pub fn item_pending(&self, now: u64) -> bool {
        self.want.item_state != 0
            && self.want.item_state != self.item_applied
            && now.wrapping_sub(self.item_since) < ITEM_TRY_MS
    }
}

pub const K_POINT_SEND_MS: u64 = 200;
pub const K_POINT_MOVE_M: f32 = 0.5;
pub const K_POINT_CHECK_MS: u64 = 250;
pub const K_POINT_LOAD_MS: u64 = 8000;
pub const K_POINT_BLEND_IN: f32 = 0.15;
pub const K_POINT_BLEND_OUT: f32 = 0.125;
pub const K_POINT_HOLD_PHASE: f32 = 0.4;
pub const K_UPPER_BODY: u32 = 0x35B1_D869;
pub const K_IK_ARM_RIGHT: i32 = 4;

pub const K_REQUEST_DICT: u64 = 0xCDE0_6B4B_579D_5D52;
pub const K_DICT_LOADED: u64 = 0xFF64_BF35_D800_9017;
pub const K_PLAY_SCRIPTED: u64 = 0xB818_030E_885E_113A;
pub const K_PLAYING_ANIM: u64 = 0x593B_6EB7_211B_62A3;
pub const K_STOP_ANIM: u64 = 0x2BF1_5FF5_6800_C95E;
pub const K_IK_TARGET: u64 = 0x9031_1326_3CD8_863E;
pub const K_IS_MALE: u64 = 0x8B77_45B9_9260_A055;

pub const K_LUCIA: u64 = 0x6B13_B6B4_3F95_9856;
pub const K_JASON: u64 = 0xFBF1_DAE4_1545_B75D;

pub const K_POINT_BLOCK: usize = 0xA0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clip {
    pub dict: &'static str,
    pub clip: &'static str,
}

pub fn point_clip(model: u64, male: bool) -> Clip {
    if model == K_JASON {
        return Clip { dict: "gameplay@gestures@amb@jason@standing", clip: "j_neutr_point_frontmid_r_001" };
    }
    if model == K_LUCIA {
        return Clip { dict: "gameplay@gestures@amb@lucia@standing", clip: "lu_neutr_point_frontmid_r_001" };
    }
    if male {
        Clip {
            dict: "gameplay@gestures@amb@male@common@silent@standing",
            clip: "m_pos_point_frontmid_r_001",
        }
    } else {
        Clip {
            dict: "gameplay@gestures@amb@female@common@silent@standing",
            clip: "f_cheer_point_fronthigh_r_001",
        }
    }
}

pub fn joaat(s: &str) -> u32 {
    crate::speclists::joaat(s)
}

pub fn point_params(dict: u32, clip: u32) -> [u8; K_POINT_BLOCK] {
    let mut b = [0u8; K_POINT_BLOCK];
    b[0x08..0x0C].copy_from_slice(&dict.to_le_bytes());
    b[0x0C..0x10].copy_from_slice(&clip.to_le_bytes());
    b[0x10..0x14].copy_from_slice(&K_POINT_HOLD_PHASE.to_le_bytes());
    b[0x14..0x18].copy_from_slice(&0.0f32.to_le_bytes());
    b[0x18..0x1C].copy_from_slice(&1.0f32.to_le_bytes());
    b[0x1C..0x20].copy_from_slice(&K_UPPER_BODY.to_le_bytes());
    b[0x20..0x24].copy_from_slice(&K_POINT_BLEND_IN.to_le_bytes());
    b[0x24..0x28].copy_from_slice(&K_POINT_BLEND_OUT.to_le_bytes());
    b[0x28..0x2C].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
    b[0x38..0x40].copy_from_slice(&0u64.to_le_bytes());
    b[0x40..0x48].copy_from_slice(&1u64.to_le_bytes());
    b[0x48..0x50].copy_from_slice(&(1u64 << 15).to_le_bytes());
    b[0x50..0x54].copy_from_slice(&(-1.0f32).to_le_bytes());
    b[0x89] = 1;
    b
}

pub fn write_point(on: bool, at: [f32; 3]) -> Vec<u8> {
    let mut d = vec![0u8; if on { 13 } else { 1 }];
    d[0] = if on { 1 } else { 0 };
    if on {
        for k in 0..3 {
            d[1 + k * 4..5 + k * 4].copy_from_slice(&at[k].to_le_bytes());
        }
    }
    d
}

pub fn read_point(d: &[u8]) -> Option<(bool, [f32; 3])> {
    if d.is_empty() {
        return None;
    }
    let on = (d[0] & 1) != 0;
    if !on {
        return Some((false, [0.0; 3]));
    }
    if d.len() < 13 {
        return None;
    }
    let mut at = [0.0f32; 3];
    for k in 0..3 {
        at[k] = f32::from_le_bytes(d[1 + k * 4..5 + k * 4].try_into().unwrap());
    }
    Some((true, at))
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PointSender {
    pub sent_on: bool,
    pub sent_at: [f32; 3],
    pub sent_when: u64,
}

impl PointSender {
    pub fn due(&self, on: bool, at: [f32; 3], now: u64) -> bool {
        if on != self.sent_on {
            return true;
        }
        if !on || now.saturating_sub(self.sent_when) < K_POINT_SEND_MS {
            return false;
        }
        let dx = at[0] - self.sent_at[0];
        let dy = at[1] - self.sent_at[1];
        let dz = at[2] - self.sent_at[2];
        dx * dx + dy * dy + dz * dz >= K_POINT_MOVE_M * K_POINT_MOVE_M
    }

    pub fn sent(&mut self, on: bool, at: [f32; 3], now: u64) {
        self.sent_on = on;
        if on {
            self.sent_at = at;
        }
        self.sent_when = now;
    }

    pub fn reset(&mut self) {
        *self = PointSender::default();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointAct {
    None,
    Request,
    Play,
    ReplayCheck,
    Stop,
    GiveUp,
}

#[derive(Debug, Clone, Default)]
pub struct Pointing {
    pub on: bool,
    pub at: [f32; 3],
    pub ped: u64,
    pub dict: u32,
    pub clip: u32,
    pub asked: bool,
    pub started: bool,
    pub since: u64,
    pub checked: u64,
}

impl Pointing {
    pub fn step(&mut self, now: u64, ped_id: u64, loaded: bool) -> PointAct {
        if !self.on {
            if self.started && self.ped == ped_id {
                self.started = false;
                self.asked = false;
                return PointAct::Stop;
            }
            self.started = false;
            self.asked = false;
            return PointAct::None;
        }
        if ped_id != self.ped {
            self.ped = ped_id;
            self.asked = false;
            self.started = false;
        }
        if !self.asked {
            self.asked = true;
            self.since = now;
            self.checked = now;
            return PointAct::Request;
        }
        if now.wrapping_sub(self.checked) < K_POINT_CHECK_MS {
            return PointAct::None;
        }
        self.checked = now;
        if !self.started {
            if loaded {
                self.started = true;
                return PointAct::Play;
            }
            if now.wrapping_sub(self.since) > K_POINT_LOAD_MS {
                self.on = false;
                self.asked = false;
                return PointAct::GiveUp;
            }
            return PointAct::None;
        }
        PointAct::ReplayCheck
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u32_at(b: &[u8], off: usize) -> u32 {
        u32::from_le_bytes(b[off..off + 4].try_into().unwrap())
    }

    fn f32_at(b: &[u8], off: usize) -> f32 {
        f32::from_le_bytes(b[off..off + 4].try_into().unwrap())
    }

    #[test]
    fn loadout_canonical_and_wire() {
        assert_eq!(canonical(vec![30, 10, 20, 10, 0]), vec![10, 20, 30]);
        let many: Vec<u32> = (1..=60).collect();
        assert_eq!(canonical(many.clone()).len(), MAX_LOADOUT);
        let d = write_loadout(&many);
        assert_eq!(d.len(), 4 + 48 * 4);
        assert!(d.len() <= 200);
        let back = read_loadout(&d).unwrap();
        assert_eq!(back, canonical(many));
        let empty = write_loadout(&[]);
        assert_eq!(read_loadout(&empty).unwrap(), Vec::<u32>::new());
        assert!(read_loadout(&[2, 0, 0, 0]).is_none());
        assert!(read_loadout(&[1, 3, 0, 0, 1, 2, 3]).is_none());
    }

    #[test]
    fn loadout_sender_dedups_and_resets() {
        let mut s = Sender::default();
        let a = [20u32, 10];
        assert!(s.due(0) && s.read(0, Some(&a)));
        assert!(!s.due(1000) && s.due(2000));
        assert!(!s.read(2000, Some(&[10, 20])));
        let c = [10u32];
        assert!(s.read(4000, Some(&c)) && s.last == c);
        assert!(!s.read(6000, None));
        s.reset();
        assert!(s.read(6000, Some(&c)));
    }

    #[test]
    fn stow_gives_missing_weapons_body_and_done() {
        let mut st = Stow::default();
        let mut have = vec![false; 3];
        let mut which = 99usize;
        assert_eq!(st.step(0, |i| have[i], &mut which), Act::None);
        assert!(st.set(&[7, 8, 9]));
        st.copy_is(1);
        assert_eq!(st.step(0, |i| have[i], &mut which), Act::Give);
        assert_eq!(which, 0);
        assert_eq!(st.step(100, |i| have[i], &mut which), Act::None);
        have[0] = true;
        assert_eq!(st.step(200, |i| have[i], &mut which), Act::Give);
        assert_eq!(which, 1);
        have[1] = true;
        assert_eq!(st.step(400, |i| have[i], &mut which), Act::Give);
        assert_eq!(which, 2);
        assert_eq!(st.step(600, |i| have[i], &mut which), Act::Give);
        assert_eq!(which, 2);
        assert_eq!(st.step(800, |i| have[i], &mut which), Act::Give);
        assert_eq!(which, 2);
        assert_eq!(st.step(1000, |i| have[i], &mut which), Act::None);
        assert_eq!(st.step(2600, |i| have[i], &mut which), Act::Body);
        assert_eq!(st.step(2900, |i| have[i], &mut which), Act::Done);
        assert_eq!(st.failed(), 1);
        assert_eq!(st.step(3200, |i| have[i], &mut which), Act::None);
        assert!(!st.set(&[9, 8, 7]));
        st.copy_is(2);
        have = vec![true; 3];
        assert_eq!(st.step(3400, |i| have[i], &mut which), Act::Body);
        assert_eq!(st.step(3600, |i| have[i], &mut which), Act::Done);
        have = vec![false; 4];
        assert!(st.set(&[7, 8, 9, 10]));
        have[0] = true;
        have[1] = true;
        have[2] = true;
        assert_eq!(st.step(3800, |i| have[i], &mut which), Act::Give);
        assert_eq!(which, 3);
    }

    #[test]
    fn gadget_hashes_and_wire() {
        assert!(is_gadget(K_ROD) && is_gadget(K_BINOCULARS) && is_gadget(K_FLASHLIGHT));
        assert!(!is_gadget(0x362C_337E));
        assert_eq!(joaat("weaponspec_sports_fishingrod_default"), K_ROD);
        assert_eq!(joaat("weaponspec_tool_binoculars_hightech"), K_BINOCULARS);
        assert_eq!(joaat("weaponspec_tool_flashlight_default"), K_FLASHLIGHT);
        let u = Use { weapon: K_FLASHLIGHT, light: true, item_state: 0x45F9_C754 };
        assert_eq!(read_gadget(&write_gadget(&u)).unwrap(), u);
        assert_eq!(sendable(&Use { weapon: 0x362C_337E, light: true, item_state: 5 }), Use::default());
        let rod = sendable(&Use { weapon: K_ROD, light: true, item_state: 5 });
        assert!(!rod.light && rod.item_state == 5);
        assert_eq!(gadget_name(K_ROD), "fishing rod");
        assert_eq!(gadget_name(1), "weapon");
    }

    #[test]
    fn gadget_copy_light_and_item_state() {
        let mut c = Copy::default();
        c.set(Use { weapon: K_FLASHLIGHT, light: true, item_state: 0 }, 0);
        assert_eq!(c.light_to_set(0), -1);
        assert_eq!(c.light_to_set(5), 1);
        c.light_set(5, true);
        assert_eq!(c.light_to_set(5), -1);
        assert_eq!(c.light_to_set(6), 1);
        c.light_set(6, true);
        c.set(Use { weapon: K_FLASHLIGHT, light: false, item_state: 0 }, 0);
        assert_eq!(c.light_to_set(6), 0);
        c.light_set(6, false);
        assert_eq!(c.light_to_set(6), -1);
        let mut dark = Copy::default();
        dark.set(Use { weapon: K_FLASHLIGHT, light: false, item_state: 0 }, 0);
        assert_eq!(dark.light_to_set(7), -1);
        c.set(Use { weapon: K_FLASHLIGHT, light: true, item_state: 0 }, 0);
        c.light_set(6, true);
        assert!(c.drifted(6, 0));
        assert!(!c.drifted(6, 1) && !c.drifted(6, -1));
        assert!(!c.drifted(8, 0));
        let mut bin = Copy::default();
        bin.set(Use { weapon: K_BINOCULARS, light: true, item_state: 0 }, 0);
        assert_eq!(bin.light_to_set(7), -1);

        let mut c = Copy::default();
        c.set(Use { weapon: K_ROD, light: false, item_state: 0 }, 0);
        assert!(!c.item_pending(0));
        c.set(Use { weapon: K_ROD, light: false, item_state: 0x4C21_7567 }, 0);
        assert!(c.item_pending(1000));
        assert!(!c.item_pending(ITEM_TRY_MS));
        c.set(Use { weapon: K_ROD, light: false, item_state: 0x45F9_C754 }, ITEM_TRY_MS);
        assert!(c.item_pending(ITEM_TRY_MS));
        c.item_applied = 0x45F9_C754;
        assert!(!c.item_pending(ITEM_TRY_MS));
        assert!(c.due(0));
        c.checked = 100;
        assert!(!c.due(200) && c.due(350));
    }

    #[test]
    fn pointing_block_clips_and_wire() {
        let b = point_params(0x6CEC_3DA5, 0x1234_5678);
        assert_eq!(u32_at(&b, 0x08), 0x6CEC_3DA5);
        assert_eq!(u32_at(&b, 0x0C), 0x1234_5678);
        assert_eq!(f32_at(&b, 0x10), K_POINT_HOLD_PHASE);
        assert_eq!(f32_at(&b, 0x14), 0.0);
        assert_eq!(f32_at(&b, 0x18), 1.0);
        assert_eq!(u32_at(&b, 0x1C), K_UPPER_BODY);
        assert_eq!(f32_at(&b, 0x20), 0.15);
        assert_eq!(f32_at(&b, 0x24), 0.125);
        assert_eq!(u32_at(&b, 0x28), 0xFFFF_FFFF);
        assert_eq!(b[0x38], 0);
        assert_eq!(b[0x40], 1);
        assert_eq!(u64::from_le_bytes(b[0x48..0x50].try_into().unwrap()), 1u64 << 15);
        assert_eq!(f32_at(&b, 0x50), -1.0);
        assert_eq!(b[0x89], 1);
        let jason = point_clip(K_JASON, true);
        let lucia = point_clip(K_LUCIA, false);
        assert_eq!(joaat(jason.dict), 0x6CEC_3DA5);
        assert_eq!(joaat(lucia.dict), 0xB339_6858);
        assert_eq!(joaat("upperbody_filter"), K_UPPER_BODY);
        assert_eq!(point_clip(1, true).clip, "m_pos_point_frontmid_r_001");
        assert_eq!(point_clip(1, false).clip, "f_cheer_point_fronthigh_r_001");
        let at = [1.0f32, 2.0, 3.0];
        let (on, back) = read_point(&write_point(true, at)).unwrap();
        assert!(on && back[2] == 3.0);
        let (on, _) = read_point(&write_point(false, at)).unwrap();
        assert!(!on);
        assert_eq!(write_point(false, at).len(), 1);
        assert!(read_point(&[1, 0]).is_none());
    }

    #[test]
    fn pointing_sender_and_gesture_state_machine() {
        let mut s = PointSender::default();
        let a = [0.0f32, 0.0, 0.0];
        let b = [0.2f32, 0.0, 0.0];
        let c = [1.0f32, 0.0, 0.0];
        assert!(!s.due(false, a, 0));
        assert!(s.due(true, a, 0));
        s.sent(true, a, 0);
        assert!(!s.due(true, c, 100));
        assert!(!s.due(true, b, 300));
        assert!(s.due(true, c, 300));
        s.sent(true, c, 300);
        assert!(s.due(false, c, 310));

        let mut p = Pointing::default();
        assert_eq!(p.step(0, 1, false), PointAct::None);
        p.on = true;
        assert_eq!(p.step(0, 1, false), PointAct::Request);
        assert_eq!(p.step(100, 1, false), PointAct::None);
        assert_eq!(p.step(300, 1, true), PointAct::Play);
        assert!(p.started);
        assert_eq!(p.step(400, 1, true), PointAct::None);
        assert_eq!(p.step(600, 1, true), PointAct::ReplayCheck);
        assert_eq!(p.step(700, 2, true), PointAct::Request);
        p.on = false;
        assert_eq!(p.step(800, 2, true), PointAct::None);
        p.on = true;
        p.step(900, 2, true);
        p.step(1200, 2, true);
        p.on = false;
        assert_eq!(p.step(1300, 2, true), PointAct::Stop);
        let mut q = Pointing::default();
        q.on = true;
        q.step(0, 1, false);
        assert_eq!(q.step(K_POINT_LOAD_MS + 1, 1, false), PointAct::GiveUp);
        assert!(!q.on);
    }
}
