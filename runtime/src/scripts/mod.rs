use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use mlua::{Lua, LuaOptions, MultiValue, Value};

use vimp_proto::latent;

use crate::filecache;
use crate::keyheld::{self, Motion, MOVEMENT_COUNT, MOVEMENT_KEYS};
use crate::natives;
use crate::resources::{FileBudget, MAX_FILES_BYTES, MAX_RESOURCE_FILES, MAX_RESOURCES};
use crate::runtime::JoinProgress;
use crate::script_guard;
use crate::sessionseal;

pub mod env;
mod gamefns;
mod hostfns;
pub mod loadscreen;
mod native_call;
pub mod runtimes;
mod sandbox;
mod state;

pub use state::{ScenarioAsk, ScriptHost, UsageRow as Usage};

use env::ScriptEnv;
use state::{
    pack_one_string, put_str, take_str_slice, Shared, SharedCell,
    COL_SHAPE_EVERY_MS, FILE_QUIET_MS, FROM_SERVER, KIND_CONVAR, KIND_EVENT, KIND_FILE,
    KIND_FILE_KEY, KIND_FILE_KEY_SEALED, KIND_FILE_REF, KIND_FILE_SEALED, KIND_FILE_WANT, KIND_HELLO_LATENT,
    KIND_HELLO_SEAL, KIND_LATENT, KIND_START, KIND_STATE, KIND_STOP, LOADSCREEN_FILE, MAPS_FILE,
    SCRIPTS_HELLO_WINDOW_MS, UI_PAGE_FILE, Vm,
};

const VH_BLOCK_KEYBOARD: u32 = 1;
const VH_BLOCK_PAD_NAV: u32 = 2;

#[cfg(windows)]
#[link(name = "advapi32")]
extern "system" {
    fn SystemFunction036(buf: *mut u8, len: u32) -> u8;
}

fn open_loadscreen(
    sh: &mut Shared,
    res: &str,
    page: &str,
    files: &BTreeMap<String, Vec<u8>>,
    manual: bool,
    message: &str,
    how: &str,
) {
    let env = sh.env.clone();
    env.nui_page(res, page, files);
    if !message.is_empty() {
        env.nui_message(res, message);
    }
    let opened = env.now_ms();
    sh.loadscreen.res = res.to_string();
    sh.loadscreen.manual = manual;
    sh.loadscreen.up = true;
    sh.loadscreen.opened_at = opened;
    let tail = if manual {
        "; its script closes it"
    } else {
        "; it closes once the player is in"
    };
    let line = format!(
        "loadscreen: {} ({}, {} files) shows, {}{}",
        res,
        page,
        files.len(),
        how,
        tail
    );
    env.log(&line);
}

fn loadscreen_close(cell: &Arc<SharedCell>, why: &str) {
    let sh = cell.lock();
    if !sh.loadscreen.up {
        return;
    }
    let env = sh.env.clone();
    let res = sh.loadscreen.res.clone();
    env.nui_drop(&res);
    let mut sh = sh;
    sh.loadscreen.up = false;
    sh.loadscreen.done = true;
    let elapsed = env.now_ms().saturating_sub(sh.loadscreen.opened_at) as f64 / 1000.0;
    let line = format!("loadscreen: closed ({}) after {:.1} s", why, elapsed);
    env.log(&line);
}

fn loadscreen_message(cell: &Arc<SharedCell>, json: &str) {
    let sh = cell.lock();
    if !sh.loadscreen.up {
        return;
    }
    let env = sh.env.clone();
    let res = sh.loadscreen.res.clone();
    env.nui_message(&res, json);
}

fn refused_name(sh: &mut Shared, res: &str) {
    if sh.refused_name_said {
        return;
    }
    sh.refused_name_said = true;
    let mut shown = String::new();
    for &b in res.as_bytes().iter().take(64) {
        shown.push(if (0x20..0x7f).contains(&b) { b as char } else { '?' });
    }
    let line = format!(
        "scripts: refused a resource with a name that is not allowed (\"{}\"); only A-Z a-z 0-9 _ - are",
        shown
    );
    sh.log_line(&line);
}

fn file_allowed(sh: &mut Shared, res: &str, path: &str) -> bool {
    if !script_guard::valid_resource_name(res) {
        refused_name(sh, res);
        return false;
    }
    if path != UI_PAGE_FILE && path != MAPS_FILE && !script_guard::valid_resource_file(path) {
        let line = format!("scripts: {}: a file with a path that is not allowed was left out", res);
        sh.log_line(&line);
        return false;
    }
    true
}

fn keep_file(sh: &mut Shared, res: &str, path: &str, bytes: Vec<u8>, how: &str) -> bool {
    let n = bytes.len();
    let (have, old, new_file, new_resource, resources) = match sh.files.get(res) {
        Some(rf) => {
            let old = rf.get(path).map_or(0, Vec::len);
            (rf.len(), old, !rf.contains_key(path), false, sh.files.len())
        }
        None => (0, 0, true, true, sh.files.len()),
    };
    if !sh
        .file_budget
        .fits(n, old, new_file, have, new_resource, resources)
    {
        if sh.file_limit_said < 4 {
            sh.file_limit_said += 1;
            let line = format!(
                "scripts: {}: a file was left out: the server's files are over the limit ({} MB, {} files a resource, {} resources)",
                res,
                MAX_FILES_BYTES >> 20,
                MAX_RESOURCE_FILES,
                MAX_RESOURCES
            );
            sh.log_line(&line);
        }
        return false;
    }
    sh.file_budget.kept(n, old);
    sh.files
        .entry(res.to_string())
        .or_default()
        .insert(path.to_string(), bytes);
    let now = sh.env.now_ms();
    sh.current_file = format!("{}/{}", res, path);
    sh.last_file_at = now;
    let line = format!("{}{}/{}", how, res, path);
    sh.join_log(&line);
    true
}

fn wanted(sh: &Shared, res: &str, path: &str) -> bool {
    sh.waiting
        .get(res)
        .is_some_and(|w| w.paths.contains(path))
}

fn arrived(cell: &Arc<SharedCell>, res: &str, path: &str) {
    let follow = {
        let mut sh = cell.lock();
        let Some(w) = sh.waiting.get_mut(res) else {
            return;
        };
        w.paths.remove(path);
        if !w.paths.is_empty() {
            return;
        }
        let done = sh.waiting.remove(res).unwrap_or_default();
        if done.start {
            Some(done.scripts)
        } else {
            None
        }
    };
    if let Some(list) = follow {
        run_start(cell, res, &list);
    }
}

fn run_start(cell: &Arc<SharedCell>, res: &str, list: &[String]) {
    {
        let mut sh = cell.lock();
        let now = sh.env.now_ms();
        let line = format!("Starting {}", res);
        sh.join_log(&line);
        sh.resources_started += 1;
        sh.current_file = res.to_string();
        sh.last_file_at = now;
    }
    if !start_resource(cell, res, list) {
        let sh = cell.lock();
        let line = format!("scripts: could not start {}", res);
        sh.log_line(&line);
    }
}

fn note_scripts_hello(cell: &Arc<SharedCell>) {
    let mut sh = cell.lock();
    if sh.scripts_hello_at == 0 {
        sh.scripts_hello_at = sh.env.now_ms();
    }
}

fn report_cache_write(cell: &Arc<SharedCell>, dir: &Path) {
    let mut sh = cell.lock();
    if sh.cache_write_said < 2 {
        sh.cache_write_said += 1;
        let line = format!(
            "scripts: cannot write the resource cache ({})",
            dir.to_string_lossy()
        );
        sh.log_line(&line);
    }
}

pub(crate) fn seal_hello(cell: &Arc<SharedCell>) -> Vec<u8> {
    let mut sh = cell.lock();
    sh.seal_asked = false;
    sh.has_session = false;
    let mut secret = [0u8; 32];
    #[cfg(windows)]
    let ok = unsafe { SystemFunction036(secret.as_mut_ptr(), secret.len() as u32) } != 0;
    #[cfg(not(windows))]
    let ok = {
        let _ = &mut secret;
        false
    };
    if !ok {
        return Vec::new();
    }
    sh.seal_secret = secret;
    sh.seal_pub = sessionseal::public_key(&secret);
    sh.seal_asked = true;
    sh.seal_pub.to_vec()
}

pub(crate) fn on_blob(cell: &Arc<SharedCell>, kind: u8, body: &[u8]) {
    let enabled = { cell.lock().enabled };
    if !script_guard::accept_blob(kind, enabled) {
        return;
    }
    gamefns::forget_lists(cell);
    match kind {
        KIND_FILE => {
            note_scripts_hello(cell);
            let mut pos = 0usize;
            let Some(res_b) = take_str_slice(body, &mut pos) else {
                return;
            };
            let Some(path_b) = take_str_slice(body, &mut pos) else {
                return;
            };
            let res = String::from_utf8_lossy(res_b).into_owned();
            let path = String::from_utf8_lossy(path_b).into_owned();
            let bytes = body[pos..].to_vec();
            let (asked, job) = {
                let mut sh = cell.lock();
                if !file_allowed(&mut sh, &res, &path) {
                    return;
                }
                let asked = wanted(&sh, &res, &path);
                let kept = keep_file(&mut sh, &res, &path, bytes, "Downloading ");
                let mut job = None;
                if kept && asked {
                    if let Some(dir) = sh.cache_dir.clone() {
                        let data = sh
                            .files
                            .get(&res)
                            .and_then(|m| m.get(&path))
                            .map(Vec::as_slice)
                            .unwrap_or(&[]);
                        let writing = if sh.has_file_key {
                            let key = sh.file_key;
                            filecache::seal_file(&key, data)
                        } else {
                            data.to_vec()
                        };
                        job = Some((dir, writing));
                    }
                }
                (asked, job)
            };
            if let Some((dir, data)) = job {
                if !filecache::write(&dir, &data) {
                    report_cache_write(cell, &dir);
                }
            }
            if asked {
                arrived(cell, &res, &path);
            }
        }
        KIND_HELLO_SEAL => {
            if body.len() != 32 {
                return;
            }
            let mut sh = cell.lock();
            if !sh.seal_asked || sh.has_session {
                return;
            }
            let mut server_pub = [0u8; 32];
            server_pub.copy_from_slice(body);
            let secret = sh.seal_secret;
            let pubkey = sh.seal_pub;
            let agreed = sessionseal::agree(&secret, &server_pub, &pubkey, &server_pub);
            sh.seal_secret = [0u8; 32];
            match agreed {
                Some(key) => {
                    sh.session_key = key;
                    sh.has_session = true;
                }
                None => {
                    sh.has_session = false;
                    sh.log_line("scripts: the server's session key is not good; its files will not open");
                }
            }
        }
        KIND_FILE_KEY_SEALED => {
            let mut sh = cell.lock();
            let key = if sh.has_session {
                sessionseal::unwrap_key(&sh.session_key, body)
            } else {
                None
            };
            match key {
                Some(key) => {
                    sh.file_key = key;
                    sh.has_file_key = true;
                }
                None => {
                    sh.log_line("scripts: the server's file key did not open under this session's key");
                }
            }
        }
        KIND_FILE_SEALED => {
            note_scripts_hello(cell);
            let mut pos = 0usize;
            let Some(res_b) = take_str_slice(body, &mut pos) else {
                return;
            };
            let Some(path_b) = take_str_slice(body, &mut pos) else {
                return;
            };
            let res = String::from_utf8_lossy(res_b).into_owned();
            let path = String::from_utf8_lossy(path_b).into_owned();
            let sealed = &body[pos..];
            let (asked, job) = {
                let mut sh = cell.lock();
                if !file_allowed(&mut sh, &res, &path) {
                    return;
                }
                let asked = wanted(&sh, &res, &path);
                let mut job = None;
                if asked && sh.has_file_key {
                    let key = sh.file_key;
                    if let Some(plain) = filecache::open_file(&key, sealed) {
                        if keep_file(&mut sh, &res, &path, plain, "Downloading ") {
                            if let Some(dir) = sh.cache_dir.clone() {
                                job = Some((dir, sealed.to_vec()));
                            }
                        }
                    }
                }
                (asked, job)
            };
            if let Some((dir, data)) = job {
                if !filecache::write(&dir, &data) {
                    report_cache_write(cell, &dir);
                }
            }
            if asked {
                arrived(cell, &res, &path);
            }
        }
        KIND_FILE_KEY => {
            if body.len() == 32 {
                let mut sh = cell.lock();
                sh.file_key.copy_from_slice(body);
                sh.has_file_key = true;
            }
        }
        KIND_FILE_REF => {
            note_scripts_hello(cell);
            let mut pos = 0usize;
            let Some(res_b) = take_str_slice(body, &mut pos) else {
                return;
            };
            let Some(path_b) = take_str_slice(body, &mut pos) else {
                return;
            };
            if body.len() - pos < 36 {
                return;
            }
            let res = String::from_utf8_lossy(res_b).into_owned();
            let path = String::from_utf8_lossy(path_b).into_owned();
            let mut h = [0u8; 32];
            h.copy_from_slice(&body[pos..pos + 32]);
            let size = u32::from_le_bytes([
                body[pos + 32],
                body[pos + 33],
                body[pos + 34],
                body[pos + 35],
            ]);
            let want = {
                let mut sh = cell.lock();
                if !file_allowed(&mut sh, &res, &path) {
                    return;
                }
                let dir = sh.cache_dir.clone().unwrap_or_default();
                let mut bytes = Vec::new();
                let mut resolved = false;
                if (size as usize) <= MAX_FILES_BYTES && filecache::read(&dir, &h, size as usize, &mut bytes) {
                    let plain = if sh.has_file_key {
                        match filecache::open_file(&sh.file_key, &bytes) {
                            Some(p) => Some(p),
                            None => None,
                        }
                    } else {
                        Some(bytes.clone())
                    };
                    if let Some(plain) = plain {
                        let _ = keep_file(&mut sh, &res, &path, plain, "Cached ");
                        resolved = true;
                    }
                }
                if resolved {
                    None
                } else {
                    let mut want = Vec::new();
                    put_str(&mut want, res.as_bytes());
                    put_str(&mut want, path.as_bytes());
                    want.extend_from_slice(&h);
                    sh.waiting
                        .entry(res.clone())
                        .or_default()
                        .paths
                        .insert(path.clone());
                    let now = sh.env.now_ms();
                    sh.current_file = format!("{}/{}", res, path);
                    sh.last_file_at = now;
                    Some(want)
                }
            };
            if let Some(want) = want {
                let env = { cell.lock().env.clone() };
                env.send_blob(KIND_FILE_WANT, &want);
            }
        }
        KIND_START => {
            note_scripts_hello(cell);
            let mut pos = 0usize;
            let Some(res_b) = take_str_slice(body, &mut pos) else {
                return;
            };
            let res = String::from_utf8_lossy(res_b).into_owned();
            let mut list = Vec::new();
            while pos < body.len() {
                let Some(s) = take_str_slice(body, &mut pos) else {
                    break;
                };
                list.push(String::from_utf8_lossy(s).into_owned());
            }
            let delayed = {
                let mut sh = cell.lock();
                if !script_guard::valid_resource_name(&res) {
                    refused_name(&mut sh, &res);
                    return;
                }
                let mut delayed = false;
                if let Some(w) = sh.waiting.get_mut(&res) {
                    if !w.paths.is_empty() {
                        w.start = true;
                        w.scripts = list.clone();
                        delayed = true;
                    }
                }
                delayed
            };
            if !delayed {
                run_start(cell, &res, &list);
            }
        }
        KIND_STOP => {
            let res = String::from_utf8_lossy(body).into_owned();
            if !script_guard::valid_resource_name(&res) {
                return;
            }
            stop_resource(cell, &res);
            let mut sh = cell.lock();
            sh.waiting.remove(&res);
            if let Some(rf) = sh.files.remove(&res) {
                for bytes in rf.values() {
                    sh.file_budget.dropped(bytes.len());
                }
            }
        }
        KIND_EVENT => {
            let mut pos = 0usize;
            let Some(name_b) = take_str_slice(body, &mut pos) else {
                return;
            };
            let name = String::from_utf8_lossy(name_b).into_owned();
            hostfns::dispatch(cell, &name, &body[pos..], FROM_SERVER, true, None);
        }
        KIND_HELLO_LATENT => {
            let mut sh = cell.lock();
            sh.latent = true;
            sh.scripts_hello_at = sh.env.now_ms();
            sh.join_log("Requesting resources...");
        }
        KIND_LATENT => {
            let event = {
                let mut sh = cell.lock();
                sh.latent_in.push(body)
            };
            if let Some(event) = event {
                on_blob(cell, KIND_EVENT, &event);
            }
        }
        KIND_STATE => {
            let mut pos = 0usize;
            let Some(bag_b) = take_str_slice(body, &mut pos) else {
                return;
            };
            let Some(key_b) = take_str_slice(body, &mut pos) else {
                return;
            };
            let bag = String::from_utf8_lossy(bag_b).into_owned();
            let key = String::from_utf8_lossy(key_b).into_owned();
            hostfns::set_state(cell, &bag, &key, &body[pos..], true);
        }
        KIND_CONVAR => {
            let mut pos = 0usize;
            let Some(name_b) = take_str_slice(body, &mut pos) else {
                return;
            };
            let Some(value_b) = take_str_slice(body, &mut pos) else {
                return;
            };
            let name = String::from_utf8_lossy(name_b).into_owned();
            let value = String::from_utf8_lossy(value_b).into_owned();
            let mut sh = cell.lock();
            sh.convars.insert(name, value);
        }
        _ => {}
    }
}

fn log_cell(cell: &Arc<SharedCell>, line: &str) {
    let env = { cell.lock().env.clone() };
    env.log(line);
}

fn open_loadscreen_embedded(sh: &mut Shared, res: &str, page: &str, manual: bool, how: &str) {
    let env = sh.env.clone();
    let count = sh.files.get(res).map_or(0, BTreeMap::len);
    if let Some(files) = sh.files.get(res) {
        env.nui_page(res, page, files);
    }
    let opened = env.now_ms();
    sh.loadscreen.res = res.to_string();
    sh.loadscreen.manual = manual;
    sh.loadscreen.up = true;
    sh.loadscreen.opened_at = opened;
    let tail = if manual {
        "; its script closes it"
    } else {
        "; it closes once the player is in"
    };
    let line = format!(
        "loadscreen: {} ({}, {} files) shows, {}{}",
        res, page, count, how, tail
    );
    env.log(&line);
}

fn error_value_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.to_string_lossy(),
        Value::Integer(i) => i.to_string(),
        Value::Number(n) => state::format_lua_number(*n),
        _ => "?".to_string(),
    }
}

fn compile_resource_chunk(
    lua: &Lua,
    cell: &Arc<SharedCell>,
    name: &str,
    path: &str,
    source: &[u8],
) -> Option<Value> {
    let globals = lua.globals();
    let loader: Value = match globals.get("__vimp_load") {
        Ok(v) => v,
        Err(e) => {
            hostfns::report_error(cell, name, &err_text_plain(&e), "lua");
            return None;
        }
    };
    let Value::Function(func) = loader else {
        hostfns::report_error(cell, name, "?", "lua");
        return None;
    };
    let src = match lua.create_string(source) {
        Ok(s) => Value::String(s),
        Err(e) => {
            hostfns::report_error(cell, name, &err_text_plain(&e), "lua");
            return None;
        }
    };
    let chunk_name = format!("@{}/{}", name, path);
    let nm = match lua.create_string(chunk_name.as_bytes()) {
        Ok(s) => Value::String(s),
        Err(e) => {
            hostfns::report_error(cell, name, &err_text_plain(&e), "lua");
            return None;
        }
    };
    let result = func.call::<MultiValue>(MultiValue::from_vec(vec![src, nm]));
    match result {
        Ok(values) => {
            let vals: Vec<Value> = values.into_iter().collect();
            let first = vals.first().cloned().unwrap_or(Value::Nil);
            let second = vals.get(1).cloned().unwrap_or(Value::Nil);
            if first.is_nil() {
                hostfns::report_error(cell, name, &error_value_text(&second), "lua");
                None
            } else {
                Some(first)
            }
        }
        Err(e) => {
            hostfns::report_error(cell, name, &err_text_plain(&e), "lua");
            None
        }
    }
}

fn err_text_plain(e: &mlua::Error) -> String {
    ledger_error_text(e)
}

fn ledger_error_text(e: &mlua::Error) -> String {
    state::err_text(e)
}

fn charge_vm(cell: &Arc<SharedCell>, name: &str, elapsed_ns: u64) {
    let mut sh = cell.lock();
    if let Some(vm) = sh.vms.iter_mut().find(|v| v.name == name) {
        vm.busy_ns = vm.busy_ns.saturating_add(elapsed_ns);
        if elapsed_ns > vm.peak_ns {
            vm.peak_ns = elapsed_ns;
        }
    }
}

fn runtime_js_ready(cell: &Arc<SharedCell>) -> bool {
    cell.lock().runtimes.as_ref().is_some_and(|r| r.js_ready())
}

fn runtime_cs_ready(cell: &Arc<SharedCell>) -> bool {
    cell.lock().runtimes.as_ref().is_some_and(|r| r.cs_ready())
}

fn start_rt_js(cell: &Arc<SharedCell>, name: &str) -> String {
    let mut rt = { cell.lock().runtimes.take() };
    let e = match rt.as_mut() {
        Some(rt) => rt.start_js(name),
        None => crate::js::ERR_NOT_RUNNING.to_string(),
    };
    if let Some(rt) = rt {
        cell.lock().runtimes = Some(rt);
    }
    e
}

fn start_rt_cs(cell: &Arc<SharedCell>, name: &str) -> String {
    let mut rt = { cell.lock().runtimes.take() };
    let e = match rt.as_mut() {
        Some(rt) => rt.start_cs(name),
        None => crate::cs::ERR_NOT_RUNNING.to_string(),
    };
    if let Some(rt) = rt {
        cell.lock().runtimes = Some(rt);
    }
    e
}

fn run_rt_js(cell: &Arc<SharedCell>, name: &str, path: &str, src: &str) -> String {
    let mut rt = { cell.lock().runtimes.take() };
    let e = match rt.as_mut() {
        Some(rt) => rt.run_js(name, path, src),
        None => crate::js::ERR_NOT_RUNNING.to_string(),
    };
    if let Some(rt) = rt {
        cell.lock().runtimes = Some(rt);
    }
    e
}

fn load_rt_cs(cell: &Arc<SharedCell>, name: &str, path: &str, bytes: &[u8]) -> String {
    let mut rt = { cell.lock().runtimes.take() };
    let e = match rt.as_mut() {
        Some(rt) => rt.load_cs(name, path, bytes),
        None => crate::cs::ERR_NOT_RUNNING.to_string(),
    };
    if let Some(rt) = rt {
        cell.lock().runtimes = Some(rt);
    }
    e
}

fn stop_rt_js(cell: &Arc<SharedCell>, name: &str) {
    let mut rt = { cell.lock().runtimes.take() };
    if let Some(rt) = rt.as_mut() {
        rt.stop_js(name);
    }
    if let Some(rt) = rt {
        cell.lock().runtimes = Some(rt);
    }
}

fn stop_rt_cs(cell: &Arc<SharedCell>, name: &str) {
    let mut rt = { cell.lock().runtimes.take() };
    if let Some(rt) = rt.as_mut() {
        rt.stop_cs(name);
    }
    if let Some(rt) = rt {
        cell.lock().runtimes = Some(rt);
    }
}

fn tick_rt_js(cell: &Arc<SharedCell>, name: &str) {
    let mut rt = { cell.lock().runtimes.take() };
    if let Some(rt) = rt.as_mut() {
        rt.tick_js(name);
    }
    if let Some(rt) = rt {
        cell.lock().runtimes = Some(rt);
    }
}

fn tick_rt_cs(cell: &Arc<SharedCell>, name: &str) {
    let mut rt = { cell.lock().runtimes.take() };
    if let Some(rt) = rt.as_mut() {
        rt.tick_cs(name);
    }
    if let Some(rt) = rt {
        cell.lock().runtimes = Some(rt);
    }
}

fn runtime_lua_cell(
    cell: &Arc<SharedCell>,
    res: &str,
    op: &str,
    a: &str,
    b: &str,
    payload: &[u8],
    out: &mut Vec<u8>,
) -> bool {
    let found = {
        let sh = cell.lock();
        match sh.find_vm(res) {
            Some(i) if sh.vms[i].js || sh.vms[i].cs => Some(sh.vms[i].lua.clone()),
            _ => None,
        }
    };
    let Some(lua) = found else {
        *out = format!("no JavaScript or C# resource {}", res).into_bytes();
        return false;
    };
    let globals = lua.globals();
    let target: Value = match globals.get("__vimp_rt_in") {
        Ok(v) => v,
        Err(_) => Value::Nil,
    };
    let Value::Function(func) = target else {
        *out = b"?".to_vec();
        return false;
    };
    let (Ok(opv), Ok(av), Ok(bv), Ok(pv)) = (
        lua.create_string(op.as_bytes()),
        lua.create_string(a.as_bytes()),
        lua.create_string(b.as_bytes()),
        lua.create_string(payload),
    ) else {
        *out = b"?".to_vec();
        return false;
    };
    let args = MultiValue::from_vec(vec![
        Value::String(opv),
        Value::String(av),
        Value::String(bv),
        Value::String(pv),
    ]);
    match func.call::<Value>(args) {
        Ok(Value::String(s)) => {
            *out = s.as_bytes().to_vec();
            true
        }
        Ok(Value::Integer(i)) => {
            *out = i.to_string().into_bytes();
            true
        }
        Ok(Value::Number(n)) => {
            *out = state::format_lua_number(n).into_bytes();
            true
        }
        Ok(_) => {
            out.clear();
            true
        }
        Err(e) => {
            *out = err_text_plain(&e).into_bytes();
            false
        }
    }
}

fn cs_file_cell(cell: &Arc<SharedCell>, res: &str, name: &str) -> Option<Vec<u8>> {
    let sh = cell.lock();
    let files = sh.files.get(res)?;
    if let Some(bytes) = files.get(name) {
        return Some(bytes.clone());
    }
    let base = name.rsplit(|c| c == '/' || c == '\\').next().unwrap_or(name);
    for (key, bytes) in files {
        let kbase = key.rsplit(|c| c == '/' || c == '\\').next().unwrap_or(key);
        if kbase.eq_ignore_ascii_case(base) {
            return Some(bytes.clone());
        }
    }
    None
}

fn start_resource(cell: &Arc<SharedCell>, name: &str, scripts_list: &[String]) -> bool {
    if !script_guard::valid_resource_name(name) {
        return false;
    }
    let exists = { cell.lock().find_vm(name).is_some() };
    if exists {
        stop_resource(cell, name);
    }
    log_cell(cell, &format!("scripts: starting {}", name));
    {
        let mut sh = cell.lock();
        sh.files.entry(name.to_string()).or_default();
        let ls_body = sh
            .files
            .get(name)
            .and_then(|m| m.get(LOADSCREEN_FILE))
            .cloned();
        let mut ls_shown = false;
        if let Some(body) = ls_body {
            let mut page = String::new();
            let mut manual = false;
            if !loadscreen::parse_marker(&body, &mut page, &mut manual) {
                let line = format!("scripts: {}: loadscreen refused", name);
                sh.log_line(&line);
            } else if sh.loadscreen.up && sh.loadscreen.res == name {
                sh.loadscreen.manual = manual;
                ls_shown = true;
                let line = format!("loadscreen: {} started; its page stays", name);
                sh.log_line(&line);
            } else if !sh.loadscreen.up && !sh.loadscreen.done {
                open_loadscreen_embedded(
                    &mut sh,
                    name,
                    &page,
                    manual,
                    "as its resource started (no folder from the launcher)",
                );
                ls_shown = true;
            }
        }
        let page_file = sh
            .files
            .get(name)
            .and_then(|m| m.get(UI_PAGE_FILE))
            .cloned();
        if let Some(pg) = page_file {
            if !ls_shown {
                let page = script_guard::normalized_page_path(&String::from_utf8_lossy(&pg));
                if script_guard::valid_resource_file(&page) {
                    let env = sh.env.clone();
                    if let Some(files) = sh.files.get(name) {
                        env.nui_page(name, &page, files);
                    }
                } else {
                    let line = format!("scripts: {}: ui_page refused", name);
                    sh.log_line(&line);
                }
            }
        }
        let maps = sh
            .files
            .get(name)
            .and_then(|m| m.get(MAPS_FILE))
            .cloned();
        if let Some(mp) = maps {
            let env = sh.env.clone();
            let text = String::from_utf8_lossy(&mp).into_owned();
            let mut n = 0usize;
            for raw in text.split('\n') {
                if n >= 64 {
                    break;
                }
                let path = raw.trim_end_matches(|c| c == '\r' || c == ' ');
                if path.is_empty() {
                    continue;
                }
                n += 1;
                let found = sh.files.get(name).and_then(|m| m.get(path));
                match found {
                    Some(bytes) if script_guard::valid_resource_file(path) => {
                        let mut why = String::new();
                        if !env.map_load(name, path, bytes, &mut why) && !why.is_empty() {
                            let line = format!("scripts: {}: map {} left out: {}", name, path, why);
                            sh.log_line(&line);
                        }
                    }
                    _ => {
                        let line = format!("scripts: {}: map {} is not among its files", name, path);
                        sh.log_line(&line);
                    }
                }
            }
        }
    }
    let lua = unsafe { Lua::unsafe_new_with(sandbox::libs(), LuaOptions::default()) };
    if sandbox::open(&lua).is_err() {
        hostfns::report_error(cell, name, "prelude: sandbox could not open", "lua");
        return false;
    }
    if hostfns::install_host(&lua, cell, name).is_err() {
        hostfns::report_error(cell, name, "prelude: host table could not be made", "lua");
        return false;
    }
    let globals = lua.globals();
    let host_table: Value = match globals.get("__host") {
        Ok(v) => v,
        Err(_) => Value::Nil,
    };
    if !hostfns::load_chunk(
        &lua,
        cell,
        name,
        hostfns::PRELUDE,
        "@vimp/prelude.lua",
        "prelude",
    ) {
        return false;
    }
    let _ = globals.set("__host", host_table.clone());
    if !hostfns::load_chunk(
        &lua,
        cell,
        name,
        hostfns::PRELUDE_COMPAT,
        "@vimp/prelude_compat.lua",
        "prelude_compat",
    ) {
        return false;
    }
    let has_js = scripts_list.iter().any(|p| natives::is_js_file(p));
    let has_cs = scripts_list.iter().any(|p| natives::is_cs_file(p));
    let env = { cell.lock().env.clone() };
    let js_ready = runtime_js_ready(cell);
    let cs_ready = runtime_cs_ready(cell);
    let cs_here = has_cs && cs_ready && env.cs_allowed();
    if has_js && !js_ready {
        log_cell(
            cell,
            &format!(
                "scripts: {}: its JavaScript files are left out (JavaScript is off here)",
                name
            ),
        );
    }
    if has_cs && !cs_ready {
        log_cell(
            cell,
            &format!(
                "scripts: {}: its C# assemblies are left out (C# is off here)",
                name
            ),
        );
    } else if has_cs && !cs_here {
        log_cell(
            cell,
            &format!(
                "scripts: {}: its C# assemblies are left out (this server is not in cs= of vimp.ini)",
                name
            ),
        );
    }
    let mut vm_js = false;
    let mut vm_cs = false;
    if (has_js && js_ready) || cs_here {
        let _ = globals.set("__host", host_table.clone());
        if hostfns::load_chunk(
            &lua,
            cell,
            name,
            hostfns::PRELUDE_RUNTIMES,
            "@vimp/prelude_runtimes.lua",
            "prelude_runtimes",
        ) {
            vm_js = has_js && js_ready;
            vm_cs = cs_here;
        } else {
            let _ = globals.set("__host", Value::Nil);
        }
    }
    if gamefns::install_globals(&lua, cell, name).is_err() {
        hostfns::report_error(cell, name, "prelude: globals could not be installed", "lua");
        return false;
    }
    {
        let mut sh = cell.lock();
        let loaded = sh.kvp_load(name);
        if loaded.is_none() {
            let line = format!("scripts: cannot read storage for {}", name);
            sh.log_line(&line);
        }
        let mut vm = Vm::new(name.to_string(), lua.clone());
        vm.js = vm_js;
        vm.cs = vm_cs;
        if let Some(k) = loaded {
            vm.kvp = k;
        }
        sh.vms.push(vm);
    }
    let mut js_now = vm_js;
    let mut cs_now = vm_cs;
    if js_now {
        let e = start_rt_js(cell, name);
        if !e.is_empty() {
            js_now = false;
            let line = format!("its JavaScript did not start: {}", e);
            {
                let mut sh = cell.lock();
                if let Some(idx) = sh.find_vm(name) {
                    sh.vms[idx].js = false;
                }
            }
            hostfns::report_error(cell, name, &line, "js");
        }
    }
    if cs_now {
        let e = start_rt_cs(cell, name);
        if !e.is_empty() {
            cs_now = false;
            let line = format!("its C# did not start: {}", e);
            {
                let mut sh = cell.lock();
                if let Some(idx) = sh.find_vm(name) {
                    sh.vms[idx].cs = false;
                }
            }
            hostfns::report_error(cell, name, &line, "cs");
        }
    }
    for path in scripts_list {
        let bytes = {
            let sh = cell.lock();
            sh.files.get(name).and_then(|m| m.get(path)).cloned()
        };
        let Some(bytes) = bytes else {
            let runtime = if natives::is_js_file(path) {
                "js"
            } else if natives::is_cs_file(path) {
                "cs"
            } else {
                "lua"
            };
            hostfns::report_error(cell, name, &format!("{}: not received", path), runtime);
            continue;
        };
        if natives::is_js_file(path) {
            if !js_now {
                continue;
            }
            let depth = {
                let mut sh = cell.lock();
                if sh.profiler.on() {
                    Some(sh.profiler.enter(name, &format!("load [{}]", path)))
                } else {
                    None
                }
            };
            let started = Instant::now();
            let src = String::from_utf8_lossy(&bytes);
            let e = run_rt_js(cell, name, path, &src);
            let elapsed = started.elapsed().as_nanos() as u64;
            {
                let mut sh = cell.lock();
                if let Some(d) = depth {
                    sh.profiler.leave(d);
                }
            }
            charge_vm(cell, name, elapsed);
            if !e.is_empty() {
                hostfns::report_error(cell, name, &e, "js");
            }
            continue;
        }
        if natives::is_cs_file(path) {
            if !cs_now {
                continue;
            }
            let depth = {
                let mut sh = cell.lock();
                if sh.profiler.on() {
                    Some(sh.profiler.enter(name, &format!("load [{}]", path)))
                } else {
                    None
                }
            };
            let started = Instant::now();
            let e = load_rt_cs(cell, name, path, &bytes);
            let elapsed = started.elapsed().as_nanos() as u64;
            {
                let mut sh = cell.lock();
                if let Some(d) = depth {
                    sh.profiler.leave(d);
                }
            }
            charge_vm(cell, name, elapsed);
            if !e.is_empty() {
                hostfns::report_error(cell, name, &format!("{}: {}", path, e), "cs");
            }
            continue;
        }
        let Some(chunk) = compile_resource_chunk(&lua, cell, name, path, &bytes) else {
            continue;
        };
        let globals = lua.globals();
        let thread_fn: Value = match globals.get("CreateThreadNow") {
            Ok(v) => v,
            Err(_) => Value::Nil,
        };
        let depth = {
            let mut sh = cell.lock();
            if sh.profiler.on() {
                Some(sh.profiler.enter(name, &format!("load [{}]", path)))
            } else {
                None
            }
        };
        let started = Instant::now();
        let ran = if let Value::Function(f) = thread_fn {
            f.call::<MultiValue>(MultiValue::from_vec(vec![chunk]))
                .map(|_| ())
                .map_err(|e| err_text_plain(&e))
        } else {
            Err("?".to_string())
        };
        let elapsed = started.elapsed().as_nanos() as u64;
        {
            let mut sh = cell.lock();
            if let Some(d) = depth {
                sh.profiler.leave(d);
            }
        }
        charge_vm(cell, name, elapsed);
        if let Err(e) = ran {
            hostfns::report_error(cell, name, &e, "lua");
        }
    }
    log_cell(
        cell,
        &format!("scripts: started {} ({} scripts)", name, scripts_list.len()),
    );
    let arg = pack_one_string(name.as_bytes());
    hostfns::dispatch(cell, "onClientResourceStart", &arg, 0, false, Some(name));
    hostfns::dispatch(cell, "onResourceStart", &arg, 0, false, Some(name));
    true
}

pub(crate) fn stop_resource(cell: &Arc<SharedCell>, name: &str) {
    let present = { cell.lock().find_vm(name).is_some() };
    if !present {
        return;
    }
    let arg = pack_one_string(name.as_bytes());
    hostfns::dispatch(cell, "onClientResourceStop", &arg, 0, false, Some(name));
    hostfns::dispatch(cell, "onResourceStop", &arg, 0, false, Some(name));
    let (vm_js, vm_cs, env) = {
        let mut sh = cell.lock();
        let Some(idx) = sh.find_vm(name) else {
            return;
        };
        let env = sh.env.clone();
        sh.draw_frame.remove(name);
        sh.settings.remove(name);
        env.map_unload(name);
        if sh.vms[idx].kvp_dirty {
            sh.kvp_save(idx);
        }
        env.nui_drop(name);
        if sh.loadscreen.up && sh.loadscreen.res == name {
            sh.loadscreen.up = false;
            sh.loadscreen.done = true;
            sh.log_line("loadscreen: closed (its resource stopped)");
        }
        native_call::delete_prompts(&mut sh, name);
        env.map_release(name);
        loop {
            let handle = sh.vms[idx].blips.keys().next().copied();
            let Some(handle) = handle else {
                break;
            };
            native_call::forget_blip_in(&mut sh, idx, handle);
        }
        if !sh.vms[idx].markers.is_empty() {
            let ids: Vec<i32> = sh.vms[idx].markers.values().copied().collect();
            for id in ids {
                env.remove_marker(id);
            }
            let count = sh.vms[idx].markers.len();
            sh.vms[idx].markers.clear();
            let line = format!("scripts: {}: removed {} world marker(s)", name, count);
            sh.log_line(&line);
        }
        let flags = (sh.vms[idx].js, sh.vms[idx].cs);
        (flags.0, flags.1, env)
    };
    if vm_js {
        stop_rt_js(cell, name);
    }
    if vm_cs {
        stop_rt_cs(cell, name);
    }
    let (vm, env) = {
        let mut sh = cell.lock();
        let Some(idx) = sh.find_vm(name) else {
            return;
        };
        let shot_ids: Vec<u32> = sh
            .shots
            .iter()
            .filter(|(_, owner)| owner.as_str() == name)
            .map(|(id, _)| *id)
            .collect();
        for id in &shot_ids {
            env.screenshot_cancel(*id);
        }
        sh.shots.retain(|_, owner| owner != name);
        if sh.page_texture.owner == name {
            gamefns::clear_page_state(&mut sh.page_texture);
        }
        if sh.vms[idx].presence_revision != 0 {
            sh.presence_dirty = true;
        }
        let vm = sh.vms.remove(idx);
        (vm, env)
    };
    drop(vm);
    flush_presence(cell);
    env.clear_bones(name);
    env.idle_cam_resource_stopped(name);
    env.interactions_resource_stopped(name);
    env.body_resource_stopped(name);
    env.vehicle_jobs_resource_stopped(name);
    env.peds_resource_stopped(name);
    {
        let mut sh = cell.lock();
        sh.colshapes.resource_stopped(name);
        if sh.voice_owner == name {
            sh.scripted = crate::voice::Scripted::default();
            sh.voice_owner.clear();
        }
        sh.commands.retain(|_, owner| owner != name);
        sh.keys.retain(|k| k.res != name);
        let line = format!("scripts: stopped {}", name);
        sh.log_line(&line);
    }
}

pub(crate) fn flush_presence(cell: &Arc<SharedCell>) {
    let (env, activity) = {
        let sh = cell.lock();
        if !sh.presence_dirty {
            return;
        }
        let mut best: Option<(u64, [String; 11])> = None;
        for vm in &sh.vms {
            if vm.presence_revision != 0
                && best
                    .as_ref()
                    .is_none_or(|(rev, _)| vm.presence_revision > *rev)
            {
                best = Some((vm.presence_revision, vm.presence.clone()));
            }
        }
        (sh.env.clone(), best.map(|(_, a)| a))
    };
    let published = env.presence_publish(activity.as_ref());
    let mut sh = cell.lock();
    sh.presence_dirty = !published;
}

fn lua_string_value(lua: &Lua, bytes: &[u8]) -> Option<Value> {
    lua.create_string(bytes).ok().map(Value::String)
}

fn colshape_events(cell: &Arc<SharedCell>, env: &Arc<dyn ScriptEnv>) {
    let now = env.now_ms();
    let due = {
        let sh = cell.lock();
        now.saturating_sub(sh.colshapes_at) >= COL_SHAPE_EVERY_MS
    };
    if !due {
        return;
    }
    let crossings = {
        let mut sh = cell.lock();
        sh.colshapes_at = now;
        let places = if sh.colshapes.is_empty() {
            Vec::new()
        } else {
            gamefns::shared_places(&mut sh)
        };
        let raw = sh.colshapes.step(places);
        let mut kept = Vec::new();
        for c in raw {
            if sh.colshapes.find(c.shape).is_some() {
                kept.push(c);
            }
        }
        kept
    };
    for c in crossings {
        let mut args = Vec::with_capacity(11);
        args.push(0x92);
        args.push(0xce);
        args.extend_from_slice(&(c.entity as u32).to_be_bytes());
        args.push(0xce);
        args.extend_from_slice(&(c.shape as u32).to_be_bytes());
        hostfns::dispatch(
            cell,
            if c.enter {
                "onColshapeEnter"
            } else {
                "onColshapeExit"
            },
            &args,
            0,
            false,
            None,
        );
    }
}

fn roll_usage(sh: &mut Shared, now: u64) {
    sh.usage_frames += 1;
    if sh.usage_since == 0 {
        sh.usage_since = now;
    }
    if now.saturating_sub(sh.usage_since) < 1000 {
        return;
    }
    let frames = sh.usage_frames.max(1) as f64;
    for vm in sh.vms.iter_mut() {
        vm.last_ms_per_frame = (vm.busy_ns as f64 / 1_000_000.0 / frames) as f32;
        vm.last_peak_ms = (vm.peak_ns as f64 / 1_000_000.0) as f32;
        vm.busy_ns = 0;
        vm.peak_ns = 0;
    }
    sh.usage_since = now;
    sh.usage_frames = 0;
}

pub(crate) fn tick(cell: &Arc<SharedCell>) {
    flush_presence(cell);
    {
        let mut sh = cell.lock();
        sh.telling_error = false;
    }
    gamefns::forget_lists(cell);
    {
        let mut sh = cell.lock();
        let lines = sh.profiler.tick();
        sh.prof_said.extend(lines);
    }
    loop {
        let row = { cell.lock().settings.next() };
        let Some(changed) = row else {
            break;
        };
        let target = {
            let mut sh = cell.lock();
            if let Some(idx) = sh.find_vm(&changed.resource) {
                let prefix = Shared::settings_prefix(&changed.resource);
                sh.vms[idx].kvp.insert(
                    format!("{}{}", prefix, changed.name),
                    if changed.value {
                        vec![b'1']
                    } else {
                        vec![b'0']
                    },
                );
                sh.vms[idx].kvp_dirty = true;
                let mut payload = pack_one_string(changed.name.as_bytes());
                payload[0] = 0x92;
                payload.push(if changed.value { 0xc3 } else { 0xc2 });
                Some((idx, sh.vms[idx].lua.clone(), payload))
            } else {
                None
            }
        };
        if let Some((idx, lua, payload)) = target {
            if let (Some(ev), Some(pl)) = (
                lua_string_value(&lua, b"onVimpSettingChanged"),
                lua_string_value(&lua, &payload),
            ) {
                hostfns::call_in(
                    cell,
                    idx,
                    "event",
                    "onVimpSettingChanged",
                    "__vimp_dispatch",
                    vec![ev, pl, Value::Nil, Value::Boolean(false), Value::Nil],
                );
            }
        }
    }
    let env = { cell.lock().env.clone() };
    for call in env.nui_take_calls() {
        let found = {
            let sh = cell.lock();
            sh.find_vm_ci(&call.resource)
                .map(|i| (i, sh.vms[i].lua.clone()))
        };
        let Some((idx, lua)) = found else {
            env.nui_reply(call.id, "");
            continue;
        };
        if let (Some(nm), Some(body)) = (
            lua_string_value(&lua, call.name.as_bytes()),
            lua_string_value(&lua, &call.body),
        ) {
            hostfns::call_in(
                cell,
                idx,
                "NUI callback",
                &call.name,
                "__vimp_nui_call",
                vec![nm, body, Value::Integer(call.id as i64)],
            );
        }
    }
    for e in env.nui_take_errors() {
        let res = {
            let sh = cell.lock();
            sh.find_vm_ci(&e.resource)
                .map(|i| sh.vms[i].name.clone())
                .unwrap_or_else(|| e.resource.clone())
        };
        hostfns::show_error(cell, &res, "nui", &e.text, &e.line);
    }
    let latent = { cell.lock().latent };
    if latent {
        let pending = env.pending();
        let pieces = {
            let mut sh = cell.lock();
            sh.latent_out.pump(env.now_ms(), pending)
        };
        for piece in pieces {
            env.send_blob(KIND_LATENT, &piece);
        }
    }
    for a in env.take_shots() {
        let owner = {
            let mut sh = cell.lock();
            sh.shots.remove(&a.id)
        };
        let Some(owner) = owner else {
            continue;
        };
        let found = {
            let sh = cell.lock();
            sh.find_vm(&owner)
                .map(|i| (i, sh.vms[i].lua.clone()))
        };
        let Some((idx, lua)) = found else {
            continue;
        };
        let data = if a.data.is_empty() {
            Value::Nil
        } else {
            lua_string_value(&lua, &a.data).unwrap_or(Value::Nil)
        };
        let err = if a.error.is_empty() {
            Value::Nil
        } else {
            lua_string_value(&lua, a.error.as_bytes()).unwrap_or(Value::Nil)
        };
        hostfns::call_in(
            cell,
            idx,
            "screenshot",
            "",
            "__vimp_shot",
            vec![Value::Integer(a.id as i64), data, err],
        );
    }
    let has_vms = { !cell.lock().vms.is_empty() };
    if !has_vms {
        return;
    }
    let front = env.game_focused();
    let taken = env.keys_taken();
    let nui_kbd = env.nui_keyboard_taken();
    let game_keys = if env.nui_ingame() {
        front && !nui_kbd
    } else {
        front || (env.nui_focused() && env.nui_keeping_input() && env.nui_helper_focused())
    };
    let focused = {
        let mut sh = cell.lock();
        keyheld::steady(game_keys && !taken, &mut sh.was_focused)
    };
    let mut movement = 0u32;
    if front && !taken {
        let sh = cell.lock();
        for k in &sh.keys {
            if k.raw {
                let index = keyheld::movement_index(k.vk);
                if index >= 0 {
                    movement |= 1u32 << (index as u32);
                }
            }
        }
    }
    let mut taps = [Motion::default(); MOVEMENT_COUNT];
    for i in 0..MOVEMENT_COUNT {
        if movement & (1u32 << i) != 0 {
            let (held, tap_ms) = env.key_motion(MOVEMENT_KEYS[i]);
            taps[i] = Motion {
                held,
                tap_ms: tap_ms.clamp(0, 100) as u32,
            };
        }
    }
    let mut i = 0usize;
    loop {
        let step = {
            let mut sh = cell.lock();
            if i >= sh.keys.len() {
                None
            } else {
                let k = sh.keys[i].clone();
                let held = env.key_held(k.vk);
                let mut stale = sh.keys[i].stale;
                let down = keyheld::down(held, focused, &mut stale);
                sh.keys[i].stale = stale;
                let index = if k.raw {
                    keyheld::movement_index(k.vk)
                } else {
                    -1
                };
                if index >= 0 {
                    let m = if front && !taken && !nui_kbd {
                        keyheld::motion(taps[index as usize], k.movement.held, down, held)
                    } else {
                        Motion::default()
                    };
                    sh.keys[i].movement = m;
                }
                if down == k.down {
                    Some(None)
                } else {
                    sh.keys[i].down = down;
                    Some(Some((k, down)))
                }
            }
        };
        let Some(change) = step else {
            break;
        };
        if let Some((k, down)) = change {
            if k.raw {
                let idx = {
                    let sh = cell.lock();
                    sh.find_vm(&k.res)
                };
                if let Some(idx) = idx {
                    let lua = {
                        let sh = cell.lock();
                        sh.vms.get(idx).map(|v| v.lua.clone())
                    };
                    if let Some(lua) = lua {
                        if let Some(cmd) = lua_string_value(&lua, k.cmd.as_bytes()) {
                            hostfns::call_in(
                                cell,
                                idx,
                                "key",
                                &k.cmd,
                                "__vimp_rawkey",
                                vec![cmd, Value::Boolean(down)],
                            );
                        }
                    }
                }
            } else if let Some(rest) = k.cmd.strip_prefix('+') {
                if down {
                    hostfns::run_command(cell, &k.cmd);
                } else {
                    hostfns::run_command(cell, &format!("-{}", rest));
                }
            } else if down {
                hostfns::run_command(cell, &k.cmd);
            }
        }
        i += 1;
    }
    colshape_events(cell, &env);
    {
        let count = { cell.lock().vms.len() };
        for idx in 0..count {
            let mut sh = cell.lock();
            native_call::refresh_blips(&mut sh, idx);
        }
    }
    let names: Vec<String> = {
        let sh = cell.lock();
        sh.vms.iter().map(|v| v.name.clone()).collect()
    };
    for name in names {
        let idx = {
            let sh = cell.lock();
            sh.find_vm(&name)
        };
        if let Some(idx) = idx {
            hostfns::call_in(cell, idx, "tick", "", "__vimp_tick", Vec::new());
        }
    }
    let rt_names: Vec<String> = {
        let sh = cell.lock();
        sh.vms
            .iter()
            .filter(|v| v.js || v.cs)
            .map(|v| v.name.clone())
            .collect()
    };
    for name in rt_names {
        let js_here = {
            let sh = cell.lock();
            sh.find_vm(&name).is_some_and(|i| sh.vms[i].js)
        };
        if js_here {
            let depth = {
                let mut sh = cell.lock();
                if sh.profiler.on() {
                    Some(sh.profiler.enter(&name, "tick, JavaScript"))
                } else {
                    None
                }
            };
            let started = Instant::now();
            tick_rt_js(cell, &name);
            let elapsed = started.elapsed().as_nanos() as u64;
            {
                let mut sh = cell.lock();
                if let Some(d) = depth {
                    sh.profiler.leave(d);
                }
            }
            if cell.lock().find_vm(&name).is_some() {
                charge_vm(cell, &name, elapsed);
            }
        }
        let cs_here = {
            let sh = cell.lock();
            sh.find_vm(&name).is_some_and(|i| sh.vms[i].cs)
        };
        if cs_here {
            let depth = {
                let mut sh = cell.lock();
                if sh.profiler.on() {
                    Some(sh.profiler.enter(&name, "tick, C#"))
                } else {
                    None
                }
            };
            let started = Instant::now();
            tick_rt_cs(cell, &name);
            let elapsed = started.elapsed().as_nanos() as u64;
            {
                let mut sh = cell.lock();
                if let Some(d) = depth {
                    sh.profiler.leave(d);
                }
            }
            if cell.lock().find_vm(&name).is_some() {
                charge_vm(cell, &name, elapsed);
            }
        }
    }
    env.nui_flush();
    let block = env.nui_keyboard_taken()
        || {
            let sh = cell.lock();
            sh.vms.iter().any(|v| v.block_keys)
        };
    if block {
        env.block_game_input(VH_BLOCK_KEYBOARD | VH_BLOCK_PAD_NAV);
    }
    {
        let mut sh = cell.lock();
        let now = env.now_ms();
        roll_usage(&mut sh, now);
        if now.saturating_sub(sh.last_save) > 5000 {
            sh.last_save = now;
            for idx in 0..sh.vms.len() {
                if sh.vms[idx].kvp_dirty {
                    sh.kvp_save(idx);
                }
            }
        }
    }
}

pub(crate) fn reset(cell: &Arc<SharedCell>) {
    {
        let mut sh = cell.lock();
        sh.profiler.stop_nui_early();
    }
    loop {
        let last = {
            let sh = cell.lock();
            sh.vms.last().map(|v| v.name.clone())
        };
        let Some(name) = last else {
            break;
        };
        stop_resource(cell, &name);
    }
    let env = { cell.lock().env.clone() };
    env.clear_key_motion();
    let mut sh = cell.lock();
    sh.draw_frame.clear();
    sh.keys.clear();
    sh.commands.clear();
    let keep = if sh.loadscreen.up {
        sh.loadscreen.res.clone()
    } else {
        String::new()
    };
    env.nui_reset(&keep);
    sh.files.clear();
    sh.file_budget = FileBudget::default();
    sh.convars.clear();
    sh.states.clear();
    sh.latent = false;
    sh.latent_out = latent::Outbox::default();
    sh.latent_in = latent::Inbox::default();
    sh.join_log.clear();
    sh.waiting.clear();
    sh.error_gate.clear();
    sh.has_file_key = false;
    sh.file_key = [0u8; 32];
    sh.seal_asked = false;
    sh.has_session = false;
    sh.seal_secret = [0u8; 32];
    sh.session_key = [0u8; 32];
    sh.resources_started = 0;
    sh.current_file.clear();
    sh.last_file_at = 0;
    sh.scripts_hello_at = 0;
}

fn join_busy_at(sh: &Shared, now: u64) -> bool {
    if !sh.enabled {
        return false;
    }
    let res_n = sh.files.len();
    if sh.scripts_hello_at != 0
        && now.saturating_sub(sh.scripts_hello_at) < SCRIPTS_HELLO_WINDOW_MS
    {
        if res_n == 0 {
            return true;
        }
        if sh.resources_started < res_n || !sh.waiting.is_empty() {
            return true;
        }
        if sh.last_file_at != 0 && now.saturating_sub(sh.last_file_at) < FILE_QUIET_MS {
            return true;
        }
    }
    false
}

impl ScriptHost {
    pub fn new(env: Arc<dyn ScriptEnv>, data_dir: &str, enabled: bool) -> Self {
        let cell = state::make_shared(env, data_dir, enabled);
        let host = ScriptHost { cell: cell.clone() };
        host.init();
        host
    }

    fn init_runtimes(&self, env: &Arc<dyn ScriptEnv>) {
        let want_js = env.javascript();
        let want_cs = env.csharp();
        if !want_js && !want_cs {
            return;
        }
        let weak_lua = Arc::downgrade(&self.cell);
        let lua: runtimes::LuaBridge = Arc::new(move |res, op, a, b, payload, out| {
            match weak_lua.upgrade() {
                Some(cell) => runtime_lua_cell(&cell, res, op, a, b, payload, out),
                None => {
                    *out = format!("no JavaScript or C# resource {}", res).into_bytes();
                    false
                }
            }
        });
        let weak_file = Arc::downgrade(&self.cell);
        let file: runtimes::FileBridge = Arc::new(move |res, name| {
            let cell = weak_file.upgrade()?;
            cs_file_cell(&cell, res, name)
        });
        let weak_print = Arc::downgrade(&self.cell);
        let print: runtimes::PrintBridge = Arc::new(move |res, line| {
            if let Some(cell) = weak_print.upgrade() {
                hostfns::log_line(&cell, &format!("[{}] {}", res, line));
            }
        });
        let weak_error = Arc::downgrade(&self.cell);
        let error: runtimes::ErrorBridge = Arc::new(move |runtime, res, e| {
            if let Some(cell) = weak_error.upgrade() {
                hostfns::show_error(
                    &cell,
                    res,
                    runtime,
                    e,
                    &format!("[{}] error: {}", res, e),
                );
            }
        });
        let weak_log = Arc::downgrade(&self.cell);
        let log: runtimes::LogBridge = Arc::new(move |line| {
            if let Some(cell) = weak_log.upgrade() {
                hostfns::log_line(&cell, line);
            }
        });
        let bridges = runtimes::Bridges {
            lua,
            file,
            print,
            error,
            log,
        };
        let Some(host) = env.runtime_host(bridges) else {
            if want_js {
                env.log(&format!(
                    "scripts: no JavaScript: {}",
                    crate::js::NO_JS_WHY
                ));
            }
            if want_cs {
                env.log(&format!("scripts: no C#: {}", crate::cs::NO_CSHARP_WHY));
            }
            return;
        };
        let mut rt = runtimes::Runtimes::new(host);
        if want_js {
            let dir = env.js_dir();
            match rt.init_js(&dir) {
                Ok(v) => env.log(&format!("scripts: JavaScript ready (V8 {})", v)),
                Err(why) => env.log(&format!("scripts: no JavaScript: {}", why)),
            }
        }
        if want_cs {
            let dir = env.cs_dir();
            match rt.init_cs(&dir) {
                Ok(v) => env.log(&format!("scripts: C# ready (.NET {})", v)),
                Err(why) => env.log(&format!("scripts: no C#: {}", why)),
            }
        }
        self.cell.lock().runtimes = Some(rt);
    }

    fn init(&self) {
        let env = { self.cell.lock().env.clone() };
        let enabled = { self.cell.lock().enabled };
        if enabled {
            self.init_runtimes(&env);
        }
        if let Some(dir) = env.env_var("VIMP_CACHE_DIR") {
            if !dir.is_empty() {
                let mut sh = self.cell.lock();
                sh.cache_dir = Some(PathBuf::from(dir));
            }
        }
        if let Some(dir) = env.env_var("VIMP_LOADSCREEN_DIR") {
            if !dir.is_empty() {
                let enabled = { self.cell.lock().enabled };
                if enabled {
                    let mut folder = loadscreen::Folder::default();
                    let mut why = String::new();
                    if loadscreen::read_folder(Path::new(&dir), &mut folder, &mut why) {
                        let mut sh = self.cell.lock();
                        open_loadscreen(
                            &mut sh,
                            &folder.res,
                            &folder.page,
                            &folder.files,
                            folder.manual,
                            &folder.message,
                            "from the launcher's folder",
                        );
                    } else {
                        env.log(&format!(
                            "loadscreen: the launcher's folder is not usable: {}",
                            why
                        ));
                    }
                }
            }
        }
    }

    pub fn on_blob(&self, kind: u8, body: &[u8]) {
        on_blob(&self.cell, kind, body);
    }

    pub fn tick(&self) {
        tick(&self.cell);
    }

    pub fn reset(&self) {
        reset(&self.cell);
    }

    pub fn seal_hello(&self) -> Vec<u8> {
        seal_hello(&self.cell)
    }

    pub fn caching(&self) -> bool {
        let (enabled, has_dir) = {
            let sh = self.cell.lock();
            (sh.enabled, sh.cache_dir.as_ref().is_some_and(|p| !p.as_os_str().is_empty()))
        };
        enabled && has_dir
    }

    pub fn javascript(&self) -> bool {
        let enabled = { self.cell.lock().enabled };
        enabled && runtime_js_ready(&self.cell)
    }

    pub fn csharp(&self) -> bool {
        let enabled = { self.cell.lock().enabled };
        enabled && runtime_cs_ready(&self.cell)
    }

    pub fn cs_allowed(&self) -> bool {
        let (enabled, env) = {
            let sh = self.cell.lock();
            (sh.enabled, sh.env.clone())
        };
        enabled && env.cs_allowed()
    }

    pub fn enabled(&self) -> bool {
        self.cell.lock().enabled
    }

    pub fn voice_scripted(&self) -> crate::voice::Scripted {
        self.cell.lock().scripted.clone()
    }

    pub fn running(&self) -> usize {
        self.cell.lock().vms.len()
    }

    pub fn usage(&self) -> Vec<Usage> {
        let sh = self.cell.lock();
        sh.vms
            .iter()
            .map(|v| Usage {
                name: v.name.clone(),
                last_ms_per_frame: v.last_ms_per_frame,
                last_peak_ms: v.last_peak_ms,
                kb: (v.lua.used_memory() / 1024) as u32,
            })
            .collect()
    }

    pub fn profiler_said(&self) -> Vec<String> {
        let mut sh = self.cell.lock();
        std::mem::take(&mut sh.prof_said)
    }

    pub fn profiler_command(&self, words: &[String]) -> Vec<String> {
        let dir = crate::profiler::profile_dir().unwrap_or_default();
        let running: Vec<String> = {
            let sh = self.cell.lock();
            sh.vms.iter().map(|v| v.name.clone()).collect()
        };
        let (out, open) = {
            let mut sh = self.cell.lock();
            let out = sh.profiler.command(words, &dir, &running);
            (out, sh.profiler.take_pending_open())
        };
        if let Some(path) = open {
            let text = path.to_string_lossy().into_owned();
            let mut cmd = std::process::Command::new("cmd");
            cmd.args(["/C", "start", "", &text]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x0800_0000);
            }
            let _ = cmd.spawn();
        }
        out
    }

    pub fn game_mouse_blocked_by(&self) -> String {
        let sh = self.cell.lock();
        sh.vms
            .iter()
            .find(|v| v.block_mouse)
            .map(|v| v.name.clone())
            .unwrap_or_default()
    }

    pub fn command(&self, line: &str) -> bool {
        let mut l = line.to_string();
        while l.starts_with('/') || l.starts_with(' ') {
            l.remove(0);
        }
        let cmd = match l.find(' ') {
            Some(i) => l[..i].to_ascii_lowercase(),
            None => l.to_ascii_lowercase(),
        };
        if cmd.is_empty() {
            return false;
        }
        let known = { self.cell.lock().commands.contains_key(&cmd) };
        if !known {
            return false;
        }
        gamefns::forget_lists(&self.cell);
        hostfns::run_command(&self.cell, &l);
        true
    }

    pub fn command_names(&self) -> Vec<String> {
        let sh = self.cell.lock();
        sh.commands.keys().cloned().collect()
    }

    pub fn last_error(&self) -> String {
        self.cell.lock().last_error.clone()
    }

    pub fn server_convar(&self, name: &str) -> String {
        let sh = self.cell.lock();
        sh.convars.get(name).cloned().unwrap_or_default()
    }

    pub fn join_busy(&self) -> bool {
        let env = { self.cell.lock().env.clone() };
        let now = env.now_ms();
        let sh = self.cell.lock();
        join_busy_at(&sh, now)
    }

    pub fn join_progress(&self) -> JoinProgress {
        let env = { self.cell.lock().env.clone() };
        let now = env.now_ms();
        let sh = self.cell.lock();
        let busy = join_busy_at(&sh, now);
        let file_count = sh.files.values().map(BTreeMap::len).sum();
        JoinProgress {
            busy,
            bytes: sh.file_budget.bytes as u64,
            file_count,
            resource_count: sh.files.len(),
            started_count: sh.resources_started,
            current: sh.current_file.clone(),
            log: sh.join_log.iter().cloned().collect(),
        }
    }

    pub fn world_touched_ago_ms(&self) -> u64 {
        let env = { self.cell.lock().env.clone() };
        let now = env.now_ms();
        let at = { self.cell.lock().world_touched_at };
        if at == 0 {
            u64::MAX
        } else {
            now.saturating_sub(at)
        }
    }

    pub fn last_scenario_ask(&self) -> ScenarioAsk {
        self.cell.lock().scenario_ask.clone()
    }

    pub fn loadscreen_up(&self) -> bool {
        self.cell.lock().loadscreen.up
    }

    pub fn loadscreen_manual(&self) -> bool {
        self.cell.lock().loadscreen.manual
    }

    pub fn loadscreen_message(&self, json: &str) {
        loadscreen_message(&self.cell, json);
    }

    pub fn loadscreen_close(&self, why: &str) {
        loadscreen_close(&self.cell, why);
    }

    pub fn runtime_lua(
        &self,
        res: &str,
        op: &str,
        a: &str,
        b: &str,
        payload: &[u8],
        out: &mut Vec<u8>,
    ) -> bool {
        runtime_lua_cell(&self.cell, res, op, a, b, payload, out)
    }

    pub fn cs_file(&self, res: &str, name: &str) -> Option<Vec<u8>> {
        cs_file_cell(&self.cell, res, name)
    }
}

#[cfg(test)]
mod tests {
    use super::runtimes::mock::{MockRt, MockState};
    use super::runtimes::{Bridges, RuntimeHost};
    use super::*;
    use std::sync::Mutex;
    use vimp_proto::blob;

    struct TestEnv {
        now: Mutex<u64>,
        out: Mutex<Vec<(u8, Vec<u8>)>>,
        logs: Mutex<Vec<String>>,
        js_on: bool,
        cs_on: bool,
        cs_allowed: bool,
        js_dir: String,
        cs_dir: String,
        rt_state: Mutex<Option<Arc<Mutex<MockState>>>>,
    }

    impl TestEnv {
        fn new() -> Arc<TestEnv> {
            TestEnv::build(false, false, false)
        }

        fn with_runtimes() -> Arc<TestEnv> {
            TestEnv::build(true, true, true)
        }

        fn build(js_on: bool, cs_on: bool, cs_allowed: bool) -> Arc<TestEnv> {
            Arc::new(TestEnv {
                now: Mutex::new(1_000),
                out: Mutex::new(Vec::new()),
                logs: Mutex::new(Vec::new()),
                js_on,
                cs_on,
                cs_allowed,
                js_dir: "C:\\vimp\\v8\\".to_string(),
                cs_dir: "C:\\vimp\\cs\\".to_string(),
                rt_state: Mutex::new(None),
            })
        }

        fn advance(&self, ms: u64) {
            let mut now = self.now.lock().unwrap();
            *now += ms;
        }

        fn out(&self) -> Vec<(u8, Vec<u8>)> {
            self.out.lock().unwrap().clone()
        }

        fn logs(&self) -> Vec<String> {
            self.logs.lock().unwrap().clone()
        }

        fn rt_state(&self) -> Arc<Mutex<MockState>> {
            self.rt_state.lock().unwrap().clone().expect("runtime host was not made")
        }
    }

    impl ScriptEnv for TestEnv {
        fn now_ms(&self) -> u64 {
            *self.now.lock().unwrap()
        }

        fn send_blob(&self, kind: u8, body: &[u8]) {
            self.out.lock().unwrap().push((kind, body.to_vec()));
        }

        fn log(&self, line: &str) {
            self.logs.lock().unwrap().push(line.to_string());
        }

        fn log_file(&self, line: &str) {
            self.logs.lock().unwrap().push(line.to_string());
        }

        fn my_server_id(&self) -> i32 {
            7
        }

        fn my_name(&self) -> String {
            "Tester".to_string()
        }

        fn javascript(&self) -> bool {
            self.js_on
        }

        fn js_dir(&self) -> String {
            self.js_dir.clone()
        }

        fn csharp(&self) -> bool {
            self.cs_on
        }

        fn cs_allowed(&self) -> bool {
            self.cs_allowed
        }

        fn cs_dir(&self) -> String {
            self.cs_dir.clone()
        }

        fn runtime_host(&self, bridges: Bridges) -> Option<Box<dyn RuntimeHost>> {
            let (host, state) = MockRt::new(bridges);
            *self.rt_state.lock().unwrap() = Some(state);
            Some(Box::new(host))
        }
    }

    #[test]
    fn resource_files_start_events_commands_ticks_and_stop() {
        let env = TestEnv::new();
        let host = ScriptHost::new(env.clone(), "C:\\vimp-test", true);
        let source = r#"
TriggerServerEvent("boot", 1)
RegisterNetEvent("srv")
AddEventHandler("srv", function(a) print("srv " .. tostring(a)) end)
AddEventHandler("local_test", function(v) print("got " .. tostring(v)) end)
RegisterCommand("ping", function() print("cmd ran") TriggerServerEvent("pong", 3) end, false)
CreateThread(function()
  Wait(10)
  TriggerEvent("local_test", 5)
end)
"#;
        host.on_blob(KIND_FILE, &blob::file("demo", "client.lua", source.as_bytes()));
        host.on_blob(KIND_START, &blob::start("demo", &["client.lua".to_string()]));
        assert!(env.logs().iter().any(|l| l.contains("scripts: starting demo")), "logs {:?}", env.logs());
        assert!(host.command_names().contains(&"ping".to_string()));
        assert!(host.command("ping"));
        let sent = env.out();
        assert!(sent.iter().any(|(kind, body)| *kind == KIND_EVENT
            && blob::read_event(body).is_some_and(|(name, _)| name == "pong")), "out {:?} logs {:?}", sent, env.logs());
        env.advance(20);
        host.tick();
        assert!(env.logs().iter().all(|l| l != "[demo] got 5"));
        env.advance(20);
        host.tick();
        assert!(env.logs().iter().any(|l| l == "[demo] got 5"), "logs {:?}", env.logs());
        host.on_blob(KIND_EVENT, &blob::event("srv", &[0x91, 0x09]));
        assert!(env.logs().iter().any(|l| l == "[demo] srv 9"), "logs {:?}", env.logs());
        host.on_blob(KIND_STOP, &blob::stop("demo"));
        assert!(host.command_names().is_empty());
        assert!(host.join_progress().started_count == 1);
    }

    #[test]
    fn disabled_host_ignores_blobs_and_reset_closes_loadscreen() {
        let env = TestEnv::new();
        let host = ScriptHost::new(env.clone(), "C:\\vimp-test", false);
        host.on_blob(KIND_FILE, &blob::file("demo", "client.lua", b"print('no')"));
        host.on_blob(KIND_START, &blob::start("demo", &["client.lua".to_string()]));
        assert!(env.logs().is_empty());
        assert!(!host.enabled());
        host.reset();
        assert!(host.command_names().is_empty());
    }

    #[test]
    fn javascript_and_csharp_resources_start_tick_ref_and_stop() {
        let env = TestEnv::with_runtimes();
        let host = ScriptHost::new(env.clone(), "C:\\vimp-test", true);
        let logs = env.logs();
        assert!(
            logs.iter().any(|l| l == "scripts: JavaScript ready (V8 13.0.0)"),
            "{:?}",
            logs
        );
        assert!(
            logs.iter().any(|l| l == "scripts: C# ready (.NET 10.0.0)"),
            "{:?}",
            logs
        );
        assert!(host.javascript());
        assert!(host.csharp());
        let st = env.rt_state();
        {
            let mut s = st.lock().unwrap();
            s.js_ref_out = b"js-ref-answer".to_vec();
            s.cs_ref_out = b"cs-ref-answer".to_vec();
            s.cs_host_call_on_load = true;
            s.js_print_on_start = Some("booted from js".to_string());
        }
        let lua_src = "function greet() end\nRegisterCommand('ping', function() end, false)\nfunction grab() return __vimp_callref('js7', '') end\n";
        host.on_blob(KIND_FILE, &blob::file("demo", "main.js", b"console.log(1)"));
        host.on_blob(KIND_FILE, &blob::file("demo", "app.net.dll", b"asm-bytes"));
        host.on_blob(KIND_FILE, &blob::file("demo", "client.lua", lua_src.as_bytes()));
        host.on_blob(
            KIND_START,
            &blob::start(
                "demo",
                &[
                    "main.js".to_string(),
                    "app.net.dll".to_string(),
                    "client.lua".to_string(),
                ],
            ),
        );
        assert!(host.command_names().contains(&"ping".to_string()));
        assert!(
            logs.iter().any(|l| l == "scripts: JavaScript ready (V8 13.0.0)"),
            "{:?}",
            env.logs()
        );
        assert!(
            env.logs().iter().any(|l| l == "[demo] booted from js"),
            "{:?}",
            env.logs()
        );
        let calls = st.lock().unwrap().calls.clone();
        assert!(
            calls.iter().any(|c| c.starts_with("js_start:") && c.contains(":demo:")),
            "{:?}",
            calls
        );
        assert!(
            calls.iter().any(|c| c.contains("js_run:") && c.ends_with(":demo/main.js")),
            "{:?}",
            calls
        );
        assert!(
            calls.iter().any(|c| c == "cs:start:demo:"),
            "{:?}",
            calls
        );
        assert!(
            calls.iter().any(|c| c == "cs:load:demo:app.net.dll"),
            "{:?}",
            calls
        );
        {
            let s = st.lock().unwrap();
            assert_eq!(
                s.file_calls,
                vec![("demo".to_string(), "app.net.dll".to_string())]
            );
            assert!(
                s.calls.iter().any(|c| c == "cs_continue:true:asm-bytes"),
                "{:?}",
                s.calls
            );
        }
        let mut out: Vec<u8> = Vec::new();
        assert!(host.runtime_lua("demo", "has", "greet", "", &[], &mut out));
        assert_eq!(out, vec![0xc3]);
        out.clear();
        assert!(host.runtime_lua("demo", "has", "absent", "", &[], &mut out));
        assert_eq!(out, vec![0xc2]);
        out.clear();
        assert!(host.runtime_lua("demo", "call", "grab", "", &[], &mut out));
        assert_eq!(
            out,
            vec![
                0x91, 0xad, b'j', b's', b'-', b'r', b'e', b'f', b'-', b'a', b'n', b's',
                b'w', b'e', b'r'
            ]
        );
        {
            let s = st.lock().unwrap();
            assert!(
                s.calls
                    .iter()
                    .any(|c| c.starts_with("js_ref:") && c.contains(":demo:7:")),
                "{:?}",
                s.calls
            );
        }
        host.tick();
        let calls = st.lock().unwrap().calls.clone();
        assert!(
            calls.iter().any(|c| c.starts_with("js_tick:") && c.ends_with(":demo")),
            "{:?}",
            calls
        );
        assert!(
            calls.iter().any(|c| c == "cs:tick:demo:"),
            "{:?}",
            calls
        );
        host.on_blob(KIND_STOP, &blob::stop("demo"));
        let calls = st.lock().unwrap().calls.clone();
        assert!(
            calls.iter().any(|c| c.starts_with("js_stop:") && c.ends_with(":demo")),
            "{:?}",
            calls
        );
        assert!(
            calls.iter().any(|c| c == "cs:stop:demo:"),
            "{:?}",
            calls
        );
        assert!(!host.command_names().contains(&"ping".to_string()));
    }

    #[test]
    fn runtimes_off_logs_js_and_cs_files_left_out() {
        let env = TestEnv::new();
        let host = ScriptHost::new(env.clone(), "C:\\vimp-test", true);
        host.on_blob(KIND_FILE, &blob::file("demo", "main.js", b"console.log(1)"));
        host.on_blob(KIND_FILE, &blob::file("demo", "app.net.dll", b"asm"));
        host.on_blob(KIND_FILE, &blob::file("demo", "client.lua", b"print(1)"));
        host.on_blob(
            KIND_START,
            &blob::start(
                "demo",
                &[
                    "main.js".to_string(),
                    "app.net.dll".to_string(),
                    "client.lua".to_string(),
                ],
            ),
        );
        let logs = env.logs();
        assert!(
            logs.iter()
                .any(|l| l == "scripts: demo: its JavaScript files are left out (JavaScript is off here)"),
            "{:?}",
            logs
        );
        assert!(
            logs.iter()
                .any(|l| l == "scripts: demo: its C# assemblies are left out (C# is off here)"),
            "{:?}",
            logs
        );
        assert!(!host.javascript());
        assert!(!host.csharp());
    }

    #[test]
    fn csharp_files_are_left_out_when_server_is_not_in_cs() {
        let env = TestEnv::build(true, true, false);
        let host = ScriptHost::new(env.clone(), "C:\\vimp-test", true);
        host.on_blob(KIND_FILE, &blob::file("demo", "app.net.dll", b"asm"));
        host.on_blob(KIND_FILE, &blob::file("demo", "main.js", b"console.log(1)"));
        host.on_blob(
            KIND_START,
            &blob::start("demo", &["app.net.dll".to_string(), "main.js".to_string()]),
        );
        let logs = env.logs();
        assert!(
            logs.iter().any(|l| l
                == "scripts: demo: its C# assemblies are left out (this server is not in cs= of vimp.ini)"),
            "{:?}",
            logs
        );
        let st = env.rt_state();
        let calls = st.lock().unwrap().calls.clone();
        assert!(
            calls.iter().any(|c| c.starts_with("js_start:") && c.contains(":demo:")),
            "{:?}",
            calls
        );
        assert!(
            !calls.iter().any(|c| c == "cs:start:demo:"),
            "{:?}",
            calls
        );
    }
}
