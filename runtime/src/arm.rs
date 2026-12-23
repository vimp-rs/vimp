pub const UNARMED: u32 = 0xA271_9263;
pub const HANDS: u32 = 0x5595_784F;
pub const AMMO: u32 = 120;
pub const GIVE_WAIT: u64 = 5000;
pub const CHECK_AFTER: u64 = 1500;
pub const REDRAWS: i32 = 2;
pub const RETRY_EVERY: u64 = 10_000;
pub const SLOW_RETRY: u64 = 60_000;
pub const QUICK_RETRIES: i32 = 6;
pub const VERIFY_EVERY: u64 = 5000;
pub const BACKUP_LOOK: u64 = 1000;
pub const GIVE_AMMO: [u32; 3] = [AMMO, 0xFFFF_FFFF, 0];

pub fn normalize(weapon: u64) -> u32 {
    let h = weapon as u32;
    if h == UNARMED || h == HANDS {
        0
    } else {
        h
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Facts {
    pub exists: bool,
    pub inventory: bool,
    pub has_item: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Same,
    PutAway,
    Give,
    Wait,
    Draw,
    Unknown,
    GaveUp,
}

pub fn action_name(a: Action) -> &'static str {
    match a {
        Action::Same => "same",
        Action::PutAway => "put away",
        Action::Give => "give",
        Action::Wait => "wait",
        Action::Draw => "draw",
        Action::Unknown => "unknown",
        Action::GaveUp => "gave up",
    }
}

#[derive(Debug, Clone, Default)]
pub struct State {
    pub shown: u32,
    pub arming: u32,
    pub since: u64,
    pub check_at: u64,
    pub redraws: i32,
    pub target: u32,
    pub failed: bool,
    pub failed_at: u64,
    pub retries: i32,
    pub unknown: bool,
    pub stuck: bool,
    pub verify_at: u64,
    pub backup_tried: bool,
    pub look_soon: bool,
}

impl State {
    pub fn wrong(&self) -> bool {
        self.failed || self.unknown || self.stuck
    }

    pub fn retry(&mut self, want: u32, now: u64) -> bool {
        if !self.failed || want == 0 || want != self.shown || self.arming != 0 {
            return false;
        }
        let wait = if self.look_soon {
            BACKUP_LOOK
        } else if self.retries < QUICK_RETRIES {
            RETRY_EVERY
        } else {
            SLOW_RETRY
        };
        if now.wrapping_sub(self.failed_at) < wait {
            return false;
        }
        if !self.look_soon {
            self.retries += 1;
        }
        self.look_soon = false;
        self.failed = false;
        self.shown = 0;
        true
    }

    pub fn backup_due(&self) -> bool {
        self.failed && !self.backup_tried && self.target != 0 && self.target == self.shown
    }

    pub fn backup_given(&mut self, took: bool) {
        self.backup_tried = true;
        self.look_soon = took && self.failed;
    }

    pub fn verify_due(&self, now: u64) -> bool {
        self.shown != 0
            && self.arming == 0
            && !self.wrong()
            && self.check_at == 0
            && self.verify_at != 0
            && now >= self.verify_at
    }

    pub fn verify(&mut self, held: u32, now: u64) -> bool {
        self.verify_at = now.wrapping_add(VERIFY_EVERY);
        if held == self.shown {
            return false;
        }
        self.redraws = 0;
        self.check_at = now.wrapping_add(CHECK_AFTER);
        true
    }

    pub fn lost(&mut self) {
        self.shown = 0;
        self.check_at = 0;
        self.verify_at = 0;
    }

    pub fn busy(&self, want: u32) -> bool {
        want != self.shown || self.arming != 0
    }

    pub fn step(&mut self, want: u32, now: u64, f: &Facts) -> Action {
        if !self.busy(want) {
            return Action::Same;
        }
        if want != self.target {
            self.target = want;
            self.retries = 0;
            self.failed = false;
            self.unknown = false;
            self.stuck = false;
            self.backup_tried = false;
            self.look_soon = false;
        }
        if want == 0 {
            self.shown = 0;
            self.arming = 0;
            self.check_at = 0;
            self.verify_at = 0;
            return Action::PutAway;
        }
        if !f.exists {
            self.shown = want;
            self.arming = 0;
            self.check_at = 0;
            self.verify_at = 0;
            self.unknown = true;
            return Action::Unknown;
        }
        if !f.inventory {
            return Action::Wait;
        }
        if self.arming == want {
            if !f.has_item {
                if now.wrapping_sub(self.since) > GIVE_WAIT {
                    self.arming = 0;
                    self.shown = want;
                    self.check_at = 0;
                    self.verify_at = 0;
                    self.failed = true;
                    self.failed_at = now;
                    return Action::GaveUp;
                }
                return Action::Wait;
            }
            self.arming = 0;
            self.shown = want;
            self.check_at = now.wrapping_add(CHECK_AFTER);
            self.redraws = 0;
            self.failed = false;
            self.stuck = false;
            self.verify_at = now.wrapping_add(VERIFY_EVERY);
            return Action::Draw;
        }
        self.arming = want;
        self.since = now;
        if f.has_item {
            Action::Wait
        } else {
            Action::Give
        }
    }

    pub fn check_due(&self, now: u64) -> bool {
        self.check_at != 0 && now >= self.check_at
    }

    pub fn check(&mut self, held: u32, now: u64) -> bool {
        if !self.check_due(now) {
            return false;
        }
        if held == self.shown || self.redraws >= REDRAWS {
            self.check_at = 0;
            self.stuck = held != self.shown;
            self.verify_at = now.wrapping_add(VERIFY_EVERY);
            return false;
        }
        self.redraws += 1;
        self.check_at = now.wrapping_add(CHECK_AFTER);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speclists;

    const PISTOL: u32 = 0x362C_337E;
    const RIFLE: u32 = 0x5DD5_E66D;

    fn facts(exists: bool, inventory: bool, has_item: bool) -> Facts {
        Facts {
            exists,
            inventory,
            has_item,
        }
    }

    #[test]
    fn normalize_maps_unarmed_and_hands_to_none() {
        assert_eq!(normalize(0), 0);
        assert_eq!(normalize(UNARMED as u64), 0);
        assert_eq!(normalize(HANDS as u64), 0);
        assert_eq!(normalize(0x362C_337E), PISTOL);
        assert_eq!(normalize(0x8000_0000_0000_0000 | PISTOL as u64), PISTOL);
    }

    #[test]
    fn give_wait_draw_and_put_away() {
        let mut s = State::default();
        assert!(!s.busy(0));
        assert_eq!(s.step(0, 0, &Facts::default()), Action::Same);
        assert_eq!(s.step(PISTOL, 1000, &facts(true, true, false)), Action::Give);
        assert_eq!(s.step(PISTOL, 1016, &facts(true, true, false)), Action::Wait);
        assert_eq!(s.step(PISTOL, 1500, &facts(true, true, true)), Action::Draw);
        assert_eq!(s.shown, PISTOL);
        assert_eq!(s.step(PISTOL, 1600, &facts(true, true, true)), Action::Same);
        assert!(!s.busy(PISTOL));
        assert!(!s.check_due(2000));
        assert!(s.check_due(3000));
        assert!(!s.check(PISTOL, 3000));
        assert!(!s.check_due(4000));
        assert_eq!(s.step(normalize(UNARMED as u64), 5000, &Facts::default()), Action::PutAway);
        assert_eq!(s.shown, 0);
        assert_eq!(s.step(0, 5016, &Facts::default()), Action::Same);
    }

    #[test]
    fn carried_weapon_is_drawn_without_giving_again() {
        let mut s = State::default();
        assert_eq!(s.step(PISTOL, 0, &facts(true, true, true)), Action::Wait);
        assert_eq!(s.step(PISTOL, 16, &facts(true, true, true)), Action::Draw);
    }

    #[test]
    fn unknown_weapon_is_not_retried_every_frame() {
        let mut s = State::default();
        assert_eq!(s.step(0xDEAD_BEEF, 0, &facts(false, true, false)), Action::Unknown);
        assert!(!s.busy(0xDEAD_BEEF));
        assert_eq!(s.step(0xDEAD_BEEF, 16, &facts(false, true, false)), Action::Same);
        assert_eq!(s.step(PISTOL, 32, &facts(true, true, false)), Action::Give);
    }

    #[test]
    fn give_up_after_wait_and_switch_weapons_while_giving() {
        let mut s = State::default();
        assert_eq!(s.step(PISTOL, 0, &facts(true, false, false)), Action::Wait);
        assert_eq!(s.arming, 0);
        assert_eq!(s.step(PISTOL, 100, &facts(true, true, false)), Action::Give);
        assert_eq!(s.step(PISTOL, 5000, &facts(true, true, false)), Action::Wait);
        assert_eq!(s.step(PISTOL, 5200, &facts(true, true, false)), Action::GaveUp);
        assert_eq!(s.shown, PISTOL);
        assert_eq!(s.step(PISTOL, 5300, &facts(true, true, false)), Action::Same);
        assert_eq!(s.step(0, 6000, &Facts::default()), Action::PutAway);
        let mut t = State::default();
        t.step(PISTOL, 0, &facts(true, true, false));
        assert_eq!(t.step(RIFLE, 100, &facts(true, true, false)), Action::Give);
        assert_eq!(t.arming, RIFLE);
        assert_eq!(t.step(RIFLE, 200, &facts(true, true, true)), Action::Draw);
        assert_eq!(t.shown, RIFLE);
    }

    #[test]
    fn redraw_check_limits_and_stuck_detection() {
        let mut s = State::default();
        s.step(PISTOL, 0, &facts(true, true, true));
        s.step(PISTOL, 16, &facts(true, true, true));
        assert!(!s.check(0, 1000));
        assert!(s.check(0, 1616));
        assert!(s.check(0, 3200));
        assert!(!s.check(0, 4800));
        assert!(!s.check_due(9000));
    }

    #[test]
    fn failed_weapon_retries_on_quick_then_slow_timers() {
        let mut s = State::default();
        s.step(PISTOL, 0, &facts(true, true, false));
        assert_eq!(s.step(PISTOL, 5200, &facts(true, true, false)), Action::GaveUp);
        assert!(s.wrong());
        assert!(!s.retry(PISTOL, 10_000));
        assert!(s.retry(PISTOL, 15_300));
        assert!(s.busy(PISTOL));
        assert_eq!(s.step(PISTOL, 15_300, &facts(true, true, false)), Action::Give);
        assert_eq!(s.step(PISTOL, 15_400, &facts(true, true, true)), Action::Draw);
        assert!(!s.wrong());
        assert!(!s.retry(PISTOL, 60_000));
        let mut u = State::default();
        u.step(PISTOL, 0, &facts(true, true, false));
        u.step(PISTOL, 5200, &facts(true, true, false));
        assert!(!u.retry(RIFLE, 20_000));
        assert!(!u.retry(0, 20_000));
        let mut now = 5200u64;
        for _ in 0..QUICK_RETRIES {
            now += RETRY_EVERY;
            assert!(u.retry(PISTOL, now));
            u.step(PISTOL, now, &facts(true, true, false));
            now += GIVE_WAIT + 1;
            assert_eq!(u.step(PISTOL, now, &facts(true, true, false)), Action::GaveUp);
        }
        assert!(!u.retry(PISTOL, now + RETRY_EVERY));
        assert!(u.retry(PISTOL, now + SLOW_RETRY));
    }

    #[test]
    fn verify_and_lost_hand_rules() {
        let mut s = State::default();
        s.step(PISTOL, 0, &facts(true, true, true));
        s.step(PISTOL, 16, &facts(true, true, true));
        assert!(!s.verify_due(3000));
        assert!(!s.check(PISTOL, 1600));
        assert!(!s.stuck);
        assert!(!s.verify_due(6000));
        assert!(s.verify_due(6700));
        assert!(!s.verify(PISTOL, 6700));
        assert!(!s.verify_due(7000));
        assert!(s.verify_due(11700));
        assert!(s.verify(0, 11700));
        assert_eq!(s.redraws, 0);
        assert!(s.check_due(13300));
        s.lost();
        assert!(s.busy(PISTOL));
        assert_eq!(s.step(PISTOL, 13400, &facts(true, true, false)), Action::Give);
        let mut k = State::default();
        k.step(PISTOL, 0, &facts(true, true, true));
        k.step(PISTOL, 16, &facts(true, true, true));
        k.check(0, 1616);
        k.check(0, 3200);
        assert!(!k.check(0, 4800));
        assert!(k.stuck);
        assert!(k.wrong());
        assert!(!k.verify_due(99_999));
        assert_eq!(k.step(RIFLE, 5000, &facts(true, true, true)), Action::Wait);
        assert!(!k.stuck);
        let mut n = State::default();
        n.step(0xDEAD_BEEF, 0, &facts(false, true, false));
        assert!(n.wrong());
        assert!(!n.verify_due(99_999));
        assert!(!n.retry(0xDEAD_BEEF, 99_999));
    }

    #[test]
    fn backup_give_once_per_weapon_and_look_soon() {
        let mut s = State::default();
        s.step(PISTOL, 0, &facts(true, true, false));
        assert!(!s.backup_due());
        assert_eq!(s.step(PISTOL, 5200, &facts(true, true, false)), Action::GaveUp);
        assert!(s.backup_due());
        s.backup_given(true);
        assert!(!s.backup_due());
        assert!(!s.retry(PISTOL, 5200 + BACKUP_LOOK - 1));
        assert!(s.retry(PISTOL, 5200 + BACKUP_LOOK));
        assert_eq!(s.retries, 0);
        assert_eq!(s.step(PISTOL, 6300, &facts(true, true, true)), Action::Wait);
        assert_eq!(s.step(PISTOL, 6316, &facts(true, true, true)), Action::Draw);
        let mut r = State::default();
        r.step(PISTOL, 0, &facts(true, true, false));
        r.step(PISTOL, 5200, &facts(true, true, false));
        r.backup_given(false);
        assert!(!r.retry(PISTOL, 5200 + BACKUP_LOOK));
        assert!(r.retry(PISTOL, 5200 + RETRY_EVERY));
        r.step(PISTOL, 15_200, &facts(true, true, false));
        assert_eq!(r.step(PISTOL, 15_200 + GIVE_WAIT + 1, &facts(true, true, false)), Action::GaveUp);
        assert!(!r.backup_due());
        r.step(RIFLE, 30_000, &facts(true, true, false));
        assert_eq!(r.step(RIFLE, 30_000 + GIVE_WAIT + 1, &facts(true, true, false)), Action::GaveUp);
        assert!(r.backup_due());
        let mut g = State::default();
        g.step(PISTOL, 0, &facts(true, true, false));
        g.backup_given(true);
        assert!(!g.look_soon);
        assert!(!g.backup_due());
    }

    #[test]
    fn spec_lists_cover_counts_and_weapon_item_hashes() {
        assert_eq!(speclists::VEHICLE_COUNT, 319);
        assert_eq!(speclists::WEAPON_COUNT, 96);
        assert_eq!(speclists::item_of("weaponspec_pistol_military_default"), PISTOL);
        assert_eq!(speclists::item_of("WEAPONSPEC_PISTOL_MILITARY_DEFAULT"), PISTOL);
        assert!(speclists::weapon_of_item(PISTOL).is_some());
        assert!(speclists::weapon_of_item(0xDEAD_BEEF).is_none());
        assert_eq!(GIVE_AMMO, [AMMO, 0xFFFF_FFFF, 0]);
    }
}
