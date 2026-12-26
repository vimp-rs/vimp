use crate::scripts::env::{
    TuningEquipment as EnvEquipment, TuningSlot as EnvSlot, TuningSnapshot as EnvSnapshot,
};
use crate::tuning_replica::{Equipment, Slot, Snapshot};
use crate::vehicle_shop::VehicleShop;

fn to_raw_equipment(saved: &EnvEquipment) -> Equipment {
    Equipment {
        model: saved.model,
        kit: saved.kit,
        preset: saved.preset,
        installed: saved.installed.clone(),
    }
}

fn to_raw_snapshot(env: &EnvSnapshot) -> Snapshot {
    Snapshot {
        model: env.equipment.model,
        kit: env.equipment.kit,
        preset: env.equipment.preset,
        installed: env.equipment.installed.clone(),
        pending: env.pending,
        linked_only: env.linked_only.clone(),
        links_known: env.links_known,
        slots: env
            .slots
            .iter()
            .map(|s| Slot {
                hash: s.hash,
                item: s.item,
                options: s.options.clone(),
            })
            .collect(),
    }
}

fn from_raw_snapshot(raw: &Snapshot) -> EnvSnapshot {
    EnvSnapshot {
        equipment: EnvEquipment {
            model: raw.model,
            kit: raw.kit,
            preset: raw.preset,
            installed: raw.installed.clone(),
        },
        pending: raw.pending,
        linked_only: raw.linked_only.clone(),
        links_known: raw.links_known,
        slots: raw
            .slots
            .iter()
            .map(|s| EnvSlot {
                hash: s.hash,
                item: s.item,
                options: s.options.clone(),
            })
            .collect(),
    }
}

pub fn get_tuning<H: crate::vehicle_shop::Host + ?Sized>(
    state: &mut VehicleShop,
    host: &mut H,
    vehicle: u64,
    out: &mut EnvSnapshot,
) -> Option<String> {
    let mut raw = to_raw_snapshot(out);
    match state.get(host, vehicle, &mut raw) {
        Some(err) => Some(err.to_string()),
        None => {
            *out = from_raw_snapshot(&raw);
            None
        }
    }
}

pub fn restore_tuning<H: crate::vehicle_shop::Host + ?Sized>(
    state: &mut VehicleShop,
    host: &mut H,
    vehicle: u64,
    saved: &EnvEquipment,
) -> Option<String> {
    let raw = to_raw_equipment(saved);
    state.restore(host, vehicle, &raw).map(|e| e.to_string())
}

pub fn get_tuning_slot<H: crate::vehicle_shop::Host + ?Sized>(
    state: &mut VehicleShop,
    host: &mut H,
    vehicle: u64,
    slot: u32,
    item: &mut u32,
) -> Option<String> {
    state.get_slot(host, vehicle, slot, item).map(|e| e.to_string())
}

pub fn set_tuning_part<H: crate::vehicle_shop::Host + ?Sized>(
    state: &mut VehicleShop,
    host: &mut H,
    vehicle: u64,
    slot: u32,
    item: u32,
) -> Option<String> {
    state.set_part(host, vehicle, slot, item).map(|e| e.to_string())
}

pub fn tuning_part_slot<H: crate::vehicle_shop::Host + ?Sized>(
    state: &mut VehicleShop,
    host: &mut H,
    item: u32,
) -> u32 {
    state.slot_of(host, item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vehicle_shop::{GameList, Host, K_BUILD, K_GET_ITEM_SLOT};

    struct Mock {
        version: u32,
        faulted: bool,
        vehicle_ok: bool,
        native: bool,
        slot_reply: Option<u32>,
        slot_calls: Vec<(u64, u32)>,
        native_calls: Vec<u64>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                version: K_BUILD,
                faulted: false,
                vehicle_ok: true,
                native: true,
                slot_reply: None,
                slot_calls: Vec::new(),
                native_calls: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn game_base(&mut self) -> u64 {
            0x1400_0000
        }
        fn game_version(&mut self) -> u32 {
            self.version
        }
        fn head_matches(&mut self, _base: u64, _rva: u32) -> bool {
            true
        }
        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
        fn fault(&mut self) -> &'static str {
            self.faulted = true;
            "tuning engine fault"
        }
        fn faulted(&mut self) -> bool {
            self.faulted
        }
        fn now_ms(&mut self) -> u64 {
            1000
        }
        fn vehicle_valid(&mut self, _vehicle: u64) -> bool {
            self.vehicle_ok
        }
        fn vehicle_object(&mut self, _vehicle: u64) -> Option<(u64, u32)> {
            None
        }
        fn does_entity_exist(&mut self, _vehicle: u64) -> bool {
            true
        }
        fn vehicle_model_of(&mut self, _vehicle: u64) -> Option<u64> {
            None
        }
        fn call_look_comp(&mut self, _addr: u64, _id: u32) -> Option<u64> {
            None
        }
        fn remote(&mut self, _copy_net: u16) -> Option<crate::vehicle_shop::Remote> {
            None
        }
        fn shared_vehicle_net(&mut self, _vehicle: u64) -> (u16, bool) {
            (0, false)
        }
        fn net_owner(&mut self, _net: u16) -> Option<u32> {
            None
        }
        fn my_id(&mut self) -> u32 {
            0
        }
        fn read_u8(&mut self, _addr: u64) -> Option<u8> {
            None
        }
        fn read_u32(&mut self, _addr: u64) -> Option<u32> {
            None
        }
        fn read_u64(&mut self, _addr: u64) -> Option<u64> {
            None
        }
        fn read_bytes(&mut self, _addr: u64, _out: &mut [u8]) -> bool {
            false
        }
        fn write_u8(&mut self, _addr: u64, _value: u8) -> bool {
            false
        }
        fn flag_usable(&mut self, _definition: u64) -> Option<bool> {
            None
        }
        fn lock_enter(&mut self, _guard: u64) -> bool {
            false
        }
        fn lock_leave(&mut self, _guard: u64) -> bool {
            false
        }
        fn remove(&mut self, _component: u64, _hash: u32) -> bool {
            false
        }
        fn install(&mut self, _component: u64, _definition: u64, _expand: u8) -> bool {
            false
        }
        fn call_slots(&mut self, _addr: u64, _id: u32, _items: &mut GameList) -> bool {
            false
        }
        fn call_options(
            &mut self,
            _addr: u64,
            _id: u32,
            _slot: u32,
            _items: &mut GameList,
        ) -> bool {
            false
        }
        fn call_free(&mut self, _addr: u64, _data: u64) -> bool {
            false
        }
        fn call_read(&mut self, _addr: u64, _item: &mut u32, _id: u32, _hash: u32) -> bool {
            false
        }
        fn native_exists(&mut self, hash: u64) -> bool {
            self.native_calls.push(hash);
            self.native
        }
        fn fit_mod(&mut self, _vehicle: u64, _item: u32) -> bool {
            false
        }
        fn remove_mod(&mut self, _vehicle: u64, _old: u32) -> bool {
            false
        }
        fn call_get_item_slot(&mut self, hash: u64, item: u32) -> Option<u32> {
            self.slot_calls.push((hash, item));
            self.slot_reply
        }
    }

    #[test]
    fn snapshot_and_equipment_round_trip_all_fields() {
        let env = EnvSnapshot {
            equipment: EnvEquipment {
                model: 0x1122_3344_5566_7788,
                kit: 0xABCD,
                preset: 7,
                installed: vec![1, 2, 3],
            },
            pending: true,
            linked_only: vec![9, 8],
            links_known: true,
            slots: vec![
                EnvSlot {
                    hash: 0xAAAA,
                    item: 0x1111,
                    options: vec![4, 5],
                },
                EnvSlot {
                    hash: 0xBBBB,
                    item: 0,
                    options: Vec::new(),
                },
            ],
        };
        let raw = to_raw_snapshot(&env);
        assert_eq!(raw.model, 0x1122_3344_5566_7788);
        assert_eq!(raw.kit, 0xABCD);
        assert_eq!(raw.preset, 7);
        assert_eq!(raw.installed, vec![1, 2, 3]);
        assert!(raw.pending);
        assert_eq!(raw.linked_only, vec![9, 8]);
        assert!(raw.links_known);
        assert_eq!(
            raw.slots,
            vec![
                Slot {
                    hash: 0xAAAA,
                    item: 0x1111,
                    options: vec![4, 5],
                },
                Slot {
                    hash: 0xBBBB,
                    item: 0,
                    options: Vec::new(),
                },
            ]
        );
        assert_eq!(from_raw_snapshot(&raw), env);
        let eq = to_raw_equipment(&env.equipment);
        assert_eq!(eq.model, 0x1122_3344_5566_7788);
        assert_eq!(eq.kit, 0xABCD);
        assert_eq!(eq.preset, 7);
        assert_eq!(eq.installed, vec![1, 2, 3]);
    }

    #[test]
    fn tuning_queries_forward_open_failures_and_keep_outputs_unchanged() {
        let mut shop = VehicleShop::new();
        let mut h = Mock::new();
        h.vehicle_ok = false;
        let mut out = EnvSnapshot {
            pending: true,
            linked_only: vec![3],
            ..EnvSnapshot::default()
        };
        assert_eq!(
            get_tuning(&mut shop, &mut h, 55, &mut out),
            Some("invalid vehicle".to_string())
        );
        assert!(out.pending);
        assert_eq!(out.linked_only, vec![3]);

        assert_eq!(
            restore_tuning(
                &mut shop,
                &mut h,
                55,
                &EnvEquipment {
                    model: 9,
                    kit: 1,
                    preset: 2,
                    installed: vec![7],
                },
            ),
            Some("invalid vehicle".to_string())
        );
        let mut item = 77;
        assert_eq!(
            get_tuning_slot(&mut shop, &mut h, 55, 3, &mut item),
            Some("invalid vehicle".to_string())
        );
        assert_eq!(item, 77);
        assert_eq!(
            set_tuning_part(&mut shop, &mut h, 55, 3, 9),
            Some("invalid vehicle".to_string())
        );

        let mut h = Mock::new();
        h.version = K_BUILD + 1;
        assert_eq!(
            get_tuning(&mut shop, &mut h, 55, &mut out),
            Some("unverified game build".to_string())
        );

        let mut h = Mock::new();
        h.faulted = true;
        assert_eq!(
            get_tuning(&mut shop, &mut h, 55, &mut out),
            Some("tuning disabled after engine fault".to_string())
        );
    }

    #[test]
    fn tuning_part_slot_checks_gates_and_native_results() {
        let mut shop = VehicleShop::new();
        let mut h = Mock::new();
        assert_eq!(tuning_part_slot(&mut shop, &mut h, 0), 0);
        assert!(h.native_calls.is_empty());

        h.version = K_BUILD + 1;
        assert_eq!(tuning_part_slot(&mut shop, &mut h, 0x1234), 0);
        assert!(h.native_calls.is_empty());

        let mut h = Mock::new();
        h.native = false;
        assert_eq!(tuning_part_slot(&mut shop, &mut h, 0x1234), 0);
        assert_eq!(h.native_calls, vec![K_GET_ITEM_SLOT]);
        assert!(h.slot_calls.is_empty());

        let mut h = Mock::new();
        h.slot_reply = Some(12);
        assert_eq!(tuning_part_slot(&mut shop, &mut h, 0x1234), 12);
        assert_eq!(h.slot_calls, vec![(K_GET_ITEM_SLOT, 0x1234)]);

        let mut h = Mock::new();
        h.slot_reply = Some(u32::MAX);
        assert_eq!(tuning_part_slot(&mut shop, &mut h, 0x1234), 0);

        let mut h = Mock::new();
        h.slot_reply = Some(0);
        assert_eq!(tuning_part_slot(&mut shop, &mut h, 0x1234), 0);

        let mut h = Mock::new();
        h.slot_reply = None;
        assert_eq!(tuning_part_slot(&mut shop, &mut h, 0x1234), 0);
        assert!(h.faulted);
    }
}
