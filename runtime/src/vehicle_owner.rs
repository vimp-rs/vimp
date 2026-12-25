use crate::wire;
use std::collections::{BTreeMap, BTreeSet};

pub const K_RECLAIM_MS: u64 = 4000;
pub const K_KIND_HELLO_PLATES: u8 = 64;
pub const K_KIND_HELLO_BLANK_PLATES: u8 = 76;
pub const K_HELLO_VEHICLES: u8 = 10;
pub const K_OWNER: u8 = 11;
pub const K_SEAT: u8 = 13;
pub const K_SEAT_REQUEST: u8 = 12;
pub const K_HELLO_VEH_HITS: u8 = 68;
pub const K_VEH_HIT: u8 = 69;
pub const K_VEHICLES_PARK: u8 = 1;
pub const K_VEHICLES_PUSH: u8 = 2;
pub const K_VEHICLES_RAM: u8 = 4;

pub trait Host {
    fn log(&mut self, line: String);
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VehInfo {
    pub owner: u16,
    pub epoch: u16,
    pub seats: BTreeMap<i8, u16>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reclaim {
    pub local: u16,
    pub since: u64,
}

pub fn owner_reason(r: u8) -> &'static str {
    match r {
        1 => "its new driver",
        2 => "its driver got out: the nearest",
        3 => "its owner left",
        4 => "the last one sent no pose of it",
        5 => "its owner left it parked",
        6 => "another player is near it and its owner is far",
        7 => "a player pushes it",
        _ => "as it is",
    }
}

pub fn veh_info_text(
    net: u16,
    srv_vehicles: bool,
    infos: &BTreeMap<u16, VehInfo>,
) -> String {
    let f = match infos.get(&net) {
        Some(f) => f,
        None => {
            return if srv_vehicles {
                "owner ?".to_string()
            } else {
                "owner fixed (older server)".to_string()
            };
        }
    };
    let mut t = format!(
        "owner {} epoch {}",
        if f.owner != 0 {
            format!("#{}", f.owner)
        } else {
            "server".to_string()
        },
        f.epoch
    );
    for (seat, p) in &f.seats {
        t.push_str(&format!(" | seat {}: #{}", seat, p));
    }
    t
}

pub fn claim_item(local: u16) -> wire::Item {
    let mut item = wire::Item::default();
    item.kind = wire::ITEM_CLAIM;
    item.local = local;
    item.entity_kind = wire::ENTITY_VEHICLE;
    item
}

pub fn claim_anew(sender: &mut wire::RelSend, local: u16) {
    sender.push(claim_item(local));
}

pub fn send_blob(sender: &mut wire::RelSend, kind: u8, body: &[u8]) {
    let mut off = 0usize;
    loop {
        let n = wire::K_MAX_DATA.min(body.len() - off);
        let mut item = wire::Item::default();
        item.kind = wire::ITEM_BLOB;
        item.blob_kind = kind;
        item.more = if off + n < body.len() { 1 } else { 0 };
        item.data.extend_from_slice(&body[off..off + n]);
        sender.push(item);
        off += n;
        if off >= body.len() {
            break;
        }
    }
}

pub fn ask_wheel(sender: &mut wire::RelSend, net: u16) {
    let body = [
        (net & 0xFF) as u8,
        (net >> 8) as u8,
        (-1i8) as u8,
        1u8,
    ];
    send_blob(sender, K_SEAT_REQUEST, &body);
}

pub fn reclaim_step<H: Host>(
    host: &mut H,
    reclaim: &mut BTreeMap<u16, Reclaim>,
    my_vehicles: &BTreeSet<u16>,
    sender: &mut wire::RelSend,
    now: u64,
) {
    let keys: Vec<u16> = reclaim.keys().copied().collect();
    for entity in keys {
        let since = match reclaim.get(&entity) {
            Some(entry) => entry.since,
            None => continue,
        };
        if now.wrapping_sub(since) < K_RECLAIM_MS {
            continue;
        }
        let entry = reclaim.remove(&entity).unwrap();
        if my_vehicles.contains(&entry.local) {
            host.log(format!(
                "our vehicle {}: entity {} did not come back in {} ms: claimed anew",
                entry.local, entity, K_RECLAIM_MS
            ));
            claim_anew(sender, entry.local);
        }
    }
}

pub fn rd16(b: &[u8], at: usize) -> u16 {
    (u16::from(b[at]) | (u16::from(b[at + 1]) << 8)) as u16
}

pub fn hello_vehicle_flags(b: &[u8]) -> (bool, bool, bool) {
    let v = b.first().copied().unwrap_or(0);
    let parks = !b.is_empty() && (v & K_VEHICLES_PARK) != 0;
    let pushes = !b.is_empty() && (v & K_VEHICLES_PUSH) != 0;
    let rams = pushes && (v & K_VEHICLES_RAM) != 0;
    (parks, pushes, rams)
}

pub fn hello_vehicle_line(parks: bool, pushes: bool) -> String {
    format!(
        "owner: the server hands vehicles over and checks seats{}{}",
        if parks {
            ", and keeps cars we leave parked"
        } else {
            ""
        },
        if pushes {
            ", and gives a car no one drives to whoever pushes it"
        } else {
            ""
        }
    )
}

pub fn parse_owner(data: &[u8]) -> Option<(u16, u16, u16, u8)> {
    if data.len() < 7 {
        return None;
    }
    Some((rd16(data, 0), rd16(data, 2), rd16(data, 4), data[6]))
}

pub fn parse_seat(data: &[u8]) -> Option<(u16, i8, u16, u8)> {
    if data.len() < 6 {
        return None;
    }
    Some((
        rd16(data, 0),
        data[2] as i8,
        rd16(data, 3),
        data[5],
    ))
}

pub fn parse_veh_hit(data: &[u8]) -> Option<(u16, u8, u8)> {
    if data.len() < 4 {
        return None;
    }
    Some((rd16(data, 0), data[2], data[3]))
}

pub fn owner_log_line(net: u16, owner: u16, epoch: u16, reason: u8) -> String {
    let who = if owner != 0 {
        format!("#{}", owner)
    } else {
        "the server".to_string()
    };
    format!(
        "owner: vehicle {} -> {} (epoch {}: {})",
        net,
        who,
        epoch,
        owner_reason(reason)
    )
}

pub fn seat_refused_line(seat: i8, net: u16, player: u16, result: u8) -> String {
    let why = match result {
        1 => "taken",
        2 => "too far from it",
        _ => "no such vehicle",
    };
    let by = if player != 0 {
        format!(" (by #{})", player)
    } else {
        String::new()
    };
    format!(
        "seat: seat {} of vehicle {} refused: {}{}",
        seat, net, why, by
    )
}

pub fn seat_jacked_line(player: u16, seat: i8, net: u16) -> String {
    format!(
        "seat: player {} took our seat {} of vehicle {} (a jack): we get out",
        player, seat, net
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        logs: Vec<String>,
    }

    impl Host for Mock {
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn pushed(sender: &wire::RelSend) -> Vec<wire::Item> {
        sender
            .pending
            .values()
            .map(|(item, _)| item.clone())
            .collect()
    }

    #[test]
    fn owner_reasons_match_all_cases() {
        assert_eq!(owner_reason(1), "its new driver");
        assert_eq!(owner_reason(2), "its driver got out: the nearest");
        assert_eq!(owner_reason(3), "its owner left");
        assert_eq!(owner_reason(4), "the last one sent no pose of it");
        assert_eq!(owner_reason(5), "its owner left it parked");
        assert_eq!(
            owner_reason(6),
            "another player is near it and its owner is far"
        );
        assert_eq!(owner_reason(7), "a player pushes it");
        assert_eq!(owner_reason(0), "as it is");
        assert_eq!(owner_reason(99), "as it is");
    }

    #[test]
    fn veh_info_text_absent_present_and_seats() {
        let mut infos = BTreeMap::new();
        assert_eq!(
            veh_info_text(7, false, &infos),
            "owner fixed (older server)"
        );
        assert_eq!(veh_info_text(7, true, &infos), "owner ?");
        infos.insert(
            7,
            VehInfo {
                owner: 0,
                epoch: 3,
                seats: BTreeMap::new(),
            },
        );
        assert_eq!(veh_info_text(7, true, &infos), "owner server epoch 3");
        let mut seats = BTreeMap::new();
        seats.insert(-1i8, 4u16);
        seats.insert(2i8, 9u16);
        infos.insert(
            7,
            VehInfo {
                owner: 4,
                epoch: 12,
                seats,
            },
        );
        assert_eq!(
            veh_info_text(7, true, &infos),
            "owner #4 epoch 12 | seat -1: #4 | seat 2: #9"
        );
    }

    #[test]
    fn claim_item_pushes_claim_with_local_and_vehicle_kind() {
        let mut sender = wire::RelSend::default();
        claim_anew(&mut sender, 42);
        let items = pushed(&sender);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, wire::ITEM_CLAIM);
        assert_eq!(items[0].local, 42);
        assert_eq!(items[0].entity_kind, wire::ENTITY_VEHICLE);
        assert_eq!(items[0].data, Vec::<u8>::new());
    }

    #[test]
    fn send_blob_splits_at_max_data_and_marks_more() {
        let mut sender = wire::RelSend::default();
        send_blob(&mut sender, 5, &[]);
        let items = pushed(&sender);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].blob_kind, 5);
        assert_eq!(items[0].more, 0);
        assert!(items[0].data.is_empty());

        let mut sender = wire::RelSend::default();
        let body: Vec<u8> = (0..450).map(|i| (i % 251) as u8).collect();
        send_blob(&mut sender, 9, &body);
        let items = pushed(&sender);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].data.len(), 200);
        assert_eq!(items[0].more, 1);
        assert_eq!(items[1].data.len(), 200);
        assert_eq!(items[1].more, 1);
        assert_eq!(items[2].data.len(), 50);
        assert_eq!(items[2].more, 0);
        for item in &items {
            assert_eq!(item.kind, wire::ITEM_BLOB);
            assert_eq!(item.blob_kind, 9);
        }
        let joined: Vec<u8> = items.iter().flat_map(|i| i.data.clone()).collect();
        assert_eq!(joined, body);

        let mut sender = wire::RelSend::default();
        send_blob(&mut sender, 1, &vec![7u8; 200]);
        let items = pushed(&sender);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].more, 0);
        assert_eq!(items[0].data.len(), 200);
    }

    #[test]
    fn ask_wheel_sends_network_id_and_driver_seat() {
        let mut sender = wire::RelSend::default();
        ask_wheel(&mut sender, 0x1234);
        let items = pushed(&sender);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].blob_kind, K_SEAT_REQUEST);
        assert_eq!(items[0].data, vec![0x34, 0x12, 0xFF, 0x01]);
        assert_eq!(items[0].more, 0);
    }

    #[test]
    fn reclaim_step_times_out_and_claims_only_owned_locals() {
        let mut host = Mock { logs: Vec::new() };
        let mut sender = wire::RelSend::default();
        let mut reclaim = BTreeMap::new();
        reclaim.insert(100u16, Reclaim { local: 1, since: 1000 });
        reclaim.insert(200u16, Reclaim { local: 2, since: 2000 });
        reclaim.insert(300u16, Reclaim { local: 7, since: 5000 });
        let mut mine = BTreeSet::new();
        mine.insert(7u16);

        reclaim_step(&mut host, &mut reclaim, &mine, &mut sender, 5000);
        assert!(!reclaim.contains_key(&100));
        assert!(reclaim.contains_key(&200));
        assert!(reclaim.contains_key(&300));
        assert!(sender.pending.is_empty());
        assert!(host.logs.is_empty());

        reclaim_step(&mut host, &mut reclaim, &mine, &mut sender, 9000);
        assert!(reclaim.is_empty());
        assert_eq!(
            host.logs,
            vec!["our vehicle 7: entity 300 did not come back in 4000 ms: claimed anew"]
        );
        let items = pushed(&sender);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, wire::ITEM_CLAIM);
        assert_eq!(items[0].local, 7);

        let mut host = Mock { logs: Vec::new() };
        let mut sender = wire::RelSend::default();
        let mut reclaim = BTreeMap::new();
        reclaim.insert(1u16, Reclaim { local: 1, since: 1000 });
        reclaim_step(&mut host, &mut reclaim, &BTreeSet::new(), &mut sender, 5000);
        assert!(reclaim.is_empty());
        assert!(host.logs.is_empty());
        assert!(sender.pending.is_empty());
    }

    #[test]
    fn blob_parsers_and_rd16_rules() {
        assert_eq!(rd16(&[0x34, 0x12], 0), 0x1234);
        assert_eq!(rd16(&[9, 0x34, 0x12], 1), 0x1234);
        assert_eq!(parse_owner(&[1, 2, 3, 4, 5, 0, 9]), Some((0x0201, 0x0403, 5, 9)));
        assert_eq!(parse_owner(&[1, 2, 3, 4, 5, 0]), None);
        assert_eq!(
            parse_seat(&[0x10, 0, 0xFF, 0x22, 0, 4, 9]),
            Some((0x0010, -1, 0x0022, 4))
        );
        assert_eq!(parse_seat(&[0; 5]), None);
        assert_eq!(parse_veh_hit(&[5, 0, 2, 3]), Some((5, 2, 3)));
        assert_eq!(parse_veh_hit(&[5, 0, 2]), None);
    }

    #[test]
    fn hello_vehicle_flags_and_line() {
        assert_eq!(hello_vehicle_flags(&[]), (false, false, false));
        assert_eq!(hello_vehicle_flags(&[0]), (false, false, false));
        assert_eq!(hello_vehicle_flags(&[1]), (true, false, false));
        assert_eq!(hello_vehicle_flags(&[2]), (false, true, false));
        assert_eq!(hello_vehicle_flags(&[6]), (false, true, true));
        assert_eq!(hello_vehicle_flags(&[7]), (true, true, true));
        assert_eq!(hello_vehicle_flags(&[4]), (false, false, false));
        assert_eq!(
            hello_vehicle_line(false, false),
            "owner: the server hands vehicles over and checks seats"
        );
        assert_eq!(
            hello_vehicle_line(true, false),
            "owner: the server hands vehicles over and checks seats, and keeps cars we leave parked"
        );
        assert_eq!(
            hello_vehicle_line(false, true),
            "owner: the server hands vehicles over and checks seats, and gives a car no one drives to whoever pushes it"
        );
        assert_eq!(
            hello_vehicle_line(true, true),
            "owner: the server hands vehicles over and checks seats, and keeps cars we leave parked, and gives a car no one drives to whoever pushes it"
        );
    }

    #[test]
    fn owner_seat_and_jack_log_lines() {
        assert_eq!(
            owner_log_line(12, 5, 3, 2),
            "owner: vehicle 12 -> #5 (epoch 3: its driver got out: the nearest)"
        );
        assert_eq!(
            owner_log_line(12, 0, 1, 0),
            "owner: vehicle 12 -> the server (epoch 1: as it is)"
        );
        assert_eq!(
            seat_refused_line(-1, 30, 9, 1),
            "seat: seat -1 of vehicle 30 refused: taken (by #9)"
        );
        assert_eq!(
            seat_refused_line(2, 30, 0, 2),
            "seat: seat 2 of vehicle 30 refused: too far from it"
        );
        assert_eq!(
            seat_refused_line(0, 30, 0, 3),
            "seat: seat 0 of vehicle 30 refused: no such vehicle"
        );
        assert_eq!(
            seat_jacked_line(8, -1, 30),
            "seat: player 8 took our seat -1 of vehicle 30 (a jack): we get out"
        );
    }
}
