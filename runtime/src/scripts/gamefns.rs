use std::collections::BTreeSet;
use std::sync::Arc;

use mlua::{Lua, MultiValue, Table, Value};

use crate::colshape;
use crate::natives;
use crate::plate;
use crate::resource_draw;
use crate::resource_settings;

use super::env::{
    BodyControl, Entity, MapEdit, TuningEquipment, TuningSnapshot, WorldMarkerSpec,
};
use super::hostfns;
use super::native_call;
use super::state::{
    arg, arg_truthy, bad_arg, check_boolean, check_integer, check_lstring, check_number, check_string, check_table,
    is_integer, is_number, lua_err, lua_int, lua_num, lua_string, opt_integer, opt_lstring, opt_number, r0, r1, rets, to_integer_exact,
    to_integer_loose, to_number, truthy, type_name, value_text, KeyMap, PageAsk, PageTextureState, Shared, SharedCell,
    MAX_MARKERS_ALL, MAX_MARKERS_PER_RESOURCE,
};

pub(crate) fn h_native(lua: &Lua, cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let name = check_string(args, 1)?;
    let Some(d) = natives::find(&name) else {
        return r1(Value::Nil);
    };
    let cell = cell.clone();
    let res = res.to_string();
    let f = lua.create_function(move |lua, args: MultiValue| {
        let vals: Vec<Value> = args.into_iter().collect();
        match name.as_str() {
            "UiPromptRegisterEnd" => native_call::prompt_register_end(lua, &cell, &res, d, &vals),
            "UiPromptDelete" => native_call::prompt_delete(lua, &cell, &res, d, &vals),
            "UiPromptSetText" => native_call::prompt_set_text(lua, &cell, &res, d, &vals),
            "DeleteScenarioPoint" => native_call::delete_scenario_point(lua, &cell, &res, d, &vals),
            _ => native_call::l_native(lua, &cell, &res, d, &vals),
        }
    })?;
    r1(Value::Function(f))
}

fn ensure_networked(sh: &mut Shared) {
    if sh.lists.known {
        return;
    }
    sh.lists.known = true;
    let list = sh.env.networked();
    for item in list {
        let h = sh.handle_of(&item.entity) as i32;
        let idx = sh.lists.list.len();
        sh.lists.by_handle.entry(h).or_insert(idx);
        sh.lists.by_net.entry(item.net).or_insert(idx);
        sh.lists.list.push(item);
    }
}

fn networked_by(sh: &mut Shared, by_net: bool, key: i64) -> Option<super::env::Networked> {
    ensure_networked(sh);
    if key <= 0 || key > i32::MAX as i64 {
        return None;
    }
    let idx = if by_net {
        sh.lists.by_net.get(&(key as i32)).copied()
    } else {
        sh.lists.by_handle.get(&(key as i32)).copied()
    }?;
    sh.lists.list.get(idx).cloned()
}

pub(crate) fn forget_lists(cell: &Arc<SharedCell>) {
    let mut sh = cell.lock();
    if sh.lists.known || !sh.lists.pools.is_empty() {
        sh.lists = Default::default();
    }
}

pub(crate) fn h_net_of(cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let key = to_integer_loose(&arg(args, 1));
    let net = {
        let mut sh = cell.lock();
        networked_by(&mut sh, false, key).map(|n| n.net).unwrap_or(0)
    };
    r1(lua_int(net as i64))
}

pub(crate) fn h_net_entity(cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let key = to_integer_loose(&arg(args, 1));
    let handle = {
        let mut sh = cell.lock();
        let found = networked_by(&mut sh, true, key);
        match found {
            Some(n) => sh.handle_of(&n.entity),
            None => 0,
        }
    };
    r1(lua_int(handle))
}

pub(crate) fn h_net_owner(cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let key = to_integer_loose(&arg(args, 1));
    let owner = {
        let mut sh = cell.lock();
        networked_by(&mut sh, false, key).map(|n| n.owner)
    };
    match owner {
        Some(o) => r1(lua_int(o as i64)),
        None => r1(Value::Nil),
    }
}

pub(crate) fn h_net_ask(cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let key = to_integer_loose(&arg(args, 1));
    let (found, env) = {
        let mut sh = cell.lock();
        let found = networked_by(&mut sh, false, key);
        (found, sh.env.clone())
    };
    if let Some(n) = found {
        env.ask_control(n.net);
    }
    r0()
}

fn pool_handles(cell: &Arc<SharedCell>, kind: i32) -> Vec<i32> {
    let mut sh = cell.lock();
    if let Some(v) = sh.lists.pools.get(&kind) {
        return v.clone();
    }
    let env = sh.env.clone();
    let entities = env.pool(kind);
    let mut out = Vec::new();
    for e in entities {
        let h = sh.handle_of(&e);
        if h != 0 {
            out.push(h as i32);
        }
    }
    sh.lists.pools.insert(kind, out.clone());
    out
}

pub(crate) fn h_entity_pool(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let kind = check_integer(args, 1)? as i32;
    let handles = pool_handles(cell, kind);
    let t = lua.create_table()?;
    for (i, h) in handles.iter().enumerate() {
        t.raw_set(i + 1, *h as i64)?;
    }
    r1(Value::Table(t))
}

pub(crate) fn h_discord_presence(cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let index = check_integer(args, 1)?;
    if !(0..10).contains(&index) || index == 7 || index == 9 {
        return r0();
    }
    let slot = index as usize;
    let button = slot >= 6;
    let value = opt_lstring(args, 2, b"")?;
    let extra = if button || slot == 1 { opt_lstring(args, 3, b"")? } else { Vec::new() };
    let limit = if slot == 0 {
        20
    } else if button {
        128
    } else if slot == 2 || slot == 4 {
        256
    } else {
        512
    };
    if value.len() > limit || extra.len() > 512 || value.contains(&0) || extra.contains(&0) {
        return r0();
    }
    let (mut value, mut extra) = (value, extra);
    if button && (value.is_empty() || extra.is_empty()) {
        value.clear();
        extra.clear();
    }
    let mut sh = cell.lock();
    let Some(idx) = sh.find_vm(res) else {
        return r0();
    };
    let value_text = String::from_utf8_lossy(&value).into_owned();
    let extra_text = String::from_utf8_lossy(&extra).into_owned();
    sh.vms[idx].presence[slot] = value_text;
    if button {
        sh.vms[idx].presence[slot + 1] = extra_text;
    }
    if slot == 1 {
        sh.vms[idx].presence[10] = if value.is_empty() { String::new() } else { String::from_utf8_lossy(&extra).into_owned() };
    }
    if slot == 1 && value.is_empty() {
        sh.vms[idx].presence_revision = 0;
    } else {
        sh.presence_revision = sh.presence_revision.wrapping_add(1);
        let rev = sh.presence_revision;
        sh.vms[idx].presence_revision = rev;
    }
    sh.presence_dirty = true;
    drop(sh);
    r0()
}

fn table_keys_i32(t: &Table, field: &str) -> Vec<i32> {
    let mut out = Vec::new();
    let Ok(Value::Table(sub)) = t.get::<Value>(field) else {
        return out;
    };
    for pair in sub.pairs::<Value, Value>() {
        let Ok((k, v)) = pair else { continue };
        if to_number(&k).is_some() && truthy(&v) {
            out.push(to_integer_loose(&k) as i32);
        }
    }
    out
}

fn table_keys_u16(t: &Table, field: &str) -> Vec<u16> {
    let mut out = Vec::new();
    let Ok(Value::Table(sub)) = t.get::<Value>(field) else {
        return out;
    };
    for pair in sub.pairs::<Value, Value>() {
        let Ok((k, v)) = pair else { continue };
        if to_number(&k).is_some() && truthy(&v) {
            out.push(to_integer_loose(&k) as u16);
        }
    }
    out
}

fn table_field_number(t: &Table, field: &str) -> f64 {
    match t.get::<Value>(field) {
        Ok(v) => to_number(&v).unwrap_or(0.0),
        Err(_) => 0.0,
    }
}

fn table_field_truthy(t: &Table, field: &str) -> bool {
    match t.get::<Value>(field) {
        Ok(v) => truthy(&v),
        Err(_) => false,
    }
}

pub(crate) fn h_voice(cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let t = check_table(args, 1)?;
    let channel = table_field_number(&t, "channel") as i32;
    let proximity = table_field_number(&t, "proximity") as f32;
    let muted = table_field_truthy(&t, "muted");
    let target = match t.get::<Value>("target") {
        Ok(v) => to_integer_loose(&v),
        Err(_) => 0,
    };
    let listens = table_keys_i32(&t, "listens");
    let mut has_target = false;
    let mut target_channels = Vec::new();
    let mut target_players = Vec::new();
    if target != 0 {
        if let Ok(Value::Table(targets)) = t.get::<Value>("targets") {
            if let Ok(Value::Table(one)) = targets.get::<Value>(target) {
                has_target = true;
                target_channels = table_keys_i32(&one, "channels");
                target_players = table_keys_u16(&one, "players");
            }
        }
    }
    let mut overrides = std::collections::BTreeMap::new();
    if let Ok(Value::Table(ov)) = t.get::<Value>("overrides") {
        for pair in ov.pairs::<Value, Value>() {
            let Ok((k, v)) = pair else { continue };
            if to_number(&k).is_some() && to_number(&v).is_some_and(|n| n >= 0.0) {
                overrides.insert(to_integer_loose(&k) as u16, to_number(&v).unwrap_or(0.0) as f32);
            }
        }
    }
    let radio: BTreeSet<u16> = table_keys_u16(&t, "submixes").into_iter().collect();
    let mut sh = cell.lock();
    sh.voice_owner = res.to_string();
    let s = &mut sh.scripted;
    s.active = true;
    s.channel = channel;
    s.proximity = proximity;
    s.muted = muted;
    s.listens = listens;
    s.has_target = has_target;
    s.target_channels = target_channels;
    s.target_players = target_players;
    s.overrides = overrides;
    s.radio = radio;
    drop(sh);
    r0()
}

pub(crate) fn h_voice_state(lua: &Lua, cell: &Arc<SharedCell>) -> mlua::Result<MultiValue> {
    let env = { cell.lock().env.clone() };
    let Some(s) = env.voice_state() else {
        return r1(Value::Nil);
    };
    if !s.on {
        return r1(Value::Nil);
    }
    let t = lua.create_table()?;
    t.set("talking", s.talking)?;
    t.set("mode", s.mode.name())?;
    t.set("key", s.key.as_str())?;
    t.set("micLevel", s.level as f64)?;
    t.set("monitor", s.monitor)?;
    t.set("muted", s.muted)?;
    let ack = if s.ack_at != 0 { s.now as i64 - s.ack_at as i64 } else { -1 };
    t.set("ackAgo", ack)?;
    t.set("heardBy", s.heard_by as i64)?;
    t.set("serverMuted", s.server_muted)?;
    r1(Value::Table(t))
}

const TAKEN_KEYS: [(i32, &str); 8] = [
    (0x73, "ViceHook's key"),
    (0x74, "VODKA's on-foot mode"),
    (0x75, "VODKA's cursor lock"),
    (0x76, "VODKA's first person"),
    (0x77, "VODKA's vehicle camera"),
    (0x78, "the layer's performance panel"),
    (0x79, "the layer's settings menu"),
    (0xC0, "ViceHook's console"),
];

pub(crate) fn h_key_mapping(cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let cmd = check_string(args, 1)?;
    let mapper = check_string(args, 2)?.to_ascii_lowercase();
    let key = check_string(args, 3)?;
    if mapper != "keyboard" {
        return r0();
    }
    let vk = natives::vk_of(&key);
    if vk == 0 {
        hostfns::log_line(cell, &format!("[{}] RegisterKeyMapping: unknown key {} for {}", res, key, cmd));
        return r0();
    }
    for (taken_vk, what) in TAKEN_KEYS {
        if taken_vk == vk {
            hostfns::log_line(
                cell,
                &format!(
                    "[{}] RegisterKeyMapping: {} for {} is also {} (the game layer gets it too): better another key",
                    res, key, cmd, what
                ),
            );
        }
    }
    let mut sh = cell.lock();
    sh.keys.push(KeyMap {
        cmd,
        res: res.to_string(),
        vk,
        raw: false,
        down: false,
        stale: false,
        movement: Default::default(),
    });
    drop(sh);
    r0()
}

pub(crate) fn h_raw_keymap(cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let cmd = check_string(args, 1)?;
    let vk = check_integer(args, 2)? as i32;
    if vk != 0 {
        let mut sh = cell.lock();
        sh.keys.push(KeyMap {
            cmd,
            res: res.to_string(),
            vk,
            raw: true,
            down: false,
            stale: false,
            movement: Default::default(),
        });
    }
    r0()
}

pub(crate) fn h_kvp_get(lua: &Lua, cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let key = check_string(args, 1)?;
    if key.starts_with(resource_settings::KVP_PREFIX) {
        return Err(lua_err("reserved setting storage key"));
    }
    let value = {
        let sh = cell.lock();
        let Some(idx) = sh.find_vm(res) else {
            return r1(Value::Nil);
        };
        sh.vms[idx].kvp.get(&key).cloned()
    };
    match value {
        Some(v) => r1(lua_string(lua, v)?),
        None => r1(Value::Nil),
    }
}

pub(crate) fn h_kvp_set(cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let key = check_string(args, 1)?;
    if key.starts_with(resource_settings::KVP_PREFIX) {
        return Err(lua_err("reserved setting storage key"));
    }
    let value = if matches!(arg(args, 2), Value::Nil) {
        None
    } else {
        Some(check_lstring(args, 2)?)
    };
    let mut sh = cell.lock();
    if let Some(idx) = sh.find_vm(res) {
        match value {
            Some(v) => {
                sh.vms[idx].kvp.insert(key, v);
            }
            None => {
                sh.vms[idx].kvp.remove(&key);
            }
        }
        sh.vms[idx].kvp_dirty = true;
    }
    drop(sh);
    r0()
}

fn quality_of(q: f64) -> f32 {
    if q > 0.0 && q <= 1.0 {
        q as f32
    } else {
        0.92
    }
}

pub(crate) fn h_screenshot(cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let w = opt_number(args, 1, 1280.0)?;
    let q = opt_number(args, 2, 0.92)?;
    let width = if w.is_finite() && w > 0.0 {
        w.min(3840.0) as u32
    } else {
        0
    };
    let env = { cell.lock().env.clone() };
    let id = env.screenshot_request(width, quality_of(q), String::new());
    if id != 0 {
        cell.lock().shots.insert(id, res.to_string());
    }
    r1(lua_int(id as i64))
}

pub(crate) fn page_slot(args: &[Value], n: usize) -> mlua::Result<Option<i32>> {
    let v = arg(args, n);
    if matches!(v, Value::Nil) {
        return Ok(None);
    }
    let value = check_integer(args, n)?;
    if (1..=4).contains(&value) {
        Ok(Some((value - 1) as i32))
    } else {
        Ok(Some(-1))
    }
}

fn page_ask_valid(a: &PageAsk) -> bool {
    let inside = |v: f32| v.is_finite() && v >= 0.0 && v <= 1.0;
    inside(a.x)
        && inside(a.y)
        && inside(a.w)
        && inside(a.h)
        && a.w > 0.0
        && a.h > 0.0
        && a.x + a.w <= 1.0001
        && a.y + a.h <= 1.0001
        && a.tw >= 16
        && a.tw <= 4096
        && a.th >= 16
        && a.th <= 4096
}

pub(crate) fn clear_page_state(p: &mut PageTextureState) {
    for i in 0..4 {
        p.paused[i] = false;
        p.asks[i] = None;
        p.versions[i] = 0;
        p.copies[i] = 0;
        p.kept[i] = false;
        p.layout[i] = 0;
        p.state[i] = 0;
        p.known_version[i] = 0;
    }
    p.slots = 0;
    p.owner.clear();
}

fn clear_page_slot(p: &mut PageTextureState, slot: usize) {
    p.paused[slot] = false;
    p.asks[slot] = None;
    p.versions[slot] = 0;
    p.copies[slot] = 0;
    p.kept[slot] = false;
    p.layout[slot] = 0;
    p.state[slot] = 0;
    p.known_version[slot] = 0;
    p.slots &= !(1u32 << slot);
    if p.slots == 0 {
        p.owner.clear();
    }
}

pub(crate) fn h_page_texture(
    lua: &Lua,
    cell: &Arc<SharedCell>,
    res: &str,
    args: &[Value],
) -> mlua::Result<MultiValue> {
    if !is_number(&arg(args, 1)) {
        let mut sh = cell.lock();
        if sh.page_texture.owner == res {
            clear_page_state(&mut sh.page_texture);
        }
        drop(sh);
        return r1(Value::Boolean(true));
    }
    let slot = match page_slot(args, 8)? {
        None => 0usize,
        Some(s) if s >= 0 => s as usize,
        Some(_) => {
            return rets(vec![Value::Boolean(false), lua_string(lua, b"the slot is 1 to 4")?]);
        }
    };
    let side = |i: usize| -> mlua::Result<u32> {
        let v = check_number(args, i)?;
        Ok(if v >= 1.0 && v <= 4096.0 { v as u32 } else { 0 })
    };
    let a = PageAsk {
        x: check_number(args, 1)? as f32,
        y: check_number(args, 2)? as f32,
        w: check_number(args, 3)? as f32,
        h: check_number(args, 4)? as f32,
        tw: side(5)?,
        th: side(6)?,
    };
    let owner = { cell.lock().page_texture.owner.clone() };
    let held = !owner.is_empty() && owner != res;
    let mut why = String::new();
    if held {
        why = format!("resource {} holds it", owner);
    }
    if !held && is_number(&arg(args, 7)) {
        let rate = check_integer(args, 7)? as u32;
        let gap = if rate != 0 { 1000 / rate.min(120) } else { 1_000_000 };
        cell.lock().page_texture.gap_ms[slot] = gap as u64;
    }
    let mut ok = false;
    if !held {
        let mut sh = cell.lock();
        let p = &mut sh.page_texture;
        if !page_ask_valid(&a) {
            why = "the rectangle is in fractions of the page (0 to 1), the texture 16 to 4096 pixels a side".to_string();
        } else {
            let mut clash = false;
            for i in 0..4 {
                if i == slot || (p.slots & (1u32 << i)) == 0 {
                    continue;
                }
                if let Some(o) = p.asks[i] {
                    if o.tw == a.tw && o.th == a.th {
                        clash = true;
                        break;
                    }
                }
            }
            if clash {
                why = "another slot has textures of that size".to_string();
            } else {
                let same = (p.slots & (1u32 << slot)) != 0 && p.asks[slot] == Some(a);
                p.asks[slot] = Some(a);
                if !same {
                    p.kept[slot] = false;
                    p.layout[slot] = 0;
                    p.state[slot] = 0;
                    p.known_version[slot] = 0;
                    p.versions[slot] = 0;
                    p.copies[slot] = 0;
                }
                p.owner = res.to_string();
                p.slots |= 1u32 << slot;
                ok = true;
            }
        }
    }
    if ok {
        r1(Value::Boolean(true))
    } else {
        rets(vec![Value::Boolean(false), lua_string(lua, why.as_bytes())?])
    }
}

pub(crate) fn h_page_texture_clear(
    cell: &Arc<SharedCell>,
    res: &str,
    args: &[Value],
) -> mlua::Result<MultiValue> {
    let slot = page_slot(args, 1)?;
    let mut sh = cell.lock();
    if let Some(s) = slot {
        if s >= 0 && sh.page_texture.owner == res {
            clear_page_slot(&mut sh.page_texture, s as usize);
        }
    }
    drop(sh);
    r0()
}

pub(crate) fn page_texture_info(p: &PageTextureState) -> String {
    let c = &p.counts;
    let mut out = format!(
        "pictures {} | at barriers {}, at list starts {} | not copied: no texture {}, no Barrier {}, no upload {} | list-start copies took {} us, longest {} us, later barriers {} | rendered:",
        c.pictures, c.in_list, c.start_copies, c.no_texture, c.no_barrier, c.no_upload, c.refresh_us, c.refresh_max_us, c.follows
    );
    for v in p.seen.iter() {
        if *v != 0 {
            out.push_str(&format!(" {}x{}", v >> 16, v & 0xFFFF));
        }
    }
    for i in 0..4usize {
        if (p.slots & (1u32 << i)) == 0 {
            continue;
        }
        let a = p.asks[i].unwrap_or_default();
        out.push_str(&format!(
            " | slot {}: {}x{}{} version {} copies {} texture {} layout {} state {} version {} gap {} ms",
            i + 1,
            a.tw,
            a.th,
            if p.paused[i] { " paused" } else { "" },
            p.versions[i],
            p.copies[i],
            if p.kept[i] { "kept" } else { "none" },
            p.layout[i],
            p.state[i],
            p.known_version[i],
            p.gap_ms[i]
        ));
    }
    out
}

pub(crate) fn h_rt_ref(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let kind = check_string(args, 1)?;
    let res = check_string(args, 2)?;
    let id = check_string(args, 3)?;
    if kind != "js" && kind != "cs" {
        return Err(lua_err(format!("no {} scripts run in the game", kind)));
    }
    let src = if matches!(arg(args, 4), Value::Nil) { String::new() } else { value_text(&arg(args, 4)) };
    let payload = opt_lstring(args, 5, b"")?;
    let mut taken = { cell.lock().runtimes.take() };
    let mut out: Vec<u8> = Vec::new();
    let ok = match taken.as_mut() {
        Some(rt) => {
            if kind == "js" {
                rt.ref_js(&res, &id, &src, &payload, &mut out)
            } else {
                rt.ref_cs(&res, &id, &src, &payload, &mut out)
            }
        }
        None => {
            out = if kind == "js" {
                crate::js::ERR_NOT_RUNNING.as_bytes().to_vec()
            } else {
                crate::cs::ERR_NOT_RUNNING.as_bytes().to_vec()
            };
            false
        }
    };
    if let Some(rt) = taken {
        cell.lock().runtimes = Some(rt);
    }
    if !ok {
        return Err(lua_err(String::from_utf8_lossy(&out).into_owned()));
    }
    r1(lua_string(lua, &out)?)
}

pub(crate) fn h_fn_where(lua: &Lua, args: &[Value]) -> mlua::Result<MultiValue> {
    let f = match arg(args, 1) {
        Value::Function(f) => f,
        v => return Err(bad_arg(1, &format!("function expected, got {}", type_name(&v)))),
    };
    let info = f.info();
    let source = info.source.unwrap_or_default();
    let line = info.line_defined.unwrap_or(0) as i64;
    rets(vec![lua_string(lua, source.as_bytes())?, lua_int(line)])
}

pub(crate) fn h_ground_z(_lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let x = check_number(args, 1)? as f32;
    let y = check_number(args, 2)? as f32;
    let z = check_number(args, 3)? as f32;
    let mut out_z: f32 = 0.0;
    let mut normal = [0f32; 3];
    let mut call_args: Vec<u64> = Vec::new();
    native_call::push_vec(&mut call_args, x, y, z);
    call_args.push(&mut out_z as *mut f32 as u64);
    call_args.push(normal.as_mut_ptr() as u64);
    let env = { cell.lock().env.clone() };
    let result = env.native_call(natives::GET_GROUND_Z, &call_args);
    if result.as_ref().and_then(|r| r.first().copied()).is_some_and(|v| (v & 0xFF) != 0) {
        r1(Value::Number(out_z as f64))
    } else {
        r1(Value::Nil)
    }
}

pub(crate) fn h_entity_model(cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let h = to_integer_loose(&arg(args, 1));
    let (e, env) = {
        let sh = cell.lock();
        (sh.entity_of(h), sh.env.clone())
    };
    if !e.valid() {
        return r1(lua_int(0));
    }
    let result = env.native_call(natives::GET_ENTITY_MODEL, &[e.a, e.b]);
    let model = result.as_ref().and_then(|r| r.first().copied()).unwrap_or(0);
    r1(lua_int(model as i64))
}

pub(crate) fn h_entity_model_name_hash(cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let h = to_integer_loose(&arg(args, 1));
    let (e, env) = {
        let sh = cell.lock();
        (sh.entity_of(h), sh.env.clone())
    };
    let hash = if e.valid() { env.model_name_hash(e) } else { 0 };
    if hash != 0 {
        r1(lua_int(hash as i32 as i64))
    } else {
        r1(Value::Nil)
    }
}

pub(crate) fn h_loaded_vehicle_models(lua: &Lua, cell: &Arc<SharedCell>) -> mlua::Result<MultiValue> {
    let env = { cell.lock().env.clone() };
    let t = lua.create_table()?;
    for (i, m) in env.loaded_vehicle_models().iter().enumerate() {
        let row = lua.create_table()?;
        row.set("key", m.key as i64)?;
        row.set("nameHash", m.name_hash as i32 as i64)?;
        row.set("count", m.count as i64)?;
        t.raw_set(i + 1, row)?;
    }
    r1(Value::Table(t))
}

pub(crate) fn h_colshape_create(cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let kind = check_integer(args, 1)? as u8;
    let t = check_table(args, 2)?;
    let n = t.raw_len();
    let mut data = Vec::with_capacity(n);
    for i in 0..n {
        let v: Value = t.raw_get(i + 1)?;
        data.push(to_number(&v).unwrap_or(0.0));
    }
    let id = cell.lock().colshapes.create(res, kind, data);
    r1(lua_int(id as i64))
}

pub(crate) fn shared_places(sh: &mut Shared) -> Vec<colshape::Place> {
    let env = sh.env.clone();
    let list = env.shared();
    let mut out = Vec::with_capacity(list.len());
    for s in list {
        let kind = if s.kind == 1 {
            11
        } else if s.kind == 2 {
            0
        } else {
            6
        };
        let entity = sh.handle_of(&s.entity) as i32;
        out.push(colshape::Place {
            entity,
            kind,
            pos: [s.pos[0] as f64, s.pos[1] as f64, s.pos[2] as f64],
        });
    }
    out
}

pub(crate) fn h_entities_near(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let at = [check_number(args, 1)?, check_number(args, 2)?, check_number(args, 3)?];
    let radius = check_number(args, 4)?;
    let vehicles = arg_truthy(args, 5);
    let places = {
        let mut sh = cell.lock();
        shared_places(&mut sh)
    };
    let mut found: Vec<(f64, i32)> = Vec::new();
    for p in places {
        let mut d = 0.0f64;
        for i in 0..3 {
            let delta = p.pos[i] - at[i];
            d += delta * delta;
        }
        if (p.kind == 0) == vehicles && radius >= 0.0 && d <= radius * radius {
            found.push((d, p.entity));
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    found.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
    let t = lua.create_table()?;
    for (i, (_, h)) in found.iter().enumerate() {
        t.raw_set(i + 1, *h as i64)?;
    }
    r1(Value::Table(t))
}

pub(crate) fn h_delete_entity(cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let e = {
        let sh = cell.lock();
        sh.entity_of(check_integer(args, 1)?)
    };
    if !e.valid() {
        return r0();
    }
    let env = { cell.lock().env.clone() };
    let there = env.native_call(natives::DOES_ENTITY_EXIST, &[e.a, e.b]);
    if !there.as_ref().and_then(|r| r.first().copied()).is_some_and(|v| (v & 0xFF) != 0) {
        return r0();
    }
    if env.delete_ped(e) {
        return r0();
    }
    let _ = env.native_call(natives::SET_ENTITY_AS_MISSION_ENTITY, &[e.a, e.b, 1, 1]);
    let ptr = &e as *const Entity as u64;
    let _ = env.native_call(natives::DELETE_ENTITY, &[ptr]);
    let mut sh = cell.lock();
    sh.lists = Default::default();
    drop(sh);
    r0()
}

#[repr(C, align(16))]
struct ScriptArray {
    head: [u8; 0x28],
    data: [u32; 4],
}

impl ScriptArray {
    fn one(value: u32) -> Self {
        let mut s = ScriptArray { head: [0u8; 0x28], data: [0u32; 4] };
        s.head[0x10..0x14].copy_from_slice(&4u32.to_le_bytes());
        s.data[0] = value;
        s
    }
}

pub(crate) fn h_entity_screen(cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let e = {
        let sh = cell.lock();
        sh.entity_of(check_integer(args, 1)?)
    };
    let name = check_integer(args, 2)? as u32;
    let a = check_integer(args, 3)? as u32;
    let b = check_integer(args, 4)? as u32;
    if !e.valid() || !(16..=4096).contains(&a) || !(16..=4096).contains(&b) {
        return r1(Value::Boolean(false));
    }
    let names = ScriptArray::one(name);
    let as_ = ScriptArray::one(a);
    let bs = ScriptArray::one(b);
    let flag_a = arg_truthy(args, 5) as u64;
    let flag_b = arg_truthy(args, 6) as u64;
    let call_args = [
        e.a,
        e.b,
        &names as *const ScriptArray as u64,
        0,
        &as_ as *const ScriptArray as u64,
        &bs as *const ScriptArray as u64,
        1,
        flag_a,
        flag_b,
    ];
    let env = { cell.lock().env.clone() };
    let result = env.native_call(natives::SET_ENTITY_RENDER_TARGETS, &call_args);
    let _ = (&names, &as_, &bs);
    r1(Value::Boolean(result.is_some()))
}

fn plate_text(args: &[Value], n: usize) -> Option<String> {
    let Value::String(s) = arg(args, n) else {
        return None;
    };
    let bytes = s.as_bytes();
    if bytes.len() > 8 {
        return None;
    }
    let mut text = String::from_utf8_lossy(&bytes).into_owned();
    if plate::parse(&mut text) {
        Some(text)
    } else {
        None
    }
}

pub(crate) fn h_vehicle_plate(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let e = {
        let sh = cell.lock();
        sh.entity_of(to_integer_loose(&arg(args, 1)))
    };
    let env = { cell.lock().env.clone() };
    let mut actual = String::new();
    let mut pending = false;
    if e.valid() && env.vehicle_plate(e, "", &mut actual, &mut pending) && !actual.is_empty() {
        let text = plate::plain(&actual);
        r1(lua_string(lua, text.as_bytes())?)
    } else {
        r1(Value::Nil)
    }
}

pub(crate) fn h_set_vehicle_plate(cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let e = {
        let sh = cell.lock();
        sh.entity_of(to_integer_loose(&arg(args, 1)))
    };
    let env = { cell.lock().env.clone() };
    let mut actual = String::new();
    let mut pending = false;
    let ok = match (e.valid(), plate_text(args, 2)) {
        (true, Some(text)) => env.vehicle_plate(e, &text, &mut actual, &mut pending),
        _ => false,
    };
    rets(vec![Value::Boolean(ok), Value::Boolean(pending)])
}

pub(crate) fn h_vehicle_sign(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let e = {
        let sh = cell.lock();
        sh.entity_of(to_integer_loose(&arg(args, 1)))
    };
    let env = { cell.lock().env.clone() };
    let mut actual = String::new();
    if matches!(arg(args, 2), Value::Nil) {
        if e.valid() && env.vehicle_sign(e, "", &mut actual) {
            r1(lua_string(lua, actual.as_bytes())?)
        } else {
            r1(Value::Nil)
        }
    } else {
        let text = match arg(args, 2) {
            Value::String(s) => s.as_bytes().to_vec(),
            _ => Vec::new(),
        };
        let ok = e.valid() && !text.is_empty() && {
            let t = String::from_utf8_lossy(&text).into_owned();
            env.vehicle_sign(e, &t, &mut actual)
        };
        r1(Value::Boolean(ok))
    }
}

pub(crate) fn h_spawn_vehicle(cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let mut plate_text_opt: Option<String> = None;
    if !matches!(arg(args, 6), Value::Nil) {
        let Some(t) = plate_text(args, 6) else {
            return r1(Value::Nil);
        };
        plate_text_opt = Some(t);
    }
    let _ = plate_text_opt;
    let key = check_integer(args, 1)? as u64;
    let x = check_number(args, 2)? as f32;
    let y = check_number(args, 3)? as f32;
    let z = check_number(args, 4)? as f32;
    let h = opt_number(args, 5, 0.0)? as f32;
    let env = { cell.lock().env.clone() };
    let t = env.ask_vehicle(res, key, x, y, z, h);
    if t <= 0 {
        r1(Value::Nil)
    } else {
        r1(lua_int(t as i64))
    }
}

pub(crate) fn h_spawn_ped(cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let key = check_integer(args, 1)? as u64;
    let x = check_number(args, 2)? as f32;
    let y = check_number(args, 3)? as f32;
    let z = check_number(args, 4)? as f32;
    let h = opt_number(args, 5, 0.0)? as f32;
    let env = { cell.lock().env.clone() };
    let t = if key != 0 && x.is_finite() && y.is_finite() && z.is_finite() && h.is_finite() {
        env.ask_ped(res, key, x, y, z, h)
    } else {
        0
    };
    if t <= 0 {
        r1(Value::Nil)
    } else {
        r1(lua_int(t as i64))
    }
}

pub(crate) fn h_spawn_result(cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let mut e = Entity::default();
    let consume = matches!(arg(args, 2), Value::Nil) || arg_truthy(args, 2);
    let ticket = check_integer(args, 1)? as i32;
    let env = { cell.lock().env.clone() };
    let r = env.vehicle_result(res, ticket, &mut e, consume);
    if r == 0 {
        r1(Value::Nil)
    } else if r < 0 || !e.valid() {
        r1(Value::Boolean(false))
    } else {
        let h = cell.lock().handle_of(&e);
        r1(lua_int(h))
    }
}

pub(crate) fn h_play_ped_anim(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let e = {
        let sh = cell.lock();
        sh.entity_of(check_integer(args, 1)?)
    };
    let dict = natives::arg_int(&arg(args, 2));
    let clip = natives::arg_int(&arg(args, 3));
    let ms = opt_integer(args, 4, -1)?.clamp(-1, i32::MAX as i64) as i32;
    let env = { cell.lock().env.clone() };
    let why = if dict == 0 || clip == 0 {
        Some("no animation named".to_string())
    } else {
        env.play_ped_anim(e, dict, clip, ms)
    };
    match why {
        None => r1(Value::Boolean(true)),
        Some(w) => rets(vec![Value::Boolean(false), lua_string(lua, w.as_bytes())?]),
    }
}

pub(crate) fn h_spawn_object(cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let key = check_integer(args, 1)? as u64;
    let x = check_number(args, 2)? as f32;
    let y = check_number(args, 3)? as f32;
    let z = check_number(args, 4)? as f32;
    let dynamic = arg_truthy(args, 5);
    let shared = arg_truthy(args, 6);
    let env = { cell.lock().env.clone() };
    let t = env.ask_object(key, x, y, z, dynamic, shared);
    if t <= 0 {
        r1(Value::Nil)
    } else {
        r1(lua_int(t as i64))
    }
}

pub(crate) fn h_object_result(cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let mut e = Entity::default();
    let ticket = check_integer(args, 1)? as i32;
    let env = { cell.lock().env.clone() };
    let r = env.object_result(ticket, &mut e);
    if r == 0 {
        r1(Value::Nil)
    } else if r < 0 || !e.valid() {
        r1(Value::Boolean(false))
    } else {
        let h = cell.lock().handle_of(&e);
        r1(lua_int(h))
    }
}

pub(crate) fn h_give_weapon(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let e = {
        let sh = cell.lock();
        sh.entity_of(check_integer(args, 1)?)
    };
    let item = natives::arg_int(&arg(args, 2));
    let mut ammo = opt_integer(args, 3, 120)?;
    if ammo < 0 {
        ammo = 0;
    }
    if ammo > 9999 {
        ammo = 9999;
    }
    let env = { cell.lock().env.clone() };
    let r = if e.valid() && item != 0 {
        env.give_weapon(e, item, ammo as u32)
    } else {
        -2
    };
    if r == 1 {
        r1(Value::Boolean(true))
    } else {
        let why = if r == 0 {
            "refused"
        } else if r == -1 {
            "unknown weapon"
        } else {
            "not allowed"
        };
        rets(vec![Value::Boolean(false), lua_string(lua, why.as_bytes())?])
    }
}

pub(crate) fn h_remove_weapon(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let e = {
        let sh = cell.lock();
        sh.entity_of(check_integer(args, 1)?)
    };
    let item = natives::arg_int(&arg(args, 2));
    let env = { cell.lock().env.clone() };
    let r = if e.valid() && item != 0 {
        env.remove_weapon(e, item)
    } else {
        -2
    };
    if r > 0 {
        r1(Value::Boolean(true))
    } else {
        let why = if r == 0 {
            "not carried"
        } else if r == -1 {
            "refused"
        } else {
            "not allowed"
        };
        rets(vec![Value::Boolean(false), lua_string(lua, why.as_bytes())?])
    }
}

pub(crate) fn h_remove_all_weapons(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let e = {
        let sh = cell.lock();
        sh.entity_of(check_integer(args, 1)?)
    };
    let env = { cell.lock().env.clone() };
    let r = if e.valid() { env.remove_weapon(e, 0) } else { -2 };
    if r >= 0 {
        r1(Value::Boolean(true))
    } else {
        let why = if r == -1 { "refused" } else { "not allowed" };
        rets(vec![Value::Boolean(false), lua_string(lua, why.as_bytes())?])
    }
}

pub(crate) fn h_set_outfit_piece(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let hash = check_integer(args, 1)?;
    let variant = opt_integer(args, 2, 0)?;
    if !(hash > 0 && hash <= u32::MAX as i64) {
        return Err(bad_arg(1, "expected nonzero uint32"));
    }
    if !(0..=u32::MAX as i64).contains(&variant) {
        return Err(bad_arg(2, "expected uint32"));
    }
    let remove = check_boolean(args, 3)?;
    let env = { cell.lock().env.clone() };
    match env.set_outfit_piece(hash as u32, variant as u32, remove) {
        None => r1(Value::Boolean(true)),
        Some(why) => rets(vec![Value::Boolean(false), lua_string(lua, why.as_bytes())?]),
    }
}

pub(crate) fn h_rebuild_outfit(lua: &Lua, cell: &Arc<SharedCell>) -> mlua::Result<MultiValue> {
    let env = { cell.lock().env.clone() };
    match env.rebuild_outfit() {
        None => r1(Value::Boolean(true)),
        Some(why) => rets(vec![Value::Boolean(false), lua_string(lua, why.as_bytes())?]),
    }
}

pub(crate) fn h_replace_outfit_item(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let hash = check_integer(args, 1)?;
    let variant = opt_integer(args, 2, 0)?;
    if !(hash > 0 && hash <= u32::MAX as i64) {
        return Err(bad_arg(1, "expected nonzero uint32"));
    }
    if !(0..=u32::MAX as i64).contains(&variant) {
        return Err(bad_arg(2, "expected uint32"));
    }
    let env = { cell.lock().env.clone() };
    match env.replace_outfit_item(hash as u32, variant as u32) {
        None => r1(Value::Boolean(true)),
        Some(why) => rets(vec![Value::Boolean(false), lua_string(lua, why.as_bytes())?]),
    }
}

fn strtoull_base0(text: &str) -> u32 {
    let t = text.trim_start();
    let (neg, rest) = if let Some(r) = t.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = t.strip_prefix('+') {
        (false, r)
    } else {
        (false, t)
    };
    let (radix, digits) = if let Some(h) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        (16, h)
    } else if rest.starts_with('0') && rest.len() > 1 {
        (8, &rest[1..])
    } else {
        (10, rest)
    };
    let mut value: u64 = 0;
    for c in digits.chars() {
        let Some(d) = c.to_digit(radix) else {
            break;
        };
        value = value.wrapping_mul(radix as u64).wrapping_add(d as u64);
    }
    if neg {
        (value.wrapping_neg() & 0xFFFF_FFFF) as u32
    } else {
        value as u32
    }
}

fn outfit_hash(v: &Value) -> u32 {
    match v {
        Value::Integer(i) => *i as u32,
        Value::String(s) => strtoull_base0(&s.to_string_lossy()),
        Value::Number(f) => (*f as i64) as u32,
        _ => 0,
    }
}

fn outfit_variant(v: &Value) -> u32 {
    match v {
        Value::Integer(i) => *i as u32,
        Value::Number(f) => (*f as i64) as u32,
        _ => 0,
    }
}

pub(crate) fn h_set_player_outfit(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let items_t = check_table(args, 1)?;
    let styled = match arg(args, 2) {
        Value::Table(t) => Some(t),
        _ => None,
    };
    let n = items_t.raw_len();
    let mut items: Vec<u32> = Vec::new();
    let mut variants: Vec<u32> = Vec::new();
    for i in 1..=n {
        if items.len() >= 64 {
            break;
        }
        let v: Value = items_t.raw_get(i)?;
        let h = outfit_hash(&v);
        if h == 0 {
            continue;
        }
        items.push(h);
        if let Some(t) = &styled {
            let vv: Value = t.raw_get(i)?;
            variants.push(outfit_variant(&vv));
        }
    }
    let env = { cell.lock().env.clone() };
    let r = env.set_outfit(&items, &variants);
    if r == 1 {
        r1(Value::Boolean(true))
    } else {
        let why = if r == 0 { "refused" } else { "not available" };
        rets(vec![Value::Boolean(false), lua_string(lua, why.as_bytes())?])
    }
}

fn push_outfit(lua: &Lua, rows: &[[u32; 3]], components: bool) -> mlua::Result<Value> {
    let t = lua.create_table()?;
    for (i, it) in rows.iter().enumerate() {
        let row = lua.create_table()?;
        row.set("hash", it[0] as i64)?;
        if !components {
            row.set("variant", it[1] as i64)?;
        }
        row.set("category", it[2] as i64)?;
        t.raw_set(i + 1, row)?;
    }
    Ok(Value::Table(t))
}

pub(crate) fn h_get_player_outfit(lua: &Lua, cell: &Arc<SharedCell>) -> mlua::Result<MultiValue> {
    let env = { cell.lock().env.clone() };
    let rows = env.my_outfit();
    r1(push_outfit(lua, &rows, false)?)
}

pub(crate) fn read_outfit(lua: &Lua, cell: &Arc<SharedCell>, components: bool) -> mlua::Result<MultiValue> {
    let env = { cell.lock().env.clone() };
    let mut rows: Vec<[u32; 3]> = Vec::new();
    match env.read_outfit(components, &mut rows) {
        None => r1(push_outfit(lua, &rows, components)?),
        Some(why) => rets(vec![Value::Nil, lua_string(lua, why.as_bytes())?]),
    }
}

pub(crate) fn h_get_player_outfit_refs(lua: &Lua, cell: &Arc<SharedCell>) -> mlua::Result<MultiValue> {
    let env = { cell.lock().env.clone() };
    let mut token = String::new();
    match env.capture_outfit_refs(&mut token) {
        Some(why) => rets(vec![Value::Nil, lua_string(lua, why.as_bytes())?]),
        None if token.is_empty() => rets(vec![Value::Nil, lua_string(lua, b"capture failed")?]),
        None => r1(lua_string(lua, token.as_bytes())?),
    }
}

pub(crate) fn h_set_player_outfit_refs(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let text = match arg(args, 1) {
        Value::String(s) => s.as_bytes().to_vec(),
        _ => {
            return rets(vec![Value::Boolean(false), lua_string(lua, b"not a snapshot")?]);
        }
    };
    let env = { cell.lock().env.clone() };
    let token = String::from_utf8_lossy(&text).into_owned();
    match env.wear_outfit_refs(&token) {
        None => r1(Value::Boolean(true)),
        Some(why) => rets(vec![Value::Boolean(false), lua_string(lua, why.as_bytes())?]),
    }
}

pub(crate) fn h_scan_bones(
    lua: &Lua,
    cell: &Arc<SharedCell>,
    res: &str,
    args: &[Value],
) -> mlua::Result<MultiValue> {
    let t = check_table(args, 1)?;
    let n = t.raw_len();
    if n > 128 {
        return Err(lua_err("too many bone tags"));
    }
    let mut tags = Vec::with_capacity(n);
    for i in 0..n {
        let v: Value = t.raw_get(i + 1)?;
        let Some(tag) = to_integer_exact(&v) else {
            return Err(bad_arg(1, "number expected"));
        };
        if tag < i32::MIN as i64 || tag > u32::MAX as i64 {
            return Err(lua_err("invalid bone tag"));
        }
        tags.push(tag as u32);
    }
    let mut scan = super::env::BoneScan {
        tag_count: n as i32,
        tags,
        ..Default::default()
    };
    let env = { cell.lock().env.clone() };
    let token = env.scan_bones(res, &mut scan);
    if token == 0 {
        return r0();
    }
    let bones = lua.create_table()?;
    for i in 0..scan.count.max(0) as usize {
        let Some(b) = scan.bones.get(i) else {
            break;
        };
        if b.slot < 0 {
            continue;
        }
        let row = lua.create_table()?;
        row.raw_set(1, b.parent as i64)?;
        row.raw_set(2, b.slot as i64)?;
        for j in 0..3 {
            row.raw_set((j + 3) as i64, b.position[j] as f64)?;
        }
        for j in 0..4 {
            row.raw_set((j + 6) as i64, b.rotation[j] as f64)?;
        }
        bones.raw_set(i as i64, row)?;
    }
    let indices = lua.create_table()?;
    for i in 0..scan.tag_count.max(0) as usize {
        let idx = scan.indices.get(i).copied().unwrap_or(0);
        indices.raw_set((i + 1) as i64, idx as i64)?;
    }
    rets(vec![lua_int(token as i64), Value::Table(bones), Value::Table(indices)])
}

pub(crate) fn h_preview_bones(
    cell: &Arc<SharedCell>,
    res: &str,
    args: &[Value],
) -> mlua::Result<MultiValue> {
    let token = check_integer(args, 1)?;
    let t = check_table(args, 2)?;
    let n = t.raw_len();
    if token <= 0 || token > u32::MAX as i64 || n > 64 {
        return r0();
    }
    let mut rows = Vec::with_capacity(n);
    for i in 0..n {
        let v: Value = t.raw_get(i + 1)?;
        let Value::Table(row) = v else {
            return Err(bad_arg(2, "table expected"));
        };
        if row.raw_len() != 11 {
            return r0();
        }
        let bone_v: Value = row.raw_get(1)?;
        let Some(bone) = to_integer_exact(&bone_v) else {
            return Err(bad_arg(2, "number expected"));
        };
        if bone <= 0 || bone >= 4096 {
            return r0();
        }
        let mut edit = crate::scripts::env::BoneEdit {
            bone: bone as i32,
            ..Default::default()
        };
        for j in 0..10 {
            let x: Value = row.raw_get(j + 2)?;
            let f = to_number(&x)
                .ok_or_else(|| bad_arg(2, "number expected"))? as f32;
            if j < 3 {
                edit.delta[j] = f;
            } else if j < 6 {
                edit.scale[j - 3] = f;
            } else {
                edit.rotation[j - 6] = f;
            }
        }
        rows.push(edit);
    }
    let batch = super::env::BoneBatch {
        count: n as i32,
        rows,
    };
    let env = { cell.lock().env.clone() };
    let mut frames = 0u32;
    if !env.preview_bones(res, token as u32, &batch, &mut frames) {
        return r0();
    }
    r1(lua_int(frames as i64))
}

const BODY_NAMES: [(&str, u32, u32); 36] = [
    ("chest_fat", 0xFBC18785, 0x47164EB7),
    ("chest_muscle", 0xF8CA1901, 0),
    ("breast_size", 0x377B0101, 0x48F90678),
    ("breast_height", 0xF9BC636E, 0x12B6DD5F),
    ("breast_spacing", 0xB3E7142F, 0x36C800C8),
    ("breast_round", 0x8A7D0C78, 0xB2EFCB7F),
    ("cleavage", 0xF9DC7B4C, 0xC7717EDF),
    ("chest_height", 0xA064C82B, 0x9B89A2B0),
    ("belly_fat", 0xEFC858C0, 0x74A5940E),
    ("belly_muscle", 0x860A629A, 0),
    ("belly_round", 0xA1AEDE2A, 0),
    ("love_handles", 0xB0C81E7F, 0x9FFEC641),
    ("love_handles_muscle", 0x3F088CD7, 0),
    ("hip_fat", 0x0978BF99, 0x596B89F1),
    ("hip_muscle", 0xFC1AAED3, 0),
    ("hip_width", 0x6C83D62B, 0),
    ("hip_height", 0xA64A2B22, 0xEE16A69C),
    ("butt_fat", 0xB65F7951, 0x1D70BFC2),
    ("butt_muscle", 0x2267FEEB, 0),
    ("butt_size", 0x5A502AE2, 0),
    ("thigh_fat", 0x525A6395, 0x7636CA63),
    ("thigh_muscle", 0x9E37DC2E, 0),
    ("calf_fat", 0x4C92B04A, 0xB3925C52),
    ("calf_muscle", 0x798AA11F, 0),
    ("shoulder_fat", 0x6D8264CA, 0xFB039566),
    ("shoulder_muscle", 0xAB82DA7B, 0),
    ("upper_arm_fat", 0xC8A41369, 0x5A7029E5),
    ("upper_arm_muscle", 0x37657A6B, 0),
    ("biceps", 0xC0FD5915, 0),
    ("triceps", 0xA981E727, 0),
    ("forearm_fat", 0x7E5F130B, 0x49C5AC98),
    ("forearm_muscle", 0x33C4E1EA, 0),
    ("back_fat", 0x722B3991, 0xE79422CF),
    ("back_muscle", 0x083E8443, 0),
    ("neck_fat", 0x334633C1, 0xEFC4DBFF),
    ("neck_muscle", 0x97D111CF, 0),
];

fn body_name_find(key: &str) -> Option<usize> {
    BODY_NAMES.iter().position(|(k, _, _)| *k == key)
}

fn body_name_of(id: u32) -> Option<(usize, bool)> {
    for (i, (_, more, less)) in BODY_NAMES.iter().enumerate() {
        if *more == id {
            return Some((i, false));
        }
        if *less != 0 && *less == id {
            return Some((i, true));
        }
    }
    None
}

fn body_parse_id(s: &str) -> Option<u32> {
    let bytes = s.as_bytes();
    let mut b = bytes;
    if b.len() >= 2 && b[0] == b'0' && (b[1] == b'x' || b[1] == b'X') {
        b = &b[2..];
    }
    if b.is_empty() || b.len() > 8 {
        return None;
    }
    let mut v: u32 = 0;
    for &c in b {
        let d = match c {
            b'0'..=b'9' => (c - b'0') as u32,
            b'a'..=b'f' => (c - b'a' + 10) as u32,
            b'A'..=b'F' => (c - b'A' + 10) as u32,
            _ => return None,
        };
        v = (v << 4) | d;
    }
    if v == 0 {
        None
    } else {
        Some(v)
    }
}

fn body_expand(idx: usize, value: f32) -> Vec<BodyControl> {
    let (_, more, less) = BODY_NAMES[idx];
    if less == 0 {
        return vec![BodyControl { id: more, value }];
    }
    vec![
        BodyControl { id: more, value: if value > 0.0 { value } else { 0.0 } },
        BodyControl { id: less, value: if value < 0.0 { -value } else { 0.0 } },
    ]
}

fn body_ped(cell: &Arc<SharedCell>, args: &[Value]) -> Entity {
    let v = arg(args, 1);
    if is_number(&v) {
        let sh = cell.lock();
        sh.entity_of(to_integer_loose(&v))
    } else {
        Entity::default()
    }
}

fn body_result(lua: &Lua, reason: Option<String>) -> mlua::Result<MultiValue> {
    match reason {
        None => r1(Value::Boolean(true)),
        Some(w) => rets(vec![Value::Boolean(false), lua_string(lua, w.as_bytes())?]),
    }
}

pub(crate) fn h_set_ped_body_shape(
    lua: &Lua,
    cell: &Arc<SharedCell>,
    res: &str,
    args: &[Value],
) -> mlua::Result<MultiValue> {
    let e = body_ped(cell, args);
    let Value::Table(t) = arg(args, 2) else {
        return body_result(lua, Some("bad value".into()));
    };
    let mut offsets: Vec<BodyControl> = Vec::new();
    for pair in t.pairs::<Value, Value>() {
        let (k, v) = match pair {
            Ok(p) => p,
            Err(_) => return body_result(lua, Some("bad value".into())),
        };
        let mut named: Option<usize> = None;
        let mut id: u32 = 0;
        if let Value::String(s) = &k {
            let key = String::from_utf8_lossy(&s.as_bytes()).into_owned();
            named = body_name_find(&key);
            if named.is_none() {
                let Some(parsed) = body_parse_id(&key) else {
                    return body_result(lua, Some("bad control id".into()));
                };
                id = parsed;
            }
        } else {
            let Some(i) = to_integer_exact(&k) else {
                return body_result(lua, Some("bad control id".into()));
            };
            if i == 0 || i < i32::MIN as i64 || i > u32::MAX as i64 {
                return body_result(lua, Some("bad control id".into()));
            }
            id = i as u32;
        }
        let value = match &v {
            Value::Integer(i) => *i as f64,
            Value::Number(f) => *f,
            _ => return body_result(lua, Some("bad value".into())),
        } as f32;
        let some = match named {
            Some(idx) => body_expand(idx, value),
            None => vec![BodyControl { id, value }],
        };
        for one in some {
            if let Some(existing) = offsets.iter_mut().find(|o| o.id == one.id) {
                existing.value = one.value;
                continue;
            }
            if offsets.len() >= 256 {
                return body_result(lua, Some("too many controls".into()));
            }
            offsets.push(one);
        }
    }
    let env = { cell.lock().env.clone() };
    body_result(lua, env.set_body_shape(e, &offsets, res))
}

fn body_id_text(id: u32) -> String {
    format!("{:08x}", id)
}

pub(crate) fn h_get_ped_body_shape(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let e = body_ped(cell, args);
    let env = { cell.lock().env.clone() };
    let mut offsets: Vec<BodyControl> = Vec::new();
    if !env.body_shape(e, &mut offsets) {
        return r0();
    }
    let t = lua.create_table()?;
    for c in offsets {
        t.set(body_id_text(c.id), c.value as f64)?;
    }
    r1(Value::Table(t))
}

pub(crate) fn h_get_ped_body_controls(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let e = body_ped(cell, args);
    let env = { cell.lock().env.clone() };
    let mut own: Vec<BodyControl> = Vec::new();
    if let Some(reason) = env.body_controls(e, &mut own) {
        return rets(vec![Value::Nil, lua_string(lua, reason.as_bytes())?]);
    }
    let t = lua.create_table()?;
    for (i, c) in own.iter().enumerate() {
        let row = lua.create_table()?;
        row.set("id", body_id_text(c.id))?;
        row.set("value", c.value as f64)?;
        if let Some((idx, less)) = body_name_of(c.id) {
            row.set("name", BODY_NAMES[idx].0)?;
            row.set("less", less)?;
        }
        t.raw_set(i + 1, row)?;
    }
    r1(Value::Table(t))
}

pub(crate) fn h_set_ped_body_scale(
    lua: &Lua,
    cell: &Arc<SharedCell>,
    res: &str,
    args: &[Value],
) -> mlua::Result<MultiValue> {
    let scale = match arg(args, 2) {
        Value::Integer(i) => i as f64,
        Value::Number(f) => f,
        _ => return body_result(lua, Some("bad value".into())),
    } as f32;
    let e = body_ped(cell, args);
    let env = { cell.lock().env.clone() };
    body_result(lua, env.set_body_scale(e, scale, res))
}

pub(crate) fn h_reset_ped_body(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let e = body_ped(cell, args);
    let env = { cell.lock().env.clone() };
    body_result(lua, env.reset_body(e))
}

fn marker_number(
    args: &[Value],
    i: usize,
    lo: f64,
    hi: f64,
    def: f32,
    optional: bool,
) -> Option<f32> {
    if optional && matches!(arg(args, i), Value::Nil) {
        return Some(def);
    }
    let v = to_number(&arg(args, i))?;
    if !v.is_finite() || v < lo || v > hi {
        return None;
    }
    Some(v as f32)
}

pub(crate) fn h_create_world_marker(
    lua: &Lua,
    cell: &Arc<SharedCell>,
    res: &str,
    args: &[Value],
) -> mlua::Result<MultiValue> {
    let env = { cell.lock().env.clone() };
    if !env.marker_supported() {
        return rets(vec![Value::Boolean(false), lua_string(lua, b"unsupported")?]);
    }
    let vm_index = {
        let sh = cell.lock();
        sh.find_vm(res)
    };
    let Some(vm_index) = vm_index else {
        return rets(vec![Value::Boolean(false), lua_string(lua, b"unsupported")?]);
    };
    let all: usize = { cell.lock().vms.iter().map(|v| v.markers.len()).sum() };
    {
        let sh = cell.lock();
        if sh.vms[vm_index].markers.len() >= MAX_MARKERS_PER_RESOURCE || all >= MAX_MARKERS_ALL {
            return rets(vec![Value::Boolean(false), lua_string(lua, b"too many")?]);
        }
    }
    let fail = |why: &[u8]| -> mlua::Result<MultiValue> {
        rets(vec![Value::Boolean(false), lua_string(lua, why)?])
    };
    let t1 = arg(args, 1);
    if !matches!(t1, Value::Integer(_) | Value::Number(_) | Value::String(_)) {
        return fail(b"bad argument");
    }
    let kind = natives::arg_int(&t1);
    if kind == 0 {
        return fail(b"bad argument");
    }
    let mut v = [0f32; 9];
    for k in 0..3 {
        let Some(x) = marker_number(args, 2 + k, -100000.0, 100000.0, 0.0, false) else {
            return fail(b"bad argument");
        };
        v[k] = x;
    }
    for k in 0..3 {
        let Some(x) = marker_number(args, 5 + k, -100000.0, 100000.0, 0.0, true) else {
            return fail(b"bad argument");
        };
        v[3 + k] = x;
    }
    for k in 0..3 {
        let Some(x) = marker_number(args, 8 + k, 0.01, 500.0, 1.0, true) else {
            return fail(b"bad argument");
        };
        v[6 + k] = x;
    }
    let Some(alpha) = marker_number(args, 12, 0.0, 255.0, 255.0, true) else {
        return fail(b"bad argument");
    };
    let ct = arg(args, 11);
    let colour = if matches!(ct, Value::Integer(_) | Value::Number(_) | Value::String(_)) {
        natives::arg_int(&ct)
    } else {
        natives::joaat_str("COLOR_RED")
    };
    if colour == 0 {
        return fail(b"bad argument");
    }
    let spec = WorldMarkerSpec {
        kind,
        colour,
        pos: [v[0], v[1], v[2]],
        rot: [
            v[3] * 0.017453292519943295f32,
            v[4] * 0.017453292519943295f32,
            v[5] * 0.017453292519943295f32,
        ],
        scale: [v[6], v[7], v[8]],
        opacity: alpha / 255.0,
    };
    let id = env.create_marker(&spec);
    if id < 0 {
        return fail(if id == -2 { b"not ready" } else { b"refused" });
    }
    let handle = {
        let mut sh = cell.lock();
        let vm = &mut sh.vms[vm_index];
        let handle = vm.next_marker;
        vm.next_marker = vm.next_marker.wrapping_add(1);
        vm.markers.insert(handle, id);
        handle
    };
    r1(lua_int(handle as i64))
}

pub(crate) fn h_delete_world_marker(
    cell: &Arc<SharedCell>,
    res: &str,
    args: &[Value],
) -> mlua::Result<MultiValue> {
    let v = arg(args, 1);
    let handle = to_integer_exact(&v);
    let id = {
        let mut sh = cell.lock();
        let Some(idx) = sh.find_vm(res) else {
            return r1(Value::Boolean(false));
        };
        let Some(h) = handle.and_then(|x| i32::try_from(x).ok()) else {
            return r1(Value::Boolean(false));
        };
        sh.vms[idx].markers.remove(&h)
    };
    let Some(id) = id else {
        return r1(Value::Boolean(false));
    };
    let env = { cell.lock().env.clone() };
    r1(Value::Boolean(env.remove_marker(id)))
}

fn tuning_validate(eq: &TuningEquipment) -> Option<&'static str> {
    if eq.model == 0 || eq.installed.is_empty() {
        return Some("tuning unavailable");
    }
    if eq.installed.len() > 2048 || eq.installed.contains(&0) {
        return Some("invalid tuning equipment");
    }
    let mut sorted = eq.installed.clone();
    sorted.sort_unstable();
    if sorted.windows(2).any(|w| w[0] == w[1]) {
        return Some("duplicate tuning item");
    }
    None
}

fn tuning_items(lua: &Lua, items: &[u32]) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    for (i, hash) in items.iter().enumerate() {
        t.raw_set(i + 1, *hash as i64)?;
    }
    Ok(t)
}

fn push_tuning_snapshot(lua: &Lua, state: &TuningSnapshot) -> mlua::Result<Value> {
    let t = lua.create_table()?;
    t.set("pending", state.pending)?;
    t.set("model", format!("0x{:016X}", state.equipment.model))?;
    t.set("kit", state.equipment.kit as i64)?;
    t.set("preset", state.equipment.preset as i64)?;
    t.set("installed", tuning_items(lua, &state.equipment.installed)?)?;
    if state.links_known {
        t.set("linkedOnly", tuning_items(lua, &state.linked_only)?)?;
    }
    let slots = lua.create_table()?;
    for (i, slot) in state.slots.iter().enumerate() {
        let row = lua.create_table()?;
        row.set("hash", slot.hash as i64)?;
        row.set("item", slot.item as i64)?;
        row.set("options", tuning_items(lua, &slot.options)?)?;
        slots.raw_set(i + 1, row)?;
    }
    t.set("slots", slots)?;
    Ok(Value::Table(t))
}

fn tuning_error(lua: &Lua, reason: &str) -> mlua::Result<MultiValue> {
    rets(vec![Value::Nil, lua_string(lua, reason.as_bytes())?])
}

fn read_tuning(lua: &Lua, cell: &Arc<SharedCell>, res: &str, args: &[Value], capture: bool) -> mlua::Result<MultiValue> {
    let v = {
        let sh = cell.lock();
        sh.entity_of(check_integer(args, 1)?)
    };
    if !v.valid() {
        return tuning_error(lua, "invalid vehicle");
    }
    if capture {
        let full = {
            let sh = cell.lock();
            sh.find_vm(res).is_some_and(|idx| sh.vms[idx].tuning_captures.len() >= 8)
        };
        if full {
            return tuning_error(lua, "tuning capture limit");
        }
    }
    let env = { cell.lock().env.clone() };
    let mut state = TuningSnapshot::default();
    if let Some(error) = env.get_tuning(v, &mut state) {
        return tuning_error(lua, &error);
    }
    if capture {
        if state.pending {
            return tuning_error(lua, "tuning pending");
        }
        if let Some(error) = tuning_validate(&state.equipment) {
            return tuning_error(lua, error);
        }
    }
    let mut token_out: Option<i64> = None;
    if capture {
        let mut sh = cell.lock();
        let Some(idx) = sh.find_vm(res) else {
            return tuning_error(lua, "not available");
        };
        if sh.next_tuning_token == i64::MAX {
            return tuning_error(lua, "tuning tokens exhausted");
        }
        sh.next_tuning_token += 1;
        let tok = sh.next_tuning_token;
        sh.vms[idx].tuning_captures.insert(tok, state.equipment.clone());
        token_out = Some(tok);
    }
    let snapshot = push_tuning_snapshot(lua, &state)?;
    match token_out {
        None => r1(snapshot),
        Some(tok) => rets(vec![lua_int(tok), snapshot]),
    }
}

fn l_get_vehicle_tuning(lua: &Lua, cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    read_tuning(lua, cell, res, args, false)
}

fn l_capture_vehicle_tuning(lua: &Lua, cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    read_tuning(lua, cell, res, args, true)
}

fn l_restore_vehicle_tuning(lua: &Lua, cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let v = {
        let sh = cell.lock();
        sh.entity_of(check_integer(args, 1)?)
    };
    if !v.valid() {
        return tuning_error(lua, "invalid vehicle");
    }
    let token = if is_integer(&arg(args, 2)) { to_integer_loose(&arg(args, 2)) } else { 0 };
    let saved = {
        let sh = cell.lock();
        let Some(idx) = sh.find_vm(res) else {
            return tuning_error(lua, "invalid tuning token");
        };
        sh.vms[idx].tuning_captures.get(&token).cloned()
    };
    let Some(saved) = saved else {
        return tuning_error(lua, "invalid tuning token");
    };
    let env = { cell.lock().env.clone() };
    if let Some(error) = env.restore_tuning(v, &saved) {
        return tuning_error(lua, &error);
    }
    r1(Value::Boolean(true))
}

fn l_release_vehicle_tuning(lua: &Lua, cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let v = arg(args, 1);
    let mut ok = false;
    if is_integer(&v) {
        let token = to_integer_loose(&v);
        let mut sh = cell.lock();
        if let Some(idx) = sh.find_vm(res) {
            ok = sh.vms[idx].tuning_captures.remove(&token).is_some();
        }
    }
    let _ = lua;
    r1(Value::Boolean(ok))
}

fn tuning_hash(v: &Value) -> Option<u32> {
    if !matches!(v, Value::Integer(_) | Value::Number(_)) {
        return None;
    }
    let n = to_integer_exact(v)?;
    if (0..=u32::MAX as i64).contains(&n) {
        Some(n as u32)
    } else {
        None
    }
}

fn l_get_vehicle_tuning_slot(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let v = {
        let sh = cell.lock();
        sh.entity_of(check_integer(args, 1)?)
    };
    if !v.valid() {
        return tuning_error(lua, "invalid vehicle");
    }
    let Some(slot) = tuning_hash(&arg(args, 2)).filter(|s| *s != 0) else {
        return tuning_error(lua, "invalid tuning slot");
    };
    let mut item = 0u32;
    let env = { cell.lock().env.clone() };
    if let Some(error) = env.get_tuning_slot(v, slot, &mut item) {
        return tuning_error(lua, &error);
    }
    r1(lua_int(item as i64))
}

fn l_get_tuning_part_slot(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let _ = lua;
    let env = { cell.lock().env.clone() };
    let item = tuning_hash(&arg(args, 1)).filter(|i| *i != 0);
    let slot = item.map(|i| env.tuning_part_slot(i)).unwrap_or(0);
    if slot != 0 {
        r1(lua_int(slot as i64))
    } else {
        r1(Value::Nil)
    }
}

fn l_set_vehicle_tuning_part(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let v = {
        let sh = cell.lock();
        sh.entity_of(check_integer(args, 1)?)
    };
    if !v.valid() {
        return tuning_error(lua, "invalid vehicle");
    }
    let Some(slot) = tuning_hash(&arg(args, 2)).filter(|s| *s != 0) else {
        return tuning_error(lua, "invalid tuning slot");
    };
    let Some(item) = tuning_hash(&arg(args, 3)) else {
        return tuning_error(lua, "invalid tuning item");
    };
    let env = { cell.lock().env.clone() };
    if let Some(error) = env.set_tuning_part(v, slot, item) {
        return tuning_error(lua, &error);
    }
    r1(Value::Boolean(true))
}

fn l_get_vehicle_deformation(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let v = {
        let sh = cell.lock();
        sh.entity_of(check_integer(args, 1)?)
    };
    let mut bytes: Vec<u8> = Vec::new();
    let env = { cell.lock().env.clone() };
    if let Some(reason) = env.get_deformation(v, &mut bytes) {
        return rets(vec![Value::Nil, lua_string(lua, reason.as_bytes())?]);
    }
    r1(lua_string(lua, &bytes)?)
}

fn l_set_vehicle_deformation(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let v = {
        let sh = cell.lock();
        sh.entity_of(check_integer(args, 1)?)
    };
    let data = match arg(args, 2) {
        Value::String(s) => s.as_bytes().to_vec(),
        _ => return Err(bad_arg(2, "string expected")),
    };
    let env = { cell.lock().env.clone() };
    if let Some(error) = env.set_deformation(v, &data) {
        return rets(vec![Value::Boolean(false), lua_string(lua, error.as_bytes())?]);
    }
    r1(Value::Boolean(true))
}

fn blip_result(lua: &Lua, error: Option<String>) -> mlua::Result<MultiValue> {
    match error {
        None => r1(Value::Boolean(true)),
        Some(e) => rets(vec![Value::Boolean(false), lua_string(lua, e.as_bytes())?]),
    }
}

fn map_string(args: &[Value], n: usize) -> String {
    match arg(args, n) {
        Value::String(s) => String::from_utf8_lossy(&s.as_bytes()).into_owned(),
        _ => String::new(),
    }
}

fn map_picture(v: &Value) -> Option<u64> {
    natives::map_picture(v)
}

const MAP_TAB: i32 = 0;
const MAP_GROUP: i32 = 1;
const MAP_HEADING: i32 = 2;
const MAP_ASSIGN: i32 = 3;
const MAP_VISIBILITY: i32 = 4;
const MAP_REMOVE: i32 = 5;
const MAP_ICON: i32 = 6;
const MAP_HIGHLIGHT: i32 = 7;
const MAP_ICON_COLOR: i32 = 8;
const MAP_HIGHLIGHT_COLOR: i32 = 9;

fn l_map_edit(lua: &Lua, cell: &Arc<SharedCell>, res: &str, args: &[Value], action: i32) -> mlua::Result<MultiValue> {
    let mut r = MapEdit { action, ..Default::default() };
    match action {
        MAP_TAB | MAP_ICON => {
            r.id = map_string(args, 1);
            let argn = if action == MAP_ICON { 2 } else { 3 };
            if action == MAP_TAB {
                r.text = map_string(args, 2);
            }
            if action == MAP_ICON || !matches!(arg(args, argn), Value::Nil) {
                let Some(icon) = map_picture(&arg(args, argn)) else {
                    return blip_result(lua, Some("invalid_icon".into()));
                };
                r.icon = icon;
            }
        }
        MAP_HIGHLIGHT => {
            let Value::Boolean(b) = arg(args, 2) else {
                return blip_result(lua, Some("invalid_highlight".into()));
            };
            r.marked = b;
            r.id = map_string(args, 1);
        }
        MAP_ICON_COLOR | MAP_HIGHLIGHT_COLOR => {
            r.id = map_string(args, 1);
            if !matches!(arg(args, 2), Value::Nil) {
                let v = arg(args, 2);
                let Some(c) = (if is_integer(&v) { to_integer_exact(&v) } else { None }).filter(|c| (0..=0xFFFFFF).contains(c)) else {
                    return blip_result(lua, Some("invalid_color".into()));
                };
                if action == MAP_ICON_COLOR {
                    r.icon_color = Some(c as u32);
                } else {
                    r.highlight_color = Some(c as u32);
                }
            }
        }
        MAP_GROUP => {
            r.parent = map_string(args, 1);
            r.id = map_string(args, 2);
            r.text = map_string(args, 3);
        }
        MAP_HEADING => {
            r.parent = map_string(args, 1);
            r.text = map_string(args, 2);
        }
        MAP_ASSIGN => {
            let v = arg(args, 1);
            let Some(handle) = (if is_integer(&v) { to_integer_exact(&v) } else { None }).filter(|h| *h > 0 && *h <= i32::MAX as i64) else {
                return blip_result(lua, Some("invalid_handle".into()));
            };
            r.handle = handle as i32;
            let owned = {
                let sh = cell.lock();
                sh.find_vm(res).is_some_and(|idx| sh.vms[idx].blips.contains_key(&r.handle))
            };
            if !owned {
                return blip_result(lua, Some("not_owned".into()));
            }
            r.parent = map_string(args, 2);
            if r.parent.is_empty() && !matches!(arg(args, 2), Value::Nil) {
                return blip_result(lua, Some("invalid_parent".into()));
            }
        }
        MAP_VISIBILITY => {
            let Value::Boolean(b) = arg(args, 2) else {
                return blip_result(lua, Some("invalid_visibility".into()));
            };
            r.visible = b;
            r.id = map_string(args, 1);
        }
        _ => {
            r.id = map_string(args, 1);
        }
    }
    let env = { cell.lock().env.clone() };
    blip_result(lua, env.map_edit(res, &r))
}

fn strict_handle(v: &Value) -> Option<i32> {
    if is_integer(v) {
        to_integer_exact(v).filter(|h| *h > 0 && *h <= i32::MAX as i64).map(|h| h as i32)
    } else {
        None
    }
}

fn l_blip_custom_name(lua: &Lua, cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let Some(handle) = strict_handle(&arg(args, 1)) else {
        return blip_result(lua, Some("invalid_handle".into()));
    };
    let owned = {
        let sh = cell.lock();
        sh.find_vm(res).is_some_and(|idx| sh.vms[idx].blips.contains_key(&handle))
    };
    if !owned {
        return blip_result(lua, Some("not_owned".into()));
    }
    let text = match arg(args, 2) {
        Value::String(s) => Some(s.as_bytes().to_vec()),
        _ => None,
    };
    let env = { cell.lock().env.clone() };
    blip_result(lua, env.blip_custom_name(handle, text.as_deref()))
}

fn l_action_label_text(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let Some(handle) = strict_handle(&arg(args, 1)) else {
        return blip_result(lua, Some("invalid_handle".into()));
    };
    let text = match arg(args, 2) {
        Value::String(s) => Some(s.as_bytes().to_vec()),
        _ => None,
    };
    let env = { cell.lock().env.clone() };
    blip_result(lua, env.action_label_text(handle, text.as_deref()))
}

fn l_insert_list_menu_item(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let text = match arg(args, 1) {
        Value::String(s) => Some(s.as_bytes().to_vec()),
        _ => None,
    };
    let is_none = |n: usize| args.len() < n;
    let b1 = if is_none(2) { true } else { truthy(&arg(args, 2)) };
    let b2 = if is_none(3) { true } else { truthy(&arg(args, 3)) };
    let b3 = if is_none(4) { true } else { truthy(&arg(args, 4)) };
    let idx = opt_integer(args, 5, -1)? as i32;
    let env = { cell.lock().env.clone() };
    blip_result(lua, env.insert_list_menu_item(text.as_deref(), b1, b2, b3, idx))
}

fn l_get_action_input(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let handle = check_integer(args, 1)? as i32;
    let env = { cell.lock().env.clone() };
    let _ = lua;
    match env.get_action_input(handle) {
        None => r1(Value::Nil),
        Some((a, b)) => rets(vec![lua_int(a as i64), lua_int(b as i64)]),
    }
}

fn l_set_action_input(lua: &Lua, cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let handle = check_integer(args, 1)? as i32;
    let id1 = check_integer(args, 2)? as u16;
    let id2 = opt_integer(args, 3, id1 as i64)? as u16;
    let env = { cell.lock().env.clone() };
    blip_result(lua, env.set_action_input(res, handle, id1, id2))
}

fn l_set_actions_by_name_hidden(
    lua: &Lua,
    cell: &Arc<SharedCell>,
    res: &str,
    args: &[Value],
) -> mlua::Result<MultiValue> {
    let _ = lua;
    let name_hash = check_integer(args, 1)? as u32;
    let hidden = if args.len() < 2 { true } else { truthy(&arg(args, 2)) };
    let env = { cell.lock().env.clone() };
    let n = env.set_actions_by_name_hidden(res, name_hash, hidden);
    r1(lua_int(n as i64))
}

fn l_blip_description(lua: &Lua, cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let Some(handle) = strict_handle(&arg(args, 1)) else {
        return blip_result(lua, Some("invalid_handle".into()));
    };
    let owned = {
        let sh = cell.lock();
        sh.find_vm(res).is_some_and(|idx| sh.vms[idx].blips.contains_key(&handle))
    };
    if !owned {
        return blip_result(lua, Some("not_owned".into()));
    }
    let text = match arg(args, 2) {
        Value::String(s) => String::from_utf8_lossy(&s.as_bytes()).into_owned(),
        _ => return blip_result(lua, Some("invalid_text".into())),
    };
    let icon = if matches!(arg(args, 3), Value::Nil) {
        "none".to_string()
    } else {
        map_string(args, 3)
    };
    let env = { cell.lock().env.clone() };
    blip_result(lua, env.blip_tooltip(handle, &text, &icon))
}

fn l_blip_scale(lua: &Lua, cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let Some(handle) = strict_handle(&arg(args, 1)) else {
        return blip_result(lua, Some("invalid_handle".into()));
    };
    let factor = match arg(args, 2) {
        Value::Integer(i) => Some(i as f64),
        Value::Number(f) => Some(f),
        _ => None,
    }
    .filter(|f| f.is_finite())
    .map(|f| f as f32)
    .filter(|f| *f >= 0.1f32 && *f <= 4.0f32);
    let Some(factor) = factor else {
        return blip_result(lua, Some("invalid_scale".into()));
    };
    let owned = {
        let sh = cell.lock();
        sh.find_vm(res).is_some_and(|idx| sh.vms[idx].blips.contains_key(&handle))
    };
    if !owned {
        return blip_result(lua, Some("not_owned".into()));
    }
    let env = { cell.lock().env.clone() };
    if let Some(error) = env.blip_scale(handle, factor) {
        if error != "sprite_pending" {
            return blip_result(lua, Some(error));
        }
    }
    {
        let mut sh = cell.lock();
        if let Some(idx) = sh.find_vm(res) {
            if let Some(opts) = sh.vms[idx].blips.get_mut(&handle) {
                opts.scale = factor;
            }
            native_call::queue_blip(&mut sh.vms[idx], handle);
        }
    }
    blip_result(lua, None)
}

fn l_blip_legend(lua: &Lua, cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let Some(handle) = strict_handle(&arg(args, 1)) else {
        return blip_result(lua, Some("invalid_handle".into()));
    };
    let Value::Boolean(visible) = arg(args, 2) else {
        return blip_result(lua, Some("invalid_visibility".into()));
    };
    let owned = {
        let sh = cell.lock();
        sh.find_vm(res).is_some_and(|idx| sh.vms[idx].blips.contains_key(&handle))
    };
    if !owned {
        return blip_result(lua, Some("not_owned".into()));
    }
    let env = { cell.lock().env.clone() };
    if let Some(error) = env.blip_legend(handle, visible) {
        if error != "sprite_pending" {
            return blip_result(lua, Some(error));
        }
    }
    {
        let mut sh = cell.lock();
        if let Some(idx) = sh.find_vm(res) {
            if let Some(opts) = sh.vms[idx].blips.get_mut(&handle) {
                opts.visible = visible;
            }
            native_call::queue_blip(&mut sh.vms[idx], handle);
        }
    }
    blip_result(lua, None)
}

fn l_shared_npcs(lua: &Lua, cell: &Arc<SharedCell>) -> mlua::Result<MultiValue> {
    let env = { cell.lock().env.clone() };
    let npcs = env.shared_npcs();
    let rows: Vec<(u16, i64)> = {
        let mut sh = cell.lock();
        npcs.iter().map(|n| (n.net, sh.handle_of(&n.ped))).collect()
    };
    let t = lua.create_table()?;
    for (net, handle) in rows {
        t.raw_set(net as i64, handle)?;
    }
    r1(Value::Table(t))
}

fn npc_net(args: &[Value]) -> mlua::Result<u16> {
    let net = check_integer(args, 1)?;
    if !(1..=u16::MAX as i64).contains(&net) {
        return Err(bad_arg(1, "expected nonzero uint16"));
    }
    Ok(net as u16)
}

fn l_npc_outfit(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let net = npc_net(args)?;
    let env = { cell.lock().env.clone() };
    let mut rows: Vec<[u32; 3]> = Vec::new();
    if let Some(why) = env.npc_outfit(net, 0, 0, 0, &mut rows) {
        return rets(vec![Value::Nil, lua_string(lua, why.as_bytes())?]);
    }
    let t = lua.create_table()?;
    for (i, it) in rows.iter().enumerate() {
        let row = lua.create_table()?;
        row.set("hash", it[0] as i64)?;
        row.set("variant", it[1] as i64)?;
        row.set("category", it[2] as i64)?;
        t.raw_set(i + 1, row)?;
    }
    r1(Value::Table(t))
}

fn l_remove_npc_piece(lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let net = npc_net(args)?;
    let hash = check_integer(args, 2)?;
    let variant = check_integer(args, 3)?;
    let category = check_integer(args, 4)?;
    if !(hash > 0 && hash <= u32::MAX as i64) {
        return Err(bad_arg(2, "expected nonzero uint32"));
    }
    if !(0..=u32::MAX as i64).contains(&variant) {
        return Err(bad_arg(3, "expected uint32"));
    }
    if !(category > 0 && category <= u32::MAX as i64) {
        return Err(bad_arg(4, "expected nonzero uint32"));
    }
    let env = { cell.lock().env.clone() };
    let mut unused: Vec<[u32; 3]> = Vec::new();
    match env.npc_outfit(net, hash as u32, variant as u32, category as u32, &mut unused) {
        None => r1(Value::Boolean(true)),
        Some(why) => rets(vec![Value::Boolean(false), lua_string(lua, why.as_bytes())?]),
    }
}

fn draw_text_arg(args: &[Value]) -> mlua::Result<Vec<u8>> {
    let text = check_lstring(args, 1)?;
    if text.len() > resource_draw::MAX_TEXT_BYTES || text.contains(&0) {
        return Err(bad_arg(1, "text must be at most 256 bytes without NUL"));
    }
    Ok(text)
}

fn draw_number(args: &[Value], i: usize, lo: f64, hi: f64) -> mlua::Result<f64> {
    let n = check_number(args, i)?;
    if !resource_draw::in_range(n, lo, hi) {
        return Err(bad_arg(i, "number out of range or not finite"));
    }
    Ok(n)
}

fn draw_font(args: &[Value], i: usize) -> mlua::Result<()> {
    let font = check_lstring(args, i)?;
    if font.as_slice() != b"plain" {
        return Err(bad_arg(i, "only the plain font is supported"));
    }
    Ok(())
}

fn draw_reserve(cell: &Arc<SharedCell>) -> mlua::Result<()> {
    let mut sh = cell.lock();
    if !sh.draw_frame.reserve() {
        return Err(lua_err("resource drawing frame limit reached"));
    }
    Ok(())
}

fn l_draw_text(cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let text = draw_text_arg(args)?;
    let x = draw_number(args, 2, -8192.0, 8192.0)?;
    let y = draw_number(args, 3, -8192.0, 8192.0)?;
    let size = draw_number(args, 4, 6.0, 200.0)?;
    draw_font(args, 5)?;
    let colour = check_integer(args, 6)?;
    if !(0..=0xFFFFFF).contains(&colour) {
        return Err(bad_arg(6, "colour must be 0x000000..0xFFFFFF"));
    }
    let alpha = draw_number(args, 7, 0.0, 1.0)?;
    let align = check_integer(args, 8)?;
    if !(0..=2).contains(&align) {
        return Err(bad_arg(8, "alignment must be 0, 1 or 2"));
    }
    let mut cmd = resource_draw::command();
    cmd.kind = resource_draw::Kind::Text;
    cmd.resource = res.to_string();
    cmd.text = String::from_utf8_lossy(&text).into_owned();
    cmd.x = x as f32;
    cmd.y = y as f32;
    cmd.size = size as f32;
    cmd.colour = colour as u32;
    cmd.alpha = alpha as f32;
    cmd.align = align as i32;
    {
        let mut sh = cell.lock();
        if !sh.draw_frame.reserve() {
            return Err(lua_err("resource drawing frame limit reached"));
        }
        sh.draw_frame.add(cmd);
    }
    r0()
}

fn l_measure_text(_lua: &Lua, cell: &Arc<SharedCell>, args: &[Value]) -> mlua::Result<MultiValue> {
    let text = draw_text_arg(args)?;
    let size = draw_number(args, 2, 6.0, 200.0)?;
    draw_font(args, 3)?;
    let text_s = String::from_utf8_lossy(&text).into_owned();
    let env = { cell.lock().env.clone() };
    let Some(width) = env.measure_resource_text(&text_s, size as f32) else {
        return Err(lua_err("resource text measurement is unavailable"));
    };
    draw_reserve(cell)?;
    r1(lua_num(width as f64))
}

fn l_draw_rect(cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let x = draw_number(args, 1, -8192.0, 8192.0)?;
    let y = draw_number(args, 2, -8192.0, 8192.0)?;
    let w = draw_number(args, 3, 0.0, 8192.0)?;
    let h = draw_number(args, 4, 0.0, 8192.0)?;
    let colour = check_integer(args, 5)?;
    if !(0..=0xFFFFFF).contains(&colour) {
        return Err(bad_arg(5, "colour must be 0x000000..0xFFFFFF"));
    }
    let alpha = draw_number(args, 6, 0.0, 1.0)?;
    let mut cmd = resource_draw::command();
    cmd.kind = resource_draw::Kind::Rect;
    cmd.resource = res.to_string();
    cmd.x = x as f32;
    cmd.y = y as f32;
    cmd.width = w as f32;
    cmd.height = h as f32;
    cmd.colour = colour as u32;
    cmd.alpha = alpha as f32;
    {
        let mut sh = cell.lock();
        if !sh.draw_frame.reserve() {
            return Err(lua_err("resource drawing frame limit reached"));
        }
        sh.draw_frame.add(cmd);
    }
    r0()
}

fn l_register_setting(cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let name_b = match arg(args, 1) {
        Value::String(s) => s.as_bytes().to_vec(),
        _ => return Err(bad_arg(1, "string expected")),
    };
    let label_b = match arg(args, 2) {
        Value::String(s) => s.as_bytes().to_vec(),
        _ => return Err(bad_arg(2, "string expected")),
    };
    let kind_b = match arg(args, 3) {
        Value::String(s) => s.as_bytes().to_vec(),
        _ => return Err(bad_arg(3, "string expected")),
    };
    let value_arg = check_boolean(args, 4)?;
    if name_b.is_empty() || name_b.len() > 48 {
        return Err(bad_arg(1, "expected 1 to 48 ASCII letters, digits, _ or -"));
    }
    for &c in &name_b {
        if !(c.is_ascii_alphanumeric() || c == b'_' || c == b'-') {
            return Err(bad_arg(1, "expected ASCII letters, digits, _ or -"));
        }
    }
    if label_b.is_empty() || label_b.len() > 64 {
        return Err(bad_arg(2, "expected 1 to 64 bytes of UTF-8 text"));
    }
    let Ok(label_s) = std::str::from_utf8(&label_b) else {
        return Err(bad_arg(2, "expected 1 to 64 bytes of UTF-8 text"));
    };
    for c in label_s.chars() {
        let u = c as u32;
        if c.is_control()
            || (0x200b..=0x200f).contains(&u)
            || (0x2028..=0x202e).contains(&u)
            || (0x2066..=0x2069).contains(&u)
            || u == 0xfeff
        {
            return Err(bad_arg(2, "control characters are not allowed"));
        }
    }
    if kind_b.as_slice() != b"boolean" {
        return Err(bad_arg(3, "only boolean is supported"));
    }
    let name = String::from_utf8_lossy(&name_b).into_owned();
    let key = format!("{}{}", Shared::settings_prefix(res), name);
    let saved = {
        let sh = cell.lock();
        sh.find_vm(res).and_then(|idx| sh.vms[idx].kvp.get(&key).cloned())
    };
    let mut value = value_arg;
    if let Some(v) = saved {
        if v.as_slice() == b"1" {
            value = true;
        } else if v.as_slice() == b"0" {
            value = false;
        } else {
            return Err(lua_err("invalid saved setting value"));
        }
    }
    let settings = { cell.lock().settings.clone() };
    if let Err(e) = settings.add(res, &name, label_s, value) {
        return Err(lua_err(e));
    }
    r0()
}

fn l_get_setting(lua: &Lua, cell: &Arc<SharedCell>, res: &str, args: &[Value]) -> mlua::Result<MultiValue> {
    let Value::String(s) = arg(args, 1) else {
        return Err(bad_arg(1, "string expected"));
    };
    let name = String::from_utf8_lossy(&s.as_bytes()).into_owned();
    let settings = { cell.lock().settings.clone() };
    let _ = lua;
    let Some(v) = settings.value(res, &name) else {
        return Err(lua_err("setting is not registered"));
    };
    r1(Value::Boolean(v))
}

pub(crate) fn install_globals(lua: &Lua, cell: &Arc<SharedCell>, res: &str) -> mlua::Result<()> {
    let globals = lua.globals();
    macro_rules! g {
        ($name:expr, |$lua:ident, $cell:ident, $res:ident, $args:ident| $body:expr) => {{
            let c2 = cell.clone();
            let r2 = res.to_string();
            let f = lua.create_function(move |$lua: &Lua, a: MultiValue| {
                let _ = &$lua;
                let $cell: &Arc<SharedCell> = &c2;
                let _ = &$cell;
                let $res: &str = &r2;
                let _ = &$res;
                let __vals: Vec<Value> = a.into_iter().collect();
                let $args: &[Value] = &__vals;
                $body
            })?;
            globals.set($name, f)?;
        }};
    }
    g!("SetBlipCustomName", |lua, cell, res, args| l_blip_custom_name(lua, cell, res, args));
    g!("SetPlayerActionLabelText", |lua, cell, res, args| l_action_label_text(lua, cell, args));
    g!("InsertListMenuItemText", |lua, cell, res, args| l_insert_list_menu_item(lua, cell, args));
    g!("GetPlayerActionInput", |lua, cell, res, args| l_get_action_input(lua, cell, args));
    g!("SetPlayerActionInput", |lua, cell, res, args| l_set_action_input(lua, cell, res, args));
    g!("SetPlayerActionsByNameHidden", |lua, cell, res, args| l_set_actions_by_name_hidden(lua, cell, res, args));
    g!("SetBlipDescription", |lua, cell, res, args| l_blip_description(lua, cell, res, args));
    g!("SetBlipIconScale", |lua, cell, res, args| l_blip_scale(lua, cell, res, args));
    g!("SetBlipInLegend", |lua, cell, res, args| l_blip_legend(lua, cell, res, args));
    const MAP_ACTIONS: [(&str, i32); 10] = [
        ("CreateMapCategory", MAP_TAB),
        ("CreateMapGroup", MAP_GROUP),
        ("SetMapCategoryIcon", MAP_ICON),
        ("SetMapCategoryHighlighted", MAP_HIGHLIGHT),
        ("SetMapCategoryIconColor", MAP_ICON_COLOR),
        ("SetMapCategoryHighlightColor", MAP_HIGHLIGHT_COLOR),
        ("AddMapHeading", MAP_HEADING),
        ("SetBlipMapGroup", MAP_ASSIGN),
        ("SetMapCategoryVisible", MAP_VISIBILITY),
        ("RemoveMapCategory", MAP_REMOVE),
    ];
    for (name, action) in MAP_ACTIONS {
        let c2 = cell.clone();
        let r2 = res.to_string();
        let f = lua.create_function(move |lua: &Lua, a: MultiValue| {
            let vals: Vec<Value> = a.into_iter().collect();
            l_map_edit(lua, &c2, &r2, &vals, action)
        })?;
        globals.set(name, f)?;
    }
    g!("GetSharedNpcs", |lua, cell, res, args| {
        let _ = (res, args);
        l_shared_npcs(lua, cell)
    });
    g!("GetSharedNpcOutfit", |lua, cell, res, args| {
        let _ = res;
        l_npc_outfit(lua, cell, args)
    });
    g!("RemoveSharedNpcOutfitPiece", |lua, cell, res, args| {
        let _ = res;
        l_remove_npc_piece(lua, cell, args)
    });
    g!("DrawVimpText", |lua, cell, res, args| {
        let _ = lua;
        l_draw_text(cell, res, args)
    });
    g!("MeasureVimpText", |lua, cell, res, args| {
        let _ = res;
        l_measure_text(lua, cell, args)
    });
    g!("DrawVimpRect", |lua, cell, res, args| {
        let _ = lua;
        l_draw_rect(cell, res, args)
    });
    g!("RegisterVimpSetting", |lua, cell, res, args| {
        let _ = lua;
        l_register_setting(cell, res, args)
    });
    g!("GetVimpSetting", |lua, cell, res, args| l_get_setting(lua, cell, res, args));
    g!("VimpBuildingDoor", |lua, cell, res, args| native_call::l_building_door(lua, cell, res, args));
    g!("GetVehicleTuning", |lua, cell, res, args| l_get_vehicle_tuning(lua, cell, res, args));
    g!("CaptureVehicleTuning", |lua, cell, res, args| l_capture_vehicle_tuning(lua, cell, res, args));
    g!("RestoreVehicleTuning", |lua, cell, res, args| l_restore_vehicle_tuning(lua, cell, res, args));
    g!("ReleaseVehicleTuning", |lua, cell, res, args| l_release_vehicle_tuning(lua, cell, res, args));
    g!("GetVehicleTuningSlot", |lua, cell, res, args| {
        let _ = res;
        l_get_vehicle_tuning_slot(lua, cell, args)
    });
    g!("SetVehicleTuningPart", |lua, cell, res, args| {
        let _ = res;
        l_set_vehicle_tuning_part(lua, cell, args)
    });
    g!("GetTuningPartSlot", |lua, cell, res, args| {
        let _ = res;
        l_get_tuning_part_slot(lua, cell, args)
    });
    g!("GetVehicleDeformationData", |lua, cell, res, args| {
        let _ = res;
        l_get_vehicle_deformation(lua, cell, args)
    });
    g!("SetVehicleDeformationData", |lua, cell, res, args| {
        let _ = res;
        l_set_vehicle_deformation(lua, cell, args)
    });
    g!("SetIdleCamEnabled", |lua, cell, res, args| {
        let _ = (lua, args);
        let env = { cell.lock().env.clone() };
        env.set_idle_cam_enabled(res, arg_truthy(args, 1));
        r0()
    });
    g!("IsIdleCamEnabled", |lua, cell, res, args| {
        let _ = (lua, res, args);
        let env = { cell.lock().env.clone() };
        r1(Value::Boolean(env.is_idle_cam_enabled()))
    });
    let citizen = match globals.get::<Value>("Citizen")? {
        Value::Table(t) => t,
        _ => {
            let t = lua.create_table()?;
            globals.set("Citizen", &t)?;
            t
        }
    };
    {
        let c2 = cell.clone();
        let r2 = res.to_string();
        let f = lua.create_function(move |lua: &Lua, a: MultiValue| {
            let vals: Vec<Value> = a.into_iter().collect();
            native_call::l_invoke(lua, &c2, &r2, &vals)
        })?;
        citizen.set("InvokeNative", f)?;
    }
    for name in [
        "ResultAsInteger",
        "ResultAsFloat",
        "ResultAsString",
        "ResultAsVector",
        "ResultAsLong",
        "ReturnResultAnyway",
    ] {
        let marker = native_call::result_marker_fn(lua, name)?;
        citizen.set(name, marker)?;
    }
    for (name, ty) in [
        ("PointerValueInt", 'i'),
        ("PointerValueIntInitialized", 'i'),
        ("PointerValueFloat", 'f'),
        ("PointerValueFloatInitialized", 'f'),
        ("PointerValueVector", 'v'),
        ("PointerValueEntity", 'e'),
    ] {
        let f = lua.create_function(move |lua: &Lua, a: MultiValue| {
            let vals: Vec<Value> = a.into_iter().collect();
            native_call::pointer_value(lua, ty, &vals)
        })?;
        citizen.set(name, f)?;
    }
    let pointer_meta = lua.create_table()?;
    pointer_meta.set("__name", "pointer value")?;
    pointer_meta.set("__metatable", false)?;
    lua.set_named_registry_value("pointer value", pointer_meta)?;
    Ok(())
}
