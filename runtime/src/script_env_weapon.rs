use crate::pedbody::Entity;

pub trait Host {
    fn player_ped(&mut self) -> Entity;
    fn wsync_on(&mut self) -> bool;
    fn weapon_exists(&mut self, hash: u32) -> bool;
    fn ped_id(&mut self, p: Entity) -> u32;
    fn inventory_of(&mut self, id: u32) -> u64;
    fn add_weapon_item(&mut self, inv: u64, hash: u32, ammo: u32) -> bool;
    fn remove_weapon_items(&mut self, p: Entity, inv: u64, hash: u32) -> i32;
    fn log(&mut self, line: String);
}

pub fn give_weapon<H: Host>(host: &mut H, ped: Entity, item: u32, ammo: u32) -> i32 {
    let me = host.player_ped();
    if !me.valid() || ped.a != me.a || ped.b != me.b || !host.wsync_on() {
        return -2;
    }
    if !host.weapon_exists(item) {
        return -1;
    }
    let id = host.ped_id(me);
    let inv = host.inventory_of(id);
    let ok = inv != 0 && host.add_weapon_item(inv, item, ammo);
    let status = if ok {
        "asked"
    } else if inv != 0 {
        "refused"
    } else {
        "no inventory"
    };
    host.log(format!(
        "weapon: a resource gave us 0x{:08X} with {} rounds: {}",
        item, ammo, status
    ));
    if ok {
        1
    } else {
        0
    }
}

pub fn remove_weapon<H: Host>(host: &mut H, ped: Entity, item: u32) -> i32 {
    let me = host.player_ped();
    if !me.valid() || ped.a != me.a || ped.b != me.b || !host.wsync_on() {
        return -2;
    }
    let id = host.ped_id(me);
    let inv = host.inventory_of(id);
    let n = if inv != 0 {
        host.remove_weapon_items(me, inv, item)
    } else {
        -1
    };
    if item != 0 {
        let status = if n > 0 {
            "asked"
        } else if n == 0 {
            "not carried"
        } else {
            "refused"
        };
        let count = if n > 0 { n } else { 0 };
        host.log(format!(
            "weapon: a resource took 0x{:08X} from us: {} ({} items)",
            item, status, count
        ));
    } else {
        let status = if n >= 0 { "asked" } else { "refused" };
        let count = if n > 0 { n } else { 0 };
        host.log(format!(
            "weapon: a resource took all our weapons: {} ({} items)",
            status, count
        ));
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        calls: Vec<String>,
        me: Entity,
        on: bool,
        weapons: Vec<u32>,
        ped_id: u32,
        inv: u64,
        add_ok: bool,
        remove_n: i32,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                calls: Vec::new(),
                me: Entity { a: 7, b: 9 },
                on: true,
                weapons: vec![0x2A, 0x99],
                ped_id: 1234,
                inv: 0x5555,
                add_ok: true,
                remove_n: 2,
                logs: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn player_ped(&mut self) -> Entity {
            self.me
        }
        fn wsync_on(&mut self) -> bool {
            self.on
        }
        fn weapon_exists(&mut self, hash: u32) -> bool {
            self.calls.push(format!("exists {}", hash));
            self.weapons.contains(&hash)
        }
        fn ped_id(&mut self, p: Entity) -> u32 {
            self.calls.push(format!("ped_id {} {}", p.a, p.b));
            self.ped_id
        }
        fn inventory_of(&mut self, id: u32) -> u64 {
            self.calls.push(format!("inv {}", id));
            self.inv
        }
        fn add_weapon_item(&mut self, inv: u64, hash: u32, ammo: u32) -> bool {
            self.calls.push(format!("add {} {} {}", inv, hash, ammo));
            self.add_ok
        }
        fn remove_weapon_items(&mut self, p: Entity, inv: u64, hash: u32) -> i32 {
            self.calls
                .push(format!("remove {} {} {} {}", p.a, p.b, inv, hash));
            self.remove_n
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    #[test]
    fn give_weapon_rejects_invalid_wrong_ped_and_sync_off() {
        let mut h = Mock::new();
        h.me = Entity::default();
        let me = h.me;
        assert_eq!(give_weapon(&mut h, me, 0x2A, 30), -2);
        assert!(h.calls.is_empty());

        let mut h = Mock::new();
        assert_eq!(give_weapon(&mut h, Entity { a: 8, b: 9 }, 0x2A, 30), -2);
        assert_eq!(give_weapon(&mut h, Entity { a: 7, b: 10 }, 0x2A, 30), -2);
        h.on = false;
        assert_eq!(give_weapon(&mut h, Entity { a: 7, b: 9 }, 0x2A, 30), -2);
        assert!(h.calls.is_empty());
        assert!(h.logs.is_empty());
    }

    #[test]
    fn give_weapon_unknown_item_returns_minus_one() {
        let mut h = Mock::new();
        assert_eq!(give_weapon(&mut h, Entity { a: 7, b: 9 }, 0x11, 30), -1);
        assert_eq!(h.calls, vec!["exists 17".to_string()]);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn give_weapon_asks_and_logs_when_inventory_adds() {
        let mut h = Mock::new();
        assert_eq!(give_weapon(&mut h, Entity { a: 7, b: 9 }, 0x2A, 30), 1);
        assert_eq!(
            h.calls,
            vec![
                "exists 42".to_string(),
                "ped_id 7 9".to_string(),
                "inv 1234".to_string(),
                "add 21845 42 30".to_string(),
            ]
        );
        assert_eq!(
            h.logs,
            vec!["weapon: a resource gave us 0x0000002A with 30 rounds: asked".to_string()]
        );
    }

    #[test]
    fn give_weapon_refused_and_no_inventory_logs() {
        let mut h = Mock::new();
        h.add_ok = false;
        assert_eq!(give_weapon(&mut h, Entity { a: 7, b: 9 }, 0x2A, 0), 0);
        assert_eq!(
            h.logs,
            vec!["weapon: a resource gave us 0x0000002A with 0 rounds: refused".to_string()]
        );

        let mut h = Mock::new();
        h.inv = 0;
        assert_eq!(give_weapon(&mut h, Entity { a: 7, b: 9 }, 0x2A, 7), 0);
        assert_eq!(
            h.calls,
            vec![
                "exists 42".to_string(),
                "ped_id 7 9".to_string(),
                "inv 1234".to_string(),
            ],
            "no add call without an inventory"
        );
        assert_eq!(
            h.logs,
            vec!["weapon: a resource gave us 0x0000002A with 7 rounds: no inventory".to_string()]
        );
    }

    #[test]
    fn remove_weapon_guards() {
        let mut h = Mock::new();
        h.me = Entity::default();
        let me = h.me;
        assert_eq!(remove_weapon(&mut h, me, 1), -2);
        let mut h = Mock::new();
        assert_eq!(remove_weapon(&mut h, Entity { a: 1, b: 2 }, 1), -2);
        let mut h = Mock::new();
        h.on = false;
        assert_eq!(remove_weapon(&mut h, Entity { a: 7, b: 9 }, 1), -2);
        assert!(h.calls.is_empty());
        assert!(h.logs.is_empty());
    }

    #[test]
    fn remove_weapon_item_statuses_and_counts() {
        let mut h = Mock::new();
        assert_eq!(remove_weapon(&mut h, Entity { a: 7, b: 9 }, 0x99), 2);
        assert_eq!(
            h.calls,
            vec![
                "ped_id 7 9".to_string(),
                "inv 1234".to_string(),
                "remove 7 9 21845 153".to_string(),
            ]
        );
        assert_eq!(
            h.logs,
            vec!["weapon: a resource took 0x00000099 from us: asked (2 items)".to_string()]
        );

        let mut h = Mock::new();
        h.remove_n = 0;
        assert_eq!(remove_weapon(&mut h, Entity { a: 7, b: 9 }, 0x99), 0);
        assert_eq!(
            h.logs,
            vec!["weapon: a resource took 0x00000099 from us: not carried (0 items)".to_string()]
        );

        let mut h = Mock::new();
        h.remove_n = -1;
        assert_eq!(remove_weapon(&mut h, Entity { a: 7, b: 9 }, 0x99), -1);
        assert_eq!(
            h.logs,
            vec!["weapon: a resource took 0x00000099 from us: refused (0 items)".to_string()]
        );
    }

    #[test]
    fn remove_weapon_without_inventory_skips_remove_and_logs_refused() {
        let mut h = Mock::new();
        h.inv = 0;
        h.remove_n = 5;
        assert_eq!(remove_weapon(&mut h, Entity { a: 7, b: 9 }, 0x99), -1);
        assert_eq!(
            h.calls,
            vec!["ped_id 7 9".to_string(), "inv 1234".to_string()]
        );
        assert_eq!(
            h.logs,
            vec!["weapon: a resource took 0x00000099 from us: refused (0 items)".to_string()]
        );
    }

    #[test]
    fn remove_all_weapons_statuses() {
        let mut h = Mock::new();
        h.remove_n = 3;
        assert_eq!(remove_weapon(&mut h, Entity { a: 7, b: 9 }, 0), 3);
        assert_eq!(h.calls.last().unwrap(), "remove 7 9 21845 0");
        assert_eq!(
            h.logs,
            vec!["weapon: a resource took all our weapons: asked (3 items)".to_string()]
        );

        let mut h = Mock::new();
        h.remove_n = 0;
        assert_eq!(remove_weapon(&mut h, Entity { a: 7, b: 9 }, 0), 0);
        assert_eq!(
            h.logs,
            vec!["weapon: a resource took all our weapons: asked (0 items)".to_string()]
        );

        let mut h = Mock::new();
        h.remove_n = -1;
        assert_eq!(remove_weapon(&mut h, Entity { a: 7, b: 9 }, 0), -1);
        assert_eq!(
            h.logs,
            vec!["weapon: a resource took all our weapons: refused (0 items)".to_string()]
        );
    }
}
