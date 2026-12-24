use std::ffi::c_void;
use std::sync::Arc;

use mlua::{LightUserData, Lua, MultiValue, UserData, Value};

use crate::natives::{self, NativeDef};
use crate::script_guard;

use super::env::Entity;
use super::state::{
    arg, bad_arg, lua_err, opt_number, opt_string, to_integer_loose, to_number, type_name,
    SharedCell,
};

const MEM_COMMIT: u32 = 0x1000;
const MEM_RESERVE: u32 = 0x2000;
const MEM_RELEASE: u32 = 0x8000;
const PAGE_NOACCESS: u32 = 0x01;
const PAGE_READONLY: u32 = 0x02;
const PAGE_READWRITE: u32 = 0x04;
const PAGE_WRITECOPY: u32 = 0x08;
const PAGE_EXECUTE_READ: u32 = 0x20;
const PAGE_EXECUTE_READWRITE: u32 = 0x40;
const PAGE_EXECUTE_WRITECOPY: u32 = 0x80;
const PAGE_GUARD: u32 = 0x100;

#[repr(C)]
struct MemoryBasicInformation {
    base_address: usize,
    allocation_base: usize,
    allocation_protect: u32,
    partition_id: u16,
    _pad0: u16,
    region_size: usize,
    state: u32,
    protect: u32,
    kind: u32,
}

extern "system" {
    fn VirtualAlloc(address: *mut u8, size: usize, allocation_type: u32, protect: u32) -> *mut u8;
    fn VirtualFree(address: *mut u8, size: usize, free_type: u32) -> i32;
    fn VirtualQuery(address: *const u8, buffer: *mut MemoryBasicInformation, length: usize) -> usize;
}

fn query(address: u64) -> Option<MemoryBasicInformation> {
    let mut mbi = MemoryBasicInformation {
        base_address: 0,
        allocation_base: 0,
        allocation_protect: 0,
        partition_id: 0,
        _pad0: 0,
        region_size: 0,
        state: 0,
        protect: 0,
        kind: 0,
    };
    let got = unsafe { VirtualQuery(address as *const u8, &mut mbi, std::mem::size_of::<MemoryBasicInformation>()) };
    if got == 0 {
        None
    } else {
        Some(mbi)
    }
}

pub(crate) struct StringArena {
    base: *mut u8,
    cap: usize,
    used: usize,
    tried: bool,
}

unsafe impl Send for StringArena {}

impl StringArena {
    pub(crate) const fn new() -> Self {
        StringArena { base: std::ptr::null_mut(), cap: 0, used: 0, tried: false }
    }

    fn ensure(&mut self) {
        if self.tried {
            return;
        }
        self.tried = true;
        let want = 4usize << 20;
        let guard = 64usize << 10;
        let memory = unsafe { VirtualAlloc(std::ptr::null_mut(), want + guard, MEM_RESERVE, PAGE_NOACCESS) };
        if memory.is_null() {
            return;
        }
        let committed = unsafe { VirtualAlloc(memory, want, MEM_COMMIT, PAGE_READWRITE) };
        if committed.is_null() {
            unsafe {
                VirtualFree(memory, 0, MEM_RELEASE);
            }
            return;
        }
        self.base = memory;
        self.cap = want;
    }

    pub(crate) fn try_put(&mut self, bytes: &[u8]) -> Option<u64> {
        self.ensure();
        let n = bytes.len();
        let at = match script_guard::arena_place(self.used, self.cap, n) {
            Some(at) => at,
            None => script_guard::arena_place(0, self.cap, n)?,
        };
        let slack = script_guard::STRING_SLACK;
        if at + n + slack > self.cap {
            return None;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), self.base.add(at), n);
            std::ptr::write_bytes(self.base.add(at + n), 0, slack);
        }
        self.used = at + n + slack;
        Some(self.base as u64 + at as u64)
    }
}

impl Drop for StringArena {
    fn drop(&mut self) {
        if !self.base.is_null() {
            unsafe {
                VirtualFree(self.base, 0, MEM_RELEASE);
            }
            self.base = std::ptr::null_mut();
        }
    }
}

pub(crate) fn committed_at(address: u32) -> bool {
    query(address as u64).is_some_and(|mbi| mbi.state == MEM_COMMIT)
}

pub(crate) fn refused_number(sh: &mut super::state::Shared, id: u64, value: u32) {
    if sh.refused_number_said >= 8 {
        return;
    }
    sh.refused_number_said += 1;
    let line = format!(
        "scripts: native 0x{:016X}: the number 0x{:08X} names memory of the game; the native got 0 instead",
        id, value
    );
    sh.log_line(&line);
}

pub(crate) fn push_safe_string(lua: &Lua, pointer: u64) -> mlua::Result<Value> {
    if pointer < 0x10000 {
        return Ok(Value::Nil);
    }
    let Some(mbi) = query(pointer) else {
        return Ok(Value::Nil);
    };
    let readable =
        PAGE_READONLY | PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY;
    if mbi.state != MEM_COMMIT || (mbi.protect & (PAGE_GUARD | PAGE_NOACCESS)) != 0 || (mbi.protect & readable) == 0 {
        return Ok(Value::Nil);
    }
    let end = (mbi.base_address as u64).wrapping_add(mbi.region_size as u64);
    if end <= pointer {
        return Ok(Value::Nil);
    }
    let room = ((end - pointer) as usize).min(4096);
    let bytes = unsafe { std::slice::from_raw_parts(pointer as *const u8, room) };
    let Some(length) = bytes.iter().position(|&b| b == 0) else {
        return Ok(Value::Nil);
    };
    Ok(Value::String(lua.create_string(&bytes[..length])?))
}

static RES_INT: u8 = b'i';
static RES_FLOAT: u8 = b'f';
static RES_STRING: u8 = b's';
static RES_VECTOR: u8 = b'v';
static RES_LONG: u8 = b'a';

fn marker_char(value: &Value) -> Option<char> {
    let Value::LightUserData(LightUserData(ptr)) = value else {
        return None;
    };
    let p = *ptr as usize;
    if p == &RES_INT as *const u8 as usize {
        Some('i')
    } else if p == &RES_FLOAT as *const u8 as usize {
        Some('f')
    } else if p == &RES_STRING as *const u8 as usize {
        Some('s')
    } else if p == &RES_VECTOR as *const u8 as usize {
        Some('v')
    } else if p == &RES_LONG as *const u8 as usize {
        Some('a')
    } else {
        None
    }
}

pub(crate) fn marker_value(ch: char) -> Value {
    let ptr: *const u8 = match ch {
        'i' => &RES_INT,
        'f' => &RES_FLOAT,
        's' => &RES_STRING,
        'v' => &RES_VECTOR,
        'a' => &RES_LONG,
        _ => &RES_LONG,
    };
    Value::LightUserData(LightUserData(ptr as *mut c_void))
}

pub(crate) fn result_marker_fn(lua: &Lua, name: &str) -> mlua::Result<Value> {
    let marker = match name {
        "ResultAsInteger" => marker_value('i'),
        "ResultAsFloat" => marker_value('f'),
        "ResultAsString" => marker_value('s'),
        "ResultAsVector" => marker_value('v'),
        _ => marker_value('a'),
    };
    let f = lua.create_function(move |_, _: MultiValue| Ok(marker.clone()))?;
    Ok(Value::Function(f))
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PointerArg {
    pub ty: u8,
    pub i: i32,
    pub f: f32,
}

impl UserData for PointerArg {}

pub(crate) fn pointer_value(lua: &Lua, ty: char, args: &[Value]) -> mlua::Result<Value> {
    let first = arg(args, 1);
    let mut pa = PointerArg { ty: ty as u8, i: 0, f: 0.0 };
    if ty == 'i' && to_number(&first).is_some() {
        pa.i = to_integer_loose(&first) as i32;
    } else if ty == 'f' && to_number(&first).is_some() {
        pa.f = to_number(&first).unwrap_or(0.0) as f32;
    }
    Ok(Value::UserData(lua.create_userdata(pa)?))
}

fn pointer_of(value: &Value) -> Option<PointerArg> {
    let Value::UserData(ud) = value else {
        return None;
    };
    ud.borrow::<PointerArg>().ok().map(|p| *p)
}

#[repr(C, align(16))]
struct Slot {
    bytes: [u8; 32],
    ty: u8,
}

impl Slot {
    fn zeroed(ty: u8) -> Self {
        Slot { bytes: [0u8; 32], ty }
    }

    fn write_i32(&mut self, v: i32) {
        self.bytes[0..4].copy_from_slice(&v.to_le_bytes());
    }

    fn write_f32(&mut self, v: f32) {
        self.bytes[0..4].copy_from_slice(&v.to_le_bytes());
    }

    fn read_i32(&self) -> i32 {
        i32::from_le_bytes([self.bytes[0], self.bytes[1], self.bytes[2], self.bytes[3]])
    }

    fn read_f32(&self) -> f32 {
        f32::from_le_bytes([self.bytes[0], self.bytes[1], self.bytes[2], self.bytes[3]])
    }

    fn read_entity(&self) -> Entity {
        let mut a = [0u8; 8];
        let mut b = [0u8; 8];
        a.copy_from_slice(&self.bytes[0..8]);
        b.copy_from_slice(&self.bytes[8..16]);
        Entity { a: u64::from_le_bytes(a), b: u64::from_le_bytes(b) }
    }

    fn read_vec(&self) -> (f32, f32, f32) {
        let x = f32::from_le_bytes([self.bytes[0], self.bytes[1], self.bytes[2], self.bytes[3]]);
        let y = f32::from_le_bytes([self.bytes[4], self.bytes[5], self.bytes[6], self.bytes[7]]);
        let z = f32::from_le_bytes([self.bytes[8], self.bytes[9], self.bytes[10], self.bytes[11]]);
        (x, y, z)
    }
}

pub(crate) fn push32(out: &mut Vec<u64>, v: u32) {
    out.push(v as u64);
}

pub(crate) fn push_f(out: &mut Vec<u64>, f: f32) {
    out.push(f.to_bits() as u64);
}

pub(crate) fn push_vec(out: &mut Vec<u64>, x: f32, y: f32, z: f32) {
    let mut c0 = [0u8; 8];
    c0[0..4].copy_from_slice(&x.to_bits().to_le_bytes());
    c0[4..8].copy_from_slice(&y.to_bits().to_le_bytes());
    out.push(u64::from_le_bytes(c0));
    out.push(z.to_bits() as u64);
}

fn vector3(lua: &Lua, x: f32, y: f32, z: f32) -> mlua::Result<Value> {
    let globals = lua.globals();
    let f: mlua::Function = match globals.get("vector3") {
        Ok(f) => f,
        Err(_) => return Ok(Value::Nil),
    };
    let v: Value = f.call((x as f64, y as f64, z as f64))?;
    Ok(v)
}

fn native_vec3(lua: &Lua, value: &Value) -> Option<[f32; 3]> {
    let globals = lua.globals();
    let f: mlua::Function = globals.get("__vimp_vecparts").ok()?;
    let (n, x, y, z): (usize, Option<f64>, Option<f64>, Option<f64>) = f.call(value.clone()).ok()?;
    if n >= 3 {
        Some([x.unwrap_or(0.0) as f32, y.unwrap_or(0.0) as f32, z.unwrap_or(0.0) as f32])
    } else {
        None
    }
}

fn push_result(lua: &Lua, ret: char, r: Option<&[u64]>, sh: &mut super::state::Shared) -> mlua::Result<Option<Value>> {
    let first = r.and_then(|v| v.first().copied()).unwrap_or(0);
    match ret {
        '-' => Ok(None),
        'b' => Ok(Some(Value::Boolean((first & 0xFF) != 0))),
        'i' | 'h' => Ok(Some(Value::Integer(first as u32 as i32 as i64))),
        'k' => Ok(Some(Value::Integer(first as i64))),
        'f' => Ok(Some(Value::Number(f32::from_bits(first as u32) as f64))),
        'e' => {
            let e = match r {
                Some(v) if v.len() >= 2 => Entity { a: v[0], b: v[1] },
                _ => Entity::default(),
            };
            Ok(Some(Value::Integer(sh.handle_of(&e))))
        }
        'v' => {
            let v = r.unwrap_or(&[]);
            let first = v.first().copied().unwrap_or(0);
            let second = v.get(1).copied().unwrap_or(0);
            let x = f32::from_bits(first as u32);
            let y = f32::from_bits((first >> 32) as u32);
            let z = f32::from_bits(second as u32);
            Ok(Some(vector3(lua, x, y, z)?))
        }
        's' => Ok(Some(push_safe_string(lua, first)?)),
        _ => Ok(Some(Value::Integer(first as i64))),
    }
}

pub(crate) fn forget_blip(sh: &mut super::state::Shared, handle: i32) {
    for vm in sh.vms.iter_mut() {
        vm.blips.remove(&handle);
    }
}

pub(crate) fn forget_blip_in(sh: &mut super::state::Shared, vm_index: usize, handle: i32) {
    if let Some(vm) = sh.vms.get_mut(vm_index) {
        vm.blips.remove(&handle);
    }
}

fn remember_blip(sh: &mut super::state::Shared, owner: usize, handle: i32) {
    let slot = handle & !0xFF;
    for i in 0..sh.vms.len() {
        let first = sh.vms[i].blips.range(slot..).next().map(|(k, _)| *k);
        if let Some(key) = first {
            if (key & !0xFF) == slot {
                if key == handle {
                    sh.vms[i].blips.remove(&key);
                } else {
                    forget_blip_in(sh, i, key);
                }
            }
        }
    }
    if let Some(vm) = sh.vms.get_mut(owner) {
        vm.blips.entry(handle).or_default();
    }
}

pub(crate) fn queue_blip(vm: &mut super::state::Vm, handle: i32) {
    let Some(options) = vm.blips.get_mut(&handle) else {
        return;
    };
    if !options.visible && options.scale == 0.0 {
        options.retries = 0;
        return;
    }
    options.retries = 6;
    vm.pending_blips = true;
}

pub(crate) fn refresh_blips(sh: &mut super::state::Shared, index: usize) {
    if index >= sh.vms.len() || !sh.vms[index].pending_blips {
        return;
    }
    sh.vms[index].pending_blips = false;
    let handles: Vec<i32> = sh.vms[index].blips.keys().copied().collect();
    let mut again = false;
    for h in handles {
        let Some(options) = sh.vms[index].blips.get_mut(&h) else {
            continue;
        };
        if options.retries == 0 {
            continue;
        }
        options.retries -= 1;
        if options.retries > 0 {
            again = true;
        }
    }
    if again {
        sh.vms[index].pending_blips = true;
    }
}

pub(crate) fn delete_prompts(sh: &mut super::state::Shared, owner: &str) {
    let owned: Vec<i32> = sh
        .prompts
        .prompts
        .iter()
        .filter(|(_, info)| info.owner == owner)
        .map(|(id, _)| *id)
        .collect();
    for p in owned {
        sh.prompts.prompts.remove(&p);
        let _ = sh.env.native_call(natives::PROMPT_DELETE, &[p as u32 as u64]);
    }
}

fn number_value(cell: &Arc<SharedCell>, id: u64, value: u32) -> u64 {
    if !script_guard::number_names_memory(value, committed_at) {
        return value as u64;
    }
    let mut sh = cell.lock();
    refused_number(&mut sh, id, value);
    0
}

pub(crate) fn call_native(
    lua: &Lua,
    cell: &Arc<SharedCell>,
    res: &str,
    d: &'static NativeDef,
    args: &[Value],
    first: usize,
    owner: Option<&str>,
) -> mlua::Result<MultiValue> {
    if natives::refused_native(d.id) {
        return Err(lua_err(format!("{} is not available: it hangs the game with these arguments", d.name)));
    }
    let env = { cell.lock().env.clone() };
    if natives::gives_order(d) {
        let h = to_integer_loose(&arg(args, first + 1));
        let e = { cell.lock().entity_of(h) };
        if !env.ped_takes_orders(e) {
            return Ok(MultiValue::new());
        }
    }
    if natives::sets_world(d.name) {
        let now = env.now_ms();
        cell.lock().world_touched_at = now;
    }
    if (d.id == natives::SCENARIO_IN_PLACE_HASH || d.id == natives::SCENARIO_AT_POSITION)
        && matches!(args.get(first), Some(Value::Integer(_)))
    {
        let mut sh = cell.lock();
        let ped = sh.entity_of(to_integer_loose(&arg(args, first + 1)));
        let hash = natives::arg_hash(&arg(args, first + 2)) as u32;
        let seq = sh.scenario_ask.seq.wrapping_add(1);
        sh.scenario_ask.ped = ped;
        sh.scenario_ask.hash = hash;
        sh.scenario_ask.seq = seq;
    }
    let attaches = d.id == natives::ATTACH_ENTITY;
    let mut att = super::env::Attach::default();
    let mut att_ints = 0;
    let mut att_bools: u32 = 0;
    let mut att_vecs = 0;
    let mut att_entities = 0;
    let mut slots: Vec<Box<Slot>> = Vec::new();
    let mut heap: Vec<Vec<u8>> = Vec::new();
    let mut a64: Vec<u64> = Vec::new();
    let mut index = first;
    let mut consumed_end = first;
    let format = d.args.as_bytes();
    let args_len = args.len();
    let get_arg = |i: usize| -> Value { args.get(i).cloned().unwrap_or(Value::Nil) };
    for &fmt in format {
        let value = get_arg(index);
        match fmt {
            b'i' => {
                let v = natives::arg_int(&value);
                if attaches {
                    let slot = if att_ints == 0 { &mut att.bone } else { &mut att.order };
                    *slot = v as i32;
                    att_ints += 1;
                }
                push32(&mut a64, v);
                index += 1;
            }
            b'h' => {
                a64.push(natives::arg_hash(&value));
                index += 1;
            }
            b'f' => {
                push_f(&mut a64, to_number(&value).unwrap_or(0.0) as f32);
                index += 1;
            }
            b'b' => {
                let on = truthy(&value);
                if attaches && on && att_bools < 8 {
                    att.bits |= 1u8 << att_bools;
                }
                att_bools = att_bools.wrapping_add(1);
                a64.push(if on { 1 } else { 0 });
                index += 1;
            }
            b'e' => {
                let h = to_integer_loose(&value);
                let e = { cell.lock().entity_of(h) };
                if attaches {
                    if att_entities == 0 {
                        att.what = e;
                    } else {
                        att.to = e;
                    }
                    att_entities += 1;
                }
                a64.push(e.a);
                a64.push(e.b);
                index += 1;
            }
            b'v' => {
                let mut place: Option<[f32; 3]> = native_vec3(lua, &value);
                let mut used = 1usize;
                if place.is_none() {
                    if let Value::Table(t) = &value {
                        let mut c = [0f32; 3];
                        for k in 0..3 {
                            let item: Value = t.raw_get(k + 1)?;
                            c[k] = to_number(&item).unwrap_or(0.0) as f32;
                        }
                        place = Some(c);
                    } else {
                        place = Some([
                            to_number(&value).unwrap_or(0.0) as f32,
                            to_number(&get_arg(index + 1)).unwrap_or(0.0) as f32,
                            to_number(&get_arg(index + 2)).unwrap_or(0.0) as f32,
                        ]);
                        used = 3;
                    }
                }
                let p = place.unwrap_or([0.0; 3]);
                if attaches && att_vecs < 2 {
                    if att_vecs == 0 {
                        att.off = p;
                    } else {
                        att.rot = p;
                    }
                    att_vecs += 1;
                }
                push_vec(&mut a64, p[0], p[1], p[2]);
                index += used;
            }
            _ => {
                let mut c: u64 = 0;
                let is_pointer = pointer_of(&value).is_some();
                if natives::writes_height(d.id) && !is_pointer {
                    if slots.len() < 8 {
                        let mut slot = Box::new(Slot::zeroed(b'f'));
                        slot.write_f32(0.0);
                        let ptr = (&mut *slot) as *mut Slot as u64;
                        slots.push(slot);
                        a64.push(ptr);
                    } else {
                        a64.push(0);
                    }
                    index += 1;
                    consumed_end = index;
                    continue;
                }
                match &value {
                    Value::String(s) => {
                        let bytes = s.as_bytes();
                        if bytes.len() <= script_guard::MAX_NATIVE_STRING {
                            let mut put = { cell.lock().arena.try_put(&bytes) };
                            if put.is_none() {
                                put = None;
                            }
                            if let Some(addr) = put {
                                c = addr;
                            } else {
                                let mut buf = vec![0u8; bytes.len() + script_guard::STRING_SLACK];
                                buf[..bytes.len()].copy_from_slice(&bytes);
                                c = buf.as_ptr() as u64;
                                heap.push(buf);
                            }
                        }
                    }
                    Value::Boolean(b) => c = if *b { 1 } else { 0 },
                    Value::Integer(i) => c = number_value(cell, d.id, *i as u32),
                    Value::Number(f) => {
                        let bits = (*f as f32).to_bits();
                        c = number_value(cell, d.id, bits);
                    }
                    Value::UserData(_) => {
                        if let Some(pa) = pointer_of(&value) {
                            if slots.len() < 8 {
                                let mut slot = Box::new(Slot::zeroed(pa.ty));
                                match pa.ty {
                                    b'i' => slot.write_i32(pa.i),
                                    b'f' => slot.write_f32(pa.f),
                                    _ => {}
                                }
                                let ptr = (&mut *slot) as *mut Slot as u64;
                                slots.push(slot);
                                c = ptr;
                            }
                        }
                    }
                    _ => {}
                }
                a64.push(c);
                index += 1;
            }
        }
        consumed_end = index;
    }
    let mut removed = 0i32;
    let removal_call = natives::BLIP_FORGET_IDS.contains(&d.id);
    if owner.is_some()
        && removal_call
        && !slots.is_empty()
        && slots[0].ty == b'i'
        && matches!(args.get(first), Some(Value::UserData(_)))
    {
        removed = slots[0].read_i32();
    }
    let result = env.native_call(d.id, &a64);
    if attaches {
        env.attached(&att);
    }
    {
        let mut sh = cell.lock();
        if removed > 0 {
            let remaining = slots.first().map(|s| s.read_i32()).unwrap_or(0);
            if remaining == 0 {
                forget_blip(&mut sh, removed);
            }
        }
        if let Some(owner_name) = owner {
            let owner_idx = sh.find_vm(owner_name);
            if let Some(idx) = owner_idx {
                let first_value = result.as_ref().and_then(|v| v.first().copied()).unwrap_or(0);
                if natives::BLIP_ADD_IDS.contains(&d.id) && (first_value as u32 as i32) > 0 {
                    remember_blip(&mut sh, idx, first_value as u32 as i32);
                }
                if natives::BLIP_RETRY_IDS.contains(&d.id) {
                    let handle = to_integer_loose(&arg(args, first + 1)) as i32;
                    if sh.vms[idx].blips.contains_key(&handle) {
                        let vm = &mut sh.vms[idx];
                        let options = vm.blips.get(&handle).cloned();
                        if let Some(mut options) = options {
                            if !options.visible && options.scale == 0.0 {
                                options.retries = 0;
                            } else {
                                options.retries = 6;
                                vm.pending_blips = true;
                            }
                            vm.blips.insert(handle, options);
                        }
                    }
                }
            }
        }
    }
    let mut marker: Option<char> = None;
    for v in args.iter().skip(consumed_end.min(args_len)) {
        if let Some(ch) = marker_char(v) {
            marker = Some(ch);
        }
    }
    let mut ret = d.ret as char;
    if ret == 'a' && marker == Some('s') {
        ret = 's';
    }
    let mut values: Vec<Value> = Vec::new();
    let mut sh = cell.lock();
    if let Some(v) = push_result(lua, ret, result.as_deref(), &mut sh)? {
        values.push(v);
    }
    for slot in &slots {
        match slot.ty {
            b'i' => values.push(Value::Integer(slot.read_i32() as i64)),
            b'f' => values.push(Value::Number(slot.read_f32() as f64)),
            b'e' => {
                let e = slot.read_entity();
                values.push(Value::Integer(sh.handle_of(&e)));
            }
            _ => {
                let (x, y, z) = slot.read_vec();
                values.push(vector3(lua, x, y, z)?);
            }
        }
    }
    drop(sh);
    let _ = res;
    Ok(MultiValue::from_vec(values))
}

fn truthy(value: &Value) -> bool {
    !matches!(value, Value::Nil | Value::Boolean(false))
}

pub(crate) fn l_building_door(
    lua: &Lua,
    cell: &Arc<SharedCell>,
    res: &str,
    args: &[Value],
) -> mlua::Result<MultiValue> {
    let _ = lua;
    let env = { cell.lock().env.clone() };
    let e = {
        let sh = cell.lock();
        sh.entity_of(to_integer_loose(&arg(args, 1)))
    };
    let Some(found) = env.native_call(natives::DOOR_FROM_ENTITY, &[e.a, e.b]) else {
        return Ok(MultiValue::new());
    };
    let id = found.first().copied().unwrap_or(0);
    if id == 0 {
        return Ok(MultiValue::new());
    }
    if let Value::Integer(exp) = arg(args, 3) {
        if exp != 0 && exp as u64 != id {
            return Ok(MultiValue::new());
        }
    }
    let mode = opt_string(args, 2, "read")?;
    let request_flags = |scripted: bool, mask: u32, val: u32, extra: u32| {
        let _ = env.native_call(
            natives::REQUEST_DOOR_FLAGS,
            &[id, if scripted { 1 } else { 0 }, mask as u64, val as u64, extra as u64],
        );
    };
    match mode.as_str() {
        "unlock" => request_flags(false, 0x0028_0001, 0, 0),
        "lock" => {
            let _ = env.native_call(natives::CLOSE_DOOR, &[id, 1, 0]);
            request_flags(false, 0x0000_0001, 0x0000_0001, 0);
        }
        "clear" => {
            let _ = env.native_call(natives::CLEAR_DOOR_FLAGS, &[id, 0]);
            let _ = env.native_call(natives::CLEAR_DOOR_FLAGS, &[id, 1]);
        }
        "move" => {
            let target = opt_number(args, 4, 0.0)? as f32;
            if target == 0.0 {
                let _ = env.native_call(natives::CLOSE_DOOR, &[id, 0, 0]);
            } else {
                let _ = env.native_call(natives::SET_DOOR_OPEN_RATIO, &[id, target.to_bits() as u64, 0, 1]);
            }
        }
        _ => {}
    }
    let locked = env
        .native_call(natives::IS_LOCKED_DOOR, &[id])
        .and_then(|r| r.first().copied())
        .is_some_and(|v| (v & 0xFF) != 0);
    let ratio_raw = env
        .native_call(natives::GET_DOOR_OPEN_RATIO, &[id])
        .and_then(|r| r.first().copied())
        .unwrap_or(0);
    let ratio = f32::from_bits(ratio_raw as u32);
    let _ = res;
    Ok(MultiValue::from_vec(vec![
        Value::Integer(id as i64),
        Value::Boolean(locked),
        Value::Number(ratio as f64),
    ]))
}

pub(crate) fn l_invoke(
    lua: &Lua,
    cell: &Arc<SharedCell>,
    res: &str,
    args: &[Value],
) -> mlua::Result<MultiValue> {
    let v = arg(args, 1);
    let Some(id) = super::state::to_integer_exact(&v) else {
        return Err(bad_arg(1, &format!("number has no integer representation, got {}", type_name(&v))));
    };
    let Some(d) = natives::find_by_id(id as u64) else {
        return Err(lua_err(format!("InvokeNative: unknown native 0x{:016x}", id as u64)));
    };
    call_native(lua, cell, res, d, args, 1, Some(res))
}

pub(crate) fn l_native(
    lua: &Lua,
    cell: &Arc<SharedCell>,
    res: &str,
    d: &'static NativeDef,
    args: &[Value],
) -> mlua::Result<MultiValue> {
    call_native(lua, cell, res, d, args, 0, Some(res))
}

pub(crate) fn prompt_register_end(
    lua: &Lua,
    cell: &Arc<SharedCell>,
    res: &str,
    d: &'static NativeDef,
    args: &[Value],
) -> mlua::Result<MultiValue> {
    let out = call_native(lua, cell, res, d, args, 0, None)?;
    let prompt = natives::arg_int(&arg(args, 1)) as i32;
    let mut sh = cell.lock();
    sh.prompts.prompts.entry(prompt).or_insert_with(|| super::state::PromptInfo { owner: res.to_string(), text: String::new() });
    Ok(out)
}

pub(crate) fn prompt_delete(
    lua: &Lua,
    cell: &Arc<SharedCell>,
    res: &str,
    d: &'static NativeDef,
    args: &[Value],
) -> mlua::Result<MultiValue> {
    let prompt = natives::arg_int(&arg(args, 1)) as i32;
    cell.lock().prompts.prompts.remove(&prompt);
    call_native(lua, cell, res, d, args, 0, None)
}

pub(crate) fn prompt_set_text(
    lua: &Lua,
    cell: &Arc<SharedCell>,
    res: &str,
    d: &'static NativeDef,
    args: &[Value],
) -> mlua::Result<MultiValue> {
    if let Value::String(s) = arg(args, 2) {
        let prompt = natives::arg_int(&arg(args, 1)) as i32;
        let text = s.to_string_lossy();
        let mut sh = cell.lock();
        if let Some(info) = sh.prompts.prompts.get_mut(&prompt) {
            info.text = text;
        }
        return Ok(MultiValue::new());
    }
    call_native(lua, cell, res, d, args, 0, None)
}

pub(crate) fn delete_scenario_point(
    lua: &Lua,
    cell: &Arc<SharedCell>,
    res: &str,
    d: &'static NativeDef,
    args: &[Value],
) -> mlua::Result<MultiValue> {
    let _ = (lua, res, d);
    let id = super::state::opt_integer(args, 1, 0)?;
    let mut e = { cell.lock().entity_of(id) };
    if !e.valid() {
        return Ok(MultiValue::new());
    }
    let env = { cell.lock().env.clone() };
    let ptr = &mut e as *mut Entity as u64;
    let _ = env.native_call(natives::DELETE_SCENARIO_POINT, &[ptr]);
    Ok(MultiValue::new())
}
