use crate::vehicle_owner::{self, VehInfo};
use crate::wire;
use std::collections::BTreeMap;

pub const K_SEAT_JACKED: u8 = 4;

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn remote_name(&mut self, player: u16) -> Option<String>;
    fn log(&mut self, line: String);
    fn chat_note(&mut self, tag: &str, text: &str);
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SeatAsk {
    pub net: u16,
    pub seat: i8,
    pub at: u64,
    pub refused: bool,
    pub refused_at: u64,
    pub jack: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Jacked {
    pub net: u16,
    pub seat: i8,
    pub by: u16,
    pub due: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MyVehicleRef {
    pub veh: u64,
    pub net: u16,
    pub model_sent: bool,
}

#[derive(Clone, Debug, Default)]
pub struct VehicleSeatState {
    pub veh_info: BTreeMap<u16, VehInfo>,
    pub my_vehicles: BTreeMap<u16, MyVehicleRef>,
    pub seat_ask: SeatAsk,
    pub jacked: Jacked,
}

pub fn on_seat<H: Host>(
    host: &mut H,
    st: &mut VehicleSeatState,
    sender: &mut wire::RelSend,
    net: u16,
    seat: i8,
    player: u16,
    result: u8,
    now: u64,
) {
    if result == K_SEAT_JACKED {
        st.jacked = Jacked {
            net,
            seat,
            by: player,
            due: true,
        };
        host.log(format!(
            "seat: player {} took our seat {} of vehicle {} (a jack): we get out",
            player, seat, net
        ));
        let who = match host.remote_name(player) {
            Some(name) => name,
            None => format!("#{}", player),
        };
        host.chat_note("seat", &format!("{} took your seat", who));
        return;
    }
    if result != 0 {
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
        host.log(format!(
            "seat: seat {} of vehicle {} refused: {}{}",
            seat, net, why, by
        ));
        if net == st.seat_ask.net && seat == st.seat_ask.seat {
            st.seat_ask.refused = true;
            st.seat_ask.refused_at = now;
        }
        if seat == -1 {
            let my = host.my_id() as u16;
            let locals: Vec<u16> = st.my_vehicles.keys().copied().collect();
            for local in locals {
                let mv_net = match st.my_vehicles.get(&local) {
                    Some(mv) => mv.net,
                    None => continue,
                };
                if mv_net != net {
                    continue;
                }
                let owner = st.veh_info.entry(net).or_default().owner;
                if owner == my {
                    continue;
                }
                host.log(format!(
                    "our vehicle {}: entity {} refused us: claimed anew",
                    local, net
                ));
                if let Some(mv) = st.my_vehicles.get_mut(&local) {
                    mv.net = 0;
                    mv.model_sent = false;
                }
                vehicle_owner::claim_anew(sender, local);
            }
        }
        host.chat_note("seat", &format!("that seat is {}", why));
        return;
    }
    let vi = st.veh_info.entry(net).or_default();
    if player != 0 {
        vi.seats.insert(seat, player);
    } else {
        vi.seats.remove(&seat);
    }
    host.log(format!(
        "seat: vehicle {} seat {}: {}",
        net,
        seat,
        if player != 0 {
            format!("#{}", player)
        } else {
            "free".to_string()
        }
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        my_id: i32,
        names: BTreeMap<u16, String>,
        logs: Vec<String>,
        notes: Vec<(String, String)>,
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn remote_name(&mut self, player: u16) -> Option<String> {
            self.names.get(&player).cloned()
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn chat_note(&mut self, tag: &str, text: &str) {
            self.notes.push((tag.to_string(), text.to_string()));
        }
    }

    fn mock() -> Mock {
        Mock {
            my_id: 7,
            names: BTreeMap::new(),
            logs: Vec::new(),
            notes: Vec::new(),
        }
    }

    #[test]
    fn jack_sets_state_logs_and_uses_remote_name_or_number() {
        let mut h = mock();
        let mut st = VehicleSeatState::default();
        let mut sender = wire::RelSend::default();
        h.names.insert(12, "Bob".to_string());
        on_seat(&mut h, &mut st, &mut sender, 30, 2, 12, 4, 500);
        assert_eq!(
            st.jacked,
            Jacked {
                net: 30,
                seat: 2,
                by: 12,
                due: true
            }
        );
        assert_eq!(
            h.logs,
            vec!["seat: player 12 took our seat 2 of vehicle 30 (a jack): we get out"]
        );
        assert_eq!(
            h.notes,
            vec![("seat".to_string(), "Bob took your seat".to_string())]
        );

        on_seat(&mut h, &mut st, &mut sender, 31, -1, 55, 4, 501);
        assert_eq!(st.jacked.by, 55);
        assert_eq!(
            h.notes[1],
            ("seat".to_string(), "#55 took your seat".to_string())
        );
        assert!(sender.pending.is_empty());
    }

    #[test]
    fn refusal_logs_and_marks_matching_recent_ask() {
        let mut h = mock();
        let mut st = VehicleSeatState::default();
        let mut sender = wire::RelSend::default();
        st.seat_ask = SeatAsk {
            net: 40,
            seat: 1,
            at: 100,
            refused: false,
            refused_at: 0,
            jack: false,
        };
        on_seat(&mut h, &mut st, &mut sender, 40, 1, 0, 1, 800);
        assert_eq!(h.logs[0], "seat: seat 1 of vehicle 40 refused: taken");
        assert!(st.seat_ask.refused);
        assert_eq!(st.seat_ask.refused_at, 800);
        assert_eq!(
            h.notes[0],
            ("seat".to_string(), "that seat is taken".to_string())
        );

        on_seat(&mut h, &mut st, &mut sender, 40, 1, 9, 2, 900);
        assert_eq!(
            h.logs[1],
            "seat: seat 1 of vehicle 40 refused: too far from it (by #9)"
        );
        assert_eq!(st.seat_ask.refused_at, 900);
        assert_eq!(
            h.notes[1],
            ("seat".to_string(), "that seat is too far from it".to_string())
        );

        on_seat(&mut h, &mut st, &mut sender, 40, 2, 9, 3, 950);
        assert_eq!(
            h.logs[2],
            "seat: seat 2 of vehicle 40 refused: no such vehicle (by #9)"
        );
        assert_eq!(
            h.notes[2],
            ("seat".to_string(), "that seat is no such vehicle".to_string())
        );
        assert_eq!(st.seat_ask.refused_at, 900);

        st.seat_ask = SeatAsk {
            net: 41,
            seat: 1,
            at: 100,
            refused: false,
            refused_at: 0,
            jack: false,
        };
        on_seat(&mut h, &mut st, &mut sender, 40, 1, 0, 1, 1000);
        assert!(!st.seat_ask.refused);
        assert_eq!(st.seat_ask.refused_at, 0);
    }

    #[test]
    fn refused_wheel_claims_matching_owned_vehicle_anew() {
        let mut h = mock();
        let mut st = VehicleSeatState::default();
        let mut sender = wire::RelSend::default();
        st.veh_info.insert(
            50,
            VehInfo {
                owner: 9,
                epoch: 2,
                seats: BTreeMap::new(),
            },
        );
        st.my_vehicles.insert(
            3,
            MyVehicleRef {
                veh: 0xABC,
                net: 50,
                model_sent: true,
            },
        );
        st.my_vehicles.insert(
            4,
            MyVehicleRef {
                veh: 0xDEF,
                net: 51,
                model_sent: true,
            },
        );
        on_seat(&mut h, &mut st, &mut sender, 50, -1, 0, 2, 1200);
        assert_eq!(
            h.logs,
            vec![
                "seat: seat -1 of vehicle 50 refused: too far from it",
                "our vehicle 3: entity 50 refused us: claimed anew"
            ]
        );
        let mv = st.my_vehicles.get(&3).unwrap();
        assert_eq!(mv.net, 0);
        assert!(!mv.model_sent);
        let mv4 = st.my_vehicles.get(&4).unwrap();
        assert_eq!(mv4.net, 51);
        assert!(mv4.model_sent);
        assert_eq!(sender.pending.len(), 1);
        let item = &sender.pending.values().next().unwrap().0;
        assert_eq!(item.kind, wire::ITEM_CLAIM);
        assert_eq!(item.local, 3);
        assert_eq!(item.entity_kind, wire::ENTITY_VEHICLE);
        assert_eq!(st.veh_info[&50].owner, 9);
    }

    #[test]
    fn refused_wheel_skips_owner_is_us_and_matching_net_only() {
        let mut h = mock();
        let mut st = VehicleSeatState::default();
        let mut sender = wire::RelSend::default();
        st.veh_info.insert(
            60,
            VehInfo {
                owner: 7,
                epoch: 1,
                seats: BTreeMap::new(),
            },
        );
        st.my_vehicles.insert(
            1,
            MyVehicleRef {
                veh: 1,
                net: 60,
                model_sent: true,
            },
        );
        st.my_vehicles.insert(
            2,
            MyVehicleRef {
                veh: 2,
                net: 62,
                model_sent: true,
            },
        );
        on_seat(&mut h, &mut st, &mut sender, 60, -1, 0, 2, 10);
        assert_eq!(h.logs.len(), 1);
        assert_eq!(
            h.logs[0],
            "seat: seat -1 of vehicle 60 refused: too far from it"
        );
        assert_eq!(st.my_vehicles[&2].net, 62);
        assert!(sender.pending.is_empty());

        on_seat(&mut h, &mut st, &mut sender, 61, -1, 0, 2, 10);
        assert!(!st.veh_info.contains_key(&61));
        assert_eq!(st.my_vehicles[&2].net, 62);

        st.veh_info.get_mut(&60).unwrap().owner = 8;
        on_seat(&mut h, &mut st, &mut sender, 60, -1, 0, 2, 11);
        assert_eq!(
            h.logs[3],
            "our vehicle 1: entity 60 refused us: claimed anew"
        );
        assert_eq!(sender.pending.len(), 1);
        assert_eq!(sender.pending.values().next().unwrap().0.local, 1);
    }

    #[test]
    fn accepted_seat_sets_and_clears_slot() {
        let mut h = mock();
        let mut st = VehicleSeatState::default();
        let mut sender = wire::RelSend::default();
        st.veh_info.insert(
            70,
            VehInfo {
                owner: 5,
                epoch: 3,
                seats: BTreeMap::new(),
            },
        );
        on_seat(&mut h, &mut st, &mut sender, 70, 2, 9, 0, 10);
        let vi = &st.veh_info[&70];
        assert_eq!(vi.owner, 5);
        assert_eq!(vi.epoch, 3);
        assert_eq!(vi.seats.get(&2), Some(&9));
        assert_eq!(h.logs[0], "seat: vehicle 70 seat 2: #9");

        on_seat(&mut h, &mut st, &mut sender, 70, 2, 0, 0, 11);
        assert!(st.veh_info[&70].seats.is_empty());
        assert_eq!(h.logs[1], "seat: vehicle 70 seat 2: free");
        assert_eq!(h.logs.len(), 2);
        assert!(h.notes.is_empty());
        assert!(sender.pending.is_empty());
    }
}
