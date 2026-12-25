use crate::vehicle_owner::{self, VehInfo};
use std::collections::BTreeMap;

pub const K_KIND_HELLO_PLATES: u8 = 64;
pub const K_KIND_HELLO_BLANK_PLATES: u8 = 76;
pub const K_KIND_HELLO_VEHICLES: u8 = 10;
pub const K_KIND_OWNER: u8 = 11;
pub const K_KIND_SEAT: u8 = 13;
pub const K_KIND_HELLO_VEH_HITS: u8 = 68;
pub const K_KIND_VEH_HIT: u8 = 69;
pub const K_HELLO_VEH_HITS_LINE: &str =
    "veh hits: the server passes windows and tyres we break on a car to its owner";

pub trait Host {
    fn log(&mut self, line: String);
    fn plates_ready(&mut self);
    fn plates_blanks_ready(&mut self);
    fn vsync_on_hit(&mut self, net: u16, windows: u8, tyres: u8);
    fn tuningsync_handover(&mut self, net: u16, epoch: u16, now: u64);
    fn deformationsync_handover(&mut self, net: u16, epoch: u16, now: u64);
    fn npcsync_on_owner(&mut self, net: u16, owner: u16) -> bool;
    fn trafficsync_on_owner(&mut self, net: u16, owner: u16) -> bool;
    fn on_owner(&mut self, net: u16, owner: u16, epoch: u16, reason: u8, now: u64);
    fn on_seat(&mut self, net: u16, seat: i8, player: u16, result: u8, now: u64);
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VehicleBlobState {
    pub srv_vehicles: bool,
    pub srv_parks: bool,
    pub srv_pushes: bool,
    pub srv_rams: bool,
    pub srv_veh_hits: bool,
    pub net_owner: BTreeMap<u16, u16>,
    pub deferred: BTreeMap<u16, u16>,
    pub veh_info: BTreeMap<u16, VehInfo>,
}

pub fn vehicle_blob<H: Host>(
    host: &mut H,
    st: &mut VehicleBlobState,
    kind: u8,
    b: &[u8],
    now: u64,
) -> bool {
    if kind == K_KIND_HELLO_PLATES {
        if b.is_empty() {
            host.plates_ready();
        }
        return true;
    }
    if kind == K_KIND_HELLO_BLANK_PLATES {
        if b.is_empty() {
            host.plates_blanks_ready();
        }
        return true;
    }
    if kind == K_KIND_HELLO_VEHICLES {
        let (parks, pushes, rams) = vehicle_owner::hello_vehicle_flags(b);
        if !st.srv_vehicles {
            host.log(vehicle_owner::hello_vehicle_line(parks, pushes));
        }
        st.srv_vehicles = true;
        st.srv_parks = parks;
        st.srv_pushes = pushes;
        st.srv_rams = rams;
        return true;
    }
    if kind == K_KIND_HELLO_VEH_HITS {
        if b.is_empty() && !st.srv_veh_hits {
            host.log(K_HELLO_VEH_HITS_LINE.to_string());
        }
        if b.is_empty() {
            st.srv_veh_hits = true;
        }
        return true;
    }
    if kind == K_KIND_VEH_HIT {
        if let Some((net, windows, tyres)) = vehicle_owner::parse_veh_hit(b) {
            host.vsync_on_hit(net, windows, tyres);
        }
        return true;
    }
    if kind == K_KIND_OWNER {
        if let Some((net, owner, epoch, reason)) = vehicle_owner::parse_owner(b) {
            st.deferred.remove(&net);
            st.net_owner.insert(net, owner);
            host.tuningsync_handover(net, epoch, now);
            host.deformationsync_handover(net, epoch, now);
            if host.npcsync_on_owner(net, owner) {
                return true;
            }
            if host.trafficsync_on_owner(net, owner) {
                return true;
            }
            host.on_owner(net, owner, epoch, reason, now);
        }
        return true;
    }
    if kind == K_KIND_SEAT {
        if let Some((net, seat, player, result)) = vehicle_owner::parse_seat(b) {
            host.on_seat(net, seat, player, result, now);
        }
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        npc: bool,
        traffic: bool,
        calls: Vec<String>,
    }

    impl Host for Mock {
        fn log(&mut self, line: String) {
            self.calls.push(format!("log {}", line));
        }
        fn plates_ready(&mut self) {
            self.calls.push("plates_ready".to_string());
        }
        fn plates_blanks_ready(&mut self) {
            self.calls.push("plates_blanks_ready".to_string());
        }
        fn vsync_on_hit(&mut self, net: u16, windows: u8, tyres: u8) {
            self.calls.push(format!("hit {} {} {}", net, windows, tyres));
        }
        fn tuningsync_handover(&mut self, net: u16, epoch: u16, now: u64) {
            self.calls.push(format!("tuning {} {} {}", net, epoch, now));
        }
        fn deformationsync_handover(&mut self, net: u16, epoch: u16, now: u64) {
            self.calls.push(format!("deform {} {} {}", net, epoch, now));
        }
        fn npcsync_on_owner(&mut self, net: u16, owner: u16) -> bool {
            self.calls.push(format!("npc_owner {} {}", net, owner));
            self.npc
        }
        fn trafficsync_on_owner(&mut self, net: u16, owner: u16) -> bool {
            self.calls.push(format!("traffic_owner {} {}", net, owner));
            self.traffic
        }
        fn on_owner(&mut self, net: u16, owner: u16, epoch: u16, reason: u8, now: u64) {
            self.calls
                .push(format!("owner {} {} {} {} {}", net, owner, epoch, reason, now));
        }
        fn on_seat(&mut self, net: u16, seat: i8, player: u16, result: u8, now: u64) {
            self.calls
                .push(format!("seat {} {} {} {} {}", net, seat, player, result, now));
        }
    }

    fn mock() -> Mock {
        Mock {
            npc: false,
            traffic: false,
            calls: Vec::new(),
        }
    }

    #[test]
    fn plate_hellos_require_empty_body() {
        let mut h = mock();
        let mut st = VehicleBlobState::default();
        assert!(vehicle_blob(&mut h, &mut st, 64, &[], 1));
        assert!(vehicle_blob(&mut h, &mut st, 64, &[1], 1));
        assert!(vehicle_blob(&mut h, &mut st, 76, &[], 2));
        assert!(vehicle_blob(&mut h, &mut st, 76, &[2], 2));
        assert_eq!(h.calls, vec!["plates_ready", "plates_blanks_ready"]);
    }

    #[test]
    fn hello_vehicles_logs_once_and_tracks_flags() {
        let mut h = mock();
        let mut st = VehicleBlobState::default();
        assert!(vehicle_blob(&mut h, &mut st, 10, &[1 | 2 | 4], 5));
        assert!(st.srv_vehicles);
        assert!(st.srv_parks);
        assert!(st.srv_pushes);
        assert!(st.srv_rams);
        assert_eq!(
            h.calls,
            vec![
                "log owner: the server hands vehicles over and checks seats, and keeps cars we leave parked, and gives a car no one drives to whoever pushes it"
            ]
        );
        assert!(vehicle_blob(&mut h, &mut st, 10, &[4], 6));
        assert!(!st.srv_parks);
        assert!(!st.srv_pushes);
        assert!(!st.srv_rams);
        assert_eq!(h.calls.len(), 1);
        assert!(vehicle_blob(&mut h, &mut st, 10, &[], 7));
        assert_eq!(h.calls.len(), 1);

        let mut h2 = mock();
        let mut st2 = VehicleBlobState::default();
        assert!(vehicle_blob(&mut h2, &mut st2, 10, &[2], 8));
        assert!(st2.srv_pushes);
        assert!(!st2.srv_rams);
        assert_eq!(
            h2.calls[0],
            "log owner: the server hands vehicles over and checks seats, and gives a car no one drives to whoever pushes it"
        );
    }

    #[test]
    fn veh_hits_hello_and_hits_are_dispatched() {
        let mut h = mock();
        let mut st = VehicleBlobState::default();
        assert!(vehicle_blob(&mut h, &mut st, 68, &[1], 1));
        assert!(!st.srv_veh_hits);
        assert!(h.calls.is_empty());
        assert!(vehicle_blob(&mut h, &mut st, 68, &[], 2));
        assert!(st.srv_veh_hits);
        assert_eq!(
            h.calls,
            vec!["log veh hits: the server passes windows and tyres we break on a car to its owner"]
        );
        assert!(vehicle_blob(&mut h, &mut st, 68, &[], 3));
        assert_eq!(h.calls.len(), 1);

        assert!(vehicle_blob(&mut h, &mut st, 69, &[1, 2, 3], 4));
        assert_eq!(h.calls.len(), 1);
        assert!(vehicle_blob(&mut h, &mut st, 69, &[0x2A, 0x01, 5, 6], 5));
        assert_eq!(h.calls[1], "hit 298 5 6");
    }

    #[test]
    fn owner_blob_updates_maps_runs_handovers_and_falls_through() {
        let mut h = mock();
        let mut st = VehicleBlobState::default();
        st.deferred.insert(300, 9);
        st.net_owner.insert(300, 1);
        let body = [0x2C, 0x01, 0x07, 0x00, 0x03, 0x00, 2];
        assert!(vehicle_blob(&mut h, &mut st, 11, &body, 700));
        assert!(!st.deferred.contains_key(&300));
        assert_eq!(st.net_owner[&300], 7);
        assert_eq!(
            h.calls,
            vec![
                "tuning 300 3 700",
                "deform 300 3 700",
                "npc_owner 300 7",
                "traffic_owner 300 7",
                "owner 300 7 3 2 700"
            ]
        );
        assert!(vehicle_blob(&mut h, &mut st, 11, &[1, 2, 3, 4, 5, 6], 701));
        assert_eq!(h.calls.len(), 5);

        h.calls.clear();
        h.traffic = true;
        st.deferred.insert(301, 1);
        assert!(vehicle_blob(
            &mut h,
            &mut st,
            11,
            &[0x2D, 0x01, 0x07, 0x00, 0x04, 0x00, 1],
            702
        ));
        assert!(!st.deferred.contains_key(&301));
        assert_eq!(
            h.calls,
            vec![
                "tuning 301 4 702",
                "deform 301 4 702",
                "npc_owner 301 7",
                "traffic_owner 301 7"
            ]
        );

        h.calls.clear();
        h.npc = true;
        assert!(vehicle_blob(
            &mut h,
            &mut st,
            11,
            &[0x2E, 0x01, 0x00, 0x00, 0x05, 0x00, 0],
            703
        ));
        assert_eq!(
            h.calls,
            vec![
                "tuning 302 5 703",
                "deform 302 5 703",
                "npc_owner 302 0"
            ]
        );
        assert_eq!(st.net_owner[&302], 0);
    }

    #[test]
    fn seat_blob_parses_signed_seat_and_ignores_short() {
        let mut h = mock();
        let mut st = VehicleBlobState::default();
        assert!(vehicle_blob(&mut h, &mut st, 13, &[1, 2, 3, 4, 5], 1));
        assert!(h.calls.is_empty());
        assert!(vehicle_blob(
            &mut h,
            &mut st,
            13,
            &[0x0A, 0x00, 0xFF, 0x09, 0x00, 4],
            800
        ));
        assert_eq!(h.calls, vec!["seat 10 -1 9 4 800"]);
    }

    #[test]
    fn unknown_kind_returns_false_and_leaves_state() {
        let mut h = mock();
        let mut st = VehicleBlobState::default();
        assert!(!vehicle_blob(&mut h, &mut st, 12, &[1, 2, 3], 1));
        assert!(!vehicle_blob(&mut h, &mut st, 0, &[], 1));
        assert!(!vehicle_blob(&mut h, &mut st, 255, &[1], 1));
        assert!(h.calls.is_empty());
        assert_eq!(st, VehicleBlobState::default());
    }
}
