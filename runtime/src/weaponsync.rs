use crate::arm;
use std::collections::BTreeMap;

pub type Ped = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameFn {
    pub rva: u32,
    pub head: [u8; 16],
    pub what: &'static str,
}

pub const K_ITEM_DEF_FIND: GameFn = GameFn {
    rva: 0xB1ED80,
    head: [0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x89, 0xD6, 0x48, 0x89, 0xCF, 0xE8, 0x80, 0xFB, 0xE1, 0xFF],
    what: "item definition lookup",
};
pub const K_REGISTRY_READ: u32 = 0x3339ED9;
pub const K_REGISTRY: u32 = 0xABB75A0;
pub const K_REGISTRY_READ_HEAD: [u8; 7] = [0x48, 0x8B, 0x05, 0xC0, 0xD6, 0x87, 0x07];
pub const K_REC_TYPE: u32 = 0x10;
pub const K_TYPE_WEAPON: u32 = 0xE68A4A98;
pub const K_INVENTORY_GET: GameFn = GameFn {
    rva: 0x50AB0D0,
    head: [0x48, 0x83, 0xEC, 0x28, 0xE8, 0x17, 0x00, 0x00, 0x00, 0x48, 0x85, 0xC0, 0x74, 0x09, 0x48, 0x8B],
    what: "inventory lookup",
};
pub const K_ADD_WEAPON: GameFn = GameFn {
    rva: 0x2EE4C60,
    head: [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0xD8],
    what: "inventory add weapon",
};
pub const K_FIND_ITEM: GameFn = GameFn {
    rva: 0x1AEEB20,
    head: [0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0xD0, 0x00, 0x00, 0x00, 0x48, 0x89, 0xD6],
    what: "inventory find item",
};
pub const K_WEAPON_MGR: GameFn = GameFn {
    rva: 0x4F3A1D0,
    head: [0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x3A, 0x81, 0xE1],
    what: "weapon manager lookup",
};
pub const K_SET_WEAPONS_ENABLED: GameFn = GameFn {
    rva: 0x4AA44C0,
    head: [0x53, 0x48, 0x83, 0xEC, 0x30, 0x48, 0x8B, 0x01, 0x48, 0x8B, 0x49, 0x08, 0x48, 0x89, 0x44, 0x24],
    what: "weapons-enabled setter",
};
pub const K_EQUIP_COMP: GameFn = GameFn {
    rva: 0x50E1520,
    head: [0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x3A, 0x81, 0xE1],
    what: "equip lookup",
};
pub const K_EQUIP_REQUEST: GameFn = GameFn {
    rva: 0x532B80,
    head: [0x48, 0x83, 0xEC, 0x68, 0xC4, 0xC1, 0x7C, 0x10, 0x01, 0x48, 0x8D, 0x44, 0x24, 0x30, 0xC5, 0xFC],
    what: "equip request",
};
pub const K_EQUIP_WEAPON: GameFn = GameFn {
    rva: 0x4AA3160,
    head: [0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x48, 0x48, 0x85, 0xC9],
    what: "equip inventory weapon",
};
pub const K_WEAPON_INFO_FIND: GameFn = GameFn {
    rva: 0x81790,
    head: [0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x85, 0xC9, 0x0F],
    what: "weapon info lookup",
};
pub const K_OBJECT_FROM_REF: GameFn = GameFn {
    rva: 0xC51680,
    head: [0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x46, 0x5C, 0x7E, 0xFF, 0x48, 0x85, 0xC0, 0x74, 0x1E, 0x48],
    what: "object lookup",
};
pub const K_GIVE_LOCK_ENTER: GameFn = GameFn {
    rva: 0x4B40,
    head: [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x28, 0x8B, 0x69, 0x1C, 0x48],
    what: "give lock enter",
};
pub const K_GIVE_LOCK_LEAVE: GameFn = GameFn {
    rva: 0x4D9DAB0,
    head: [0x48, 0x8B, 0x01, 0xFF, 0x49, 0x10, 0x75, 0x2A, 0x49, 0xB8, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF],
    what: "give lock leave",
};
pub const K_GIVE_PARSE: GameFn = GameFn {
    rva: 0x192DA80,
    head: [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0x28],
    what: "give-weapon parse",
};
pub const K_GIVE_CALL: GameFn = GameFn {
    rva: 0x192D2A0,
    head: [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0xA8, 0x01, 0x00, 0x00, 0x48, 0x89, 0xCB, 0x48],
    what: "give-weapon give",
};

pub const ON_FUNCTIONS: [GameFn; 11] = [
    K_ITEM_DEF_FIND,
    K_INVENTORY_GET,
    K_ADD_WEAPON,
    K_FIND_ITEM,
    K_WEAPON_MGR,
    K_SET_WEAPONS_ENABLED,
    K_EQUIP_COMP,
    K_EQUIP_REQUEST,
    K_EQUIP_WEAPON,
    K_WEAPON_INFO_FIND,
    K_OBJECT_FROM_REF,
];

pub const INTERNAL_FUNCTIONS: [GameFn; 4] = [K_GIVE_LOCK_ENTER, K_GIVE_LOCK_LEAVE, K_GIVE_PARSE, K_GIVE_CALL];

pub const K_QUERY: u32 = 0x190;
pub const K_CONTAINER: u32 = 0x10;
pub const K_GROUP_COUNT: u32 = 0x60;
pub const K_GROUPS: u32 = 0x68;
pub const K_GROUP_SIZE: u32 = 400;
pub const K_ITEM_KEY: u32 = 0x20;
pub const K_ITEM_DEF: u32 = 0x38;
pub const K_DEF_HASH: u32 = 0x08;
pub const K_GIVE_SIZE: u32 = 0x88;
pub const K_GIVE_HASH: u32 = 0x64;
pub const K_GIVE_REASON: u32 = 0x70;
pub const K_GIVE_AMMO: u32 = 0x74;
pub const K_GIVE_SLOT: u32 = 0x78;
pub const K_SLOT_NONE: u32 = 0xA1212100;
pub const K_REASON_PICKUP: u32 = 0xBC93F7C8;
pub const K_CALLBACK_SIZE: u32 = 0x70;
pub const K_EQUIP_REQ_SIZE: usize = 0x30;
pub const K_EQUIP_TARGET: u32 = 0x10;
pub const K_MGR_ENABLED: u32 = 0x1454;
pub const K_MGR_EQUIP_MODE: u32 = 0x49;
pub const K_MGR_ENABLED_BIT: u8 = 0x20;
pub const K_GIVE_LOCK: u32 = 0xAAD44E0;
pub const K_OPT_WEAPON: u32 = 0x10;
pub const K_OPT_MODE: u32 = 0x18;
pub const K_OPT_AMMO: u32 = 0x1C;
pub const K_OUT_TAG: u32 = 0x78;
pub const K_REQ_COPY: u32 = 0x28;
pub const K_REQ_COPY_LEN: u32 = 0x5B;
pub const K_OUT_TAG_VALUE: u64 = 0xA1212100;
pub const K_HIDE_PED_WEAPONS: u64 = 0x21C3_9C13_0333_7791;
pub const K_REMOVE_WEAPON_BY_GUID: u64 = 0x6E7E_EB7A_AE3C_48EA;
pub const K_REMOVE_REASON: u32 = 0xE4DF46D5;
pub const RATE_LIMIT: i32 = 30;
pub const RATE_WINDOW_MS: u64 = 60_000;
pub const REDRAW_AIM_MS: u64 = 1500;
pub const SENDABLE_LOOK_MS: u64 = 2000;
pub const ITEM_WALK_CAP: usize = 256;
pub const AMMO_LOG_LINES: i32 = 10;

pub trait Host {
    fn game_base(&mut self) -> u64;
    fn head_matches(&mut self, rva: u32) -> bool;
    fn head_text(&mut self, rva: u32) -> String;
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn read_u8(&mut self, addr: u64) -> Option<u8>;
    fn read_u32(&mut self, addr: u64) -> Option<u32>;
    fn read_u64(&mut self, addr: u64) -> Option<u64>;
    fn plausible(&self, addr: u64) -> bool;
    fn native_exists(&mut self, hash: u64) -> bool;
    fn item_def_find(&mut self, registry: u64, hash: u32) -> Option<u64>;
    fn call1(&mut self, rva: u32, a: u64) -> u64;
    fn ask_find_item(&mut self, inv: u64, hash: u32) -> u64;
    fn add_weapon_item(&mut self, inv: u64, hash: u32, ammo: u32) -> bool;
    fn set_weapons_enabled(&mut self, ped: Ped, on: u64) -> bool;
    fn ask_equip(&mut self, target: u64, key: u64, req: &[u8; K_EQUIP_REQ_SIZE]) -> u8;
    fn ask_equip_weapon(&mut self, ped_object: u64, key4: &[u32; 4]) -> bool;
    fn ask_remove(&mut self, ped: Ped, guid: &[u32; 16]) -> bool;
    fn current_weapon(&mut self, ped: Ped) -> u64;
    fn ped_id(&mut self, ped: Ped) -> u32;
    fn resolve_entity(&mut self, ped: Ped) -> u64;
    fn guarded_set_weapon(&mut self, ped: Ped, weapon: u32);
    fn hide_ped_weapons(&mut self, ped: Ped) -> bool;
    fn endless_ammo(&mut self, ped: Ped) -> bool;
    fn give_internal_call(&mut self, ped: Ped, item: u32, ammo: i32) -> i32;
    fn log(&mut self, line: String);
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RateLog {
    pub start: u64,
    pub n: i32,
    pub dropped: i32,
}

impl RateLog {
    pub fn ok(&mut self, h: &mut dyn Host, now: u64, prefix: &str) -> bool {
        if now.wrapping_sub(self.start) >= RATE_WINDOW_MS {
            if self.dropped != 0 {
                h.log(format!("{} {} more lines not written in the last minute", prefix, self.dropped));
            }
            self.start = now;
            self.n = 0;
            self.dropped = 0;
        }
        if self.n >= RATE_LIMIT {
            self.dropped += 1;
            return false;
        }
        self.n += 1;
        true
    }
}

#[derive(Debug, Clone, Default)]
pub struct Remote {
    pub name: String,
    pub ped: Ped,
    pub arm_ped: Ped,
    pub arm: arm::State,
    pub veh_net: u16,
    pub aiming: bool,
    pub weapon: u64,
    pub aim_at_when: u64,
    pub dead: bool,
}

#[derive(Debug, Clone)]
pub struct WeaponSync {
    pub on_state: i32,
    pub base: u64,
    pub hide: bool,
    pub internal: i32,
    pub internal_given: i32,
    pub internal_failed: i32,
    pub given: i32,
    pub drawn: i32,
    pub away: i32,
    pub unknown: i32,
    pub gave_up: i32,
    pub redrawn: i32,
    pub retried: i32,
    pub lost_hand: i32,
    pub lost_item: i32,
    pub rate: RateLog,
    pub seen: BTreeMap<u32, (u32, u64)>,
    pub ammo_lines: i32,
}

impl Default for WeaponSync {
    fn default() -> Self {
        Self::new()
    }
}

pub fn internal_why(r: i32) -> &'static str {
    match r {
        -11 => "the request was refused",
        -12 => "the parsed request said no",
        -13 => "the give returned no request",
        -20 => "it faulted",
        -100 => "off",
        _ => "?",
    }
}

pub fn item_guid(h: &mut dyn Host, item: u64) -> Option<[u32; 4]> {
    let k0 = h.read_u64(item.wrapping_add(K_ITEM_KEY as u64))?;
    let k1 = h.read_u64(item.wrapping_add(K_ITEM_KEY as u64 + 8))?;
    Some([
        (k0 >> 32) as u32,
        k0 as u32,
        (k1 >> 32) as u32,
        k1 as u32,
    ])
}

pub fn each_item(
    h: &mut dyn Host,
    inv: u64,
    f: &mut dyn FnMut(&mut dyn Host, u64, u32) -> bool,
) -> bool {
    let Some(c) = h.read_u64(inv.wrapping_add(K_CONTAINER as u64)) else {
        return false;
    };
    if !h.plausible(c) {
        return false;
    }
    let Some(n) = h.read_u32(c.wrapping_add(K_GROUP_COUNT as u64)) else {
        return false;
    };
    let Some(groups) = h.read_u64(c.wrapping_add(K_GROUPS as u64)) else {
        return false;
    };
    if n < 1 || n > 4096 || !h.plausible(groups) {
        return false;
    }
    for gi in 0..n as u64 {
        let grp = groups.wrapping_add(gi * K_GROUP_SIZE as u64);
        let mut ctrl = [0u8; 16];
        if !h.read_bytes(grp, &mut ctrl) {
            return true;
        }
        for j in 0..16usize {
            if ctrl[j] >= 0x80 {
                continue;
            }
            let item_addr = grp.wrapping_add(16 + (j as u64) * 24 + 16);
            let Some(item) = h.read_u64(item_addr) else {
                continue;
            };
            if !h.plausible(item) {
                continue;
            }
            let Some(def) = h.read_u64(item.wrapping_add(K_ITEM_DEF as u64)) else {
                continue;
            };
            if !h.plausible(def) {
                continue;
            }
            let Some(hash) = h.read_u32(def.wrapping_add(K_DEF_HASH as u64)) else {
                continue;
            };
            if !f(h, item, hash) {
                return true;
            }
        }
    }
    true
}

impl WeaponSync {
    pub fn new() -> Self {
        WeaponSync {
            on_state: -1,
            base: 0,
            hide: false,
            internal: -1,
            internal_given: 0,
            internal_failed: 0,
            given: 0,
            drawn: 0,
            away: 0,
            unknown: 0,
            gave_up: 0,
            redrawn: 0,
            retried: 0,
            lost_hand: 0,
            lost_item: 0,
            rate: RateLog::default(),
            seen: BTreeMap::new(),
            ammo_lines: 0,
        }
    }

    pub fn on(&mut self, h: &mut dyn Host) -> bool {
        if self.on_state >= 0 {
            return self.on_state == 1;
        }
        self.on_state = 0;
        self.base = h.game_base();
        if self.base == 0 {
            h.log("weapon: off: no game image".to_string());
            return false;
        }
        for f in ON_FUNCTIONS {
            if !h.head_matches(f.rva) {
                let text = h.head_text(f.rva);
                h.log(format!(
                    "weapon: off: the {} at +0x{:X} is not what the dump has ({})",
                    f.what, f.rva, text
                ));
                return false;
            }
        }
        let mut head = [0u8; 7];
        if !h.read_bytes(self.base.wrapping_add(K_REGISTRY_READ as u64), &mut head)
            || head != K_REGISTRY_READ_HEAD
        {
            let text = h.head_text(K_REGISTRY_READ);
            h.log(format!(
                "weapon: off: the read of the item registry at +0x{:X} is not what the dump has ({})",
                K_REGISTRY_READ, text
            ));
            return false;
        }
        self.hide = h.native_exists(K_HIDE_PED_WEAPONS);
        self.on_state = 1;
        let hide_text = if self.hide {
            "found"
        } else {
            "not in this game: put away by SET_CURRENT_PED_WEAPON only"
        };
        h.log(format!(
            "weapon: on (11 functions match the dump; a copy is given its player's weapon ({} rounds), draws it and puts it away; _HIDE_PED_WEAPONS {})",
            arm::AMMO, hide_text
        ));
        true
    }

    pub fn internal_on(&mut self, h: &mut dyn Host) -> bool {
        if self.internal >= 0 {
            return self.internal == 1;
        }
        self.internal = 0;
        if self.base == 0 {
            return false;
        }
        for f in INTERNAL_FUNCTIONS {
            if !h.head_matches(f.rva) {
                let text = h.head_text(f.rva);
                h.log(format!(
                    "weapon: the second way of giving is off: the {} at +0x{:X} is not what the dump has ({})",
                    f.what, f.rva, text
                ));
                return false;
            }
        }
        self.internal = 1;
        h.log(
            "weapon: the second way of giving is on (its 4 functions match the dump): used when the inventory refuses a weapon or it does not show up"
                .to_string(),
        );
        true
    }

    pub fn give_internal(&mut self, h: &mut dyn Host, p: Ped, item: u32, ammo: i32) -> i32 {
        if !self.internal_on(h) {
            return -100;
        }
        h.give_internal_call(p, item, ammo)
    }

    pub fn give_internal_any(
        &mut self,
        h: &mut dyn Host,
        p: Ped,
        item: u32,
    ) -> (i32, usize) {
        let mut r = -100;
        let mut asked = 0usize;
        for i in 0..3 {
            r = self.give_internal(h, p, item, arm::GIVE_AMMO[i] as i32);
            asked = i;
            if r != -11 {
                break;
            }
        }
        if r > 0 {
            self.internal_given += 1;
        } else if r != -100 {
            self.internal_failed += 1;
        }
        (r, asked)
    }

    pub fn weapon_exists(&mut self, h: &mut dyn Host, hash: u32) -> bool {
        if self.on_state != 1 || hash == 0 {
            return false;
        }
        let Some(registry) = h.read_u64(self.base.wrapping_add(K_REGISTRY as u64)) else {
            return false;
        };
        if !h.plausible(registry) {
            return false;
        }
        let Some(rec) = h.item_def_find(registry, hash) else {
            return false;
        };
        if rec == 0 {
            return false;
        }
        matches!(h.read_u32(rec.wrapping_add(K_REC_TYPE as u64)), Some(t) if t == K_TYPE_WEAPON)
    }

    pub fn inventory_of(&mut self, h: &mut dyn Host, id: u32) -> u64 {
        if id == 0 {
            0
        } else {
            h.call1(K_INVENTORY_GET.rva, id as u64)
        }
    }

    pub fn manager_of(&mut self, h: &mut dyn Host, id: u32) -> u64 {
        if id == 0 {
            0
        } else {
            h.call1(K_WEAPON_MGR.rva, id as u64)
        }
    }

    pub fn find_item(&mut self, h: &mut dyn Host, inv: u64, hash: u32) -> u64 {
        let mut found = 0u64;
        let walked = each_item(h, inv, &mut |_h, item, hh| {
            if hh != hash {
                return true;
            }
            found = item;
            false
        });
        if walked {
            return found;
        }
        h.ask_find_item(inv, hash)
    }

    pub fn add_weapon_item(&mut self, h: &mut dyn Host, inv: u64, hash: u32, ammo: u32) -> bool {
        h.add_weapon_item(inv, hash, ammo)
    }

    pub fn weapons_enabled(&mut self, h: &mut dyn Host, id: u32) -> i32 {
        let wm = self.manager_of(h, id);
        if wm == 0 {
            return -1;
        }
        let Some(b) = h.read_u8(wm.wrapping_add(K_MGR_ENABLED as u64)) else {
            return -1;
        };
        if b & K_MGR_ENABLED_BIT != 0 {
            1
        } else {
            0
        }
    }

    pub fn enable_weapons(&mut self, h: &mut dyn Host, p: Ped) -> bool {
        h.set_weapons_enabled(p, 1)
    }

    pub fn draw_item(&mut self, h: &mut dyn Host, ped_object: u64, id: u32, item: u64) -> i32 {
        let equip = h.call1(K_EQUIP_COMP.rva, id as u64);
        let wm = self.manager_of(h, id);
        if equip != 0 && wm != 0 {
            let mut req = [0u8; K_EQUIP_REQ_SIZE];
            let mode = h.read_u8(wm.wrapping_add(K_MGR_EQUIP_MODE as u64)).unwrap_or(0);
            let first: u32 = if mode & 0x10 != 0 { 1 } else { 2 };
            let second: u32 = 3;
            req[0..4].copy_from_slice(&first.to_le_bytes());
            req[4..8].copy_from_slice(&second.to_le_bytes());
            req[0x0D] = 1;
            req[0x0E] = 1;
            if h.ask_equip(
                equip.wrapping_add(K_EQUIP_TARGET as u64),
                item.wrapping_add(K_ITEM_KEY as u64),
                &req,
            ) != 0
            {
                return 1;
            }
        }
        if ped_object == 0 {
            return 0;
        }
        let Some(key4) = item_guid(h, item) else {
            return 0;
        };
        if h.ask_equip_weapon(ped_object, &key4) {
            2
        } else {
            0
        }
    }

    pub fn remove_weapon_items(
        &mut self,
        h: &mut dyn Host,
        p: Ped,
        inv: u64,
        hash: u32,
    ) -> i32 {
        let mut items: Vec<u64> = Vec::new();
        let walked = each_item(h, inv, &mut |h, item, hh| {
            let weapon = if hash != 0 {
                hh == hash
            } else {
                hh != arm::UNARMED && hh != arm::HANDS && self.weapon_exists(h, hh)
            };
            if weapon {
                items.push(item);
            }
            items.len() < ITEM_WALK_CAP
        });
        if !walked && hash != 0 {
            let item = h.ask_find_item(inv, hash);
            if item != 0 {
                items.push(item);
            }
        }
        if items.is_empty() {
            return 0;
        }
        if !h.native_exists(K_REMOVE_WEAPON_BY_GUID) {
            return -1;
        }
        let mut asked = 0;
        for item in items {
            let Some(key4) = item_guid(h, item) else {
                continue;
            };
            let mut guid = [0u32; 16];
            guid[..4].copy_from_slice(&key4);
            if !h.ask_remove(p, &guid) {
                return -1;
            }
            asked += 1;
        }
        asked
    }

    pub fn weapon_info(&mut self, h: &mut dyn Host, hash: u32) -> u64 {
        h.call1(K_WEAPON_INFO_FIND.rva, hash as u64)
    }

    pub fn item_of_info(&mut self, h: &mut dyn Host, inv: u64, info: u32) -> u32 {
        let mut found = 0u32;
        each_item(h, inv, &mut |h, _item, hh| {
            if !self.weapon_exists(h, hh) {
                return true;
            }
            let wi = self.weapon_info(h, hh);
            if h.plausible(wi) {
                let direct = h.read_u32(wi.wrapping_add(0x20));
                if direct == Some(info) {
                    found = hh;
                } else {
                    let data = h.read_u64(wi.wrapping_add(0x10));
                    if let Some(data) = data {
                        if h.plausible(data) {
                            let indirect = h.read_u32(data.wrapping_add(0x20));
                            if indirect == Some(info) {
                                found = hh;
                            }
                        }
                    }
                }
            }
            found == 0
        });
        found
    }

    pub fn held_item(&mut self, h: &mut dyn Host, p: Ped) -> (u32, bool) {
        let raw = h.current_weapon(p);
        let held = arm::normalize(raw);
        if held == 0 || self.on_state != 1 || self.weapon_exists(h, held) {
            return (held, false);
        }
        let id = h.ped_id(p);
        let inv = self.inventory_of(h, id);
        let item = self.item_of_info(h, inv, held);
        if item == 0 {
            (held, false)
        } else {
            (item, true)
        }
    }

    pub fn sendable(&mut self, h: &mut dyn Host, me: Ped, raw: u64, now: u64) -> u64 {
        if !self.on(h) {
            return raw;
        }
        let held = arm::normalize(raw);
        if held == 0 {
            return 0;
        }
        if self.weapon_exists(h, held) {
            return held as u64;
        }
        let prev = self.seen.get(&held).copied();
        if let Some((item, at)) = prev {
            if item != 0 || now.wrapping_sub(at) < SENDABLE_LOOK_MS {
                return if item != 0 { item as u64 } else { held as u64 };
            }
        }
        let id = h.ped_id(me);
        let inv = self.inventory_of(h, id);
        let item = self.item_of_info(h, inv, held);
        if prev.is_none() || (item != 0 && prev.map(|p| p.0).unwrap_or(0) == 0) {
            if item != 0 {
                h.log(format!(
                    "weapon: we hold 0x{:08X}, not an item hash: sent as the item it belongs to, 0x{:08X}",
                    held, item
                ));
            } else {
                h.log(format!(
                    "weapon: we hold 0x{:08X}, not an item hash, and no weapon we carry has it as its info: sent as it is",
                    held
                ));
            }
        }
        self.seen.insert(held, (item, now));
        if item != 0 {
            item as u64
        } else {
            held as u64
        }
    }

    pub fn put_away(&mut self, h: &mut dyn Host, p: Ped) {
        h.guarded_set_weapon(p, arm::UNARMED);
        if !self.hide {
            return;
        }
        h.hide_ped_weapons(p);
    }

    pub fn guarded_endless_ammo(&mut self, h: &mut dyn Host, p: Ped) -> bool {
        h.endless_ammo(p)
    }

    pub fn apply(&mut self, h: &mut dyn Host, id: u16, rm: &mut Remote, now: u64) -> bool {
        if !self.on(h) {
            return false;
        }
        if rm.arm_ped != rm.ped {
            rm.arm_ped = rm.ped;
            rm.arm = arm::State::default();
            let ok = self.guarded_endless_ammo(h, rm.ped);
            if self.ammo_lines < AMMO_LOG_LINES {
                self.ammo_lines += 1;
                let tail = if self.ammo_lines == AMMO_LOG_LINES {
                    " (last such line)"
                } else {
                    ""
                };
                h.log(format!(
                    "weapon: player {} ({}): its copy's ammo {}{}",
                    id,
                    rm.name,
                    if ok { "made endless" } else { "NOT made endless (faulted)" },
                    tail
                ));
            }
        }
        if rm.veh_net != 0
            && !(rm.aiming
                && rm.weapon != 0
                && rm.aim_at_when != 0
                && now.wrapping_sub(rm.aim_at_when) < REDRAW_AIM_MS)
        {
            return true;
        }
        let want = arm::normalize(rm.weapon);
        if rm.arm.check_due(now) {
            let (held, mapped) = self.held_item(h, rm.ped);
            let shown = rm.arm.shown;
            if rm.arm.check(held, now) {
                let pid = h.ped_id(rm.ped);
                let inv = self.inventory_of(h, pid);
                let item = if inv != 0 {
                    self.find_item(h, inv, shown)
                } else {
                    0
                };
                let ped_object = h.resolve_entity(rm.ped);
                let how = if item != 0 {
                    self.draw_item(h, ped_object, pid, item)
                } else {
                    0
                };
                h.guarded_set_weapon(rm.ped, shown);
                self.redrawn += 1;
                if self.rate.ok(h, now, "weapon:") {
                    h.log(format!(
                        "weapon: player {} ({}) holds 0x{:08X}{} after the draw, not 0x{:08X}: drawn again ({})",
                        id,
                        rm.name,
                        held,
                        if mapped { " (mapped)" } else { "" },
                        shown,
                        if how == 1 {
                            "equip request"
                        } else if how == 2 {
                            "equip function"
                        } else {
                            "no item"
                        }
                    ));
                }
            } else if !rm.arm.check_due(now)
                && rm.arm.redraws > 0
                && held != shown
                && self.rate.ok(h, now, "weapon:")
            {
                h.log(format!(
                    "weapon: player {} ({}) still holds 0x{:08X}, not 0x{:08X}, after {} draws: left so (WRONG weapon in its copy's hand)",
                    id,
                    rm.name,
                    held,
                    shown,
                    rm.arm.redraws + 1
                ));
            } else if held == shown && self.rate.ok(h, now, "weapon:") {
                h.log(format!(
                    "weapon: player {} ({}) holds 0x{:08X}: ok",
                    id, rm.name, held
                ));
            }
        }
        if !rm.dead && rm.arm.verify_due(now) {
            let (held, mapped) = self.held_item(h, rm.ped);
            let shown = rm.arm.shown;
            if rm.arm.verify(held, now) {
                let pid = h.ped_id(rm.ped);
                let inv = self.inventory_of(h, pid);
                let item = if inv != 0 {
                    self.find_item(h, inv, shown)
                } else {
                    0
                };
                if item == 0 {
                    rm.arm.lost();
                    self.lost_item += 1;
                    if self.rate.ok(h, now, "weapon:") {
                        h.log(format!(
                            "weapon: player {} ({}): 0x{:08X} is gone from its copy's inventory (the copy holds 0x{:08X}): given again",
                            id, rm.name, shown, held
                        ));
                    }
                } else {
                    let ped_object = h.resolve_entity(rm.ped);
                    let how = self.draw_item(h, ped_object, pid, item);
                    h.guarded_set_weapon(rm.ped, shown);
                    self.lost_hand += 1;
                    if self.rate.ok(h, now, "weapon:") {
                        h.log(format!(
                            "weapon: player {} ({}): its copy held 0x{:08X}{}, not 0x{:08X}, though it was drawn: drawn again ({}; {} so far)",
                            id,
                            rm.name,
                            held,
                            if mapped { " (mapped)" } else { "" },
                            shown,
                            if how == 1 {
                                "equip request"
                            } else if how == 2 {
                                "equip function"
                            } else {
                                "SET_CURRENT_PED_WEAPON only"
                            },
                            self.lost_hand
                        ));
                    }
                }
            }
        }
        if rm.arm.backup_due() && self.internal_on(h) {
            let (r, asked) = self.give_internal_any(h, rm.ped, rm.arm.shown);
            rm.arm.backup_given(r > 0);
            if self.rate.ok(h, now, "weapon:") {
                h.log(format!(
                    "weapon: player {} ({}): 0x{:08X} never showed up: given the second way (game's give-weapon steps, rounds {}): {}{}{} ({} given, {} failed so far)",
                    id,
                    rm.name,
                    rm.arm.shown,
                    arm::GIVE_AMMO[asked] as i32,
                    if r > 0 { "took it, request " } else { internal_why(r) },
                    if r > 0 { "" } else { ", code " },
                    r,
                    self.internal_given,
                    self.internal_failed
                ));
            }
        }
        if rm.arm.retry(want, now) {
            self.retried += 1;
            if self.rate.ok(h, now, "weapon:") {
                h.log(format!(
                    "weapon: player {} ({}): 0x{:08X} given up on before: trying again (try {})",
                    id,
                    rm.name,
                    want,
                    rm.arm.retries + 1
                ));
            }
        }
        if !rm.arm.busy(want) {
            return true;
        }
        let pid = h.ped_id(rm.ped);
        let mut inv = 0u64;
        let mut f = arm::Facts::default();
        if want != 0 {
            f.exists = self.weapon_exists(h, want);
            inv = if f.exists { self.inventory_of(h, pid) } else { 0 };
            f.inventory = inv != 0;
            f.has_item = inv != 0 && self.find_item(h, inv, want) != 0;
        }
        let action = rm.arm.step(want, now, &f);
        match action {
            arm::Action::PutAway => {
                self.put_away(h, rm.ped);
                self.away += 1;
                if self.rate.ok(h, now, "weapon:") {
                    h.log(format!(
                        "weapon: player {} ({}) holds nothing: put away",
                        id, rm.name
                    ));
                }
            }
            arm::Action::Give => {
                const ASKED: [&str; 3] = [
                    "with its rounds",
                    "with no ammo (-1), refused with rounds",
                    "with 0 rounds, refused with rounds and with -1",
                ];
                let mut took: i32 = -1;
                for i in 0..3 {
                    if took < 0 && self.add_weapon_item(h, inv, want, arm::GIVE_AMMO[i]) {
                        took = i as i32;
                    }
                }
                self.given += 1;
                if took < 0 && self.internal_on(h) {
                    let (r, asked) = self.give_internal_any(h, rm.ped, want);
                    rm.arm.backup_given(r > 0);
                    if self.rate.ok(h, now, "weapon:") {
                        h.log(format!(
                            "weapon: player {} ({}): 0x{:08X} refused by the inventory: given the second way (rounds {}): {}{}{}",
                            id,
                            rm.name,
                            want,
                            arm::GIVE_AMMO[asked] as i32,
                            if r > 0 { "took it, request " } else { internal_why(r) },
                            if r > 0 { "" } else { ", code " },
                            r
                        ));
                    }
                }
                if self.rate.ok(h, now, "weapon:") {
                    h.log(format!(
                        "weapon: player {} ({}) holds 0x{:08X}: given to its copy ({}{})",
                        id,
                        rm.name,
                        want,
                        if took >= 0 {
                            "the inventory took it "
                        } else {
                            "the inventory refused it with rounds, with -1 and with 0: waiting 5 s anyway"
                        },
                        if took >= 0 { ASKED[took as usize] } else { "" }
                    ));
                }
            }
            arm::Action::Draw => {
                if self.weapons_enabled(h, pid) == 0 {
                    self.enable_weapons(h, rm.ped);
                }
                h.guarded_set_weapon(rm.ped, want);
                let item = self.find_item(h, inv, want);
                let ped_object = h.resolve_entity(rm.ped);
                let how = if item != 0 {
                    self.draw_item(h, ped_object, pid, item)
                } else {
                    0
                };
                self.drawn += 1;
                if self.rate.ok(h, now, "weapon:") {
                    h.log(format!(
                        "weapon: player {} ({}): 0x{:08X} drawn ({})",
                        id,
                        rm.name,
                        want,
                        if how == 1 {
                            "equip request"
                        } else if how == 2 {
                            "equip function"
                        } else {
                            "SET_CURRENT_PED_WEAPON only"
                        }
                    ));
                }
            }
            arm::Action::Unknown => {
                self.unknown += 1;
                if self.rate.ok(h, now, "weapon:") {
                    h.log(format!(
                        "weapon: player {} ({}) holds 0x{:08X}, which this game does not define as a weapon: left alone until it changes",
                        id, rm.name, want
                    ));
                }
            }
            arm::Action::GaveUp => {
                self.gave_up += 1;
                if self.rate.ok(h, now, "weapon:") {
                    let secs = if rm.arm.retries < arm::QUICK_RETRIES {
                        arm::RETRY_EVERY
                    } else {
                        arm::SLOW_RETRY
                    } / 1000;
                    h.log(format!(
                        "weapon: player {} ({}): 0x{:08X} never showed up in its copy's inventory in 5 s: its copy holds NOTHING; tried again in {} s",
                        id, rm.name, want, secs
                    ));
                }
            }
            _ => {}
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet, VecDeque};

    const BASE: u64 = 0x1_4000_0000;
    const REG: u64 = 0x4_0000_0000;
    const PED: u64 = 0x1111_2222_3333_4444;
    const OTHER_PED: u64 = 0x5555_6666_7777_8888;
    const PID: u32 = 7;
    const INV: u64 = 0x2_0000_0100;
    const CONTAINER: u64 = 0x5_1000_0000;
    const GROUPS: u64 = 0x5_0000_0000;
    const WM: u64 = 0x7_0000_0000;
    const EQUIP: u64 = 0x7_0000_1000;
    const OBJ: u64 = 0x6_0000_0000;
    const REC_P: u64 = 0x4_1000_0100;
    const REC_R: u64 = 0x4_1000_0200;
    const REC_BAD: u64 = 0x4_1000_0300;
    const ITEM: u64 = 0x3_0000_0100;
    const ITEM2: u64 = 0x3_0001_0100;
    const ITEM3: u64 = 0x3_0002_0100;
    const ITEM4: u64 = 0x3_0003_0100;
    const ITEM5: u64 = 0x3_0004_0100;
    const PISTOL: u32 = 0x362C_337E;
    const RIFLE: u32 = 0x5DD5_E66D;
    const NONWEAPON: u32 = 0xBAD0_0001;
    const INFO: u32 = 0xCAFE_0001;
    const SHOTGUN: u32 = 0x7A11_0001;

    struct Mock {
        base: u64,
        bad_heads: BTreeSet<u32>,
        head_texts: BTreeMap<u32, String>,
        mem: BTreeMap<u64, u8>,
        natives: BTreeSet<u64>,
        plausible_lo: u64,
        plausible_hi: u64,
        defs: BTreeMap<(u64, u32), u64>,
        def_faults: BTreeSet<(u64, u32)>,
        def_calls: Vec<(u64, u32)>,
        call1_map: BTreeMap<(u32, u64), u64>,
        call1_log: Vec<(u32, u64)>,
        ask_find_map: BTreeMap<(u64, u32), u64>,
        ask_find_log: Vec<(u64, u32)>,
        add_results: VecDeque<bool>,
        add_calls: Vec<(u64, u32, u32)>,
        set_enabled_calls: Vec<(u64, u64)>,
        set_enabled_result: bool,
        ask_equip_result: u8,
        ask_equip_calls: Vec<(u64, u64, [u8; K_EQUIP_REQ_SIZE])>,
        ask_equip_weapon_result: bool,
        ask_equip_weapon_calls: Vec<(u64, [u32; 4])>,
        ask_remove_results: VecDeque<bool>,
        ask_remove_calls: Vec<(u64, [u32; 16])>,
        current_weapon_map: BTreeMap<u64, u64>,
        ped_ids: BTreeMap<u64, u32>,
        resolve_map: BTreeMap<u64, u64>,
        guarded_set_calls: Vec<(u64, u32)>,
        hide_calls: Vec<u64>,
        hide_result: bool,
        endless_calls: Vec<u64>,
        endless_result: bool,
        give_calls: Vec<(u64, u32, i32)>,
        give_results: VecDeque<i32>,
        head_calls: Vec<u32>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                base: BASE,
                bad_heads: BTreeSet::new(),
                head_texts: BTreeMap::new(),
                mem: BTreeMap::new(),
                natives: BTreeSet::new(),
                plausible_lo: 0x10000,
                plausible_hi: 0x0000_7FFF_FFFF_FFFF,
                defs: BTreeMap::new(),
                def_faults: BTreeSet::new(),
                def_calls: Vec::new(),
                call1_map: BTreeMap::new(),
                call1_log: Vec::new(),
                ask_find_map: BTreeMap::new(),
                ask_find_log: Vec::new(),
                add_results: VecDeque::new(),
                add_calls: Vec::new(),
                set_enabled_calls: Vec::new(),
                set_enabled_result: true,
                ask_equip_result: 0,
                ask_equip_calls: Vec::new(),
                ask_equip_weapon_result: false,
                ask_equip_weapon_calls: Vec::new(),
                ask_remove_results: VecDeque::new(),
                ask_remove_calls: Vec::new(),
                current_weapon_map: BTreeMap::new(),
                ped_ids: BTreeMap::new(),
                resolve_map: BTreeMap::new(),
                guarded_set_calls: Vec::new(),
                hide_calls: Vec::new(),
                hide_result: false,
                endless_calls: Vec::new(),
                endless_result: true,
                give_calls: Vec::new(),
                give_results: VecDeque::new(),
                head_calls: Vec::new(),
                logs: Vec::new(),
            }
        }

        fn put_u8(&mut self, addr: u64, v: u8) {
            self.mem.insert(addr, v);
        }

        fn put_bytes(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn put_u32(&mut self, addr: u64, v: u32) {
            self.put_bytes(addr, &v.to_le_bytes());
        }

        fn put_u64(&mut self, addr: u64, v: u64) {
            self.put_bytes(addr, &v.to_le_bytes());
        }

        fn add_def(&mut self, hash: u32, rec: u64, typ: u32) {
            self.defs.insert((REG, hash), rec);
            self.put_u32(rec + K_REC_TYPE as u64, typ);
        }

        fn make_inv(&mut self, inv: u64, container: u64, groups: u64, n: u32) {
            self.put_u64(inv + K_CONTAINER as u64, container);
            self.put_u32(container + K_GROUP_COUNT as u64, n);
            self.put_u64(container + K_GROUPS as u64, groups);
            for gi in 0..n.min(4096) {
                let grp = groups + gi as u64 * K_GROUP_SIZE as u64;
                for k in 0..16u64 {
                    self.mem.entry(grp + k).or_insert(0);
                }
            }
        }

        fn put_item_in(&mut self, gi: u32, slot: usize, item: u64, hash: u32) {
            let grp = GROUPS + gi as u64 * K_GROUP_SIZE as u64;
            let def = item + 0x1000;
            self.put_u64(grp + 32 + 24 * slot as u64, item);
            self.put_u64(item + K_ITEM_DEF as u64, def);
            self.put_u32(def + K_DEF_HASH as u64, hash);
        }

        fn put_key(&mut self, item: u64, k0: u64, k1: u64) {
            self.put_u64(item + K_ITEM_KEY as u64, k0);
            self.put_u64(item + K_ITEM_KEY as u64 + 8, k1);
        }
    }

    fn ready_mock() -> Mock {
        let mut h = Mock::new();
        h.put_bytes(BASE + K_REGISTRY_READ as u64, &K_REGISTRY_READ_HEAD);
        h.put_u64(BASE + K_REGISTRY as u64, REG);
        h.add_def(PISTOL, REC_P, K_TYPE_WEAPON);
        h.add_def(RIFLE, REC_R, K_TYPE_WEAPON);
        h.add_def(NONWEAPON, REC_BAD, 0x1234);
        h.ped_ids.insert(PED, PID);
        h.resolve_map.insert(PED, OBJ);
        h.call1_map.insert((K_INVENTORY_GET.rva, PID as u64), INV);
        h.call1_map.insert((K_WEAPON_MGR.rva, PID as u64), WM);
        h.call1_map.insert((K_EQUIP_COMP.rva, PID as u64), EQUIP);
        h.make_inv(INV, CONTAINER, GROUPS, 1);
        h
    }

    fn turn_on(c: &mut WeaponSync, h: &mut Mock) {
        assert!(c.on(h));
        h.logs.clear();
    }

    impl Host for Mock {
        fn game_base(&mut self) -> u64 {
            self.base
        }

        fn head_matches(&mut self, rva: u32) -> bool {
            self.head_calls.push(rva);
            !self.bad_heads.contains(&rva)
        }

        fn head_text(&mut self, rva: u32) -> String {
            self.head_texts.get(&rva).cloned().unwrap_or_default()
        }

        fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
            let mut tmp = Vec::with_capacity(out.len());
            for i in 0..out.len() {
                let Some(v) = self.mem.get(&addr.wrapping_add(i as u64)) else {
                    return false;
                };
                tmp.push(*v);
            }
            out.copy_from_slice(&tmp);
            true
        }

        fn read_u8(&mut self, addr: u64) -> Option<u8> {
            self.mem.get(&addr).copied()
        }

        fn read_u32(&mut self, addr: u64) -> Option<u32> {
            let mut b = [0u8; 4];
            if self.read_bytes(addr, &mut b) {
                Some(u32::from_le_bytes(b))
            } else {
                None
            }
        }

        fn read_u64(&mut self, addr: u64) -> Option<u64> {
            let mut b = [0u8; 8];
            if self.read_bytes(addr, &mut b) {
                Some(u64::from_le_bytes(b))
            } else {
                None
            }
        }

        fn plausible(&self, addr: u64) -> bool {
            addr >= self.plausible_lo && addr <= self.plausible_hi
        }

        fn native_exists(&mut self, hash: u64) -> bool {
            self.natives.contains(&hash)
        }

        fn item_def_find(&mut self, registry: u64, hash: u32) -> Option<u64> {
            self.def_calls.push((registry, hash));
            if self.def_faults.contains(&(registry, hash)) {
                None
            } else {
                Some(self.defs.get(&(registry, hash)).copied().unwrap_or(0))
            }
        }

        fn call1(&mut self, rva: u32, a: u64) -> u64 {
            self.call1_log.push((rva, a));
            self.call1_map.get(&(rva, a)).copied().unwrap_or(0)
        }

        fn ask_find_item(&mut self, inv: u64, hash: u32) -> u64 {
            self.ask_find_log.push((inv, hash));
            self.ask_find_map.get(&(inv, hash)).copied().unwrap_or(0)
        }

        fn add_weapon_item(&mut self, inv: u64, hash: u32, ammo: u32) -> bool {
            self.add_calls.push((inv, hash, ammo));
            self.add_results.pop_front().unwrap_or(false)
        }

        fn set_weapons_enabled(&mut self, ped: Ped, on: u64) -> bool {
            self.set_enabled_calls.push((ped, on));
            self.set_enabled_result
        }

        fn ask_equip(&mut self, target: u64, key: u64, req: &[u8; K_EQUIP_REQ_SIZE]) -> u8 {
            self.ask_equip_calls.push((target, key, *req));
            self.ask_equip_result
        }

        fn ask_equip_weapon(&mut self, ped_object: u64, key4: &[u32; 4]) -> bool {
            self.ask_equip_weapon_calls.push((ped_object, *key4));
            self.ask_equip_weapon_result
        }

        fn ask_remove(&mut self, ped: Ped, guid: &[u32; 16]) -> bool {
            self.ask_remove_calls.push((ped, *guid));
            self.ask_remove_results.pop_front().unwrap_or(true)
        }

        fn current_weapon(&mut self, ped: Ped) -> u64 {
            self.current_weapon_map.get(&ped).copied().unwrap_or(0)
        }

        fn ped_id(&mut self, ped: Ped) -> u32 {
            self.ped_ids.get(&ped).copied().unwrap_or(0)
        }

        fn resolve_entity(&mut self, ped: Ped) -> u64 {
            self.resolve_map.get(&ped).copied().unwrap_or(0)
        }

        fn guarded_set_weapon(&mut self, ped: Ped, weapon: u32) {
            self.guarded_set_calls.push((ped, weapon));
        }

        fn hide_ped_weapons(&mut self, ped: Ped) -> bool {
            self.hide_calls.push(ped);
            self.hide_result
        }

        fn endless_ammo(&mut self, ped: Ped) -> bool {
            self.endless_calls.push(ped);
            self.endless_result
        }

        fn give_internal_call(&mut self, ped: Ped, item: u32, ammo: i32) -> i32 {
            self.give_calls.push((ped, item, ammo));
            self.give_results.pop_front().unwrap_or(-20)
        }

        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    #[test]
    fn dump_signatures_and_tables_match_header() {
        assert_eq!(ON_FUNCTIONS.len(), 11);
        assert_eq!(INTERNAL_FUNCTIONS.len(), 4);
        assert_eq!(ON_FUNCTIONS[0], K_ITEM_DEF_FIND);
        assert_eq!(ON_FUNCTIONS[0].rva, 0xB1ED80);
        assert_eq!(ON_FUNCTIONS[0].what, "item definition lookup");
        assert_eq!(ON_FUNCTIONS[6], K_EQUIP_COMP);
        assert_eq!(ON_FUNCTIONS[10], K_OBJECT_FROM_REF);
        assert_eq!(K_OBJECT_FROM_REF.rva, 0xC51680);
        assert_eq!(K_OBJECT_FROM_REF.what, "object lookup");
        assert_eq!(K_ITEM_DEF_FIND.head[0], 0x56);
        assert_eq!(K_ITEM_DEF_FIND.head[15], 0xFF);
        assert_eq!(K_REGISTRY_READ, 0x3339ED9);
        assert_eq!(K_REGISTRY, 0xABB75A0);
        assert_eq!(K_REGISTRY_READ_HEAD, [0x48, 0x8B, 0x05, 0xC0, 0xD6, 0x87, 0x07]);
        assert_eq!(K_REC_TYPE, 0x10);
        assert_eq!(K_TYPE_WEAPON, 0xE68A4A98);
        assert_eq!(K_GIVE_LOCK, 0xAAD44E0);
        assert_eq!(K_OUT_TAG_VALUE, 0xA1212100);
        assert_eq!(K_HIDE_PED_WEAPONS, 0x21C3_9C13_0333_7791);
        assert_eq!(K_REMOVE_WEAPON_BY_GUID, 0x6E7E_EB7A_AE3C_48EA);
        assert_eq!(K_REMOVE_REASON, 0xE4DF46D5);
        assert_eq!(K_GROUP_SIZE, 400);
        assert_eq!(K_EQUIP_REQ_SIZE, 0x30);
        assert_eq!(K_GIVE_SIZE, 0x88);
        assert_eq!(K_CALLBACK_SIZE, 0x70);
        assert_eq!(K_MGR_ENABLED, 0x1454);
        assert_eq!(K_MGR_EQUIP_MODE, 0x49);
        assert_eq!(K_MGR_ENABLED_BIT, 0x20);
        assert_eq!(INTERNAL_FUNCTIONS[0], K_GIVE_LOCK_ENTER);
        assert_eq!(INTERNAL_FUNCTIONS[3], K_GIVE_CALL);
        assert_eq!(INTERNAL_FUNCTIONS[3].rva, 0x192D2A0);
    }

    #[test]
    fn on_gates_game_image_and_each_signature() {
        let mut h = Mock::new();
        h.base = 0;
        let mut c = WeaponSync::new();
        assert!(!c.on(&mut h));
        assert_eq!(h.logs, vec!["weapon: off: no game image".to_string()]);
        assert_eq!(c.on_state, 0);
        assert_eq!(c.base, 0);
        assert!(!c.on(&mut h));
        assert_eq!(h.logs.len(), 1);

        for (idx, f) in ON_FUNCTIONS.iter().enumerate() {
            let mut h = Mock::new();
            h.bad_heads.insert(f.rva);
            h.head_texts.insert(f.rva, "aa bb".to_string());
            let mut c = WeaponSync::new();
            assert!(!c.on(&mut h));
            assert_eq!(
                h.logs,
                vec![format!(
                    "weapon: off: the {} at +0x{:X} is not what the dump has (aa bb)",
                    f.what, f.rva
                )]
            );
            assert_eq!(h.head_calls.len(), idx + 1);
            assert_eq!(*h.head_calls.last().unwrap(), f.rva);
            assert_eq!(c.on_state, 0);
            assert_eq!(c.base, BASE);
        }

        let mut h = ready_mock();
        h.mem.insert(BASE + K_REGISTRY_READ as u64, 0);
        h.head_texts.insert(K_REGISTRY_READ, "bad read".to_string());
        let mut c = WeaponSync::new();
        assert!(!c.on(&mut h));
        assert_eq!(
            h.logs,
            vec![format!(
                "weapon: off: the read of the item registry at +0x{:X} is not what the dump has (bad read)",
                K_REGISTRY_READ
            )]
        );

        let mut h = ready_mock();
        h.mem.remove(&(BASE + K_REGISTRY_READ as u64 + 3));
        h.head_texts.insert(K_REGISTRY_READ, "short".to_string());
        let mut c = WeaponSync::new();
        assert!(!c.on(&mut h));
        assert_eq!(
            h.logs,
            vec![format!(
                "weapon: off: the read of the item registry at +0x{:X} is not what the dump has (short)",
                K_REGISTRY_READ
            )]
        );

        let mut h = ready_mock();
        let mut c = WeaponSync::new();
        assert!(c.on(&mut h));
        assert_eq!(
            h.logs,
            vec![
                "weapon: on (11 functions match the dump; a copy is given its player's weapon (120 rounds), draws it and puts it away; _HIDE_PED_WEAPONS not in this game: put away by SET_CURRENT_PED_WEAPON only)"
                    .to_string()
            ]
        );
        assert_eq!(c.on_state, 1);
        assert!(!c.hide);
        assert_eq!(c.base, BASE);
        let calls = h.head_calls.len();
        assert_eq!(calls, 11);
        assert!(c.on(&mut h));
        assert_eq!(h.head_calls.len(), calls);
        assert_eq!(h.logs.len(), 1);

        let mut h = ready_mock();
        h.natives.insert(K_HIDE_PED_WEAPONS);
        let mut c = WeaponSync::new();
        assert!(c.on(&mut h));
        assert!(c.hide);
        assert_eq!(
            h.logs,
            vec![
                "weapon: on (11 functions match the dump; a copy is given its player's weapon (120 rounds), draws it and puts it away; _HIDE_PED_WEAPONS found)"
                    .to_string()
            ]
        );
    }

    #[test]
    fn internal_on_checks_four_functions_and_caches() {
        let mut h = Mock::new();
        let mut c = WeaponSync::new();
        assert!(!c.internal_on(&mut h));
        assert_eq!(c.internal, 0);
        assert!(h.logs.is_empty());
        assert!(h.head_calls.is_empty());

        for (idx, f) in INTERNAL_FUNCTIONS.iter().enumerate() {
            let mut h = Mock::new();
            h.bad_heads.insert(f.rva);
            h.head_texts.insert(f.rva, "zz".to_string());
            let mut c = WeaponSync::new();
            c.base = BASE;
            assert!(!c.internal_on(&mut h));
            assert_eq!(
                h.logs,
                vec![format!(
                    "weapon: the second way of giving is off: the {} at +0x{:X} is not what the dump has (zz)",
                    f.what, f.rva
                )]
            );
            assert_eq!(h.head_calls.len(), idx + 1);
        }

        let mut h = Mock::new();
        let mut c = WeaponSync::new();
        c.base = BASE;
        assert!(c.internal_on(&mut h));
        assert_eq!(c.internal, 1);
        assert_eq!(
            h.logs,
            vec![
                "weapon: the second way of giving is on (its 4 functions match the dump): used when the inventory refuses a weapon or it does not show up"
                    .to_string()
            ]
        );
        assert_eq!(h.head_calls.len(), 4);
        assert!(c.internal_on(&mut h));
        assert_eq!(h.head_calls.len(), 4);
        assert_eq!(h.logs.len(), 1);
    }

    #[test]
    fn weapon_exists_reads_registry_and_checks_type() {
        let mut h = ready_mock();
        let mut c = WeaponSync::new();
        assert!(!c.weapon_exists(&mut h, PISTOL));
        assert!(h.def_calls.is_empty());

        c.on_state = 1;
        c.base = BASE;
        assert!(!c.weapon_exists(&mut h, 0));
        assert!(c.weapon_exists(&mut h, PISTOL));
        assert_eq!(h.def_calls, vec![(REG, PISTOL)]);
        assert!(c.weapon_exists(&mut h, RIFLE));

        let mut h = ready_mock();
        h.mem.remove(&(BASE + K_REGISTRY as u64));
        let mut c = WeaponSync::new();
        c.on_state = 1;
        c.base = BASE;
        assert!(!c.weapon_exists(&mut h, PISTOL));

        let mut h = ready_mock();
        h.put_u64(BASE + K_REGISTRY as u64, 0x100);
        let mut c = WeaponSync::new();
        c.on_state = 1;
        c.base = BASE;
        assert!(!c.weapon_exists(&mut h, PISTOL));

        let mut h = ready_mock();
        h.def_faults.insert((REG, PISTOL));
        let mut c = WeaponSync::new();
        c.on_state = 1;
        c.base = BASE;
        assert!(!c.weapon_exists(&mut h, PISTOL));

        assert!(!c.weapon_exists(&mut h, SHOTGUN));
        assert!(!c.weapon_exists(&mut h, NONWEAPON));
    }

    #[test]
    fn inventory_and_manager_lookup_only_for_nonzero_id() {
        let mut h = ready_mock();
        let mut c = WeaponSync::new();
        assert_eq!(c.inventory_of(&mut h, 0), 0);
        assert!(h.call1_log.is_empty());
        assert_eq!(c.inventory_of(&mut h, PID), INV);
        assert_eq!(c.manager_of(&mut h, 0), 0);
        assert_eq!(h.call1_log.len(), 1);
        assert_eq!(c.manager_of(&mut h, PID), WM);
        assert_eq!(
            h.call1_log,
            vec![
                (K_INVENTORY_GET.rva, PID as u64),
                (K_WEAPON_MGR.rva, PID as u64)
            ]
        );
    }

    #[test]
    fn each_item_walks_groups_skips_slots_and_stops() {
        let mut h = Mock::new();
        h.make_inv(INV, CONTAINER, GROUPS, 2);
        h.put_item_in(0, 0, ITEM, PISTOL);
        let g0 = GROUPS;
        h.put_u8(g0 + 1, 0x80);
        h.put_item_in(0, 1, ITEM2, RIFLE);
        h.put_u64(g0 + 32 + 24 * 2, 0x100);
        h.put_u64(g0 + 32 + 24 * 3, ITEM3);
        h.put_u64(g0 + 32 + 24 * 4, ITEM3);
        h.put_u64(ITEM3 + K_ITEM_DEF as u64, ITEM3 + 0x1000);
        h.put_item_in(0, 5, ITEM4, RIFLE);
        h.put_item_in(1, 0, ITEM5, PISTOL);

        let mut seen = Vec::new();
        let walked = each_item(&mut h, INV, &mut |_h, item, hash| {
            seen.push((item, hash));
            true
        });
        assert!(walked);
        assert_eq!(seen, vec![(ITEM, PISTOL), (ITEM4, RIFLE), (ITEM5, PISTOL)]);

        let mut seen2 = Vec::new();
        let walked2 = each_item(&mut h, INV, &mut |_h, item, hash| {
            seen2.push((item, hash));
            seen2.len() < 2
        });
        assert!(walked2);
        assert_eq!(seen2, vec![(ITEM, PISTOL), (ITEM4, RIFLE)]);

        let mut h = Mock::new();
        let walked = each_item(&mut h, INV, &mut |_h, _item, _hash| true);
        assert!(!walked);

        let mut h = Mock::new();
        h.put_u64(INV + K_CONTAINER as u64, 0x100);
        assert!(!each_item(&mut h, INV, &mut |_h, _item, _hash| true));

        let mut h = Mock::new();
        h.make_inv(INV, CONTAINER, GROUPS, 0);
        assert!(!each_item(&mut h, INV, &mut |_h, _item, _hash| true));

        let mut h = Mock::new();
        h.make_inv(INV, CONTAINER, GROUPS, 4097);
        assert!(!each_item(&mut h, INV, &mut |_h, _item, _hash| true));

        let mut h = Mock::new();
        h.make_inv(INV, CONTAINER, GROUPS, 1);
        h.put_u64(CONTAINER + K_GROUPS as u64, 0x100);
        assert!(!each_item(&mut h, INV, &mut |_h, _item, _hash| true));

        let mut h = Mock::new();
        h.make_inv(INV, CONTAINER, GROUPS, 2);
        h.put_item_in(0, 0, ITEM, PISTOL);
        for k in 0..16u64 {
            h.mem.remove(&(GROUPS + K_GROUP_SIZE as u64 + k));
        }
        let mut seen = Vec::new();
        let walked = each_item(&mut h, INV, &mut |_h, item, hash| {
            seen.push((item, hash));
            true
        });
        assert!(walked);
        assert_eq!(seen, vec![(ITEM, PISTOL)]);
    }

    #[test]
    fn find_item_prefers_map_then_asks_game() {
        let mut h = Mock::new();
        h.make_inv(INV, CONTAINER, GROUPS, 1);
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.put_item_in(0, 1, ITEM2, RIFLE);
        let mut c = WeaponSync::new();
        assert_eq!(c.find_item(&mut h, INV, PISTOL), ITEM);
        assert_eq!(c.find_item(&mut h, INV, RIFLE), ITEM2);
        assert_eq!(c.find_item(&mut h, INV, SHOTGUN), 0);
        assert!(h.ask_find_log.is_empty());

        let mut h = Mock::new();
        h.ask_find_map.insert((INV, PISTOL), ITEM2);
        let mut c = WeaponSync::new();
        assert_eq!(c.find_item(&mut h, INV, PISTOL), ITEM2);
        assert_eq!(h.ask_find_log, vec![(INV, PISTOL)]);

        let mut h = Mock::new();
        h.make_inv(INV, CONTAINER, GROUPS, 0);
        h.ask_find_map.insert((INV, RIFLE), ITEM);
        let mut c = WeaponSync::new();
        assert_eq!(c.find_item(&mut h, INV, RIFLE), ITEM);
        assert_eq!(h.ask_find_log, vec![(INV, RIFLE)]);
    }

    #[test]
    fn weapons_enabled_reads_manager_byte() {
        let mut h = ready_mock();
        let mut c = WeaponSync::new();
        assert_eq!(c.weapons_enabled(&mut h, 0), -1);
        assert!(h.call1_log.is_empty());

        let mut h = ready_mock();
        h.call1_map.remove(&(K_WEAPON_MGR.rva, PID as u64));
        let mut c = WeaponSync::new();
        assert_eq!(c.weapons_enabled(&mut h, PID), -1);

        let mut h = ready_mock();
        let mut c = WeaponSync::new();
        assert_eq!(c.weapons_enabled(&mut h, PID), -1);
        h.put_u8(WM + K_MGR_ENABLED as u64, 0);
        assert_eq!(c.weapons_enabled(&mut h, PID), 0);
        h.put_u8(WM + K_MGR_ENABLED as u64, K_MGR_ENABLED_BIT);
        assert_eq!(c.weapons_enabled(&mut h, PID), 1);
        h.put_u8(WM + K_MGR_ENABLED as u64, 0xE0);
        assert_eq!(c.weapons_enabled(&mut h, PID), 1);
    }

    #[test]
    fn item_guid_swaps_word_halves() {
        let mut h = Mock::new();
        h.put_key(ITEM, 0x1122_3344_5566_7788, 0x99AA_BBCC_DDEE_FF00);
        assert_eq!(
            item_guid(&mut h, ITEM),
            Some([0x1122_3344, 0x5566_7788, 0x99AA_BBCC, 0xDDEE_FF00])
        );
        let mut h = Mock::new();
        h.put_u64(ITEM + K_ITEM_KEY as u64, 1);
        assert_eq!(item_guid(&mut h, ITEM), None);
        let mut h = Mock::new();
        h.put_u64(ITEM + K_ITEM_KEY as u64 + 8, 1);
        assert_eq!(item_guid(&mut h, ITEM), None);
    }

    #[test]
    fn draw_item_equip_request_only_when_equip_and_manager() {
        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.put_key(ITEM, 0x0000_0002_0000_0001, 0x0000_0004_0000_0003);
        h.ask_equip_result = 1;
        let mut c = WeaponSync::new();
        assert_eq!(c.draw_item(&mut h, OBJ, PID, ITEM), 1);
        let mut req = [0u8; K_EQUIP_REQ_SIZE];
        req[0] = 2;
        req[4] = 3;
        req[0x0D] = 1;
        req[0x0E] = 1;
        assert_eq!(
            h.ask_equip_calls,
            vec![(EQUIP + K_EQUIP_TARGET as u64, ITEM + K_ITEM_KEY as u64, req)]
        );
        assert!(h.ask_equip_weapon_calls.is_empty());

        let mut h = ready_mock();
        h.put_u8(WM + K_MGR_EQUIP_MODE as u64, 0x10);
        h.put_key(ITEM, 1, 2);
        h.ask_equip_result = 1;
        let mut c = WeaponSync::new();
        assert_eq!(c.draw_item(&mut h, OBJ, PID, ITEM), 1);
        let mut req = [0u8; K_EQUIP_REQ_SIZE];
        req[0] = 1;
        req[4] = 3;
        req[0x0D] = 1;
        req[0x0E] = 1;
        assert_eq!(h.ask_equip_calls[0].2, req);

        let mut h = ready_mock();
        h.put_key(ITEM, 1, 2);
        h.ask_equip_result = 1;
        let mut c = WeaponSync::new();
        assert_eq!(c.draw_item(&mut h, OBJ, PID, ITEM), 1);
        assert_eq!(h.ask_equip_calls[0].2[0], 2);

        let mut h = ready_mock();
        h.call1_map.remove(&(K_EQUIP_COMP.rva, PID as u64));
        h.put_key(ITEM, 0x0000_0002_0000_0001, 0x0000_0004_0000_0003);
        h.ask_equip_weapon_result = true;
        let mut c = WeaponSync::new();
        assert_eq!(c.draw_item(&mut h, OBJ, PID, ITEM), 2);
        assert!(h.ask_equip_calls.is_empty());
        assert_eq!(
            h.ask_equip_weapon_calls,
            vec![(OBJ, [2, 1, 4, 3])]
        );

        let mut h = ready_mock();
        h.call1_map.remove(&(K_WEAPON_MGR.rva, PID as u64));
        h.put_key(ITEM, 1, 2);
        h.ask_equip_weapon_result = true;
        let mut c = WeaponSync::new();
        assert_eq!(c.draw_item(&mut h, OBJ, PID, ITEM), 2);
        assert!(h.ask_equip_calls.is_empty());

        let mut h = ready_mock();
        h.put_key(ITEM, 1, 2);
        h.ask_equip_result = 0;
        h.ask_equip_weapon_result = true;
        let mut c = WeaponSync::new();
        assert_eq!(c.draw_item(&mut h, OBJ, PID, ITEM), 2);
        assert_eq!(h.ask_equip_calls.len(), 1);
        assert_eq!(h.ask_equip_weapon_calls.len(), 1);

        let mut h = ready_mock();
        h.put_key(ITEM, 1, 2);
        h.ask_equip_result = 0;
        h.ask_equip_weapon_result = false;
        let mut c = WeaponSync::new();
        assert_eq!(c.draw_item(&mut h, OBJ, PID, ITEM), 0);

        let mut h = ready_mock();
        h.put_key(ITEM, 1, 2);
        h.ask_equip_result = 0;
        h.ask_equip_weapon_result = true;
        let mut c = WeaponSync::new();
        assert_eq!(c.draw_item(&mut h, 0, PID, ITEM), 0);
        assert!(h.ask_equip_weapon_calls.is_empty());

        let mut h = ready_mock();
        h.ask_equip_result = 0;
        h.ask_equip_weapon_result = true;
        let mut c = WeaponSync::new();
        assert_eq!(c.draw_item(&mut h, OBJ, PID, ITEM), 0);
        assert!(h.ask_equip_weapon_calls.is_empty());
    }

    #[test]
    fn remove_weapon_items_collects_and_removes_by_guid() {
        let mut h = Mock::new();
        h.make_inv(INV, CONTAINER, GROUPS, 1);
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.put_item_in(0, 1, ITEM2, PISTOL);
        h.put_item_in(0, 2, ITEM3, RIFLE);
        h.put_key(ITEM, 0x0000_0002_0000_0001, 0x0000_0004_0000_0003);
        h.put_key(ITEM2, 0xAA, 0xBB);
        h.natives.insert(K_REMOVE_WEAPON_BY_GUID);
        let mut c = WeaponSync::new();
        assert_eq!(c.remove_weapon_items(&mut h, PED, INV, PISTOL), 2);
        assert_eq!(h.ask_remove_calls.len(), 2);
        let mut g1 = [0u32; 16];
        g1[..4].copy_from_slice(&[2, 1, 4, 3]);
        let mut g2 = [0u32; 16];
        g2[..4].copy_from_slice(&[0, 0xAA, 0, 0xBB]);
        assert_eq!(h.ask_remove_calls[0], (PED, g1));
        assert_eq!(h.ask_remove_calls[1], (PED, g2));

        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.put_item_in(0, 1, ITEM2, RIFLE);
        h.put_item_in(0, 2, ITEM3, arm::UNARMED);
        h.put_item_in(0, 3, ITEM4, arm::HANDS);
        h.put_item_in(0, 4, ITEM5, NONWEAPON);
        h.put_key(ITEM, 1, 2);
        h.put_key(ITEM2, 3, 4);
        h.put_key(ITEM3, 5, 6);
        h.put_key(ITEM4, 7, 8);
        h.put_key(ITEM5, 9, 10);
        h.natives.insert(K_REMOVE_WEAPON_BY_GUID);
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        assert_eq!(c.remove_weapon_items(&mut h, PED, INV, 0), 2);
        assert_eq!(h.ask_remove_calls.len(), 2);
        let mut g1 = [0u32; 16];
        g1[..4].copy_from_slice(&[0, 1, 0, 2]);
        let mut g2 = [0u32; 16];
        g2[..4].copy_from_slice(&[0, 3, 0, 4]);
        assert_eq!(h.ask_remove_calls[0], (PED, g1));
        assert_eq!(h.ask_remove_calls[1], (PED, g2));

        let mut h = ready_mock();
        h.put_u64(INV + K_CONTAINER as u64, 0x100);
        h.ask_find_map.insert((INV, PISTOL), ITEM2);
        h.put_key(ITEM2, 11, 12);
        h.natives.insert(K_REMOVE_WEAPON_BY_GUID);
        let mut c = WeaponSync::new();
        assert_eq!(c.remove_weapon_items(&mut h, PED, INV, PISTOL), 1);
        assert_eq!(h.ask_find_log, vec![(INV, PISTOL)]);
        assert_eq!(h.ask_remove_calls.len(), 1);

        let mut h = ready_mock();
        h.put_u64(INV + K_CONTAINER as u64, 0x100);
        let mut c = WeaponSync::new();
        assert_eq!(c.remove_weapon_items(&mut h, PED, INV, 0), 0);
        assert!(h.ask_find_log.is_empty());

        let mut h = ready_mock();
        let mut c = WeaponSync::new();
        assert_eq!(c.remove_weapon_items(&mut h, PED, INV, PISTOL), 0);

        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.put_item_in(0, 1, ITEM2, PISTOL);
        h.put_key(ITEM, 1, 2);
        h.put_key(ITEM2, 3, 4);
        let mut c = WeaponSync::new();
        assert_eq!(c.remove_weapon_items(&mut h, PED, INV, PISTOL), -1);
        assert!(h.ask_remove_calls.is_empty());

        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.put_item_in(0, 1, ITEM2, PISTOL);
        h.put_key(ITEM, 1, 2);
        h.put_key(ITEM2, 3, 4);
        h.natives.insert(K_REMOVE_WEAPON_BY_GUID);
        h.ask_remove_results.push_back(true);
        h.ask_remove_results.push_back(false);
        let mut c = WeaponSync::new();
        assert_eq!(c.remove_weapon_items(&mut h, PED, INV, PISTOL), -1);
        assert_eq!(h.ask_remove_calls.len(), 2);

        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.put_item_in(0, 1, ITEM2, PISTOL);
        h.put_key(ITEM2, 3, 4);
        h.natives.insert(K_REMOVE_WEAPON_BY_GUID);
        let mut c = WeaponSync::new();
        assert_eq!(c.remove_weapon_items(&mut h, PED, INV, PISTOL), 1);
        assert_eq!(h.ask_remove_calls.len(), 1);

        let mut h = Mock::new();
        h.make_inv(INV, CONTAINER, GROUPS, 17);
        for idx in 0..257u64 {
            let gi = (idx / 16) as u32;
            let slot = (idx % 16) as usize;
            let item = 0x3_1000_0000 + idx * 0x2000;
            h.put_item_in(gi, slot, item, PISTOL);
            h.put_key(item, idx + 1, 0);
        }
        h.natives.insert(K_REMOVE_WEAPON_BY_GUID);
        let mut c = WeaponSync::new();
        assert_eq!(c.remove_weapon_items(&mut h, PED, INV, PISTOL), 256);
        assert_eq!(h.ask_remove_calls.len(), 256);
    }

    #[test]
    fn item_of_info_maps_direct_and_indirect_info() {
        let wi_p = 0x8_0000_0100u64;
        let wi_r = 0x8_0000_0200u64;
        let data = 0x8_0000_0300u64;
        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.put_item_in(0, 1, ITEM2, RIFLE);
        h.put_item_in(0, 2, ITEM3, NONWEAPON);
        h.call1_map.insert((K_WEAPON_INFO_FIND.rva, PISTOL as u64), wi_p);
        h.call1_map.insert((K_WEAPON_INFO_FIND.rva, RIFLE as u64), wi_r);
        h.put_u32(wi_p + 0x20, INFO);
        h.put_u64(wi_r + 0x10, data);
        h.put_u32(data + 0x20, INFO + 1);
        let mut c = WeaponSync::new();
        c.on_state = 1;
        c.base = BASE;
        assert_eq!(c.item_of_info(&mut h, INV, INFO), PISTOL);
        assert_eq!(h.call1_log, vec![(K_WEAPON_INFO_FIND.rva, PISTOL as u64)]);
        assert_eq!(c.item_of_info(&mut h, INV, INFO + 1), RIFLE);
        assert_eq!(
            h.call1_log,
            vec![
                (K_WEAPON_INFO_FIND.rva, PISTOL as u64),
                (K_WEAPON_INFO_FIND.rva, PISTOL as u64),
                (K_WEAPON_INFO_FIND.rva, RIFLE as u64)
            ]
        );
        assert_eq!(c.item_of_info(&mut h, INV, 0x1234), 0);
        assert_eq!(
            h.call1_log
                .iter()
                .map(|e| e.1)
                .collect::<Vec<_>>(),
            vec![
                PISTOL as u64,
                PISTOL as u64,
                RIFLE as u64,
                PISTOL as u64,
                RIFLE as u64
            ]
        );

        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.call1_map
            .insert((K_WEAPON_INFO_FIND.rva, PISTOL as u64), 0x100);
        let mut c = WeaponSync::new();
        c.on_state = 1;
        c.base = BASE;
        assert_eq!(c.item_of_info(&mut h, INV, INFO), 0);

        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, RIFLE);
        h.call1_map.insert((K_WEAPON_INFO_FIND.rva, RIFLE as u64), wi_r);
        h.put_u64(wi_r + 0x10, 0x100);
        let mut c = WeaponSync::new();
        c.on_state = 1;
        c.base = BASE;
        assert_eq!(c.item_of_info(&mut h, INV, INFO), 0);

        let mut h = Mock::new();
        let mut c = WeaponSync::new();
        c.on_state = 1;
        c.base = BASE;
        assert_eq!(c.item_of_info(&mut h, INV, INFO), 0);
    }

    #[test]
    fn held_item_normalizes_and_maps_info() {
        let wi_p = 0x8_0000_0100u64;
        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.call1_map.insert((K_WEAPON_INFO_FIND.rva, PISTOL as u64), wi_p);
        h.put_u32(wi_p + 0x20, 0xCAFE);
        let mut c = WeaponSync::new();
        h.current_weapon_map.insert(PED, arm::UNARMED as u64);
        assert_eq!(c.held_item(&mut h, PED), (0, false));
        h.current_weapon_map.insert(PED, PISTOL as u64);
        assert_eq!(c.held_item(&mut h, PED), (PISTOL, false));
        assert!(h.call1_log.is_empty());

        turn_on(&mut c, &mut h);
        assert_eq!(c.held_item(&mut h, PED), (PISTOL, false));
        assert!(h.call1_log.is_empty());

        h.current_weapon_map.insert(PED, 0xCAFE);
        assert_eq!(c.held_item(&mut h, PED), (PISTOL, true));
        assert!(h
            .call1_log
            .contains(&(K_INVENTORY_GET.rva, PID as u64)));

        h.current_weapon_map.insert(PED, 0xDEAD);
        assert_eq!(c.held_item(&mut h, PED), (0xDEAD, false));

        h.current_weapon_map
            .insert(PED, 0x8000_0000_0000_0000u64 | PISTOL as u64);
        assert_eq!(c.held_item(&mut h, PED), (PISTOL, false));
    }

    #[test]
    fn sendable_maps_caches_and_logs() {
        let mut h = Mock::new();
        h.base = 0;
        let mut c = WeaponSync::new();
        assert_eq!(
            c.sendable(&mut h, PED, 0xFFFF_FFFF_1234_5678, 0),
            0xFFFF_FFFF_1234_5678
        );
        assert_eq!(h.logs, vec!["weapon: off: no game image".to_string()]);
        assert!(c.seen.is_empty());

        let wi_p = 0x8_0000_0100u64;
        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.call1_map.insert((K_WEAPON_INFO_FIND.rva, PISTOL as u64), wi_p);
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        assert_eq!(c.sendable(&mut h, PED, PISTOL as u64, 0), PISTOL as u64);
        assert_eq!(c.sendable(&mut h, PED, arm::UNARMED as u64, 0), 0);
        assert_eq!(
            c.sendable(&mut h, PED, arm::HANDS as u64, 0),
            0
        );

        assert_eq!(c.sendable(&mut h, PED, 0xDEAD, 1000), 0xDEAD);
        assert_eq!(
            h.logs,
            vec![
                "weapon: we hold 0x0000DEAD, not an item hash, and no weapon we carry has it as its info: sent as it is"
                    .to_string()
            ]
        );
        assert_eq!(c.seen[&0xDEAD], (0, 1000));
        let calls = h.call1_log.len();
        assert_eq!(c.sendable(&mut h, PED, 0xDEAD, 2999), 0xDEAD);
        assert_eq!(h.call1_log.len(), calls);
        assert_eq!(c.sendable(&mut h, PED, 0xDEAD, 3000), 0xDEAD);
        assert!(h.call1_log.len() > calls);
        assert_eq!(h.logs.len(), 1);
        assert_eq!(c.seen[&0xDEAD], (0, 3000));
        let calls = h.call1_log.len();
        assert_eq!(c.sendable(&mut h, PED, 0xDEAD, 4999), 0xDEAD);
        assert_eq!(h.call1_log.len(), calls);

        h.put_u32(wi_p + 0x20, 0xDEAD);
        assert_eq!(c.sendable(&mut h, PED, 0xDEAD, 5000), PISTOL as u64);
        assert_eq!(
            h.logs,
            vec![
                "weapon: we hold 0x0000DEAD, not an item hash, and no weapon we carry has it as its info: sent as it is"
                    .to_string(),
                "weapon: we hold 0x0000DEAD, not an item hash: sent as the item it belongs to, 0x362C337E"
                    .to_string()
            ]
        );
        let calls = h.call1_log.len();
        assert_eq!(c.sendable(&mut h, PED, 0xDEAD, 999_999), PISTOL as u64);
        assert_eq!(h.call1_log.len(), calls);

        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.call1_map.insert((K_WEAPON_INFO_FIND.rva, PISTOL as u64), wi_p);
        h.put_u32(wi_p + 0x20, 0xCAFE);
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        assert_eq!(
            c.sendable(&mut h, PED, 0x8000_0000_0000_0000u64 | 0xCAFE, 500),
            PISTOL as u64
        );
        assert_eq!(
            h.logs,
            vec![
                "weapon: we hold 0x0000CAFE, not an item hash: sent as the item it belongs to, 0x362C337E"
                    .to_string()
            ]
        );
        assert_eq!(c.seen[&0xCAFE], (PISTOL, 500));
    }

    #[test]
    fn rate_log_caps_thirty_per_minute() {
        let mut h = Mock::new();
        let mut r = RateLog::default();
        for _ in 0..30 {
            assert!(r.ok(&mut h, 1000, "weapon:"));
        }
        assert_eq!(r.n, 30);
        assert_eq!(r.start, 0);
        for _ in 0..5 {
            assert!(!r.ok(&mut h, 1000, "weapon:"));
        }
        assert_eq!(r.dropped, 5);
        assert!(r.ok(&mut h, 60_000, "weapon:"));
        assert_eq!(r.start, 60_000);
        assert_eq!(r.n, 1);
        assert_eq!(r.dropped, 0);
        assert_eq!(
            h.logs,
            vec!["weapon: 5 more lines not written in the last minute".to_string()]
        );
        for _ in 1..30 {
            assert!(r.ok(&mut h, 60_000, "weapon:"));
        }
        assert_eq!(r.n, 30);
        assert!(!r.ok(&mut h, 60_000, "weapon:"));
        assert_eq!(r.dropped, 1);
        assert!(r.ok(&mut h, 120_000, "other:"));
        assert_eq!(h.logs[1], "other: 1 more lines not written in the last minute");
        assert_eq!(r.n, 1);

        let mut h = Mock::new();
        let mut r = RateLog::default();
        assert!(r.ok(&mut h, 0, "weapon:"));
        assert!(r.ok(&mut h, 60_000, "weapon:"));
        assert!(h.logs.is_empty());
        assert_eq!(r.start, 60_000);
        assert_eq!(r.n, 1);
    }

    #[test]
    fn put_away_sets_unarmed_and_hides_only_when_available() {
        let mut h = Mock::new();
        let mut c = WeaponSync::new();
        c.put_away(&mut h, PED);
        assert_eq!(h.guarded_set_calls, vec![(PED, arm::UNARMED)]);
        assert!(h.hide_calls.is_empty());

        let mut h = Mock::new();
        let mut c = WeaponSync::new();
        c.hide = true;
        c.put_away(&mut h, PED);
        assert_eq!(h.guarded_set_calls, vec![(PED, arm::UNARMED)]);
        assert_eq!(h.hide_calls, vec![PED]);
    }

    #[test]
    fn give_internal_and_any_retry_and_count() {
        let mut h = Mock::new();
        h.base = 0;
        let mut c = WeaponSync::new();
        assert_eq!(c.give_internal(&mut h, PED, PISTOL, 120), -100);
        assert!(h.give_calls.is_empty());
        let (r, asked) = c.give_internal_any(&mut h, PED, PISTOL);
        assert_eq!((r, asked), (-100, 0));
        assert_eq!((c.internal_given, c.internal_failed), (0, 0));
        assert!(h.give_calls.is_empty());
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        h.give_results.push_back(0x55);
        let mut c = WeaponSync::new();
        c.base = BASE;
        assert_eq!(c.give_internal(&mut h, PED, PISTOL, 120), 0x55);
        assert_eq!(h.give_calls, vec![(PED, PISTOL, 120)]);
        assert_eq!(c.internal, 1);
        assert_eq!(
            h.logs,
            vec![
                "weapon: the second way of giving is on (its 4 functions match the dump): used when the inventory refuses a weapon or it does not show up"
                    .to_string()
            ]
        );

        let mut h = Mock::new();
        h.give_results.push_back(-11);
        h.give_results.push_back(0x55);
        let mut c = WeaponSync::new();
        c.base = BASE;
        let (r, asked) = c.give_internal_any(&mut h, PED, PISTOL);
        assert_eq!((r, asked), (0x55, 1));
        assert_eq!(
            h.give_calls,
            vec![(PED, PISTOL, 120), (PED, PISTOL, -1)]
        );
        assert_eq!((c.internal_given, c.internal_failed), (1, 0));

        let mut h = Mock::new();
        for _ in 0..3 {
            h.give_results.push_back(-11);
        }
        let mut c = WeaponSync::new();
        c.base = BASE;
        let (r, asked) = c.give_internal_any(&mut h, PED, PISTOL);
        assert_eq!((r, asked), (-11, 2));
        assert_eq!(
            h.give_calls,
            vec![(PED, PISTOL, 120), (PED, PISTOL, -1), (PED, PISTOL, 0)]
        );
        assert_eq!((c.internal_given, c.internal_failed), (0, 1));

        let mut h = Mock::new();
        h.give_results.push_back(-11);
        h.give_results.push_back(-12);
        let mut c = WeaponSync::new();
        c.base = BASE;
        let (r, asked) = c.give_internal_any(&mut h, PED, PISTOL);
        assert_eq!((r, asked), (-12, 1));
        assert_eq!(h.give_calls.len(), 2);
        assert_eq!((c.internal_given, c.internal_failed), (0, 1));

        for code in [-13, -20] {
            let mut h = Mock::new();
            h.give_results.push_back(code);
            let mut c = WeaponSync::new();
            c.base = BASE;
            let (r, asked) = c.give_internal_any(&mut h, PED, PISTOL);
            assert_eq!((r, asked), (code, 0));
            assert_eq!(h.give_calls, vec![(PED, PISTOL, 120)]);
            assert_eq!((c.internal_given, c.internal_failed), (0, 1));
        }

        let mut h = Mock::new();
        h.give_results.push_back(-100);
        let mut c = WeaponSync::new();
        c.base = BASE;
        let (r, asked) = c.give_internal_any(&mut h, PED, PISTOL);
        assert_eq!((r, asked), (-100, 0));
        assert_eq!((c.internal_given, c.internal_failed), (0, 0));

        assert_eq!(internal_why(-11), "the request was refused");
        assert_eq!(internal_why(-12), "the parsed request said no");
        assert_eq!(internal_why(-13), "the give returned no request");
        assert_eq!(internal_why(-20), "it faulted");
        assert_eq!(internal_why(-100), "off");
        assert_eq!(internal_why(5), "?");
    }

    #[test]
    fn apply_requires_on_and_new_ped_tracks_ammo_log_cap() {
        let mut h = Mock::new();
        h.base = 0;
        let mut c = WeaponSync::new();
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            ..Remote::default()
        };
        assert!(!c.apply(&mut h, 5, &mut rm, 100));
        assert_eq!(rm.arm_ped, 0);
        assert!(h.endless_calls.is_empty());

        let mut h = ready_mock();
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            ..Remote::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 100));
        assert_eq!(rm.arm_ped, PED);
        assert_eq!(h.endless_calls, vec![PED]);
        assert_eq!(
            h.logs,
            vec!["weapon: player 5 (bob): its copy's ammo made endless".to_string()]
        );

        h.logs.clear();
        c.ammo_lines = 0;
        for i in 0..12u64 {
            let ped = 0x2000 + i;
            let mut r = Remote {
                name: format!("p{}", i),
                ped,
                ..Remote::default()
            };
            assert!(c.apply(&mut h, i as u16, &mut r, 100));
        }
        assert_eq!(h.logs.len(), 10);
        assert_eq!(
            h.logs[0],
            "weapon: player 0 (p0): its copy's ammo made endless"
        );
        assert_eq!(
            h.logs[9],
            "weapon: player 9 (p9): its copy's ammo made endless (last such line)"
        );

        let mut h = ready_mock();
        h.endless_result = false;
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            ..Remote::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 100));
        assert_eq!(
            h.logs,
            vec!["weapon: player 5 (bob): its copy's ammo NOT made endless (faulted)".to_string()]
        );
        h.endless_result = true;
        rm.arm.shown = PISTOL;
        rm.arm.arming = PISTOL;
        assert!(c.apply(&mut h, 5, &mut rm, 200));
        assert_eq!(h.endless_calls.len(), 1);
        assert_eq!(h.logs.len(), 2);
        assert_eq!(
            h.logs[1],
            "weapon: player 5 (bob) holds nothing: put away"
        );
        rm.ped = OTHER_PED;
        assert!(c.apply(&mut h, 5, &mut rm, 300));
        assert_eq!(rm.arm_ped, OTHER_PED);
        assert_eq!(rm.arm.shown, 0);
        assert_eq!(rm.arm.arming, 0);
        assert_eq!(h.endless_calls, vec![PED, OTHER_PED]);
        assert_eq!(h.logs.len(), 3);
        assert_eq!(
            h.logs[2],
            "weapon: player 5 (bob): its copy's ammo made endless"
        );
    }

    #[test]
    fn apply_vehicle_gating_and_driveby_aim() {
        let mut h = ready_mock();
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            veh_net: 5,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 100));
        assert_eq!(c.given, 0);
        assert!(h.guarded_set_calls.is_empty());
        assert!(h.add_calls.is_empty());
        assert!(h.logs.is_empty());

        rm.aiming = true;
        rm.aim_at_when = 0;
        assert!(c.apply(&mut h, 5, &mut rm, 100));
        assert_eq!(c.given, 0);

        rm.aim_at_when = 1000;
        assert!(c.apply(&mut h, 5, &mut rm, 2500));
        assert_eq!(c.given, 0);
        assert!(h.add_calls.is_empty());

        h.add_results.push_back(true);
        assert!(c.apply(&mut h, 5, &mut rm, 2499));
        assert_eq!(c.given, 1);
        assert_eq!(h.add_calls, vec![(INV, PISTOL, arm::AMMO)]);
        assert_eq!(
            h.logs,
            vec![
                "weapon: player 5 (bob) holds 0x362C337E: given to its copy (the inventory took it with its rounds)"
                    .to_string()
            ]
        );

        let mut h = ready_mock();
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            veh_net: 5,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 100));
        assert_eq!(h.endless_calls, vec![PED]);
        assert_eq!(rm.arm_ped, PED);
        assert_eq!(c.given, 0);
        assert_eq!(
            h.logs,
            vec!["weapon: player 5 (bob): its copy's ammo made endless".to_string()]
        );
    }

    #[test]
    fn apply_give_refused_second_way_wait_and_gave_up() {
        let mut h = ready_mock();
        for _ in 0..3 {
            h.give_results.push_back(-11);
        }
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "alice".to_string(),
            ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 0));
        assert_eq!(
            h.add_calls,
            vec![
                (INV, PISTOL, arm::AMMO),
                (INV, PISTOL, 0xFFFF_FFFF),
                (INV, PISTOL, 0)
            ]
        );
        assert_eq!(
            h.give_calls,
            vec![(PED, PISTOL, 120), (PED, PISTOL, -1), (PED, PISTOL, 0)]
        );
        assert_eq!(c.given, 1);
        assert_eq!(c.internal, 1);
        assert_eq!(c.internal_failed, 1);
        assert_eq!(c.internal_given, 0);
        assert_eq!(rm.arm.arming, PISTOL);
        assert_eq!(rm.arm.since, 0);
        assert!(rm.arm.backup_tried);
        assert_eq!(
            h.logs,
            vec![
                "weapon: player 5 (alice): its copy's ammo made endless".to_string(),
                "weapon: the second way of giving is on (its 4 functions match the dump): used when the inventory refuses a weapon or it does not show up".to_string(),
                "weapon: player 5 (alice): 0x362C337E refused by the inventory: given the second way (rounds 0): the request was refused, code -11".to_string(),
                "weapon: player 5 (alice) holds 0x362C337E: given to its copy (the inventory refused it with rounds, with -1 and with 0: waiting 5 s anyway)".to_string(),
            ]
        );

        assert!(c.apply(&mut h, 5, &mut rm, 1000));
        assert_eq!(h.logs.len(), 4);
        assert_eq!(h.give_calls.len(), 3);

        assert!(c.apply(&mut h, 5, &mut rm, 5001));
        assert_eq!(rm.arm.shown, PISTOL);
        assert!(rm.arm.failed);
        assert_eq!(rm.arm.failed_at, 5001);
        assert_eq!(c.gave_up, 1);
        assert_eq!(
            h.logs[4],
            "weapon: player 5 (alice): 0x362C337E never showed up in its copy's inventory in 5 s: its copy holds NOTHING; tried again in 10 s"
        );
        assert_eq!(h.logs.len(), 5);
        assert_eq!(h.give_calls.len(), 3);

        assert!(c.apply(&mut h, 5, &mut rm, 15_000));
        assert!(rm.arm.failed);
        assert_eq!(h.logs.len(), 5);
        assert_eq!(h.add_calls.len(), 3);

        h.add_results.push_back(true);
        assert!(c.apply(&mut h, 5, &mut rm, 15_001));
        assert_eq!(c.retried, 1);
        assert!(!rm.arm.failed);
        assert_eq!(rm.arm.retries, 1);
        assert_eq!(rm.arm.arming, PISTOL);
        assert_eq!(rm.arm.since, 15_001);
        assert_eq!(c.given, 2);
        assert_eq!(h.add_calls.len(), 4);
        assert_eq!(h.add_calls[3], (INV, PISTOL, arm::AMMO));
        assert_eq!(
            h.logs[5],
            "weapon: player 5 (alice): 0x362C337E given up on before: trying again (try 2)"
        );
        assert_eq!(
            h.logs[6],
            "weapon: player 5 (alice) holds 0x362C337E: given to its copy (the inventory took it with its rounds)"
        );
        assert_eq!(h.logs.len(), 7);
        assert_eq!(h.give_calls.len(), 3);

        h.put_item_in(0, 0, ITEM, PISTOL);
        h.ask_equip_result = 1;
        assert!(c.apply(&mut h, 5, &mut rm, 15_002));
        assert_eq!(rm.arm.shown, PISTOL);
        assert_eq!(rm.arm.arming, 0);
        assert_eq!(rm.arm.check_at, 16_502);
        assert_eq!(rm.arm.verify_at, 20_002);
        assert_eq!(c.drawn, 1);
        assert_eq!(h.guarded_set_calls, vec![(PED, PISTOL)]);
        assert_eq!(h.ask_equip_calls.len(), 1);
        assert_eq!(
            h.logs[7],
            "weapon: player 5 (alice): 0x362C337E drawn (equip request)"
        );
        assert_eq!(h.logs.len(), 8);
        assert!(h.set_enabled_calls.is_empty());
    }

    #[test]
    fn apply_give_reduced_ammo_names_and_internal_off() {
        let mut h = ready_mock();
        h.add_results.push_back(false);
        h.add_results.push_back(true);
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "alice".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 0));
        assert_eq!(
            h.add_calls,
            vec![(INV, PISTOL, 120), (INV, PISTOL, 0xFFFF_FFFF)]
        );
        assert_eq!(rm.arm.arming, PISTOL);
        assert_eq!(c.given, 1);
        assert_eq!(
            h.logs,
            vec![
                "weapon: player 5 (alice) holds 0x362C337E: given to its copy (the inventory took it with no ammo (-1), refused with rounds)"
                    .to_string()
            ]
        );
        assert!(h.give_calls.is_empty());

        let mut h = ready_mock();
        h.add_results.push_back(false);
        h.add_results.push_back(false);
        h.add_results.push_back(true);
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "alice".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 0));
        assert_eq!(h.add_calls.len(), 3);
        assert_eq!(
            h.add_calls[2],
            (INV, PISTOL, 0)
        );
        assert_eq!(
            h.logs,
            vec![
                "weapon: player 5 (alice) holds 0x362C337E: given to its copy (the inventory took it with 0 rounds, refused with rounds and with -1)"
                    .to_string()
            ]
        );

        let mut h = ready_mock();
        h.add_results.push_back(true);
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "alice".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 0));
        assert_eq!(h.add_calls, vec![(INV, PISTOL, arm::AMMO)]);
        assert_eq!(
            h.logs,
            vec![
                "weapon: player 5 (alice) holds 0x362C337E: given to its copy (the inventory took it with its rounds)"
                    .to_string()
            ]
        );

        let mut h = ready_mock();
        h.bad_heads.insert(K_GIVE_PARSE.rva);
        h.head_texts.insert(K_GIVE_PARSE.rva, "bad".to_string());
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "alice".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 0));
        assert_eq!(c.internal, 0);
        assert_eq!(c.given, 1);
        assert!(h.give_calls.is_empty());
        assert_eq!(
            h.logs,
            vec![
                "weapon: the second way of giving is off: the give-weapon parse at +0x192DA80 is not what the dump has (bad)".to_string(),
                "weapon: player 5 (alice) holds 0x362C337E: given to its copy (the inventory refused it with rounds, with -1 and with 0: waiting 5 s anyway)".to_string(),
            ]
        );

        assert!(c.apply(&mut h, 5, &mut rm, 5001));
        assert_eq!(c.gave_up, 1);
        assert!(h.give_calls.is_empty());
        assert_eq!(h.logs.len(), 3);
        assert_eq!(
            h.logs[2],
            "weapon: player 5 (alice): 0x362C337E never showed up in its copy's inventory in 5 s: its copy holds NOTHING; tried again in 10 s"
        );
    }

    #[test]
    fn apply_gave_up_backup_then_look_soon_retry() {
        let mut h = ready_mock();
        h.add_results.push_back(true);
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "alice".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 0));
        assert_eq!(c.given, 1);
        assert_eq!(h.logs.len(), 1);

        assert!(c.apply(&mut h, 5, &mut rm, 5001));
        assert_eq!(c.gave_up, 1);
        assert_eq!(
            h.logs[1],
            "weapon: player 5 (alice): 0x362C337E never showed up in its copy's inventory in 5 s: its copy holds NOTHING; tried again in 10 s"
        );
        assert_eq!(h.logs.len(), 2);

        h.give_results.push_back(0x77);
        assert!(c.apply(&mut h, 5, &mut rm, 5100));
        assert_eq!(c.internal, 1);
        assert_eq!(c.internal_given, 1);
        assert_eq!(c.internal_failed, 0);
        assert_eq!(h.give_calls, vec![(PED, PISTOL, 120)]);
        assert!(rm.arm.backup_tried);
        assert!(rm.arm.look_soon);
        assert_eq!(c.retried, 0);
        assert_eq!(
            h.logs[2],
            "weapon: the second way of giving is on (its 4 functions match the dump): used when the inventory refuses a weapon or it does not show up"
        );
        assert_eq!(
            h.logs[3],
            "weapon: player 5 (alice): 0x362C337E never showed up: given the second way (game's give-weapon steps, rounds 120): took it, request 119 (1 given, 0 failed so far)"
        );
        assert_eq!(h.logs.len(), 4);

        assert!(c.apply(&mut h, 5, &mut rm, 6000));
        assert_eq!(c.retried, 0);
        assert_eq!(h.logs.len(), 4);

        h.add_results.push_back(true);
        assert!(c.apply(&mut h, 5, &mut rm, 6001));
        assert_eq!(c.retried, 1);
        assert!(!rm.arm.look_soon);
        assert!(!rm.arm.failed);
        assert_eq!(rm.arm.retries, 0);
        assert_eq!(rm.arm.arming, PISTOL);
        assert_eq!(rm.arm.since, 6001);
        assert_eq!(c.given, 2);
        assert_eq!(
            h.logs[4],
            "weapon: player 5 (alice): 0x362C337E given up on before: trying again (try 1)"
        );
        assert_eq!(
            h.logs[5],
            "weapon: player 5 (alice) holds 0x362C337E: given to its copy (the inventory took it with its rounds)"
        );
        assert_eq!(h.logs.len(), 6);
    }

    #[test]
    fn apply_gave_up_after_quick_retries_and_backup_failure_code() {
        let mut h = ready_mock();
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        rm.arm = arm::State {
            arming: PISTOL,
            target: PISTOL,
            retries: arm::QUICK_RETRIES,
            since: 0,
            ..arm::State::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 5001));
        assert!(rm.arm.failed);
        assert_eq!(
            h.logs,
            vec![
                "weapon: player 5 (bob): 0x362C337E never showed up in its copy's inventory in 5 s: its copy holds NOTHING; tried again in 60 s"
                    .to_string()
            ]
        );

        let mut h = ready_mock();
        h.give_results.push_back(-11);
        h.give_results.push_back(-12);
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        rm.arm = arm::State {
            shown: PISTOL,
            target: PISTOL,
            failed: true,
            failed_at: 0,
            ..arm::State::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 6000));
        assert_eq!(
            h.give_calls,
            vec![(PED, PISTOL, 120), (PED, PISTOL, -1)]
        );
        assert_eq!(c.internal_failed, 1);
        assert_eq!(c.internal_given, 0);
        assert!(rm.arm.backup_tried);
        assert!(!rm.arm.look_soon);
        assert_eq!(h.logs.len(), 2);
        assert_eq!(
            h.logs[1],
            "weapon: player 5 (bob): 0x362C337E never showed up: given the second way (game's give-weapon steps, rounds -1): the parsed request said no, code -12 (0 given, 1 failed so far)"
        );
    }

    #[test]
    fn apply_draw_enables_weapons_and_logs_how() {
        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.put_u8(WM + K_MGR_ENABLED as u64, 0);
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 0));
        assert_eq!(rm.arm.arming, PISTOL);
        assert_eq!(rm.arm.shown, 0);
        assert!(h.logs.is_empty());
        assert!(h.guarded_set_calls.is_empty());
        assert_eq!(c.drawn, 0);

        assert!(c.apply(&mut h, 5, &mut rm, 16));
        assert_eq!(h.set_enabled_calls, vec![(PED, 1)]);
        assert_eq!(h.guarded_set_calls, vec![(PED, PISTOL)]);
        assert_eq!(rm.arm.shown, PISTOL);
        assert_eq!(rm.arm.arming, 0);
        assert_eq!(rm.arm.check_at, 1516);
        assert_eq!(rm.arm.verify_at, 5016);
        assert_eq!(c.drawn, 1);
        assert_eq!(
            h.logs,
            vec!["weapon: player 5 (bob): 0x362C337E drawn (SET_CURRENT_PED_WEAPON only)".to_string()]
        );

        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.put_u8(WM + K_MGR_ENABLED as u64, K_MGR_ENABLED_BIT);
        h.ask_equip_result = 1;
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 0));
        assert!(c.apply(&mut h, 5, &mut rm, 16));
        assert!(h.set_enabled_calls.is_empty());
        assert_eq!(c.drawn, 1);
        assert_eq!(h.ask_equip_calls.len(), 1);
        assert_eq!(
            h.logs,
            vec!["weapon: player 5 (bob): 0x362C337E drawn (equip request)".to_string()]
        );

        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.put_u8(WM + K_MGR_ENABLED as u64, K_MGR_ENABLED_BIT);
        h.ask_equip_result = 0;
        h.ask_equip_weapon_result = true;
        h.put_key(ITEM, 1, 2);
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 0));
        assert!(c.apply(&mut h, 5, &mut rm, 16));
        assert_eq!(h.ask_equip_weapon_calls, vec![(OBJ, [0, 1, 0, 2])]);
        assert_eq!(c.drawn, 1);
        assert_eq!(
            h.logs,
            vec!["weapon: player 5 (bob): 0x362C337E drawn (equip function)".to_string()]
        );
    }

    #[test]
    fn apply_unknown_weapon_and_retry_after_gave_up() {
        let mut h = ready_mock();
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: 0xDEAD,
            ..Remote::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 0));
        assert_eq!(c.unknown, 1);
        assert_eq!(rm.arm.shown, 0xDEAD);
        assert!(rm.arm.unknown);
        assert_eq!(
            h.logs,
            vec![
                "weapon: player 5 (bob) holds 0x0000DEAD, which this game does not define as a weapon: left alone until it changes"
                    .to_string()
            ]
        );
        assert!(c.apply(&mut h, 5, &mut rm, 16));
        assert_eq!(c.unknown, 1);
        assert_eq!(h.logs.len(), 1);

        let mut h = ready_mock();
        h.add_results.push_back(true);
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        rm.arm = arm::State {
            shown: PISTOL,
            target: PISTOL,
            failed: true,
            failed_at: 0,
            backup_tried: true,
            ..arm::State::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 10_000));
        assert_eq!(c.retried, 1);
        assert_eq!(rm.arm.retries, 1);
        assert!(!rm.arm.failed);
        assert_eq!(rm.arm.arming, PISTOL);
        assert_eq!(rm.arm.since, 10_000);
        assert_eq!(c.given, 1);
        assert_eq!(
            h.logs[0],
            "weapon: player 5 (bob): 0x362C337E given up on before: trying again (try 2)"
        );
        assert_eq!(
            h.logs[1],
            "weapon: player 5 (bob) holds 0x362C337E: given to its copy (the inventory took it with its rounds)"
        );
        assert_eq!(h.logs.len(), 2);
    }

    #[test]
    fn apply_redraw_check_and_stuck_logs() {
        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.current_weapon_map.insert(PED, RIFLE as u64);
        h.ask_equip_result = 1;
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        rm.arm = arm::State {
            shown: PISTOL,
            target: PISTOL,
            check_at: 1500,
            verify_at: 20_000,
            ..arm::State::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 1500));
        assert_eq!(rm.arm.redraws, 1);
        assert_eq!(rm.arm.check_at, 3000);
        assert_eq!(c.redrawn, 1);
        assert_eq!(h.guarded_set_calls, vec![(PED, PISTOL)]);
        assert_eq!(
            h.logs,
            vec![
                "weapon: player 5 (bob) holds 0x5DD5E66D after the draw, not 0x362C337E: drawn again (equip request)"
                    .to_string()
            ]
        );
        assert!(c.apply(&mut h, 5, &mut rm, 3000));
        assert_eq!(rm.arm.redraws, 2);
        assert_eq!(rm.arm.check_at, 4500);
        assert_eq!(c.redrawn, 2);
        assert_eq!(h.guarded_set_calls.len(), 2);
        assert_eq!(h.logs.len(), 2);
        assert!(c.apply(&mut h, 5, &mut rm, 4500));
        assert_eq!(rm.arm.redraws, 2);
        assert_eq!(rm.arm.check_at, 0);
        assert!(rm.arm.stuck);
        assert_eq!(rm.arm.verify_at, 9500);
        assert_eq!(c.redrawn, 2);
        assert_eq!(h.guarded_set_calls.len(), 2);
        assert_eq!(h.logs.len(), 3);
        assert_eq!(
            h.logs[2],
            "weapon: player 5 (bob) still holds 0x5DD5E66D, not 0x362C337E, after 3 draws: left so (WRONG weapon in its copy's hand)"
        );
        assert!(c.apply(&mut h, 5, &mut rm, 5000));
        assert_eq!(h.logs.len(), 3);
        assert_eq!(h.guarded_set_calls.len(), 2);

        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.current_weapon_map.insert(PED, PISTOL as u64);
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        rm.arm = arm::State {
            shown: PISTOL,
            target: PISTOL,
            check_at: 1500,
            verify_at: 30_000,
            redraws: 1,
            ..arm::State::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 1500));
        assert_eq!(rm.arm.check_at, 0);
        assert!(!rm.arm.stuck);
        assert_eq!(rm.arm.verify_at, 6500);
        assert_eq!(c.redrawn, 0);
        assert!(h.guarded_set_calls.is_empty());
        assert_eq!(
            h.logs,
            vec!["weapon: player 5 (bob) holds 0x362C337E: ok".to_string()]
        );

        let wi_p = 0x8_0000_0100u64;
        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.put_item_in(0, 1, ITEM2, RIFLE);
        h.call1_map.insert((K_WEAPON_INFO_FIND.rva, PISTOL as u64), wi_p);
        h.put_u32(wi_p + 0x20, 0xCAFE);
        h.current_weapon_map.insert(PED, 0xCAFE);
        h.ask_equip_result = 1;
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: RIFLE as u64,
            ..Remote::default()
        };
        rm.arm = arm::State {
            shown: RIFLE,
            target: RIFLE,
            check_at: 1500,
            verify_at: 30_000,
            ..arm::State::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 1500));
        assert_eq!(c.redrawn, 1);
        assert_eq!(rm.arm.shown, RIFLE);
        assert_eq!(h.guarded_set_calls, vec![(PED, RIFLE)]);
        assert_eq!(
            h.logs,
            vec![
                "weapon: player 5 (bob) holds 0x362C337E (mapped) after the draw, not 0x5DD5E66D: drawn again (equip request)"
                    .to_string()
            ]
        );

        let mut h = ready_mock();
        h.current_weapon_map.insert(PED, RIFLE as u64);
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        rm.arm = arm::State {
            shown: PISTOL,
            target: PISTOL,
            check_at: 1500,
            verify_at: 30_000,
            ..arm::State::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 1500));
        assert_eq!(c.redrawn, 1);
        assert_eq!(h.guarded_set_calls, vec![(PED, PISTOL)]);
        assert!(h.ask_equip_calls.is_empty());
        assert_eq!(
            h.logs,
            vec![
                "weapon: player 5 (bob) holds 0x5DD5E66D after the draw, not 0x362C337E: drawn again (no item)"
                    .to_string()
            ]
        );
    }

    #[test]
    fn apply_verify_redraws_and_lost_item() {
        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.current_weapon_map.insert(PED, RIFLE as u64);
        h.ask_equip_result = 1;
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        rm.arm = arm::State {
            shown: PISTOL,
            target: PISTOL,
            check_at: 0,
            verify_at: 5000,
            ..arm::State::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 5000));
        assert_eq!(rm.arm.verify_at, 10_000);
        assert_eq!(rm.arm.check_at, 6500);
        assert_eq!(rm.arm.redraws, 0);
        assert_eq!(c.lost_hand, 1);
        assert_eq!(c.lost_item, 0);
        assert_eq!(h.guarded_set_calls, vec![(PED, PISTOL)]);
        assert_eq!(
            h.logs,
            vec![
                "weapon: player 5 (bob): its copy held 0x5DD5E66D, not 0x362C337E, though it was drawn: drawn again (equip request; 1 so far)"
                    .to_string()
            ]
        );

        let mut h = ready_mock();
        h.current_weapon_map.insert(PED, RIFLE as u64);
        h.add_results.push_back(true);
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        rm.arm = arm::State {
            shown: PISTOL,
            target: PISTOL,
            check_at: 0,
            verify_at: 5000,
            ..arm::State::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 5000));
        assert_eq!(c.lost_item, 1);
        assert_eq!(c.given, 1);
        assert_eq!(rm.arm.shown, 0);
        assert_eq!(rm.arm.arming, PISTOL);
        assert_eq!(rm.arm.since, 5000);
        assert_eq!(h.add_calls, vec![(INV, PISTOL, 120)]);
        assert_eq!(
            h.logs,
            vec![
                "weapon: player 5 (bob): 0x362C337E is gone from its copy's inventory (the copy holds 0x5DD5E66D): given again"
                    .to_string(),
                "weapon: player 5 (bob) holds 0x362C337E: given to its copy (the inventory took it with its rounds)"
                    .to_string(),
            ]
        );

        let mut h = ready_mock();
        h.current_weapon_map.insert(PED, RIFLE as u64);
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            dead: true,
            ..Remote::default()
        };
        rm.arm = arm::State {
            shown: PISTOL,
            target: PISTOL,
            check_at: 0,
            verify_at: 5000,
            ..arm::State::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 5000));
        assert!(h.logs.is_empty());
        assert_eq!(c.lost_hand, 0);
        assert_eq!(c.lost_item, 0);
        assert_eq!(rm.arm.verify_at, 5000);
        assert!(h.guarded_set_calls.is_empty());

        let mut h = ready_mock();
        h.current_weapon_map.insert(PED, PISTOL as u64);
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        rm.arm = arm::State {
            shown: PISTOL,
            target: PISTOL,
            check_at: 0,
            verify_at: 5000,
            ..arm::State::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 5000));
        assert_eq!(rm.arm.verify_at, 10_000);
        assert_eq!(c.lost_hand, 0);
        assert!(h.logs.is_empty());
        assert!(h.guarded_set_calls.is_empty());

        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.current_weapon_map.insert(PED, RIFLE as u64);
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        rm.arm = arm::State {
            shown: PISTOL,
            target: PISTOL,
            check_at: 0,
            verify_at: 5000,
            ..arm::State::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 5000));
        assert_eq!(c.lost_hand, 1);
        assert_eq!(
            h.logs,
            vec![
                "weapon: player 5 (bob): its copy held 0x5DD5E66D, not 0x362C337E, though it was drawn: drawn again (SET_CURRENT_PED_WEAPON only; 1 so far)"
                    .to_string()
            ]
        );

        let mut h = ready_mock();
        h.put_item_in(0, 0, ITEM, PISTOL);
        h.put_key(ITEM, 1, 2);
        h.current_weapon_map.insert(PED, RIFLE as u64);
        h.ask_equip_weapon_result = true;
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: PISTOL as u64,
            ..Remote::default()
        };
        rm.arm = arm::State {
            shown: PISTOL,
            target: PISTOL,
            check_at: 0,
            verify_at: 5000,
            ..arm::State::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 5000));
        assert_eq!(c.lost_hand, 1);
        assert_eq!(
            h.logs,
            vec![
                "weapon: player 5 (bob): its copy held 0x5DD5E66D, not 0x362C337E, though it was drawn: drawn again (equip function; 1 so far)"
                    .to_string()
            ]
        );
    }

    #[test]
    fn apply_rate_limit_suppresses_logs() {
        let mut h = ready_mock();
        let mut c = WeaponSync::new();
        turn_on(&mut c, &mut h);
        let mut rm = Remote {
            name: "bob".to_string(),
            ped: PED,
            arm_ped: PED,
            weapon: 0,
            ..Remote::default()
        };
        rm.arm = arm::State {
            shown: PISTOL,
            target: PISTOL,
            ..arm::State::default()
        };
        c.rate.n = RATE_LIMIT;
        c.rate.start = 1000;
        assert!(c.apply(&mut h, 5, &mut rm, 2000));
        assert_eq!(c.away, 1);
        assert_eq!(c.rate.dropped, 1);
        assert!(h.logs.is_empty());
        assert_eq!(h.guarded_set_calls, vec![(PED, arm::UNARMED)]);

        rm.arm = arm::State {
            shown: RIFLE,
            target: RIFLE,
            ..arm::State::default()
        };
        assert!(c.apply(&mut h, 5, &mut rm, 62_000));
        assert_eq!(c.away, 2);
        assert_eq!(c.rate.start, 62_000);
        assert_eq!(c.rate.dropped, 0);
        assert_eq!(c.rate.n, 1);
        assert_eq!(h.guarded_set_calls.len(), 2);
        assert_eq!(
            h.logs,
            vec![
                "weapon: 1 more lines not written in the last minute".to_string(),
                "weapon: player 5 (bob) holds nothing: put away".to_string(),
            ]
        );
    }
}
