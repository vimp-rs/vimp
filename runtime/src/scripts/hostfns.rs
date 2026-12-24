use std::sync::Arc;
use std::time::Instant;

use mlua::{Lua, MultiValue, Value};

use super::gamefns;
use super::state::{
    arg, arg_truthy, check_integer, check_lstring, check_number, check_string, err_text, lua_err, lua_int, lua_string,
    opt_number, put_str, r0, r1, rets, SharedCell, KIND_EVENT, KIND_STATE, SCRIPT_ERROR_EVENT,
};

pub(crate) fn log_line(cell: &Arc<SharedCell>, line: &str) {
    let env = { cell.lock().env.clone() };
    env.log(line);
}

pub(crate) fn call_in(cell: &Arc<SharedCell>, index: usize, kind: &str, what: &str, fn_name: &str, args: Vec<Value>) -> bool {
    let (lua, name, depth) = {
        let mut sh = cell.lock();
        let Some(vm) = sh.vms.get(index) else {
            return false;
        };
        let name = vm.name.clone();
        let lua = vm.lua.clone();
        let depth = if sh.profiler.on() {
            let why = if what.is_empty() {
                kind.to_string()
            } else {
                format!("{} [{}]", kind, what)
            };
            Some(sh.profiler.enter(&name, &why))
        } else {
            None
        };
        (lua, name, depth)
    };
    let globals = lua.globals();
    let f: Value = match globals.get(fn_name) {
        Ok(v) => v,
        Err(_) => return false,
    };
    let Value::Function(func) = f else {
        return false;
    };
    let started = Instant::now();
    let result = func.call::<MultiValue>(MultiValue::from_vec(args));
    let elapsed = started.elapsed().as_nanos() as u64;
    {
        let mut sh = cell.lock();
        if let Some(d) = depth {
            sh.profiler.leave(d);
        }
        if let Some(vm) = sh.vms.iter_mut().find(|v| v.name == name) {
            vm.busy_ns = vm.busy_ns.saturating_add(elapsed);
            if elapsed > vm.peak_ns {
                vm.peak_ns = elapsed;
            }
        }
    }
    match result {
        Ok(_) => true,
        Err(e) => {
            let text = err_text(&e);
            report_error(cell, &name, &text, "lua");
            false
        }
    }
}

pub(crate) fn report_error(cell: &Arc<SharedCell>, res: &str, e: &str, runtime: &str) {
    let line = format!("[{}] {}", res, e);
    {
        let mut sh = cell.lock();
        sh.last_error = line.clone();
    }
    show_error(cell, res, runtime, e, &format!("script error: {}", line));
}

pub(crate) fn show_error(cell: &Arc<SharedCell>, res: &str, runtime: &str, text: &str, line: &str) {
    if tell_error(cell, res, runtime, text) {
        log_line(cell, line);
    } else {
        let env = { cell.lock().env.clone() };
        env.log_file(line);
    }
}

pub(crate) fn tell_error(cell: &Arc<SharedCell>, res: &str, told: &str, text: &str) -> bool {
    {
        let sh = cell.lock();
        if sh.telling_error {
            return true;
        }
    }
    let info = crate::scripterror::parse(text);
    let runtime = crate::scripterror::runtime_of(told, &info.file);
    let key = format!("{}\n{}\n{}:{}\n{}", res, runtime, info.file, info.line, info.message);
    let now = { cell.lock().now() };
    let count = { cell.lock().error_gate.pass(&key, now) };
    if count != 0 {
        {
            cell.lock().telling_error = true;
        }
        let payload = crate::scripterror::pack(res, &runtime, &info, count);
        dispatch(cell, SCRIPT_ERROR_EVENT, &payload, 0, false, Some(res));
        {
            cell.lock().telling_error = false;
        }
        let was = { cell.lock().was_event_canceled };
        cell.lock().error_gate.hide(&key, was);
    }
    let hidden = { cell.lock().error_gate.hidden(&key) };
    !hidden
}

pub(crate) fn dispatch(cell: &Arc<SharedCell>, name: &str, payload: &[u8], src: i32, net: bool, invoker: Option<&str>) {
    let outer = {
        let mut sh = cell.lock();
        let outer = sh.event_canceled;
        sh.event_canceled = false;
        outer
    };
    let names: Vec<String> = { cell.lock().vms.iter().map(|v| v.name.clone()).collect() };
    for vm_name in names {
        let Some(index) = ({ cell.lock().find_vm(&vm_name) }) else {
            continue;
        };
        let Some(lua) = ({ cell.lock().vms.get(index).map(|v| v.lua.clone()) }) else {
            continue;
        };
        let (Ok(a), Ok(b)) = (lua.create_string(name.as_bytes()), lua.create_string(payload)) else {
            continue;
        };
        let c = match invoker {
            Some(s) => match lua.create_string(s.as_bytes()) {
                Ok(s) => Value::String(s),
                Err(_) => continue,
            },
            None => Value::Nil,
        };
        let args = vec![
            Value::String(a),
            Value::String(b),
            if src == 0 { Value::Nil } else { Value::Integer(src as i64) },
            Value::Boolean(net),
            c,
        ];
        call_in(cell, index, "event", name, "__vimp_dispatch", args);
    }
    let mut sh = cell.lock();
    sh.was_event_canceled = sh.event_canceled;
    sh.event_canceled = outer;
}

pub(crate) fn state_changed(cell: &Arc<SharedCell>, bag: &str, key: &str, value: &[u8], replicated: bool) {
    let names: Vec<String> = { cell.lock().vms.iter().map(|v| v.name.clone()).collect() };
    for vm_name in names {
        let Some(index) = ({ cell.lock().find_vm(&vm_name) }) else {
            continue;
        };
        let Some(lua) = ({ cell.lock().vms.get(index).map(|v| v.lua.clone()) }) else {
            continue;
        };
        let (Ok(b), Ok(k), Ok(v)) = (
            lua.create_string(bag.as_bytes()),
            lua.create_string(key.as_bytes()),
            lua.create_string(value),
        ) else {
            continue;
        };
        let args = vec![Value::String(b), Value::String(k), Value::String(v), Value::Boolean(replicated)];
        call_in(cell, index, "state", key, "__vimp_statechange", args);
    }
}

pub(crate) fn set_state(cell: &Arc<SharedCell>, bag: &str, key: &str, value: &[u8], replicated: bool) {
    {
        let mut sh = cell.lock();
        if value == [0xc0] {
            if let Some(b) = sh.states.get_mut(bag) {
                b.remove(key);
            }
        } else {
            sh.states.entry(bag.to_string()).or_default().insert(key.to_string(), value.to_vec());
        }
    }
    state_changed(cell, bag, key, value, replicated);
}

pub(crate) fn run_command(cell: &Arc<SharedCell>, line: &str) {
    let mut l = line.to_string();
    while l.starts_with('/') || l.starts_with(' ') {
        l.remove(0);
    }
    let cmd = match l.find(' ') {
        Some(i) => l[..i].to_ascii_lowercase(),
        None => l.to_ascii_lowercase(),
    };
    let owner = { cell.lock().commands.get(&cmd).cloned() };
    match owner {
        Some(res) => {
            let Some(index) = ({ cell.lock().find_vm(&res) }) else { return };
            let Some(lua) = ({ cell.lock().vms.get(index).map(|v| v.lua.clone()) }) else { return };
            let (Ok(c), Ok(full)) = (lua.create_string(cmd.as_bytes()), lua.create_string(l.as_bytes())) else {
                return;
            };
            let args = vec![Value::String(c), Value::Integer(0), Value::String(full)];
            call_in(cell, index, "command", &cmd, "__vimp_command", args);
        }
        None => {
            if cmd == "quit" {
                let env = { cell.lock().env.clone() };
                env.quit();
            }
        }
    }
}

fn result_to_lua(lua: &Lua, v: Option<Value>) -> mlua::Result<Value> {
    match v {
        Some(Value::String(s)) => Ok(Value::String(lua.create_string(&s.as_bytes())?)),
        Some(Value::Integer(i)) => Ok(Value::String(lua.create_string(i.to_string().as_bytes())?)),
        Some(Value::Number(n)) => Ok(Value::String(lua.create_string(super::state::format_lua_number(n).as_bytes())?)),
        _ => Ok(Value::String(lua.create_string(b"")?)),
    }
}

pub(crate) fn call_other(
    lua: &Lua,
    cell: &Arc<SharedCell>,
    caller: &str,
    fn_name: &str,
    target: &str,
    a: &[u8],
    payload: &[u8],
    c: &[u8],
) -> mlua::Result<Value> {
    let olua = {
        let sh = cell.lock();
        let Some(idx) = sh.find_vm(target) else {
            return Err(lua_err(format!("no such resource {}", target)));
        };
        sh.vms[idx].lua.clone()
    };
    let globals = olua.globals();
    let f: Value = globals.get(fn_name).map_err(|e| lua_err(err_text(&e)))?;
    let Value::Function(func) = f else {
        return Ok(Value::String(lua.create_string(b"")?));
    };
    let sa = olua.create_string(a).map_err(|e| lua_err(err_text(&e)))?;
    let sp = olua.create_string(payload).map_err(|e| lua_err(err_text(&e)))?;
    let sc = olua.create_string(c).map_err(|e| lua_err(err_text(&e)))?;
    let why = if c.is_empty() {
        format!("function from {}", caller)
    } else {
        format!("export [{}] from {}", String::from_utf8_lossy(a), caller)
    };
    let depth = {
        let mut sh = cell.lock();
        if sh.profiler.on() {
            Some(sh.profiler.enter(target, &why))
        } else {
            None
        }
    };
    let out = func.call::<MultiValue>(MultiValue::from_vec(vec![
        Value::String(sa),
        Value::String(sp),
        Value::String(sc),
    ]));
    {
        let mut sh = cell.lock();
        if let Some(d) = depth {
            sh.profiler.leave(d);
        }
    }
    match out {
        Ok(values) => result_to_lua(lua, values.into_iter().next().map(|v| match v {
            Value::String(_) | Value::Integer(_) | Value::Number(_) => v,
            _ => Value::String(lua.create_string(b"").unwrap()),
        })),
        Err(e) => Err(lua_err(err_text(&e))),
    }
}

fn host_fn<F>(lua: &Lua, cell: &Arc<SharedCell>, res: &str, f: F) -> mlua::Result<Value>
where
    F: Fn(&Lua, &Arc<SharedCell>, &str, &[Value]) -> mlua::Result<MultiValue> + Send + 'static,
{
    let cell = cell.clone();
    let res = res.to_string();
    Ok(Value::Function(lua.create_function(move |lua, args: MultiValue| {
        let vals: Vec<Value> = args.into_iter().collect();
        f(lua, &cell, &res, &vals)
    })?))
}

pub(crate) fn install_host(lua: &Lua, cell: &Arc<SharedCell>, res: &str) -> mlua::Result<()> {
    let host = lua.create_table()?;
    macro_rules! h {
        ($name:literal, |$lua:ident, $cell:ident, $res:ident, $args:ident| $body:expr) => {{
            let v = host_fn(lua, cell, res, move |$lua: &Lua, $cell: &Arc<SharedCell>, $res: &str, $args: &[Value]| {
                let _ = &$lua;
                let _ = &$cell;
                let _ = &$res;
                let _ = &$args;
                $body
            })?;
            host.set($name, v)?;
        }};
    }
    h!("resource_name", |lua, cell, res, args| { let _ = (cell, args); r1(lua_string(lua, res.as_bytes())?) });
    h!("is_server", |lua, cell, res, args| { let _ = (lua, cell, res, args); r1(Value::Boolean(false)) });
    h!("now", |lua, cell, res, args| { let _ = (lua, res, args); let sh = cell.lock(); r1(lua_int(sh.now().saturating_sub(sh.start_ms) as i64)) });
    h!("server_time", |lua, cell, res, args| { let _ = (lua, res, args); let env = { cell.lock().env.clone() }; r1(match env.server_time() { Some(v) => Value::Integer(v), None => Value::Nil }) });
    h!("print", |lua, cell, res, args| { let _ = lua; let msg = check_string(args, 1)?; log_line(cell, &format!("[{}] {}", res, msg)); r0() });
    h!("error", |lua, cell, res, args| { let _ = lua; let msg = check_string(args, 1)?; report_error(cell, res, &msg, "lua"); r0() });
    h!("trigger_local", |lua, cell, res, args| { let _ = lua; let n = check_string(args, 1)?; let p = check_lstring(args, 2)?; dispatch(cell, &n, &p, 0, false, Some(res)); r0() });
    h!("trigger_server", |lua, cell, res, args| { let _ = (lua, res); let n = check_string(args, 1)?; let p = check_lstring(args, 2)?; let mut body = Vec::new(); put_str(&mut body, n.as_bytes()); body.extend_from_slice(&p); let env = { cell.lock().env.clone() }; env.send_blob(KIND_EVENT, &body); r0() });
    h!("trigger_server_latent", |lua, cell, res, args| { let _ = (lua, res); let n = check_string(args, 1)?; let p = check_lstring(args, 2)?; let rate = opt_number(args, 3, 0.0)?; let mut body = Vec::new(); put_str(&mut body, n.as_bytes()); body.extend_from_slice(&p); let (latent, env) = { let sh = cell.lock(); (sh.latent, sh.env.clone()) }; if !latent { env.send_blob(KIND_EVENT, &body); } else { let rate_i = if rate > 0.0 && rate < 4e9 { rate as i64 } else { 0 }; let ok = { cell.lock().latent_out.push(Arc::new(body), rate_i) }; if !ok { env.log(&format!("latent event {} not sent: too big, or too much is waiting", n)); } } r0() });
    h!("cancel_event", |lua, cell, res, args| { let _ = (lua, res, args); cell.lock().event_canceled = true; r0() });
    h!("was_canceled", |lua, cell, res, args| { let _ = (lua, res, args); r1(Value::Boolean(cell.lock().was_event_canceled)) });
    h!("call_export", |lua, cell, res, args| { let t = check_string(args, 1)?; let n = check_string(args, 2)?; let p = check_lstring(args, 3)?; let out = call_other(lua, cell, res, "__vimp_export", &t, n.as_bytes(), &p, res.as_bytes())?; r1(out) });
    h!("call_ref", |lua, cell, res, args| { let r = check_string(args, 1)?; let p = check_lstring(args, 2)?; let Some(colon) = r.rfind(':') else { return Err(lua_err("bad function reference")); }; let out = call_other(lua, cell, res, "__vimp_callref", &r[..colon], r[colon + 1..].as_bytes(), &p, b"")?; r1(out) });
    h!("register_command", |lua, cell, res, args| { let _ = lua; let n = check_string(args, 1)?; cell.lock().commands.insert(n, res.to_string()); r0() });
    h!("execute", |lua, cell, res, args| { let _ = (lua, res); let l = check_string(args, 1)?; run_command(cell, &l); r0() });
    h!("get_convar", |lua, cell, res, args| { let _ = res; let n = check_string(args, 1)?; let env = { cell.lock().env.clone() }; if n.starts_with("vimp_client_") { let v = env.client_convar(&n); if !v.is_empty() { return r1(lua_string(lua, v.as_bytes())?); } } let v = { cell.lock().convars.get(&n).cloned() }; match v { Some(s) => r1(lua_string(lua, s.as_bytes())?), None => r1(Value::Nil) } });
    h!("set_convar", |lua, cell, res, args| { let _ = (lua, cell, res, args); r0() });
    h!("state_get", |lua, cell, res, args| { let _ = res; let bag = check_string(args, 1)?; let key = check_string(args, 2)?; let v = { cell.lock().states.get(&bag).and_then(|b| b.get(&key)).cloned() }; match v { Some(b) => r1(lua_string(lua, b)?), None => r1(Value::Nil) } });
    h!("state_set", |lua, cell, res, args| { let _ = (lua, res); let bag = check_string(args, 1)?; let key = check_string(args, 2)?; let value = check_lstring(args, 3)?; let rep = arg_truthy(args, 4); let env = { cell.lock().env.clone() }; if rep && bag == format!("player:{}", env.my_server_id()) { let mut body = Vec::new(); put_str(&mut body, bag.as_bytes()); put_str(&mut body, key.as_bytes()); body.extend_from_slice(&value); env.send_blob(KIND_STATE, &body); } set_state(cell, &bag, &key, &value, rep); r0() });
    h!("players", |lua, cell, res, args| { let _ = (res, args); let env = { cell.lock().env.clone() }; let t = lua.create_table()?; for (i, r) in env.remotes().into_iter().enumerate() { t.raw_set(i + 1, r.id as i64)?; } r1(Value::Table(t)) });
    h!("player_name", |lua, cell, res, args| { let _ = res; let id = check_integer(args, 1)?; let env = { cell.lock().env.clone() }; if id == env.my_server_id() as i64 { return r1(lua_string(lua, env.my_name().as_bytes())?); } for r in env.remotes() { if r.id as i64 == id { return r1(lua_string(lua, r.name.as_bytes())?); } } r1(Value::Nil) });
    h!("player_ped", |lua, cell, res, args| { let _ = (lua, res); let id = check_integer(args, 1)?; let env = { cell.lock().env.clone() }; for r in env.remotes() { if r.id as i64 == id && r.ped.valid() { let h = cell.lock().handle_of(&r.ped); return r1(lua_int(h)); } } r1(Value::Nil) });
    h!("native", |lua, cell, res, args| gamefns::h_native(lua, cell, res, args));
    h!("net_of", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_net_of(cell, args) });
    h!("net_entity", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_net_entity(cell, args) });
    h!("net_owner", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_net_owner(cell, args) });
    h!("net_ask", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_net_ask(cell, args) });
    h!("entity_pool", |lua, cell, res, args| { let _ = res; gamefns::h_entity_pool(lua, cell, args) });
    h!("load_file", |lua, cell, res, args| { let _ = res; let r = check_string(args, 1)?; let p = check_string(args, 2)?; let v = { cell.lock().files.get(&r).and_then(|f| f.get(&p)).cloned() }; match v { Some(b) => r1(lua_string(lua, b)?), None => r1(Value::Nil) } });
    h!("resource_state", |lua, cell, res, args| { let _ = res; let n = check_string(args, 1)?; let sh = cell.lock(); let s = if sh.find_vm(&n).is_some() { "started" } else if sh.files.contains_key(&n) { "stopped" } else { "missing" }; r1(lua_string(lua, s.as_bytes())?) });
    h!("resource_path", |lua, cell, res, args| { let _ = (cell, res, args); r1(lua_string(lua, b"")?) });
    h!("resources", |lua, cell, res, args| { let _ = (res, args); let t = lua.create_table()?; let names: Vec<String> = { cell.lock().vms.iter().map(|v| v.name.clone()).collect() }; for (i, n) in names.iter().enumerate() { t.raw_set(i + 1, lua.create_string(n.as_bytes())?)?; } r1(Value::Table(t)) });
    h!("joaat", |lua, cell, res, args| { let _ = (lua, cell, res); let s = check_string(args, 1)?; r1(lua_int(crate::natives::joaat_str(&s) as i32 as i64)) });
    h!("my_server_id", |lua, cell, res, args| { let _ = (lua, res, args); let env = { cell.lock().env.clone() }; r1(lua_int(env.my_server_id() as i64)) });
    h!("discord_presence", |lua, cell, res, args| { let _ = lua; gamefns::h_discord_presence(cell, res, args) });
    h!("server_endpoint", |lua, cell, res, args| { let _ = (res, args); let env = { cell.lock().env.clone() }; let s = env.server_endpoint(); if s.is_empty() { r1(Value::Nil) } else { r1(lua_string(lua, s.as_bytes())?) } });
    h!("game_build", |lua, cell, res, args| { let _ = (lua, res, args); let env = { cell.lock().env.clone() }; r1(lua_int(env.game_build() as i64)) });
    h!("voice", |lua, cell, res, args| { let _ = lua; gamefns::h_voice(cell, res, args) });
    h!("voice_ptt", |lua, cell, res, args| { let _ = (lua, res, args); let mut sh = cell.lock(); let now = sh.now(); sh.scripted.ptt_until = now + 150; r0() });
    h!("voice_talking", |lua, cell, res, args| { let _ = (lua, res); let id = check_integer(args, 1)? as i32; let env = { cell.lock().env.clone() }; r1(Value::Boolean(env.voice_talking(id))) });
    h!("voice_state", |lua, cell, res, args| { let _ = (res, args); gamefns::h_voice_state(lua, cell) });
    h!("key_mapping", |lua, cell, res, args| { let _ = lua; gamefns::h_key_mapping(cell, res, args) });
    h!("raw_keymap", |lua, cell, res, args| { let _ = lua; gamefns::h_raw_keymap(cell, res, args) });
    h!("block_keys", |lua, cell, res, args| { let _ = lua; let on = arg_truthy(args, 1); let mut sh = cell.lock(); if let Some(i) = sh.find_vm(res) { sh.vms[i].block_keys = on; } r0() });
    h!("pad_buttons", |lua, cell, res, args| { let _ = (lua, res, args); let env = { cell.lock().env.clone() }; let front = if env.nui_ingame() { env.game_focused() } else { env.game_focused() || (env.nui_focused() && env.nui_helper_focused()) }; match if front { env.pad_buttons() } else { None } { Some(b) => r1(lua_int(b as i64)), None => r1(Value::Nil) } });
    h!("movement_input", |lua, cell, res, args| { let _ = lua; let vk = check_integer(args, 1)? as i32; let sample = { cell.lock().keys.iter().find(|k| k.raw && k.vk == vk && k.res == res).map(|k| k.movement).unwrap_or_default() }; rets(vec![Value::Boolean(sample.held), Value::Integer(sample.tap_ms as i64)]) });
    h!("launcher_language", |lua, cell, res, args| { let _ = (res, args); let env = { cell.lock().env.clone() }; let Some(code) = env.env_var("VIMP_LAUNCHER_LANGUAGE") else { return r0(); }; let bytes = code.as_bytes(); if bytes.is_empty() || bytes.len() >= 32 { return r0(); } for (i, &c) in bytes.iter().enumerate() { let ok = c.is_ascii_alphabetic() || (i > 0 && (c.is_ascii_digit() || (c == b'-' && i + 1 < bytes.len() && bytes[i - 1] != b'-'))); if !ok { return r0(); } } r1(lua_string(lua, bytes)?) });
    h!("block_mouse", |lua, cell, res, args| { let _ = lua; let on = arg_truthy(args, 1); let mut sh = cell.lock(); if let Some(i) = sh.find_vm(res) { sh.vms[i].block_mouse = on; } r0() });
    h!("kvp_get", |lua, cell, res, args| gamefns::h_kvp_get(lua, cell, res, args));
    h!("kvp_set", |lua, cell, res, args| { let _ = lua; gamefns::h_kvp_set(cell, res, args) });
    h!("loadscreen_message", |lua, cell, res, args| { let _ = (lua, res); let json = check_string(args, 1)?; let (up, r, env) = { let sh = cell.lock(); (sh.loadscreen.up, sh.loadscreen.res.clone(), sh.env.clone()) }; if up { env.nui_message(&r, &json); } r0() });
    h!("loadscreen_close", |lua, cell, res, args| { let _ = (lua, res, args); super::loadscreen_close(cell, "its script closed it"); r0() });
    h!("loadscreen_up", |lua, cell, res, args| { let _ = (lua, res, args); r1(Value::Boolean(cell.lock().loadscreen.up)) });
    h!("nui_message", |lua, cell, res, args| { let _ = lua; let s = check_string(args, 1)?; let env = { cell.lock().env.clone() }; env.nui_message(res, &s); r0() });
    h!("nui_focus", |lua, cell, res, args| { let _ = lua; let env = { cell.lock().env.clone() }; env.nui_focus(res, arg_truthy(args, 1), arg_truthy(args, 2)); r0() });
    h!("nui_keep_input", |lua, cell, res, args| { let _ = lua; let env = { cell.lock().env.clone() }; env.nui_keep_input(res, arg_truthy(args, 1)); r0() });
    h!("nui_is_focused", |lua, cell, res, args| { let _ = (lua, res, args); let env = { cell.lock().env.clone() }; r1(Value::Boolean(env.nui_focused())) });
    h!("nui_is_keeping_input", |lua, cell, res, args| { let _ = (lua, res, args); let env = { cell.lock().env.clone() }; r1(Value::Boolean(env.nui_keeping_input())) });
    h!("nui_cursor_pos", |lua, cell, res, args| { let _ = (lua, res, args); let env = { cell.lock().env.clone() }; let (x, y) = env.nui_cursor_pos(); rets(vec![Value::Integer(x as i64), Value::Integer(y as i64)]) });
    h!("nui_set_cursor", |lua, cell, res, args| { let _ = (lua, res); let x = check_number(args, 1)? as f32; let y = check_number(args, 2)? as f32; let env = { cell.lock().env.clone() }; r1(Value::Boolean(env.nui_set_cursor(x, y))) });
    h!("nui_reply", |lua, cell, res, args| { let _ = (lua, res); let id = check_integer(args, 1)? as u32; let text = check_lstring(args, 2)?; let env = { cell.lock().env.clone() }; env.nui_reply(id, &String::from_utf8_lossy(&text)); r0() });
    h!("nui_has_page", |lua, cell, res, args| { let _ = (lua, args); let env = { cell.lock().env.clone() }; r1(Value::Boolean(env.nui_has_page(res))) });
    h!("screenshot", |lua, cell, res, args| { let _ = lua; gamefns::h_screenshot(cell, res, args) });
    h!("set_outfit_piece", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_set_outfit_piece(lua, cell, args) });
    h!("rebuild_outfit", |lua, cell, res, args| { let _ = (lua, res, args); gamefns::h_rebuild_outfit(lua, cell) });
    h!("replace_outfit_item", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_replace_outfit_item(lua, cell, args) });
    h!("get_player_outfit_refs", |lua, cell, res, args| { let _ = (res, args); gamefns::h_get_player_outfit_refs(lua, cell) });
    h!("set_player_outfit_refs", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_set_player_outfit_refs(lua, cell, args) });
    h!("player_outfit_refs_state", |lua, cell, res, args| { let _ = (lua, res, args); let env = { cell.lock().env.clone() }; r1(lua_int(env.outfit_refs_state() as i64)) });
    h!("scan_player_bones", |lua, cell, res, args| gamefns::h_scan_bones(lua, cell, res, args));
    h!("preview_player_bones", |lua, cell, res, args| { let _ = lua; gamefns::h_preview_bones(cell, res, args) });
    h!("clear_player_bones", |lua, cell, res, args| { let _ = (lua, res, args); let env = { cell.lock().env.clone() }; env.clear_bones(res); r0() });
    h!("set_ped_body_shape", |lua, cell, res, args| { let _ = lua; gamefns::h_set_ped_body_shape(lua, cell, res, args) });
    h!("get_ped_body_shape", |lua, cell, res, args| { let _ = res; gamefns::h_get_ped_body_shape(lua, cell, args) });
    h!("get_ped_body_controls", |lua, cell, res, args| { let _ = res; gamefns::h_get_ped_body_controls(lua, cell, args) });
    h!("set_ped_body_scale", |lua, cell, res, args| { let _ = lua; gamefns::h_set_ped_body_scale(lua, cell, res, args) });
    h!("reset_ped_body", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_reset_ped_body(lua, cell, args) });
    h!("vehicle_plate", |lua, cell, res, args| { let _ = res; gamefns::h_vehicle_plate(lua, cell, args) });
    h!("set_vehicle_plate", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_set_vehicle_plate(cell, args) });
    h!("vehicle_sign", |lua, cell, res, args| { let _ = res; gamefns::h_vehicle_sign(lua, cell, args) });
    h!("spawn_ped", |lua, cell, res, args| { let _ = lua; gamefns::h_spawn_ped(cell, res, args) });
    h!("play_ped_anim", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_play_ped_anim(lua, cell, args) });
    h!("spawn_vehicle", |lua, cell, res, args| { let _ = lua; gamefns::h_spawn_vehicle(cell, res, args) });
    h!("give_weapon", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_give_weapon(lua, cell, args) });
    h!("remove_weapon", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_remove_weapon(lua, cell, args) });
    h!("remove_all_weapons", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_remove_all_weapons(lua, cell, args) });
    h!("create_world_marker", |lua, cell, res, args| { let _ = lua; gamefns::h_create_world_marker(lua, cell, res, args) });
    h!("delete_world_marker", |lua, cell, res, args| { let _ = lua; gamefns::h_delete_world_marker(cell, res, args) });
    h!("set_player_outfit", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_set_player_outfit(lua, cell, args) });
    h!("get_player_outfit", |lua, cell, res, args| { let _ = (res, args); gamefns::h_get_player_outfit(lua, cell) });
    h!("get_player_outfit_now", |lua, cell, res, args| { let _ = (res, args); gamefns::read_outfit(lua, cell, false) });
    h!("get_player_outfit_components", |lua, cell, res, args| { let _ = (res, args); gamefns::read_outfit(lua, cell, true) });
    h!("spawn_result", |lua, cell, res, args| { let _ = lua; gamefns::h_spawn_result(cell, res, args) });
    h!("spawn_object", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_spawn_object(cell, args) });
    h!("object_result", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_object_result(cell, args) });
    h!("model_key", |lua, cell, res, args| { let _ = (cell, res); let s = check_string(args, 1)?; r1(lua_int(crate::natives::name64(&s) as i64)) });
    h!("delete_entity", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_delete_entity(cell, args) });
    h!("entity_screen", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_entity_screen(cell, args) });
    h!("pause_menu", |lua, cell, res, args| { let _ = (lua, res, args); let env = { cell.lock().env.clone() }; r1(Value::Boolean(env.pause_menu())) });
    h!("press_phone", |lua, cell, res, args| { let _ = (lua, res, args); let env = { cell.lock().env.clone() }; r1(Value::Boolean(env.press_phone())) });
    h!("phone_pose", |lua, cell, res, args| { let _ = res; let st = check_integer(args, 1)? as i32; let env = { cell.lock().env.clone() }; match env.phone_pose(st) { None => r1(Value::Boolean(true)), Some(w) => rets(vec![Value::Boolean(false), lua_string(lua, w.as_bytes())?]) } });
    h!("press_game_key", |lua, cell, res, args| { let _ = (lua, res); let vk = check_integer(args, 1)? as i32; let allowed = (vk >= b'A' as i32 && vk <= b'Z' as i32) || (vk >= b'0' as i32 && vk <= b'9' as i32) || (0x25..=0x28).contains(&vk) || vk == 0x0D; let env = { cell.lock().env.clone() }; r1(Value::Boolean(allowed && env.press_key(vk))) });
    h!("page_texture", |lua, cell, res, args| gamefns::h_page_texture(lua, cell, res, args));
    h!("page_texture_copies", |lua, cell, res, args| { let _ = (lua, res); let slot = gamefns::page_slot(args, 1)?; let copies = match slot { None => cell.lock().page_texture.copies[0], Some(s) if s >= 0 => cell.lock().page_texture.copies[s as usize], _ => 0 }; r1(lua_int(copies as i64)) });
    h!("page_texture_info", |lua, cell, res, args| { let _ = (res, args); let s = gamefns::page_texture_info(&cell.lock().page_texture); r1(lua_string(lua, s.as_bytes())?) });
    h!("page_texture_pause", |lua, cell, res, args| { let _ = lua; let paused = arg_truthy(args, 1); let slot = gamefns::page_slot(args, 2)?; let mut sh = cell.lock(); if sh.page_texture.owner == res { match slot { None => { for p in &mut sh.page_texture.paused { *p = paused; } } Some(s) if s >= 0 => sh.page_texture.paused[s as usize] = paused, _ => {} } } r0() });
    h!("page_texture_clear", |lua, cell, res, args| { let _ = lua; gamefns::h_page_texture_clear(cell, res, args) });
    h!("block_pause", |lua, cell, res, args| { let _ = (lua, res, args); let env = { cell.lock().env.clone() }; env.block_pause(); r0() });
    h!("open_frontend", |lua, cell, res, args| { let _ = (lua, res); let env = { cell.lock().env.clone() }; env.open_frontend(arg_truthy(args, 1)); r0() });
    h!("ground_z", |lua, cell, res, args| { let _ = res; gamefns::h_ground_z(lua, cell, args) });
    h!("entity_model", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_entity_model(cell, args) });
    h!("entity_model_name_hash", |lua, cell, res, args| { let _ = (lua, res); gamefns::h_entity_model_name_hash(cell, args) });
    h!("loaded_vehicle_models", |lua, cell, res, args| { let _ = (res, args); gamefns::h_loaded_vehicle_models(lua, cell) });
    h!("colshape_create", |lua, cell, res, args| { let _ = lua; gamefns::h_colshape_create(cell, res, args) });
    h!("colshape_delete", |lua, cell, res, args| { let _ = (lua, res); let id = check_integer(args, 1)? as i32; cell.lock().colshapes.erase(id); r0() });
    h!("colshape_kind", |lua, cell, res, args| { let _ = (lua, res); let id = check_integer(args, 1)? as i32; let k = cell.lock().colshapes.find(id).map(|s| s.kind as i64).unwrap_or(0); r1(lua_int(k)) });
    h!("colshape_data", |lua, cell, res, args| { let _ = res; let id = check_integer(args, 1)? as i32; let kind = check_integer(args, 2)? as i32; let data = { cell.lock().colshapes.find(id).filter(|s| s.kind as i32 == kind).map(|s| s.data.clone()) }; match data { None => r1(Value::Nil), Some(d) => { let t = lua.create_table()?; for (i, v) in d.iter().enumerate() { t.raw_set(i + 1, *v)?; } r1(Value::Table(t)) } } });
    h!("colshape_contains", |lua, cell, res, args| { let _ = (lua, res); let id = check_integer(args, 1)? as i32; let at = [check_number(args, 2)?, check_number(args, 3)?, check_number(args, 4)?]; let inside = cell.lock().colshapes.find(id).is_some_and(|s| s.contains(&at)); r1(Value::Boolean(inside)) });
    h!("colshape_detect", |lua, cell, res, args| { let _ = (lua, res); let id = check_integer(args, 1)? as i32; let kind = check_integer(args, 2)? as i32; let on = arg_truthy(args, 3); cell.lock().colshapes.detect(id, kind, on); r0() });
    h!("colshape_detects", |lua, cell, res, args| { let _ = (lua, res); let id = check_integer(args, 1)? as i32; let kind = check_integer(args, 2)? as i32; r1(Value::Boolean(cell.lock().colshapes.detects(id, kind))) });
    h!("entities_near", |lua, cell, res, args| { let _ = res; gamefns::h_entities_near(lua, cell, args) });
    h!("set_player_model", |lua, cell, res, args| { let _ = (lua, res); let model = crate::natives::arg_hash(&arg(args, 1)); let env = { cell.lock().env.clone() }; r1(Value::Boolean(model != 0 && env.ask_player_model(model) == 1)) });
    h!("player_model_state", |lua, cell, res, args| { let _ = (lua, res, args); let env = { cell.lock().env.clone() }; r1(lua_int(env.player_model_state() as i64)) });
    h!("rt_ref", |lua, cell, res, args| { let _ = res; gamefns::h_rt_ref(lua, cell, args) });
    h!("prof_on", |lua, cell, res, args| { let _ = (lua, res, args); r1(Value::Boolean(cell.lock().profiler.on())) });
    h!("prof_enter", |lua, cell, res, args| { let _ = lua; let name = check_string(args, 1)?; let own = arg_truthy(args, 2); let depth = cell.lock().profiler.scope(res, &name, own); if depth == crate::profiler::OFF { r1(Value::Nil) } else { r1(lua_int(depth as i64)) } });
    h!("prof_leave", |lua, cell, res, args| { let _ = (lua, res); let d = check_integer(args, 1)?; if d >= 0 { cell.lock().profiler.leave(d as usize); } r0() });
    h!("prof_exit", |lua, cell, res, args| { let _ = (lua, res, args); cell.lock().profiler.exit_scope(); r0() });
    h!("fn_where", |lua, cell, res, args| { let _ = (cell, res); gamefns::h_fn_where(lua, args) });
    h!("voice_active", |lua, cell, res, args| { let _ = (lua, res, args); r1(Value::Boolean(!cell.lock().scripted.muted)) });
    lua.globals().set("__host", host)?;
    Ok(())
}

pub(crate) const PRELUDE: &str = include_str!("../../../server/src/prelude.lua");
pub(crate) const PRELUDE_COMPAT: &str = include_str!("../../../server/src/prelude_compat.lua");
pub(crate) const PRELUDE_RUNTIMES: &str = include_str!("../../../server/src/prelude_runtimes.lua");

pub(crate) fn load_chunk(lua: &Lua, cell: &Arc<SharedCell>, res: &str, source: &str, name: &str, stage: &str) -> bool {
    match lua.load(source).set_name(name).exec() {
        Ok(()) => true,
        Err(e) => {
            report_error(cell, res, &format!("{}: {}", stage, err_text(&e)), "lua");
            false
        }
    }
}
