use crate::dentpacket::{self, Point, Shape};
use crate::dentsample::{
    Array, Block, GameFn, K_CAPTURE, K_LOOKUP, K_POINTS, K_TABLE,
};
use crate::pendingguard::{
    K_OBJECT_FROM_REF_HEAD, K_OBJECT_FROM_REF_RVA, K_OBJECT_FROM_REF_WHAT,
};

pub const K_BUILD: u32 = 1_794_606_036;
pub const K_OBJECT_FROM_REF: GameFn = GameFn {
    rva: K_OBJECT_FROM_REF_RVA,
    head: K_OBJECT_FROM_REF_HEAD,
    what: K_OBJECT_FROM_REF_WHAT,
};

pub const K_REST_SOURCE: GameFn = GameFn {
    rva: 0x01C7_34B8,
    head: [
        0x45, 0x0F, 0xB7, 0x45, 0x06, 0x4D, 0x8B, 0x4F, 0x40, 0x8D, 0x14, 0x08, 0x48, 0xC1, 0xE2,
        0x04,
    ],
    what: "rest point source",
};

pub const K_RESTORE_CHECKS: [GameFn; 11] = [
    GameFn {
        rva: 0x04E2_5990,
        head: [
            0xB8, 0x11, 0x05, 0x00, 0x00, 0x48, 0x8D, 0x15, 0x14, 0x9A, 0xD9, 0x05, 0xC4, 0xE2,
            0x78, 0xF7,
        ],
        what: "fragment component",
    },
    GameFn {
        rva: 0x057D_FFBF,
        head: [
            0xB2, 0x01, 0x49, 0x8B, 0x06, 0x4C, 0x89, 0xF1, 0xFF, 0x90, 0x80, 0x01, 0x00, 0x00,
            0x49, 0x8B,
        ],
        what: "initialization slot",
    },
    GameFn {
        rva: 0x057D_FFCD,
        head: [
            0x49, 0x8B, 0x06, 0x4C, 0x89, 0xF1, 0xFF, 0x90, 0xB0, 0x01, 0x00, 0x00, 0x48, 0x85,
            0xC0, 0x74,
        ],
        what: "controller slot",
    },
    GameFn {
        rva: 0x0298_9CE0,
        head: [
            0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x66, 0x83, 0xFA, 0xFF, 0x0F, 0x84, 0x92,
            0x00, 0x00,
        ],
        what: "group check",
    },
    GameFn {
        rva: 0x0298_9E20,
        head: [
            0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x20,
            0x48, 0x89,
        ],
        what: "restore geometry",
    },
    GameFn {
        rva: 0x047F_7130,
        head: [
            0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x8B, 0x81, 0x3C, 0x01, 0x00, 0x00, 0x48, 0x89,
            0xCF, 0x44,
        ],
        what: "copy group",
    },
    GameFn {
        rva: 0x04DB_7A10,
        head: [
            0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x04, 0x00, 0x75, 0x33,
            0x81, 0xE1,
        ],
        what: "vehicle component",
    },
    GameFn {
        rva: 0x057E_005D,
        head: [
            0x48, 0x8D, 0x15, 0x64, 0x40, 0x36, 0x05, 0x49, 0x89, 0xC6, 0xE8, 0xA4, 0x79, 0xDC,
            0xFB, 0x49,
        ],
        what: "refresh argument",
    },
    GameFn {
        rva: 0x015A_7A10,
        head: [
            0x48, 0x83, 0xE1, 0xF0, 0x48, 0x8B, 0x49, 0x38, 0x48, 0x85, 0xC9, 0x74, 0x16, 0x80,
            0xB9, 0x56,
        ],
        what: "refresh vehicle",
    },
    GameFn {
        rva: 0x05DA_F8E0,
        head: [
            0x48, 0x83, 0xEC, 0x28, 0xE8, 0x07, 0x92, 0x0E, 0xFF, 0x80, 0x88, 0xBC, 0x01, 0x00,
            0x00, 0x20,
        ],
        what: "refresh fragment",
    },
    GameFn {
        rva: 0x04E9_8AF0,
        head: [
            0x48, 0x83, 0xEC, 0x28, 0x48, 0x83, 0xE1, 0xF0, 0x8B, 0x89, 0x9C, 0x00, 0x00, 0x00,
            0xE8, 0x8D,
        ],
        what: "fragment lookup",
    },
];

pub const K_FRAGMENT_COMPONENT_RVA: u32 = 0x04E2_5990;
pub const K_VEHICLE_COMPONENT_RVA: u32 = 0x04DB_7A10;
pub const K_RESTORE_GEOMETRY_RVA: u32 = 0x0298_9E20;
pub const K_REFRESH_ARGUMENT_RVA: u32 = 0x015A_7A10;
pub const K_REFRESH_ARGUMENT_CONST: u64 = 0x0AB4_40C8;
pub const K_REFRESH_FRAGMENT_RVA: u32 = 0x05DA_F8E0;
pub const K_PTR_RANGE_END: u64 = 0x05F4_0966;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RestoreBlock {
    pub geometry: Block,
    pub extra: Array,
    pub reserved: [u8; 8],
}

pub trait Host {
    fn game_base(&mut self) -> u64;
    fn game_version(&mut self) -> u32;
    fn head_matches(&mut self, base: u64, rva: u32) -> bool;
    fn log(&mut self, line: String);
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn plausible_ptr(&mut self, value: u64) -> bool;
    fn entity_valid(&mut self, entity: u64) -> bool;
    fn vehicle_object(&mut self, entity: u64) -> Option<(u64, u32)>;
    fn does_entity_exist(&mut self, entity: u64) -> bool;
    fn vehicle_model_of(&mut self, entity: u64) -> Option<u64>;
    fn take_record(&mut self, entity: u64) -> u32;
    fn release_record(&mut self, id: u32) -> bool;
    fn sample_record(&mut self, key: u32, out: &mut Vec<u8>) -> Result<(), &'static str>;
    fn call_fragment_component(&mut self, base: u64, id: u32) -> Option<u64>;
    fn call_initialize(&mut self, addr: u64, fragment: u64, full: bool) -> Option<()>;
    fn call_controller_getter(&mut self, addr: u64, fragment: u64) -> Option<u64>;
    fn call_vehicle_component(&mut self, base: u64, id: u32) -> Option<u64>;
    fn call_restore_geometry(
        &mut self,
        base: u64,
        controller: u64,
        data: &RestoreBlock,
    ) -> Option<()>;
    fn call_refresh_argument(&mut self, base: u64, tag: u64, arg: u64) -> Option<()>;
    fn call_refresh_fragment(&mut self, base: u64, tag: u64) -> Option<()>;
}

fn read_exact<H: Host + ?Sized>(host: &mut H, addr: u64, len: usize) -> Option<Vec<u8>> {
    let mut buf = vec![0u8; len];
    if !host.read_bytes(addr, &mut buf) {
        return None;
    }
    Some(buf)
}

fn read_u16<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<u16> {
    let b = read_exact(host, addr, 2)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn read_u32<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<u32> {
    let b = read_exact(host, addr, 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn read_u64<H: Host + ?Sized>(host: &mut H, addr: u64) -> Option<u64> {
    let b = read_exact(host, addr, 8)?;
    Some(u64::from_le_bytes([
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
    ]))
}

#[derive(Debug, Default)]
pub struct GeometryRestore {
    verified: Option<bool>,
}

pub fn vehicle_model<H: Host + ?Sized>(host: &mut H, v: u64) -> (u64, u64, u32) {
    if !host.entity_valid(v) {
        return (0, 0, 0);
    }
    let Some((object, id)) = host.vehicle_object(v) else {
        return (0, 0, 0);
    };
    if !host.plausible_ptr(object) || !host.does_entity_exist(v) {
        return (0, object, id);
    }
    let model = host.vehicle_model_of(v).unwrap_or(0);
    (model, object, id)
}

pub fn method<H: Host + ?Sized>(host: &mut H, base: u64, object: u64, slot: u64) -> u64 {
    let Some(table) = read_u64(host, object) else {
        return 0;
    };
    if !host.plausible_ptr(table) {
        return 0;
    }
    let Some(address) = read_u64(host, table.wrapping_add(slot)) else {
        return 0;
    };
    let lo = base.wrapping_add(0x1000);
    let hi = base.wrapping_add(K_PTR_RANGE_END);
    if address >= lo && address < hi {
        address
    } else {
        0
    }
}

pub fn rest_points<H: Host + ?Sized>(
    host: &mut H,
    shape: &mut Shape,
    rows: &[u8],
    live_count: u32,
    topology: u64,
) -> bool {
    let Some(rest) = read_u64(host, topology + 0x40) else {
        return false;
    };
    if !host.plausible_ptr(rest) {
        return false;
    }
    let mut dst = 0usize;
    for &group in &shape.groups {
        let row_at = usize::from(group) * 22;
        if row_at + 8 > rows.len() {
            return false;
        }
        let length = u16::from_le_bytes([rows[row_at + 4], rows[row_at + 5]]);
        let start = u16::from_le_bytes([rows[row_at + 6], rows[row_at + 7]]);
        if u32::from(start) > live_count
            || u32::from(length) > live_count - u32::from(start)
            || dst > shape.points.len()
            || usize::from(length) > shape.points.len() - dst
        {
            return false;
        }
        for i in 0..u32::from(length) {
            let slot = dst;
            dst += 1;
            let addr = rest + u64::from(start) * 12 + u64::from(i) * 12;
            let Some(raw) = read_exact(host, addr, 12) else {
                return false;
            };
            let mut p = Point {
                x: f32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]),
                y: f32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]),
                z: f32::from_le_bytes([raw[8], raw[9], raw[10], raw[11]]),
                unused: 0.0,
            };
            if !dentpacket::valid_point(&p) {
                return false;
            }
            p.unused = p.x;
            shape.points[slot] = p;
        }
    }
    dst == shape.points.len()
}

pub fn apply_geometry<H: Host + ?Sized>(
    host: &mut H,
    base: u64,
    object: u64,
    id: u32,
    shape: &mut Shape,
    data: &RestoreBlock,
    clean: bool,
) -> Result<(), &'static str> {
    let component = host
        .call_fragment_component(base, id)
        .ok_or("geometry call faulted")?;
    if !host.plausible_ptr(component) {
        return Err("missing fragment");
    }
    let fragment = read_u64(host, component + 0x18).ok_or("missing fragment")?;
    if !host.plausible_ptr(fragment) {
        return Err("missing fragment");
    }
    let initialize = method(host, base, fragment, 0x180);
    if initialize == 0 {
        return Err("missing initializer");
    }
    host.call_initialize(initialize, fragment, true)
        .ok_or("geometry call faulted")?;
    let get_controller = method(host, base, fragment, 0x1B0);
    if get_controller == 0 {
        return Err("missing controller getter");
    }
    let controller = host
        .call_controller_getter(get_controller, fragment)
        .ok_or("geometry call faulted")?;
    if !host.plausible_ptr(controller) || (controller & 15) != 0 {
        return Err("controller not ready");
    }
    let active = read_u16(host, controller + 0x98).ok_or("controller not ready")?;
    if active == 0xFFFF {
        return Err("controller not ready");
    }
    let topology = read_u64(host, controller + 0x78).ok_or("controller not ready")?;
    if !host.plausible_ptr(topology) {
        return Err("controller not ready");
    }
    let descriptors = read_u64(host, topology + 0x30).ok_or("controller not ready")?;
    if !host.plausible_ptr(descriptors) {
        return Err("controller not ready");
    }
    let group_count = read_u16(host, topology + 0x38).ok_or("controller not ready")?;
    if group_count == 0 || usize::from(group_count) > dentpacket::K_MAX_DESCRIPTORS {
        return Err("controller not ready");
    }
    let live_count = read_u32(host, controller + 0x13C).ok_or("controller not ready")?;
    if live_count == 0 || live_count > 65535 {
        return Err("controller not ready");
    }
    let xyz = read_u64(host, controller + 0x140).ok_or("controller not ready")?;
    if !host.plausible_ptr(xyz) || (xyz & 15) != 0 {
        return Err("controller not ready");
    }
    let rows = read_exact(host, descriptors, usize::from(group_count) * 22)
        .ok_or("geometry call faulted")?;
    if !dentpacket::compatible(shape, &rows, usize::from(group_count), live_count) {
        return Err(dentpacket::K_INCOMPATIBLE_TOPOLOGY);
    }
    if clean && !rest_points(host, shape, &rows, live_count, topology) {
        return Err("missing rest points");
    }
    let body = host
        .call_vehicle_component(base, id)
        .ok_or("geometry call faulted")?;
    let mut tag = 0u64;
    if body != 0 {
        if !host.plausible_ptr(body) {
            return Err("vehicle component changed");
        }
        tag = read_u64(host, body + 8).ok_or("vehicle component changed")?;
        if (tag & !15u64) != object {
            return Err("vehicle component changed");
        }
    }
    host.call_restore_geometry(base, controller, data)
        .ok_or("geometry call faulted")?;
    if body != 0 {
        host.call_refresh_argument(base, tag, base.wrapping_add(K_REFRESH_ARGUMENT_CONST))
            .ok_or("geometry call faulted")?;
        let again = read_u64(host, body + 8).ok_or("fragment changed after restore")?;
        if again != tag {
            return Err("fragment changed after restore");
        }
        let comp_again = host
            .call_fragment_component(base, id)
            .ok_or("geometry call faulted")?;
        if comp_again != component {
            return Err("fragment changed after restore");
        }
        let frag_again = read_u64(host, component + 0x18).ok_or("fragment changed after restore")?;
        if frag_again != fragment {
            return Err("fragment changed after restore");
        }
        host.call_refresh_fragment(base, tag)
            .ok_or("geometry call faulted")?;
    }
    Ok(())
}

impl GeometryRestore {
    pub fn new() -> Self {
        GeometryRestore::default()
    }

    pub fn available<H: Host + ?Sized>(&mut self, host: &mut H) -> bool {
        if let Some(value) = self.verified {
            return value;
        }
        let base = host.game_base();
        let ok = if base == 0 || host.game_version() != K_BUILD {
            host.log("deformation: unsupported game build".to_string());
            false
        } else {
            let guards = [
                K_OBJECT_FROM_REF,
                K_LOOKUP,
                K_TABLE,
                K_CAPTURE,
                K_POINTS,
                K_REST_SOURCE,
            ];
            let mut good = true;
            for guard in guards
                .into_iter()
                .chain(K_RESTORE_CHECKS.iter().copied())
            {
                if host.head_matches(base, guard.rva) {
                    continue;
                }
                host.log(format!(
                    "deformation: disabled, {} at +0x{:08X} did not match",
                    guard.what, guard.rva
                ));
                good = false;
                break;
            }
            good
        };
        self.verified = Some(ok);
        ok
    }

    pub fn capture<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        v: u64,
        out: &mut Vec<u8>,
    ) -> Result<(), &'static str> {
        out.clear();
        if !self.available(host) {
            return Err("unverified game build");
        }
        let (model, _object, _id) = vehicle_model(host, v);
        if model == 0 {
            return Err("invalid vehicle");
        }
        let key = host.take_record(v);
        if key == 0 {
            return Err("capture failed");
        }
        let error = host.sample_record(key, out);
        let released = host.release_record(key);
        if !released {
            out.clear();
            return Err("record release failed");
        }
        if let Err(err) = error {
            return Err(err);
        }
        let mut header = [0u8; 16];
        header[0..4].copy_from_slice(b"VDF1");
        header[4..8].copy_from_slice(&K_BUILD.to_le_bytes());
        header[8..16].copy_from_slice(&model.to_le_bytes());
        let mut combined = Vec::with_capacity(out.len() + 16);
        combined.extend_from_slice(&header);
        combined.extend_from_slice(out);
        *out = combined;
        Ok(())
    }

    pub fn restore<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        v: u64,
        bytes: &[u8],
    ) -> Result<(), &'static str> {
        if !self.available(host) {
            return Err("unverified game build");
        }
        let base = host.game_base();
        let (model, object, id) = vehicle_model(host, v);
        if model == 0 {
            return Err("invalid vehicle");
        }
        let mut shape = Shape::default();
        dentpacket::decode(bytes, model, &mut shape)?;
        let clean = shape.points.is_empty();
        if clean {
            let mut current = Vec::new();
            self.capture(host, v, &mut current)?;
            dentpacket::decode(&current, model, &mut shape)?;
            if shape.points.is_empty() {
                return Ok(());
            }
            let (again_model, again_obj, current_id) = vehicle_model(host, v);
            if again_model != model || id != current_id || object != again_obj {
                return Err("vehicle changed");
            }
        }
        let n = shape.points.len() as u32;
        let g = shape.groups.len() as u32;
        let b = RestoreBlock {
            geometry: Block {
                flags: 0x10,
                reserved: [0u8; 6],
                points: Array {
                    capacity: n,
                    count: n,
                    data: shape.points.as_ptr() as u64,
                },
                groups: Array {
                    capacity: g,
                    count: g,
                    data: shape.groups.as_ptr() as u64,
                },
            },
            extra: Array::default(),
            reserved: [0u8; 8],
        };
        apply_geometry(host, base, object, id, &mut shape, &b, clean)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    const BASE: u64 = 0x1_4000_0000;
    const VEH: u64 = 0x5000;
    const OBJECT: u64 = 0x6000;
    const ID: u32 = 0x1234;
    const MODEL: u64 = 0x1122_3344_5566_7788;
    const COMPONENT: u64 = 0x7000;
    const FRAGMENT: u64 = 0x8000;
    const TABLE: u64 = 0x11000;
    const INIT_ADDR: u64 = BASE + 0x1_0000;
    const GET_ADDR: u64 = BASE + 0x2_0000;
    const CONTROLLER: u64 = 0xB000;
    const TOPOLOGY: u64 = 0xC000;
    const DESCRIPTORS: u64 = 0xD000;
    const XYZ: u64 = 0xE000;
    const BODY: u64 = 0xF000;
    const REST: u64 = 0x12000;
    const KEY: u32 = 0x4242;
    const TAG: u64 = OBJECT | 5;

    struct Mock {
        base: u64,
        version: u32,
        base_calls: usize,
        version_calls: usize,
        bad_heads: BTreeSet<u32>,
        head_calls: Vec<(u64, u32)>,
        logs: Vec<String>,
        mem: BTreeMap<u64, u8>,
        reads: Vec<(u64, usize)>,
        plausible: BTreeSet<u64>,
        plausible_calls: Vec<u64>,
        entity_valid_result: bool,
        entity_valid_calls: usize,
        vehicle_object_result: Option<(u64, u32)>,
        vehicle_object_queue: Vec<Option<(u64, u32)>>,
        vehicle_object_calls: Vec<u64>,
        exists_result: bool,
        exists_calls: Vec<u64>,
        model_of_result: Option<u64>,
        model_of_queue: Vec<Option<u64>>,
        model_of_calls: Vec<u64>,
        take_key: u32,
        take_calls: Vec<u64>,
        release_ok: bool,
        release_calls: Vec<u32>,
        sample_result: Result<(), &'static str>,
        sample_payload: Vec<u8>,
        sample_calls: Vec<u32>,
        fragment_default: Option<u64>,
        fragment_queue: Vec<Option<u64>>,
        fragment_calls: Vec<(u64, u32)>,
        init_fault: bool,
        init_calls: Vec<(u64, u64, bool)>,
        getter_fault: bool,
        controller_value: u64,
        getter_calls: Vec<(u64, u64)>,
        body_fault: bool,
        body_value: u64,
        body_calls: Vec<(u64, u32)>,
        restore_fault: bool,
        restore_calls: Vec<(u64, u64, RestoreBlock)>,
        on_restore: Vec<(u64, Vec<u8>)>,
        refresh_arg_fault: bool,
        refresh_arg_calls: Vec<(u64, u64, u64)>,
        refresh_frag_fault: bool,
        refresh_frag_calls: Vec<(u64, u64)>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                base: BASE,
                version: K_BUILD,
                base_calls: 0,
                version_calls: 0,
                bad_heads: BTreeSet::new(),
                head_calls: Vec::new(),
                logs: Vec::new(),
                mem: BTreeMap::new(),
                reads: Vec::new(),
                plausible: BTreeSet::new(),
                plausible_calls: Vec::new(),
                entity_valid_result: true,
                entity_valid_calls: 0,
                vehicle_object_result: Some((OBJECT, ID)),
                vehicle_object_queue: Vec::new(),
                vehicle_object_calls: Vec::new(),
                exists_result: true,
                exists_calls: Vec::new(),
                model_of_result: Some(MODEL),
                model_of_queue: Vec::new(),
                model_of_calls: Vec::new(),
                take_key: KEY,
                take_calls: Vec::new(),
                release_ok: true,
                release_calls: Vec::new(),
                sample_result: Ok(()),
                sample_payload: Vec::new(),
                sample_calls: Vec::new(),
                fragment_default: Some(COMPONENT),
                fragment_queue: Vec::new(),
                fragment_calls: Vec::new(),
                init_fault: false,
                init_calls: Vec::new(),
                getter_fault: false,
                controller_value: CONTROLLER,
                getter_calls: Vec::new(),
                body_fault: false,
                body_value: 0,
                body_calls: Vec::new(),
                restore_fault: false,
                restore_calls: Vec::new(),
                on_restore: Vec::new(),
                refresh_arg_fault: false,
                refresh_arg_calls: Vec::new(),
                refresh_frag_fault: false,
                refresh_frag_calls: Vec::new(),
            }
        }

        fn put(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn put_u16(&mut self, addr: u64, v: u16) {
            self.put(addr, &v.to_le_bytes());
        }

        fn put_u32(&mut self, addr: u64, v: u32) {
            self.put(addr, &v.to_le_bytes());
        }

        fn put_u64(&mut self, addr: u64, v: u64) {
            self.put(addr, &v.to_le_bytes());
        }

        fn allow(&mut self, addr: u64) {
            self.plausible.insert(addr);
        }

        fn full_memory() -> Self {
            let mut host = Mock::new();
            for p in [
                OBJECT, COMPONENT, FRAGMENT, TABLE, CONTROLLER, TOPOLOGY, DESCRIPTORS, XYZ,
                BODY, REST,
            ] {
                host.allow(p);
            }
            host.put_u64(COMPONENT + 0x18, FRAGMENT);
            host.put_u64(FRAGMENT, TABLE);
            host.put_u64(TABLE + 0x180, INIT_ADDR);
            host.put_u64(TABLE + 0x1B0, GET_ADDR);
            host.put_u16(CONTROLLER + 0x98, 0);
            host.put_u64(CONTROLLER + 0x78, TOPOLOGY);
            host.put_u32(CONTROLLER + 0x13C, 2);
            host.put_u64(CONTROLLER + 0x140, XYZ);
            host.put_u64(TOPOLOGY + 0x30, DESCRIPTORS);
            host.put_u16(TOPOLOGY + 0x38, 1);
            host.put_u64(TOPOLOGY + 0x40, REST);
            let mut row = [0u8; 22];
            row[0] = 4;
            row[4..6].copy_from_slice(&2u16.to_le_bytes());
            row[6..8].copy_from_slice(&0u16.to_le_bytes());
            host.put(DESCRIPTORS, &row);
            host.put_point(REST, [1.0, 2.0, 3.0]);
            host.put_point(REST + 12, [4.0, 5.0, 6.0]);
            host
        }

        fn put_point(&mut self, addr: u64, p: [f32; 3]) {
            for (i, v) in p.iter().enumerate() {
                self.put(addr + (i * 4) as u64, &v.to_le_bytes());
            }
        }

        fn shape() -> Shape {
            Shape {
                groups: vec![0],
                points: vec![
                    Point { x: 0.0, y: 0.0, z: 0.0, unused: 0.0 },
                    Point { x: 0.0, y: 0.0, z: 0.0, unused: 0.0 },
                ],
            }
        }

        fn block() -> RestoreBlock {
            RestoreBlock {
                geometry: Block {
                    flags: 0x10,
                    reserved: [0u8; 6],
                    points: Array { capacity: 2, count: 2, data: 0xDEAD_1000 },
                    groups: Array { capacity: 1, count: 1, data: 0xDEAD_2000 },
                },
                extra: Array::default(),
                reserved: [0u8; 8],
            }
        }
    }

    impl Host for Mock {
        fn game_base(&mut self) -> u64 {
            self.base_calls += 1;
            self.base
        }

        fn game_version(&mut self) -> u32 {
            self.version_calls += 1;
            self.version
        }

        fn head_matches(&mut self, base: u64, rva: u32) -> bool {
            self.head_calls.push((base, rva));
            !self.bad_heads.contains(&rva)
        }

        fn log(&mut self, line: String) {
            self.logs.push(line);
        }

        fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
            self.reads.push((addr, out.len()));
            let mut bytes = Vec::with_capacity(out.len());
            for i in 0..out.len() {
                let Some(b) = self.mem.get(&addr.wrapping_add(i as u64)) else {
                    return false;
                };
                bytes.push(*b);
            }
            out.copy_from_slice(&bytes);
            true
        }

        fn plausible_ptr(&mut self, value: u64) -> bool {
            self.plausible_calls.push(value);
            self.plausible.contains(&value)
        }

        fn entity_valid(&mut self, _entity: u64) -> bool {
            self.entity_valid_calls += 1;
            self.entity_valid_result
        }

        fn vehicle_object(&mut self, entity: u64) -> Option<(u64, u32)> {
            self.vehicle_object_calls.push(entity);
            if self.vehicle_object_queue.is_empty() {
                self.vehicle_object_result
            } else {
                self.vehicle_object_queue.remove(0)
            }
        }

        fn does_entity_exist(&mut self, entity: u64) -> bool {
            self.exists_calls.push(entity);
            self.exists_result
        }

        fn vehicle_model_of(&mut self, entity: u64) -> Option<u64> {
            self.model_of_calls.push(entity);
            if self.model_of_queue.is_empty() {
                self.model_of_result
            } else {
                self.model_of_queue.remove(0)
            }
        }

        fn take_record(&mut self, entity: u64) -> u32 {
            self.take_calls.push(entity);
            self.take_key
        }

        fn release_record(&mut self, id: u32) -> bool {
            self.release_calls.push(id);
            self.release_ok
        }

        fn sample_record(&mut self, key: u32, out: &mut Vec<u8>) -> Result<(), &'static str> {
            self.sample_calls.push(key);
            out.extend_from_slice(&self.sample_payload);
            self.sample_result
        }

        fn call_fragment_component(&mut self, base: u64, id: u32) -> Option<u64> {
            self.fragment_calls.push((base, id));
            if self.fragment_queue.is_empty() {
                self.fragment_default
            } else {
                self.fragment_queue.remove(0)
            }
        }

        fn call_initialize(&mut self, addr: u64, fragment: u64, full: bool) -> Option<()> {
            self.init_calls.push((addr, fragment, full));
            if self.init_fault {
                None
            } else {
                Some(())
            }
        }

        fn call_controller_getter(&mut self, addr: u64, fragment: u64) -> Option<u64> {
            self.getter_calls.push((addr, fragment));
            if self.getter_fault {
                None
            } else {
                Some(self.controller_value)
            }
        }

        fn call_vehicle_component(&mut self, base: u64, id: u32) -> Option<u64> {
            self.body_calls.push((base, id));
            if self.body_fault {
                None
            } else {
                Some(self.body_value)
            }
        }

        fn call_restore_geometry(
            &mut self,
            base: u64,
            controller: u64,
            data: &RestoreBlock,
        ) -> Option<()> {
            self.restore_calls.push((base, controller, data.clone()));
            let pending = std::mem::take(&mut self.on_restore);
            for (addr, bytes) in pending {
                self.put(addr, &bytes);
            }
            if self.restore_fault {
                None
            } else {
                Some(())
            }
        }

        fn call_refresh_argument(&mut self, base: u64, tag: u64, arg: u64) -> Option<()> {
            self.refresh_arg_calls.push((base, tag, arg));
            if self.refresh_arg_fault {
                None
            } else {
                Some(())
            }
        }

        fn call_refresh_fragment(&mut self, base: u64, tag: u64) -> Option<()> {
            self.refresh_frag_calls.push((base, tag));
            if self.refresh_frag_fault {
                None
            } else {
                Some(())
            }
        }
    }

    #[test]
    fn constants_match_client_tables() {
        assert_eq!(K_BUILD, 1_794_606_036);
        assert_eq!(K_OBJECT_FROM_REF.rva, 0xC51680);
        assert_eq!(K_OBJECT_FROM_REF.what, "object lookup");
        assert_eq!(K_REST_SOURCE.rva, 0x01C7_34B8);
        assert_eq!(K_REST_SOURCE.what, "rest point source");
        assert_eq!(K_RESTORE_CHECKS.len(), 11);
        for guard in K_RESTORE_CHECKS {
            assert_eq!(guard.head.len(), 16);
            assert!(!guard.what.is_empty());
        }
        assert_eq!(K_RESTORE_CHECKS[0].rva, 0x04E2_5990);
        assert_eq!(K_RESTORE_CHECKS[0].what, "fragment component");
        assert_eq!(K_RESTORE_CHECKS[10].rva, 0x04E9_8AF0);
        assert_eq!(K_RESTORE_CHECKS[10].what, "fragment lookup");
        assert_eq!(K_FRAGMENT_COMPONENT_RVA, 0x04E2_5990);
        assert_eq!(K_VEHICLE_COMPONENT_RVA, 0x04DB_7A10);
        assert_eq!(K_RESTORE_GEOMETRY_RVA, 0x0298_9E20);
        assert_eq!(K_REFRESH_ARGUMENT_RVA, 0x015A_7A10);
        assert_eq!(K_REFRESH_ARGUMENT_CONST, 0x0AB4_40C8);
        assert_eq!(K_REFRESH_FRAGMENT_RVA, 0x05DA_F8E0);
    }

    #[test]
    fn available_checks_every_guard_once_and_caches_result() {
        let mut host = Mock::new();
        let mut geo = GeometryRestore::new();
        assert!(geo.available(&mut host));
        let want = [
            K_OBJECT_FROM_REF.rva,
            K_LOOKUP.rva,
            K_TABLE.rva,
            K_CAPTURE.rva,
            K_POINTS.rva,
            K_REST_SOURCE.rva,
            K_RESTORE_CHECKS[0].rva,
            K_RESTORE_CHECKS[1].rva,
            K_RESTORE_CHECKS[2].rva,
            K_RESTORE_CHECKS[3].rva,
            K_RESTORE_CHECKS[4].rva,
            K_RESTORE_CHECKS[5].rva,
            K_RESTORE_CHECKS[6].rva,
            K_RESTORE_CHECKS[7].rva,
            K_RESTORE_CHECKS[8].rva,
            K_RESTORE_CHECKS[9].rva,
            K_RESTORE_CHECKS[10].rva,
        ];
        assert_eq!(
            host.head_calls,
            want.iter().map(|&rva| (BASE, rva)).collect::<Vec<_>>()
        );
        assert!(host.logs.is_empty());
        assert_eq!(host.base_calls, 1);
        assert_eq!(host.version_calls, 1);
        assert!(geo.available(&mut host));
        assert_eq!(host.head_calls.len(), 17);
        assert_eq!(host.base_calls, 1);
        assert_eq!(host.version_calls, 1);

        let mut host = Mock::new();
        host.base = 0;
        let mut geo = GeometryRestore::new();
        assert!(!geo.available(&mut host));
        assert_eq!(host.logs, vec!["deformation: unsupported game build"]);
        assert_eq!(host.version_calls, 0);
        assert!(host.head_calls.is_empty());
        assert!(!geo.available(&mut host));
        assert_eq!(host.base_calls, 1);
        assert_eq!(host.logs.len(), 1);

        let mut host = Mock::new();
        host.version = K_BUILD + 1;
        let mut geo = GeometryRestore::new();
        assert!(!geo.available(&mut host));
        assert_eq!(host.logs, vec!["deformation: unsupported game build"]);
        assert_eq!(host.base_calls, 1);
        assert_eq!(host.version_calls, 1);
        assert!(host.head_calls.is_empty());

        let mut host = Mock::new();
        host.bad_heads.insert(K_RESTORE_CHECKS[5].rva);
        let mut geo = GeometryRestore::new();
        assert!(!geo.available(&mut host));
        assert_eq!(host.head_calls.len(), 12);
        assert_eq!(
            host.logs,
            vec!["deformation: disabled, copy group at +0x047F7130 did not match"]
        );
        assert!(!geo.available(&mut host));
        assert_eq!(host.head_calls.len(), 12);
        assert_eq!(host.logs.len(), 1);

        let mut host = Mock::new();
        host.bad_heads.insert(K_OBJECT_FROM_REF_RVA);
        let mut geo = GeometryRestore::new();
        assert!(!geo.available(&mut host));
        assert_eq!(host.head_calls.len(), 1);
        assert_eq!(
            host.logs,
            vec!["deformation: disabled, object lookup at +0x00C51680 did not match"]
        );
    }

    #[test]
    fn method_checks_table_pointer_bounds_and_range() {
        let object = 0x30000u64;
        let table = 0x40000u64;
        let mut host = Mock::new();
        assert_eq!(method(&mut host, BASE, object, 0x180), 0);
        assert_eq!(host.reads, vec![(object, 8)]);
        assert!(host.plausible_calls.is_empty());

        let mut host = Mock::new();
        host.put_u64(object, table);
        assert_eq!(method(&mut host, BASE, object, 0x180), 0);
        assert_eq!(host.reads, vec![(object, 8)]);
        assert_eq!(host.plausible_calls, vec![table]);

        let mut host = Mock::new();
        host.put_u64(object, table);
        host.allow(table);
        assert_eq!(method(&mut host, BASE, object, 0x180), 0);
        assert_eq!(host.reads, vec![(object, 8), (table + 0x180, 8)]);

        let mut host = Mock::new();
        host.put_u64(object, table);
        host.allow(table);
        let cases = [
            (BASE + 0xFFF, 0),
            (BASE + 0x1000, BASE + 0x1000),
            (BASE + K_PTR_RANGE_END - 1, BASE + K_PTR_RANGE_END - 1),
            (BASE + K_PTR_RANGE_END, 0),
            (BASE + K_PTR_RANGE_END + 1, 0),
        ];
        for (stored, expected) in cases {
            host.put_u64(table + 0x180, stored);
            assert_eq!(method(&mut host, BASE, object, 0x180), expected);
        }

        let mut host = Mock::new();
        host.put_u64(object, table);
        host.allow(table);
        host.put_u64(table + 0x1B0, BASE + 0x2000);
        assert_eq!(method(&mut host, BASE, object, 0x1B0), BASE + 0x2000);
    }

    #[test]
    fn rest_points_copies_groups_with_bounds_and_valid_points() {
        let mut host = Mock::full_memory();
        let mut shape = Mock::shape();
        let rows = [0u8; 22];
        assert!(!rest_points(&mut host, &mut shape, &rows, 2, TOPOLOGY));
        assert_eq!(shape.points[0].x, 0.0);

        let mut host = Mock::full_memory();
        let mut shape = Mock::shape();
        let mut row = [0u8; 22];
        row[0] = 4;
        row[4..6].copy_from_slice(&2u16.to_le_bytes());
        row[6..8].copy_from_slice(&0u16.to_le_bytes());
        assert!(rest_points(&mut host, &mut shape, &row, 2, TOPOLOGY));
        assert_eq!(
            shape.points[0],
            Point { x: 1.0, y: 2.0, z: 3.0, unused: 1.0 }
        );
        assert_eq!(
            shape.points[1],
            Point { x: 4.0, y: 5.0, z: 6.0, unused: 4.0 }
        );
    }

    #[test]
    fn rest_points_rejects_bad_rest_bounds_faults_and_points() {
        let mut row = [0u8; 22];
        row[4..6].copy_from_slice(&2u16.to_le_bytes());
        row[6..8].copy_from_slice(&0u16.to_le_bytes());

        let mut host = Mock::full_memory();
        host.mem.remove(&(TOPOLOGY + 0x40));
        let mut shape = Mock::shape();
        assert!(!rest_points(&mut host, &mut shape, &row, 2, TOPOLOGY));
        assert_eq!(shape.points[0], Point::default());

        let mut host = Mock::full_memory();
        host.put_u64(TOPOLOGY + 0x40, 0x9999);
        let mut shape = Mock::shape();
        assert!(!rest_points(&mut host, &mut shape, &row, 2, TOPOLOGY));

        let mut host = Mock::full_memory();
        shape.groups = vec![1];
        shape.points = vec![Point::default(); 2];
        assert!(!rest_points(&mut host, &mut shape, &[0u8; 29], 2, TOPOLOGY));

        let mut host = Mock::full_memory();
        let mut shape = Mock::shape();
        row[6..8].copy_from_slice(&3u16.to_le_bytes());
        assert!(!rest_points(&mut host, &mut shape, &row, 2, TOPOLOGY));

        row[6..8].copy_from_slice(&2u16.to_le_bytes());
        let mut host = Mock::full_memory();
        let mut shape = Mock::shape();
        assert!(!rest_points(&mut host, &mut shape, &row, 3, TOPOLOGY));

        row[6..8].copy_from_slice(&0u16.to_le_bytes());
        row[4..6].copy_from_slice(&3u16.to_le_bytes());
        let mut host = Mock::full_memory();
        let mut shape = Mock::shape();
        assert!(!rest_points(&mut host, &mut shape, &row, 5, TOPOLOGY));

        row[4..6].copy_from_slice(&2u16.to_le_bytes());
        let mut host = Mock::full_memory();
        host.mem.remove(&(REST + 12 + 11));
        let mut shape = Mock::shape();
        assert!(!rest_points(&mut host, &mut shape, &row, 2, TOPOLOGY));
        assert_eq!(
            shape.points[0],
            Point { x: 1.0, y: 2.0, z: 3.0, unused: 1.0 }
        );
        assert_eq!(shape.points[1], Point::default());

        let mut host = Mock::full_memory();
        host.put_point(REST + 12, [f32::NAN, 0.0, 0.0]);
        let mut shape = Mock::shape();
        assert!(!rest_points(&mut host, &mut shape, &row, 2, TOPOLOGY));

        let mut host = Mock::full_memory();
        let mut shape = Mock::shape();
        shape.points.push(Point::default());
        assert!(!rest_points(&mut host, &mut shape, &row, 2, TOPOLOGY));

        let mut host = Mock::full_memory();
        let mut shape = Shape {
            groups: vec![0],
            points: Vec::new(),
        };
        let mut zero_row = [0u8; 22];
        zero_row[6..8].copy_from_slice(&2u16.to_le_bytes());
        assert!(rest_points(&mut host, &mut shape, &zero_row, 2, TOPOLOGY));
        assert!(shape.points.is_empty());
    }

    fn run_apply(host: &mut Mock, shape: &mut Shape, clean: bool) -> Result<(), &'static str> {
        let block = Mock::block();
        apply_geometry(host, BASE, OBJECT, ID, shape, &block, clean)
    }

    #[test]
    fn apply_geometry_success_without_body_calls_exactly_once() {
        let mut host = Mock::full_memory();
        let mut shape = Mock::shape();
        let block = Mock::block();
        assert_eq!(
            apply_geometry(&mut host, BASE, OBJECT, ID, &mut shape, &block, false),
            Ok(())
        );
        assert_eq!(host.fragment_calls, vec![(BASE, ID)]);
        assert_eq!(host.init_calls, vec![(INIT_ADDR, FRAGMENT, true)]);
        assert_eq!(host.getter_calls, vec![(GET_ADDR, FRAGMENT)]);
        assert_eq!(host.body_calls, vec![(BASE, ID)]);
        assert_eq!(host.restore_calls, vec![(BASE, CONTROLLER, block)]);
        assert!(host.refresh_arg_calls.is_empty());
        assert!(host.refresh_frag_calls.is_empty());
        assert!(host.logs.is_empty());
        assert_eq!(
            host.plausible_calls,
            vec![
                COMPONENT,
                FRAGMENT,
                TABLE,
                TABLE,
                CONTROLLER,
                TOPOLOGY,
                DESCRIPTORS,
                XYZ,
            ]
        );
        assert_eq!(shape.points[0], Point::default());
        assert!(host.reads.contains(&(DESCRIPTORS, 22)));
    }

    #[test]
    fn apply_geometry_success_with_body_checks_and_refreshes() {
        let mut host = Mock::full_memory();
        host.body_value = BODY;
        host.put_u64(BODY + 8, TAG);
        let mut shape = Mock::shape();
        let block = Mock::block();
        assert_eq!(
            apply_geometry(&mut host, BASE, OBJECT, ID, &mut shape, &block, false),
            Ok(())
        );
        assert_eq!(host.fragment_calls, vec![(BASE, ID), (BASE, ID)]);
        assert_eq!(host.body_calls, vec![(BASE, ID)]);
        assert_eq!(host.restore_calls, vec![(BASE, CONTROLLER, block)]);
        assert_eq!(
            host.refresh_arg_calls,
            vec![(BASE, TAG, BASE + K_REFRESH_ARGUMENT_CONST)]
        );
        assert_eq!(host.refresh_frag_calls, vec![(BASE, TAG)]);
        assert!(host.logs.is_empty());
        assert!(host.plausible_calls.contains(&BODY));
    }

    #[test]
    fn apply_geometry_fragment_and_slot_errors_short_circuit() {
        let mut host = Mock::full_memory();
        host.fragment_default = None;
        let mut shape = Mock::shape();
        assert_eq!(run_apply(&mut host, &mut shape, false), Err("geometry call faulted"));
        assert!(host.init_calls.is_empty());

        let mut host = Mock::full_memory();
        host.fragment_default = Some(0x7777);
        let mut shape = Mock::shape();
        assert_eq!(run_apply(&mut host, &mut shape, false), Err("missing fragment"));

        let mut host = Mock::full_memory();
        host.mem.remove(&(COMPONENT + 0x18));
        let mut shape = Mock::shape();
        assert_eq!(run_apply(&mut host, &mut shape, false), Err("missing fragment"));

        let mut host = Mock::full_memory();
        host.put_u64(COMPONENT + 0x18, 0x8888);
        let mut shape = Mock::shape();
        assert_eq!(run_apply(&mut host, &mut shape, false), Err("missing fragment"));

        let mut host = Mock::full_memory();
        host.mem.remove(&(TABLE + 0x180));
        let mut shape = Mock::shape();
        assert_eq!(run_apply(&mut host, &mut shape, false), Err("missing initializer"));
        assert!(host.init_calls.is_empty());

        let mut host = Mock::full_memory();
        host.init_fault = true;
        let mut shape = Mock::shape();
        assert_eq!(run_apply(&mut host, &mut shape, false), Err("geometry call faulted"));
        assert_eq!(host.init_calls, vec![(INIT_ADDR, FRAGMENT, true)]);
        assert!(host.getter_calls.is_empty());

        let mut host = Mock::full_memory();
        host.mem.remove(&(TABLE + 0x1B0));
        let mut shape = Mock::shape();
        assert_eq!(run_apply(&mut host, &mut shape, false), Err("missing controller getter"));
        assert!(host.init_calls.len() == 1);

        let mut host = Mock::full_memory();
        host.getter_fault = true;
        let mut shape = Mock::shape();
        assert_eq!(run_apply(&mut host, &mut shape, false), Err("geometry call faulted"));
        assert_eq!(host.getter_calls, vec![(GET_ADDR, FRAGMENT)]);
        assert!(host.restore_calls.is_empty());
    }

    #[test]
    fn apply_geometry_controller_readiness_checks() {
        let cases: Vec<(&str, Box<dyn Fn(&mut Mock)>)> = vec![
            (
                "controller pointer",
                Box::new(|h: &mut Mock| h.controller_value = 0x9999),
            ),
            (
                "controller alignment",
                Box::new(|h: &mut Mock| {
                    h.allow(CONTROLLER + 1);
                    h.controller_value = CONTROLLER + 1;
                }),
            ),
            (
                "active ffff",
                Box::new(|h: &mut Mock| h.put_u16(CONTROLLER + 0x98, 0xFFFF)),
            ),
            (
                "active missing",
                Box::new(|h: &mut Mock| {
                    h.mem.remove(&(CONTROLLER + 0x98));
                }),
            ),
            (
                "topology pointer",
                Box::new(|h: &mut Mock| h.put_u64(CONTROLLER + 0x78, 0x9999)),
            ),
            (
                "descriptors read",
                Box::new(|h: &mut Mock| {
                    h.mem.remove(&(TOPOLOGY + 0x30));
                }),
            ),
            (
                "descriptors pointer",
                Box::new(|h: &mut Mock| h.put_u64(TOPOLOGY + 0x30, 0x9999)),
            ),
            (
                "group count zero",
                Box::new(|h: &mut Mock| h.put_u16(TOPOLOGY + 0x38, 0)),
            ),
            (
                "group count over",
                Box::new(|h: &mut Mock| h.put_u16(TOPOLOGY + 0x38, 4097)),
            ),
            (
                "live count zero",
                Box::new(|h: &mut Mock| h.put_u32(CONTROLLER + 0x13C, 0)),
            ),
            (
                "live count over",
                Box::new(|h: &mut Mock| h.put_u32(CONTROLLER + 0x13C, 65536)),
            ),
            (
                "xyz pointer",
                Box::new(|h: &mut Mock| h.put_u64(CONTROLLER + 0x140, 0x9999)),
            ),
            (
                "xyz alignment",
                Box::new(|h: &mut Mock| {
                    h.allow(XYZ + 4);
                    h.put_u64(CONTROLLER + 0x140, XYZ + 4);
                }),
            ),
        ];
        for (name, mutate) in cases {
            let mut host = Mock::full_memory();
            mutate(&mut host);
            let mut shape = Mock::shape();
            assert_eq!(
                run_apply(&mut host, &mut shape, false),
                Err("controller not ready"),
                "{}",
                name
            );
            assert!(host.body_calls.is_empty(), "{}", name);
            assert!(host.restore_calls.is_empty(), "{}", name);
        }
    }

    #[test]
    fn apply_geometry_topology_and_rest_point_errors() {
        let mut host = Mock::full_memory();
        host.put(DESCRIPTORS, &[0u8; 22]);
        let mut shape = Mock::shape();
        assert_eq!(
            run_apply(&mut host, &mut shape, false),
            Err(dentpacket::K_INCOMPATIBLE_TOPOLOGY)
        );
        assert!(host.body_calls.is_empty());
        assert!(host.restore_calls.is_empty());

        let mut host = Mock::full_memory();
        host.put_u64(TOPOLOGY + 0x40, 0x9999);
        let mut shape = Mock::shape();
        assert_eq!(run_apply(&mut host, &mut shape, true), Err("missing rest points"));
        assert!(host.body_calls.is_empty());
        assert!(host.restore_calls.is_empty());

        let mut host = Mock::full_memory();
        shape = Mock::shape();
        assert_eq!(run_apply(&mut host, &mut shape, true), Ok(()));
        assert_eq!(
            shape.points[0],
            Point { x: 1.0, y: 2.0, z: 3.0, unused: 1.0 }
        );
        assert_eq!(
            shape.points[1],
            Point { x: 4.0, y: 5.0, z: 6.0, unused: 4.0 }
        );
        assert_eq!(
            host.reads.iter().filter(|&&(a, n)| a == REST && n == 12).count(),
            1
        );
        assert_eq!(
            host.reads.iter().filter(|&&(a, n)| a == REST + 12 && n == 12).count(),
            1
        );
    }

    #[test]
    fn apply_geometry_body_checks_and_post_restore_errors() {
        let mut host = Mock::full_memory();
        host.body_value = BODY;
        host.plausible.remove(&BODY);
        let mut shape = Mock::shape();
        assert_eq!(
            run_apply(&mut host, &mut shape, false),
            Err("vehicle component changed")
        );
        assert!(host.restore_calls.is_empty());

        let mut host = Mock::full_memory();
        host.body_value = BODY;
        host.put_u64(BODY + 8, OBJECT + 16);
        let mut shape = Mock::shape();
        assert_eq!(
            run_apply(&mut host, &mut shape, false),
            Err("vehicle component changed")
        );
        assert!(host.restore_calls.is_empty());

        let mut host = Mock::full_memory();
        host.body_value = BODY;
        let mut shape = Mock::shape();
        assert_eq!(
            run_apply(&mut host, &mut shape, false),
            Err("vehicle component changed")
        );

        let mut host = Mock::full_memory();
        host.restore_fault = true;
        let mut shape = Mock::shape();
        assert_eq!(run_apply(&mut host, &mut shape, false), Err("geometry call faulted"));
        assert_eq!(host.restore_calls.len(), 1);
        assert!(host.refresh_arg_calls.is_empty());

        let mut host = Mock::full_memory();
        host.body_value = BODY;
        host.put_u64(BODY + 8, TAG);
        host.refresh_arg_fault = true;
        let mut shape = Mock::shape();
        assert_eq!(run_apply(&mut host, &mut shape, false), Err("geometry call faulted"));
        assert_eq!(host.refresh_arg_calls.len(), 1);
        assert!(host.refresh_frag_calls.is_empty());

        let mut host = Mock::full_memory();
        host.body_value = BODY;
        host.put_u64(BODY + 8, TAG);
        host.on_restore
            .push((BODY + 8, (TAG + 16).to_le_bytes().to_vec()));
        let mut shape = Mock::shape();
        assert_eq!(
            run_apply(&mut host, &mut shape, false),
            Err("fragment changed after restore")
        );
        assert_eq!(host.fragment_calls.len(), 1);
        assert_eq!(host.refresh_arg_calls.len(), 1);
        assert!(host.refresh_frag_calls.is_empty());

        let mut host = Mock::full_memory();
        host.body_value = BODY;
        host.put_u64(BODY + 8, TAG);
        host.fragment_queue = vec![Some(COMPONENT), Some(COMPONENT + 0x10)];
        let mut shape = Mock::shape();
        assert_eq!(
            run_apply(&mut host, &mut shape, false),
            Err("fragment changed after restore")
        );
        assert_eq!(host.fragment_calls.len(), 2);
        assert!(host.refresh_frag_calls.is_empty());

        let mut host = Mock::full_memory();
        host.body_value = BODY;
        host.put_u64(BODY + 8, TAG);
        host.on_restore
            .push((COMPONENT + 0x18, (FRAGMENT + 0x10).to_le_bytes().to_vec()));
        let mut shape = Mock::shape();
        assert_eq!(
            run_apply(&mut host, &mut shape, false),
            Err("fragment changed after restore")
        );
        assert_eq!(host.fragment_calls.len(), 2);
        assert!(host.refresh_frag_calls.is_empty());

        let mut host = Mock::full_memory();
        host.body_value = BODY;
        host.put_u64(BODY + 8, TAG);
        host.refresh_frag_fault = true;
        let mut shape = Mock::shape();
        assert_eq!(run_apply(&mut host, &mut shape, false), Err("geometry call faulted"));
        assert_eq!(host.refresh_frag_calls.len(), 1);
        assert_eq!(host.refresh_arg_calls.len(), 1);
    }

    fn shape_payload(groups: &[u16], points: &[[f32; 3]]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&(groups.len() as u32).to_le_bytes());
        out.extend_from_slice(&(points.len() as u32).to_le_bytes());
        for &g in groups {
            out.extend_from_slice(&g.to_le_bytes());
        }
        for p in points {
            for v in p {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        out
    }

    fn make_shape_bytes(groups: &[u16], points: &[[f32; 3]], model: u64) -> Vec<u8> {
        let mut out = Vec::with_capacity(24 + groups.len() * 2 + points.len() * 12);
        out.extend_from_slice(b"VDF1");
        out.extend_from_slice(&K_BUILD.to_le_bytes());
        out.extend_from_slice(&model.to_le_bytes());
        out.extend_from_slice(&(groups.len() as u32).to_le_bytes());
        out.extend_from_slice(&(points.len() as u32).to_le_bytes());
        for &g in groups {
            out.extend_from_slice(&g.to_le_bytes());
        }
        for p in points {
            for v in p {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        out
    }

    #[test]
    fn vehicle_model_checks_each_condition_in_order() {
        let mut host = Mock::new();
        host.allow(OBJECT);
        assert_eq!(vehicle_model(&mut host, VEH), (MODEL, OBJECT, ID));
        assert_eq!(host.entity_valid_calls, 1);
        assert_eq!(host.vehicle_object_calls, vec![VEH]);
        assert_eq!(host.exists_calls, vec![VEH]);
        assert_eq!(host.model_of_calls, vec![VEH]);
        assert_eq!(host.plausible_calls, vec![OBJECT]);

        let mut host = Mock::new();
        host.entity_valid_result = false;
        assert_eq!(vehicle_model(&mut host, VEH), (0, 0, 0));
        assert_eq!(host.entity_valid_calls, 1);
        assert!(host.vehicle_object_calls.is_empty());

        let mut host = Mock::new();
        host.vehicle_object_result = None;
        assert_eq!(vehicle_model(&mut host, VEH), (0, 0, 0));
        assert_eq!(host.vehicle_object_calls, vec![VEH]);
        assert!(host.plausible_calls.is_empty());

        let mut host = Mock::new();
        assert_eq!(vehicle_model(&mut host, VEH), (0, OBJECT, ID));
        assert_eq!(host.plausible_calls, vec![OBJECT]);
        assert!(host.exists_calls.is_empty());
        assert!(host.model_of_calls.is_empty());

        let mut host = Mock::new();
        host.allow(OBJECT);
        host.exists_result = false;
        assert_eq!(vehicle_model(&mut host, VEH), (0, OBJECT, ID));
        assert_eq!(host.exists_calls, vec![VEH]);
        assert!(host.model_of_calls.is_empty());

        let mut host = Mock::new();
        host.allow(OBJECT);
        host.model_of_result = None;
        assert_eq!(vehicle_model(&mut host, VEH), (0, OBJECT, ID));
        assert_eq!(host.model_of_calls, vec![VEH]);
    }

    #[test]
    fn capture_prefixes_header_and_releases_record_on_errors() {
        let mut host = Mock::new();
        host.allow(OBJECT);
        host.sample_payload = vec![1, 2, 3];
        let mut geo = GeometryRestore::new();
        let mut out = b"old".to_vec();
        assert_eq!(geo.capture(&mut host, VEH, &mut out), Ok(()));
        let mut expected = Vec::new();
        expected.extend_from_slice(b"VDF1");
        expected.extend_from_slice(&K_BUILD.to_le_bytes());
        expected.extend_from_slice(&MODEL.to_le_bytes());
        expected.extend_from_slice(&[1, 2, 3]);
        assert_eq!(out, expected);
        assert_eq!(out.len(), 19);
        assert_eq!(host.take_calls, vec![VEH]);
        assert_eq!(host.sample_calls, vec![KEY]);
        assert_eq!(host.release_calls, vec![KEY]);
        assert_eq!(host.entity_valid_calls, 1);
        assert_eq!(host.head_calls.len(), 17);
        assert!(host.logs.is_empty());

        let mut host = Mock::new();
        host.entity_valid_result = false;
        let mut geo = GeometryRestore::new();
        let mut out = b"old".to_vec();
        assert_eq!(geo.capture(&mut host, VEH, &mut out), Err("invalid vehicle"));
        assert!(out.is_empty());
        assert!(host.take_calls.is_empty());
        assert!(host.vehicle_object_calls.is_empty());

        let mut host = Mock::new();
        host.allow(OBJECT);
        host.take_key = 0;
        let mut geo = GeometryRestore::new();
        let mut out = b"old".to_vec();
        assert_eq!(geo.capture(&mut host, VEH, &mut out), Err("capture failed"));
        assert!(out.is_empty());
        assert_eq!(host.take_calls, vec![VEH]);
        assert!(host.sample_calls.is_empty());
        assert!(host.release_calls.is_empty());

        let mut host = Mock::new();
        host.allow(OBJECT);
        host.sample_result = Err("sample bad");
        host.sample_payload = b"partial".to_vec();
        let mut geo = GeometryRestore::new();
        let mut out = b"old".to_vec();
        assert_eq!(geo.capture(&mut host, VEH, &mut out), Err("sample bad"));
        assert_eq!(out, b"partial");
        assert_eq!(host.release_calls, vec![KEY]);

        let mut host = Mock::new();
        host.allow(OBJECT);
        host.sample_result = Err("sample bad");
        host.sample_payload = b"partial".to_vec();
        host.release_ok = false;
        let mut geo = GeometryRestore::new();
        let mut out = b"old".to_vec();
        assert_eq!(
            geo.capture(&mut host, VEH, &mut out),
            Err("record release failed")
        );
        assert!(out.is_empty());
        assert_eq!(host.release_calls, vec![KEY]);

        let mut host = Mock::new();
        host.bad_heads.insert(K_OBJECT_FROM_REF_RVA);
        let mut geo = GeometryRestore::new();
        let mut out = b"old".to_vec();
        assert_eq!(
            geo.capture(&mut host, VEH, &mut out),
            Err("unverified game build")
        );
        assert!(out.is_empty());
        assert_eq!(
            geo.capture(&mut host, VEH, &mut out),
            Err("unverified game build")
        );
        assert_eq!(host.logs.len(), 1);
        assert_eq!(host.head_calls.len(), 1);
        assert_eq!(host.entity_valid_calls, 0);
    }

    #[test]
    fn restore_applies_non_clean_packet_and_builds_block() {
        let mut host = Mock::full_memory();
        let bytes = make_shape_bytes(&[0], &[[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]], MODEL);
        let mut geo = GeometryRestore::new();
        assert_eq!(geo.restore(&mut host, VEH, &bytes), Ok(()));
        assert_eq!(host.take_calls.len(), 0);
        assert_eq!(host.sample_calls.len(), 0);
        assert_eq!(host.entity_valid_calls, 1);
        assert_eq!(host.fragment_calls, vec![(BASE, ID)]);
        assert_eq!(host.body_calls, vec![(BASE, ID)]);
        assert_eq!(host.restore_calls.len(), 1);
        let (base, controller, block) = &host.restore_calls[0];
        assert_eq!(*base, BASE);
        assert_eq!(*controller, CONTROLLER);
        assert_eq!(block.geometry.flags, 0x10);
        assert_eq!(block.geometry.reserved, [0u8; 6]);
        assert_eq!(block.geometry.points.capacity, 2);
        assert_eq!(block.geometry.points.count, 2);
        assert_ne!(block.geometry.points.data, 0);
        assert_eq!(block.geometry.points.data % 4, 0);
        assert_eq!(block.geometry.groups.capacity, 1);
        assert_eq!(block.geometry.groups.count, 1);
        assert_ne!(block.geometry.groups.data, 0);
        assert_eq!(block.geometry.groups.data % 2, 0);
        assert_eq!(block.extra, Array::default());
        assert_eq!(block.reserved, [0u8; 8]);
        assert!(host.refresh_arg_calls.is_empty());
        assert!(host.refresh_frag_calls.is_empty());
        assert!(host.logs.is_empty());
    }

    #[test]
    fn restore_clean_packet_leaves_pristine_capture_untouched() {
        let mut host = Mock::full_memory();
        host.sample_payload = shape_payload(&[], &[]);
        let clean = make_shape_bytes(&[], &[], MODEL);
        let mut geo = GeometryRestore::new();
        assert_eq!(geo.restore(&mut host, VEH, &clean), Ok(()));
        assert_eq!(host.entity_valid_calls, 2);
        assert_eq!(host.take_calls, vec![VEH]);
        assert_eq!(host.sample_calls, vec![KEY]);
        assert_eq!(host.release_calls, vec![KEY]);
        assert!(host.fragment_calls.is_empty());
        assert!(host.body_calls.is_empty());
        assert!(host.restore_calls.is_empty());
        assert!(host.refresh_arg_calls.is_empty());
        assert!(host.logs.is_empty());
    }

    #[test]
    fn restore_clean_packet_fills_rest_points_and_restores() {
        let mut host = Mock::full_memory();
        host.sample_payload = shape_payload(&[0], &[[0.5, 0.5, 0.5], [-0.5, -0.5, -0.5]]);
        let clean = make_shape_bytes(&[], &[], MODEL);
        let mut geo = GeometryRestore::new();
        assert_eq!(geo.restore(&mut host, VEH, &clean), Ok(()));
        assert_eq!(host.entity_valid_calls, 3);
        assert_eq!(host.take_calls, vec![VEH]);
        assert_eq!(host.sample_calls, vec![KEY]);
        assert_eq!(host.release_calls, vec![KEY]);
        assert_eq!(host.fragment_calls, vec![(BASE, ID)]);
        assert_eq!(host.restore_calls.len(), 1);
        let (_, _, block) = &host.restore_calls[0];
        assert_eq!(block.geometry.points.capacity, 2);
        assert_eq!(block.geometry.points.count, 2);
        assert_eq!(block.geometry.groups.capacity, 1);
        assert_eq!(block.geometry.groups.count, 1);
        assert_eq!(
            host.reads
                .iter()
                .filter(|&&(a, n)| a == REST && n == 12)
                .count(),
            1
        );
        assert_eq!(
            host.reads
                .iter()
                .filter(|&&(a, n)| a == REST + 12 && n == 12)
                .count(),
            1
        );
        assert!(host.logs.is_empty());
    }

    #[test]
    fn restore_rejects_unverified_build_and_invalid_vehicle() {
        let bytes = make_shape_bytes(&[], &[], MODEL);
        let mut host = Mock::new();
        host.bad_heads.insert(K_OBJECT_FROM_REF_RVA);
        let mut geo = GeometryRestore::new();
        assert_eq!(
            geo.restore(&mut host, VEH, &bytes),
            Err("unverified game build")
        );
        assert!(host.vehicle_object_calls.is_empty());
        assert_eq!(host.logs.len(), 1);

        let mut host = Mock::new();
        host.entity_valid_result = false;
        let mut geo = GeometryRestore::new();
        assert_eq!(geo.restore(&mut host, VEH, &bytes), Err("invalid vehicle"));
        assert_eq!(host.head_calls.len(), 17);
        assert!(host.vehicle_object_calls.is_empty());

        let mut host = Mock::new();
        host.allow(OBJECT);
        host.exists_result = false;
        let mut geo = GeometryRestore::new();
        assert_eq!(geo.restore(&mut host, VEH, &bytes), Err("invalid vehicle"));
        assert_eq!(host.exists_calls, vec![VEH]);
        assert!(host.take_calls.is_empty());
    }

    #[test]
    fn restore_rejects_bad_packet_and_capture_failures() {
        let clean = make_shape_bytes(&[], &[], MODEL);

        let mut host = Mock::full_memory();
        host.sample_result = Err("no record table");
        let mut geo = GeometryRestore::new();
        assert_eq!(
            geo.restore(&mut host, VEH, &clean),
            Err("no record table")
        );
        assert_eq!(host.take_calls, vec![VEH]);
        assert_eq!(host.sample_calls, vec![KEY]);
        assert_eq!(host.release_calls, vec![KEY]);
        assert!(host.fragment_calls.is_empty());

        let mut host = Mock::full_memory();
        host.sample_result = Err("no record table");
        host.release_ok = false;
        let mut geo = GeometryRestore::new();
        assert_eq!(
            geo.restore(&mut host, VEH, &clean),
            Err("record release failed")
        );
        assert_eq!(host.release_calls, vec![KEY]);

        let mut host = Mock::full_memory();
        host.sample_payload = b"junk".to_vec();
        let mut geo = GeometryRestore::new();
        assert_eq!(geo.restore(&mut host, VEH, &clean), Err("bad format"));
        assert_eq!(host.release_calls, vec![KEY]);
        assert!(host.restore_calls.is_empty());

        let mut host = Mock::full_memory();
        let mut geo = GeometryRestore::new();
        assert_eq!(geo.restore(&mut host, VEH, b"bad"), Err("bad format"));
        assert_eq!(host.entity_valid_calls, 1);
        assert!(host.take_calls.is_empty());

        let mut host = Mock::full_memory();
        let zeros = [0u8; 24];
        let mut geo = GeometryRestore::new();
        assert_eq!(geo.restore(&mut host, VEH, &zeros), Err("bad format"));
        let mut wrong_model = make_shape_bytes(&[], &[], MODEL + 1);
        let mut geo = GeometryRestore::new();
        assert_eq!(
            geo.restore(&mut host, VEH, &wrong_model),
            Err("wrong model or build")
        );
        assert!(host.take_calls.is_empty());
        wrong_model.truncate(23);
        let mut geo = GeometryRestore::new();
        assert_eq!(geo.restore(&mut host, VEH, &wrong_model), Err("bad format"));
        assert!(host.take_calls.is_empty());
    }

    #[test]
    fn restore_rejects_changed_vehicle_after_capture() {
        let clean = make_shape_bytes(&[], &[], MODEL);
        let payload = shape_payload(&[0], &[[0.5, 0.5, 0.5], [-0.5, -0.5, -0.5]]);
        let other = 0x9000u64;

        let mut host = Mock::full_memory();
        host.allow(other);
        host.sample_payload = payload.clone();
        host.vehicle_object_queue = vec![
            Some((OBJECT, ID)),
            Some((OBJECT, ID)),
            Some((other, ID)),
        ];
        let mut geo = GeometryRestore::new();
        assert_eq!(geo.restore(&mut host, VEH, &clean), Err("vehicle changed"));
        assert_eq!(host.vehicle_object_calls, vec![VEH, VEH, VEH]);
        assert!(host.restore_calls.is_empty());

        let mut host = Mock::full_memory();
        host.sample_payload = payload.clone();
        host.vehicle_object_queue = vec![
            Some((OBJECT, ID)),
            Some((OBJECT, ID)),
            Some((OBJECT, ID + 1)),
        ];
        let mut geo = GeometryRestore::new();
        assert_eq!(geo.restore(&mut host, VEH, &clean), Err("vehicle changed"));
        assert!(host.restore_calls.is_empty());

        let mut host = Mock::full_memory();
        host.sample_payload = payload;
        host.model_of_queue = vec![Some(MODEL), Some(MODEL), Some(MODEL + 1)];
        let mut geo = GeometryRestore::new();
        assert_eq!(geo.restore(&mut host, VEH, &clean), Err("vehicle changed"));
        assert!(host.restore_calls.is_empty());
    }

    #[test]
    fn restore_propagates_apply_geometry_errors() {
        let mut host = Mock::full_memory();
        host.put_u64(TOPOLOGY + 0x40, 0x9999);
        host.sample_payload = shape_payload(&[0], &[[0.5, 0.5, 0.5], [-0.5, -0.5, -0.5]]);
        let clean = make_shape_bytes(&[], &[], MODEL);
        let mut geo = GeometryRestore::new();
        assert_eq!(
            geo.restore(&mut host, VEH, &clean),
            Err("missing rest points")
        );
        assert!(host.restore_calls.is_empty());

        let mut host = Mock::full_memory();
        host.put(DESCRIPTORS, &[0u8; 22]);
        let bytes = make_shape_bytes(&[0], &[[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]], MODEL);
        let mut geo = GeometryRestore::new();
        assert_eq!(
            geo.restore(&mut host, VEH, &bytes),
            Err(dentpacket::K_INCOMPATIBLE_TOPOLOGY)
        );
        assert!(host.restore_calls.is_empty());
    }
}
