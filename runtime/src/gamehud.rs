pub const K_PACK_COUNT: usize = 5;
pub const K_PACK_CONVAR: [&str; K_PACK_COUNT] = [
    "vimp_game_hud",
    "vimp_game_navigation",
    "vimp_game_notifications",
    "vimp_game_progress",
    "vimp_game_controls",
];
pub const K_BUILD: u32 = 1794606036;
pub const K_PROFILE_HOLDER: usize = 0x0AAD3CE0;
pub const K_SETTINGS_GETTER: usize = 0x05073A10;
pub const K_GETTER_SLOT: usize = 9;
pub const K_SETTINGS_AT: usize = 0x848;
pub const K_SETTINGS_SIZE: usize = 0x800;
pub const K_MAX_VALUE: u8 = 3;
pub const K_COUNT: usize = 34;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pack {
    Hud = 0,
    Navigation = 1,
    Notifications = 2,
    Progress = 3,
    Controls = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Setting {
    pub at: u16,
    pub off: u8,
    pub pack: Pack,
}

pub const K_SETTINGS: [Setting; K_COUNT] = [
    Setting { at: 0x318, off: 0, pack: Pack::Hud },
    Setting { at: 0x319, off: 0, pack: Pack::Hud },
    Setting { at: 0x31A, off: 0, pack: Pack::Hud },
    Setting { at: 0x31B, off: 0, pack: Pack::Hud },
    Setting { at: 0x31C, off: 0, pack: Pack::Hud },
    Setting { at: 0x36C, off: 0, pack: Pack::Hud },
    Setting { at: 0x36D, off: 0, pack: Pack::Hud },
    Setting { at: 0x36E, off: 0, pack: Pack::Hud },
    Setting { at: 0x36F, off: 0, pack: Pack::Hud },
    Setting { at: 0x330, off: 2, pack: Pack::Navigation },
    Setting { at: 0x334, off: 2, pack: Pack::Navigation },
    Setting { at: 0x340, off: 2, pack: Pack::Navigation },
    Setting { at: 0x348, off: 1, pack: Pack::Navigation },
    Setting { at: 0x3F4, off: 2, pack: Pack::Navigation },
    Setting { at: 0x3FC, off: 0, pack: Pack::Navigation },
    Setting { at: 0x371, off: 0, pack: Pack::Notifications },
    Setting { at: 0x372, off: 0, pack: Pack::Notifications },
    Setting { at: 0x373, off: 0, pack: Pack::Notifications },
    Setting { at: 0x374, off: 0, pack: Pack::Notifications },
    Setting { at: 0x375, off: 0, pack: Pack::Notifications },
    Setting { at: 0x376, off: 0, pack: Pack::Notifications },
    Setting { at: 0x377, off: 0, pack: Pack::Notifications },
    Setting { at: 0x378, off: 0, pack: Pack::Notifications },
    Setting { at: 0x379, off: 0, pack: Pack::Notifications },
    Setting { at: 0x37A, off: 0, pack: Pack::Notifications },
    Setting { at: 0x37B, off: 0, pack: Pack::Notifications },
    Setting { at: 0x37C, off: 0, pack: Pack::Progress },
    Setting { at: 0x3D8, off: 0, pack: Pack::Progress },
    Setting { at: 0x3D9, off: 0, pack: Pack::Progress },
    Setting { at: 0x3DA, off: 0, pack: Pack::Progress },
    Setting { at: 0x3F1, off: 0, pack: Pack::Controls },
    Setting { at: 0x3F0, off: 0, pack: Pack::Controls },
    Setting { at: 0x3F2, off: 0, pack: Pack::Controls },
    Setting { at: 0x3FD, off: 0, pack: Pack::Controls },
];

pub fn bit(p: Pack) -> u8 {
    1u8 << (p as u8)
}

pub fn count_off(packs_off: u8) -> usize {
    K_SETTINGS.iter().filter(|s| (packs_off & bit(s.pack)) != 0).count()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hold {
    pub held: [bool; K_COUNT],
    pub before: [u8; K_COUNT],
}

impl Default for Hold {
    fn default() -> Self {
        Hold { held: [false; K_COUNT], before: [0; K_COUNT] }
    }
}

impl Hold {
    pub fn any(&self) -> bool {
        self.held.iter().any(|&h| h)
    }

    pub fn apply(&mut self, settings: &mut [u8], packs_off: u8) -> bool {
        if settings.len() < K_SETTINGS_SIZE {
            return false;
        }
        for s in &K_SETTINGS {
            if settings[s.at as usize] > K_MAX_VALUE {
                return false;
            }
        }
        for i in 0..K_COUNT {
            let s = K_SETTINGS[i];
            let at = s.at as usize;
            if (packs_off & bit(s.pack)) != 0 {
                if !self.held[i] {
                    self.before[i] = settings[at];
                    self.held[i] = true;
                }
                if settings[at] != s.off {
                    settings[at] = s.off;
                }
            } else if self.held[i] {
                settings[at] = self.before[i];
                self.held[i] = false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player_defaults(block: &mut [u8]) {
        block.fill(0);
        for s in &K_SETTINGS {
            block[s.at as usize] = if s.off == 0 { 1 } else { 0 };
        }
        block[0x330] = 1;
        block[0x414] = 2;
    }

    fn all_off(block: &[u8], packs_off: u8) -> bool {
        K_SETTINGS
            .iter()
            .all(|s| (packs_off & bit(s.pack)) == 0 || block[s.at as usize] == s.off)
    }

    #[test]
    fn table_is_unique_and_covers_every_pack() {
        let mut unique = true;
        let mut inside = true;
        let mut valid = true;
        for i in 0..K_COUNT {
            if (K_SETTINGS[i].at as usize) >= K_SETTINGS_SIZE {
                inside = false;
            }
            if K_SETTINGS[i].off > K_MAX_VALUE {
                valid = false;
            }
            for j in (i + 1)..K_COUNT {
                if K_SETTINGS[i].at == K_SETTINGS[j].at {
                    unique = false;
                }
            }
        }
        assert!(unique && inside && valid);
        let packs = [Pack::Hud, Pack::Navigation, Pack::Notifications, Pack::Progress, Pack::Controls];
        for p in packs {
            assert!(count_off(bit(p)) > 0);
            assert!(K_PACK_CONVAR[p as usize].starts_with("vimp_game_"));
        }
        let sum: usize = packs.iter().map(|p| count_off(bit(*p))).sum();
        assert!(sum == K_COUNT && count_off(0x1F) == K_COUNT);
    }

    #[test]
    fn hold_restores_and_respected_player_values() {
        let mut block = [0u8; K_SETTINGS_SIZE];
        player_defaults(&mut block);
        let mut h = Hold::default();
        let copy = block;
        assert!(h.apply(&mut block, 0) && !h.any() && block == copy);
        let nav = bit(Pack::Navigation);
        assert!(h.apply(&mut block, nav) && all_off(&block, nav) && block[0x330] == 2);
        assert!(block[0x318] == 1 && block[0x3F1] == 1 && block[0x414] == 2);
        block[0x330] = 0;
        assert!(h.apply(&mut block, nav) && block[0x330] == 2);
        assert!(h.apply(&mut block, 0) && !h.any() && block == copy);

        player_defaults(&mut block);
        let mut h = Hold::default();
        let copy = block;
        let four = bit(Pack::Hud) | bit(Pack::Navigation) | bit(Pack::Notifications) | bit(Pack::Progress);
        assert!(h.apply(&mut block, four) && all_off(&block, four));
        assert!(block[0x3F1] == 1 && block[0x3F0] == 1);
        assert!(h.apply(&mut block, bit(Pack::Hud)) && all_off(&block, bit(Pack::Hud)) && block[0x330] == 1 && block[0x374] == 1);
        assert!(h.apply(&mut block, 0) && block == copy);

        player_defaults(&mut block);
        block[0x334] = 2;
        let mut h = Hold::default();
        assert!(h.apply(&mut block, bit(Pack::Navigation)) && block[0x334] == 2);
        assert!(h.apply(&mut block, 0) && block[0x334] == 2);

        player_defaults(&mut block);
        block[0x3D9] = 7;
        let mut h = Hold::default();
        let copy = block;
        assert!(!h.apply(&mut block, 0x1F) && !h.any() && block == copy);
    }
}
