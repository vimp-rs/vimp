use crate::deformationsync;
use crate::dentrestore;
use crate::platesync;

pub fn vehicle_plate<H: platesync::Host>(
    state: &mut platesync::State,
    vehicle: u64,
    text: &str,
    actual: &mut String,
    pending: &mut bool,
    host: &mut H,
) -> bool {
    state.script(vehicle, text, actual, pending, host)
}

pub fn get_deformation<H: dentrestore::Host>(
    state: &mut dentrestore::GeometryRestore,
    host: &mut H,
    vehicle: u64,
    out: &mut Vec<u8>,
) -> Option<String> {
    state
        .capture(host, vehicle, out)
        .err()
        .map(|e| e.to_string())
}

pub fn set_deformation<H: deformationsync::Host>(
    state: &mut deformationsync::State,
    host: &mut H,
    vehicle: deformationsync::Entity,
    data: &[u8],
) -> Option<String> {
    state.set(vehicle, data, host).err().map(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct PlateMock {
        owner: Option<u16>,
        my_id: u16,
        net: Option<u16>,
        result: platesync::LocalResult,
        local_calls: Vec<(u64, Option<String>)>,
        logs: Vec<String>,
    }

    impl PlateMock {
        fn new() -> PlateMock {
            PlateMock {
                owner: Some(2),
                my_id: 1,
                net: None,
                result: platesync::LocalResult::Done {
                    actual: "ABC123".to_string(),
                },
                local_calls: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    impl platesync::Host for PlateMock {
        fn owner(&self, _net: u16) -> Option<u16> {
            self.owner
        }
        fn my_id(&self) -> u16 {
            self.my_id
        }
        fn shared_vehicle_net(&self, _v: u64) -> Option<u16> {
            self.net
        }
        fn local_set(&mut self, v: u64, text: Option<&str>) -> platesync::LocalResult {
            self.local_calls
                .push((v, text.map(|s| s.to_string())));
            self.result.clone()
        }
        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    struct DentMock {
        base: u64,
        version: u32,
        entity_ok: bool,
        vehicle_object: Option<(u64, u32)>,
        model: Option<u64>,
        take_key: u32,
        release_ok: bool,
        logs: Vec<String>,
    }

    impl DentMock {
        fn new() -> DentMock {
            DentMock {
                base: 0x1_4000_0000,
                version: dentrestore::K_BUILD,
                entity_ok: true,
                vehicle_object: Some((0x6000, 0x1234)),
                model: Some(0x1122_3344_5566_7788),
                take_key: 7,
                release_ok: true,
                logs: Vec::new(),
            }
        }
    }

    impl dentrestore::Host for DentMock {
        fn game_base(&mut self) -> u64 {
            self.base
        }
        fn game_version(&mut self) -> u32 {
            self.version
        }
        fn head_matches(&mut self, _base: u64, _rva: u32) -> bool {
            true
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn read_bytes(&mut self, _addr: u64, _out: &mut [u8]) -> bool {
            false
        }
        fn plausible_ptr(&mut self, _value: u64) -> bool {
            true
        }
        fn entity_valid(&mut self, _entity: u64) -> bool {
            self.entity_ok
        }
        fn vehicle_object(&mut self, _entity: u64) -> Option<(u64, u32)> {
            self.vehicle_object
        }
        fn does_entity_exist(&mut self, _entity: u64) -> bool {
            true
        }
        fn vehicle_model_of(&mut self, _entity: u64) -> Option<u64> {
            self.model
        }
        fn take_record(&mut self, _entity: u64) -> u32 {
            self.take_key
        }
        fn release_record(&mut self, _id: u32) -> bool {
            self.release_ok
        }
        fn sample_record(&mut self, _key: u32, _out: &mut Vec<u8>) -> Result<(), &'static str> {
            Ok(())
        }
        fn call_fragment_component(&mut self, _base: u64, _id: u32) -> Option<u64> {
            None
        }
        fn call_initialize(&mut self, _addr: u64, _fragment: u64, _full: bool) -> Option<()> {
            None
        }
        fn call_controller_getter(&mut self, _addr: u64, _fragment: u64) -> Option<u64> {
            None
        }
        fn call_vehicle_component(&mut self, _base: u64, _id: u32) -> Option<u64> {
            None
        }
        fn call_restore_geometry(
            &mut self,
            _base: u64,
            _controller: u64,
            _data: &dentrestore::RestoreBlock,
        ) -> Option<()> {
            None
        }
        fn call_refresh_argument(&mut self, _base: u64, _tag: u64, _arg: u64) -> Option<()> {
            None
        }
        fn call_refresh_fragment(&mut self, _base: u64, _tag: u64) -> Option<()> {
            None
        }
    }

    struct DeformMock {
        shared: (u16, bool),
        owner: bool,
        restore: Result<(), &'static str>,
        now: u64,
        restore_calls: Vec<(u64, Vec<u8>)>,
        logs: Vec<String>,
    }

    impl DeformMock {
        fn new() -> DeformMock {
            DeformMock {
                shared: (0, true),
                owner: true,
                restore: Ok(()),
                now: 1000,
                restore_calls: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    impl deformationsync::Host for DeformMock {
        fn now_ms(&mut self) -> u64 {
            self.now
        }
        fn available(&mut self) -> bool {
            true
        }
        fn send_blob(&mut self, _kind: u8, _body: &[u8]) {}
        fn decode(&mut self, _packet: &[u8], _model: u64) -> Result<(), &'static str> {
            Ok(())
        }
        fn restore(&mut self, vehicle: u64, data: &[u8]) -> Result<(), &'static str> {
            self.restore_calls.push((vehicle, data.to_vec()));
            self.restore
        }
        fn capture(&mut self, _vehicle: u64) -> Result<Vec<u8>, &'static str> {
            Ok(Vec::new())
        }
        fn shared_vehicle_net(&mut self, _vehicle: u64) -> (u16, bool) {
            self.shared
        }
        fn is_owner(&mut self, _net: u16) -> bool {
            self.owner
        }
        fn rel_pending(&mut self) -> usize {
            0
        }
        fn tuning_blocked(&mut self, _net: u16, _now: u64) -> bool {
            false
        }
        fn visits(&mut self) -> Vec<deformationsync::Visit> {
            Vec::new()
        }
        fn has_remote(&mut self, _net: u16) -> bool {
            false
        }
        fn sent_vehicle_net(&mut self) -> u16 {
            0
        }
        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    #[test]
    fn vehicle_plate_reads_writes_pending_and_respects_ownership() {
        let mut h = PlateMock::new();
        let mut st = platesync::State::new();
        let mut actual = String::new();
        let mut pending = false;
        assert!(vehicle_plate(&mut st, 10, "", &mut actual, &mut pending, &mut h));
        assert_eq!(actual, "ABC123");
        assert!(!pending);
        assert_eq!(h.local_calls, vec![(10, None)]);

        h.result = platesync::LocalResult::Pending;
        assert!(!vehicle_plate(&mut st, 10, "XYZ", &mut actual, &mut pending, &mut h));
        assert!(pending);
        assert_eq!(h.local_calls[1], (10, Some("XYZ".to_string())));

        h.net = Some(5);
        h.owner = Some(2);
        h.local_calls.clear();
        assert!(!vehicle_plate(&mut st, 10, "XYZ", &mut actual, &mut pending, &mut h));
        assert!(h.local_calls.is_empty());
    }

    #[test]
    fn get_deformation_captures_vdf1_header_and_maps_errors() {
        let mut h = DentMock::new();
        let mut st = dentrestore::GeometryRestore::new();
        let mut out = vec![9u8];
        assert_eq!(get_deformation(&mut st, &mut h, 0x5000, &mut out), None);
        assert_eq!(&out[..4], b"VDF1");
        assert_eq!(out.len(), 16);
        assert_eq!(&out[4..8], &dentrestore::K_BUILD.to_le_bytes());
        assert_eq!(&out[8..16], &0x1122_3344_5566_7788u64.to_le_bytes());

        let mut h = DentMock::new();
        h.version = 1;
        let mut st = dentrestore::GeometryRestore::new();
        let mut out = vec![9u8];
        assert_eq!(
            get_deformation(&mut st, &mut h, 0x5000, &mut out),
            Some("unverified game build".to_string())
        );
        assert!(out.is_empty());
        assert_eq!(h.logs, vec!["deformation: unsupported game build"]);

        let mut h = DentMock::new();
        h.release_ok = false;
        let mut st = dentrestore::GeometryRestore::new();
        let mut out = Vec::new();
        assert_eq!(
            get_deformation(&mut st, &mut h, 0x5000, &mut out),
            Some("record release failed".to_string())
        );
        assert!(out.is_empty());
    }

    #[test]
    fn set_deformation_gates_owner_restores_and_schedules_car() {
        let mut h = DeformMock::new();
        let mut st = deformationsync::State::default();
        assert_eq!(set_deformation(&mut st, &mut h, 55, &[1, 2, 3]), None);
        assert_eq!(h.restore_calls, vec![(55, vec![1, 2, 3])]);

        let mut h = DeformMock::new();
        h.shared = (5, true);
        h.owner = false;
        let mut st = deformationsync::State::default();
        assert_eq!(
            set_deformation(&mut st, &mut h, 55, &[1, 2, 3]),
            Some("not vehicle owner".to_string())
        );
        assert!(h.restore_calls.is_empty());

        let mut h = DeformMock::new();
        h.restore = Err("not loaded");
        let mut st = deformationsync::State::default();
        assert_eq!(
            set_deformation(&mut st, &mut h, 55, &[1, 2, 3]),
            Some("not loaded".to_string())
        );

        let mut h = DeformMock::new();
        let mut st = deformationsync::State::default();
        st.cars.insert(
            0,
            deformationsync::Car {
                vehicle: 11,
                apply: true,
                settling: false,
                ..deformationsync::Car::default()
            },
        );
        let data = [4u8; 24];
        assert_eq!(set_deformation(&mut st, &mut h, 55, &data), None);
        let c = &st.cars[&0];
        assert_eq!(c.vehicle, 55);
        assert!(!c.apply);
        assert!(c.settling);
        assert_eq!(c.next_read, 1350);
        assert!(c.wanted.is_empty());
    }
}
