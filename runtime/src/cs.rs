pub const HDT_LOAD_ASSEMBLY_AND_GET_FUNCTION_POINTER: i32 = 5;
pub const UNMANAGED_CALLERS_ONLY: i64 = -1;
pub const K_CALL: i32 = 1;
pub const K_REPLY: i32 = 2;
pub const K_FAIL: i32 = 3;
pub const K_GAME: i32 = 0;
pub const K_NET: i32 = 1;
pub const K_SPIN_TURNS: i32 = 2000;
pub const K_WAIT_TIMEOUT_MS: i32 = 1000;
pub const K_TOO_LONG_MS: u64 = 10_000;
pub const K_MAX_PATH: usize = 260;
pub const K_HOST_ERRORS_CAP: usize = 4000;
pub const LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR: u32 = 0x100;
pub const LOAD_LIBRARY_SEARCH_DEFAULT_DIRS: u32 = 0x1000;
pub const HOSTFXR_INIT: &str = "hostfxr_initialize_for_runtime_config";
pub const HOSTFXR_GET_DELEGATE: &str = "hostfxr_get_runtime_delegate";
pub const HOSTFXR_CLOSE: &str = "hostfxr_close";
pub const HOSTFXR_SET_ERROR_WRITER: &str = "hostfxr_set_error_writer";
pub const GAME_TYPE: &str = "Vimp.Host.Game, CitizenFX.Core.Client";
pub const RUNTIME_CONFIG_FILE: &str = "CitizenFX.Core.Client.runtimeconfig.json";
pub const ASSEMBLY_FILE: &str = "CitizenFX.Core.Client.dll";
pub const ERR_NO_DOTNET: &str = ".NET not found: extract the release's VI-MP-runtimes zip into VI:MP's folder (its dotnet folder goes beside vimp.exe), or install the .NET 10 runtime or newer (x64)";
pub const ERR_TOO_OLD: &str = " is too old: install the .NET 10 runtime or newer";
pub const ERR_RUNTIME_HINT: &str = "install the .NET 10 runtime or newer (x64)";
pub const ERR_NO_LOADER: &str = "the .NET runtime gave no way to load the API";
pub const ERR_INIT_FAILED: &str = "the C# API did not start";
pub const ERR_NOT_RUNNING: &str = "C# is not running here";
pub const ERR_SLOW_LOG: &str = "scripts: C# ({}) has run for more than 10 seconds; the game waits for it";
pub const NO_CSHARP: &str = "C# is not in this vimp.asi";
pub const NO_CSHARP_WHY: &str = "this vimp.asi was built without it (VIMP_CSHARP)";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HostErrors {
    units: Vec<u16>,
}

impl HostErrors {
    pub fn new() -> Self {
        HostErrors { units: Vec::new() }
    }

    pub fn push(&mut self, message: &str) {
        if self.units.len() >= K_HOST_ERRORS_CAP {
            return;
        }
        let end = message.find('\0').unwrap_or(message.len());
        self.units.extend(message[..end].encode_utf16());
        self.units.push(b' ' as u16);
    }

    pub fn is_empty(&self) -> bool {
        self.units.is_empty()
    }

    pub fn len(&self) -> usize {
        self.units.len()
    }

    pub fn narrow(&self) -> String {
        String::from_utf16_lossy(&self.units)
    }
}

fn wcstol32(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        neg = b[i] == b'-';
        i += 1;
    }
    let start = i;
    let limit: i64 = if neg { 2_147_483_648 } else { 2_147_483_647 };
    let mut acc: i64 = 0;
    let mut overflow = false;
    while i < b.len() && b[i].is_ascii_digit() {
        let d = (b[i] - b'0') as i64;
        if !overflow {
            if acc > (limit - d) / 10 {
                overflow = true;
            } else {
                acc = acc * 10 + d;
            }
        }
        i += 1;
    }
    if i == start {
        return 0;
    }
    if overflow {
        return if neg { i32::MIN } else { i32::MAX };
    }
    if neg {
        (-acc) as i32
    } else {
        acc as i32
    }
}

pub fn version_parts(v: &str) -> [i32; 4] {
    let mut p: Vec<i32> = Vec::new();
    let mut at = 0usize;
    while at < v.len() && p.len() < 3 {
        p.push(wcstol32(&v[at..]));
        match v[at..].find('.') {
            Some(dot) => at = at + dot + 1,
            None => break,
        }
    }
    p.resize(3, 0);
    p.push(if v.contains('-') { 0 } else { 1 });
    [p[0], p[1], p[2], p[3]]
}

pub fn newer(a: &str, b: &str) -> bool {
    version_parts(a) > version_parts(b)
}

pub fn win_join(base: &str, child: &str) -> String {
    if base.is_empty() {
        return child.to_string();
    }
    if base.ends_with('\\') || base.ends_with('/') {
        format!("{}{}", base, child)
    } else {
        format!("{}\\{}", base, child)
    }
}

pub fn dotnet_roots<H: Host + ?Sized>(host: &mut H, dotnet: &str) -> Vec<String> {
    let mut roots = Vec::new();
    if !dotnet.is_empty() {
        roots.push(dotnet.to_string());
    }
    for var in ["DOTNET_ROOT_X64", "DOTNET_ROOT"] {
        if let Some(v) = host.env_var(var) {
            let n = v.encode_utf16().count();
            if n > 0 && n < K_MAX_PATH {
                roots.push(v);
            }
        }
    }
    if let Some(v) = host.registry_install_location() {
        roots.push(v);
    }
    if let Some(v) = host.env_var("ProgramFiles") {
        let n = v.encode_utf16().count();
        if n > 0 && n < K_MAX_PATH {
            roots.push(win_join(&v, "dotnet"));
        }
    }
    roots
}

pub fn find_hostfxr<H: Host + ?Sized>(roots: &[String], host: &mut H) -> (String, String) {
    for r in roots {
        let fxr_dir = win_join(&win_join(r, "host"), "fxr");
        let mut best = String::new();
        let mut best_version = String::new();
        for name in host.list_dir(&fxr_dir) {
            let d = win_join(&fxr_dir, &name);
            let dll = win_join(&d, "hostfxr.dll");
            if host.exists(&dll) && (best.is_empty() || newer(&name, &best_version)) {
                best = dll;
                best_version = name;
            }
        }
        if !best.is_empty() {
            return (best, r.clone());
        }
    }
    (String::new(), String::new())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchStep {
    Done(i32, Vec<u8>),
    HostCall(Vec<Vec<u8>>),
}

pub trait Host {
    fn dotnet_dir(&mut self) -> String;
    fn env_var(&mut self, name: &str) -> Option<String>;
    fn registry_install_location(&mut self) -> Option<String>;
    fn exists(&mut self, path: &str) -> bool;
    fn list_dir(&mut self, path: &str) -> Vec<String>;
    fn load_library(&mut self, path: &str, flags: u32) -> Option<u64>;
    fn get_proc(&mut self, lib: u64, name: &str) -> Option<u64>;
    fn set_error_writer(&mut self, proc_handle: u64, enabled: bool, errors: &mut HostErrors);
    fn fxr_init(
        &mut self,
        init: u64,
        config: &str,
        dotnet_root: &str,
        errors: &mut HostErrors,
    ) -> (i32, Option<u64>);
    fn fxr_get_delegate(
        &mut self,
        get_delegate: u64,
        ctx: u64,
        delegate_type: i32,
        errors: &mut HostErrors,
    ) -> Option<u64>;
    fn fxr_close(&mut self, close: u64, ctx: u64);
    fn load_api_fn(
        &mut self,
        load: u64,
        assembly: &str,
        type_name: &str,
        method: &str,
        delegate_type: i64,
        errors: &mut HostErrors,
    ) -> Option<u64>;
    fn api_init(&mut self, init_fn: u64) -> i32;
    fn api_dispatch(&mut self, dispatch: u64, fields: &[&[u8]]) -> (i32, Vec<u8>);
    fn dispatch_start(&mut self, dispatch: u64, fields: &[Vec<u8>]) -> DispatchStep;
    fn dispatch_continue(&mut self, host_call_ok: bool, out: &[u8]) -> DispatchStep;
    fn env_lua(
        &mut self,
        res: &str,
        op: &str,
        a: &str,
        b: &str,
        payload: &[u8],
        out: &mut String,
    ) -> bool;
    fn env_file(&mut self, res: &str, name: &str, out: &mut String) -> bool;
    fn env_print(&mut self, res: &str, line: &str);
    fn env_error(&mut self, res: &str, e: &str);
    fn env_log(&mut self, line: &str);
    fn now_ms(&mut self) -> u64;
    fn spawn_net_thread(&mut self);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Msg {
    pub kind: i32,
    pub f: Vec<Vec<u8>>,
}

impl Msg {
    pub fn empty() -> Self {
        Msg {
            kind: 0,
            f: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NetState {
    Idle,
    AwaitHostCall,
}

#[derive(Debug, Clone)]
struct Pending {
    what: Vec<u8>,
    t0: u64,
    said: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToNetPoll {
    Waiting,
    Done(bool, Vec<u8>),
}

pub struct Cs {
    ready: bool,
    version: Vec<u8>,
    dispatch: Option<u64>,
    slot: Msg,
    turn: i32,
    net_state: NetState,
    pending: Option<Pending>,
    host_errors: HostErrors,
}

impl Default for Cs {
    fn default() -> Self {
        Self::new()
    }
}

impl Cs {
    pub fn new() -> Self {
        Cs {
            ready: false,
            version: Vec::new(),
            dispatch: None,
            slot: Msg::empty(),
            turn: K_GAME,
            net_state: NetState::Idle,
            pending: None,
            host_errors: HostErrors::new(),
        }
    }

    pub fn ready(&self) -> bool {
        self.ready
    }

    pub fn version(&self) -> String {
        String::from_utf8_lossy(&self.version).into_owned()
    }

    pub fn host_errors(&self) -> &HostErrors {
        &self.host_errors
    }

    pub fn init<H: Host + ?Sized>(&mut self, host: &mut H, dir: &str) -> Result<(), String> {
        if self.ready {
            return Ok(());
        }
        let why = self.boot(host, dir);
        if !why.is_empty() {
            return Err(why);
        }
        host.spawn_net_thread();
        self.ready = true;
        Ok(())
    }

    fn boot<H: Host + ?Sized>(&mut self, host: &mut H, dir: &str) -> String {
        let dotnet = host.dotnet_dir();
        let roots = dotnet_roots(host, &dotnet);
        let (fxr, root) = find_hostfxr(&roots, host);
        if fxr.is_empty() {
            return ERR_NO_DOTNET.to_string();
        }
        let Some(lib) = host.load_library(
            &fxr,
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
        ) else {
            return format!("cannot load {}", fxr);
        };
        let init = host.get_proc(lib, HOSTFXR_INIT);
        let get_delegate = host.get_proc(lib, HOSTFXR_GET_DELEGATE);
        let close = host.get_proc(lib, HOSTFXR_CLOSE);
        let set_errors = host.get_proc(lib, HOSTFXR_SET_ERROR_WRITER);
        let (Some(init), Some(get_delegate), Some(close)) = (init, get_delegate, close) else {
            return format!("{}{}", fxr, ERR_TOO_OLD);
        };
        if let Some(se) = set_errors {
            host.set_error_writer(se, true, &mut self.host_errors);
        }
        let config = format!("{}{}", dir, RUNTIME_CONFIG_FILE);
        let assembly = format!("{}{}", dir, ASSEMBLY_FILE);
        if !host.exists(&assembly) {
            return format!("the C# API is not there ({})", assembly);
        }
        let (rc, ctx) = host.fxr_init(init, &config, &root, &mut self.host_errors);
        if rc < 0 || ctx.is_none() {
            if let Some(c) = ctx {
                host.fxr_close(close, c);
            }
            let code = format!("0x{:08X}", rc as u32);
            let detail = if self.host_errors.is_empty() {
                ERR_RUNTIME_HINT.to_string()
            } else {
                self.host_errors.narrow()
            };
            return format!("the .NET runtime did not start ({}): {}", code, detail);
        }
        let ctx = ctx.unwrap_or(0);
        let load = host.fxr_get_delegate(
            get_delegate,
            ctx,
            HDT_LOAD_ASSEMBLY_AND_GET_FUNCTION_POINTER,
            &mut self.host_errors,
        );
        host.fxr_close(close, ctx);
        let Some(load) = load else {
            return ERR_NO_LOADER.to_string();
        };
        let init_fn = match host.load_api_fn(
            load,
            &assembly,
            GAME_TYPE,
            "Init",
            UNMANAGED_CALLERS_ONLY,
            &mut self.host_errors,
        ) {
            Some(f) => f,
            None => return api_mismatch(&assembly, &self.host_errors),
        };
        let dispatch = match host.load_api_fn(
            load,
            &assembly,
            GAME_TYPE,
            "Dispatch",
            UNMANAGED_CALLERS_ONLY,
            &mut self.host_errors,
        ) {
            Some(f) => f,
            None => return api_mismatch(&assembly, &self.host_errors),
        };
        self.dispatch = Some(dispatch);
        if let Some(se) = set_errors {
            host.set_error_writer(se, false, &mut self.host_errors);
        }
        if host.api_init(init_fn) != 0 {
            return ERR_INIT_FAILED.to_string();
        }
        let (rc, version) = host.api_dispatch(dispatch, &[b"hello"]);
        if rc != 0 {
            return format!(
                "the C# API did not answer: {}",
                String::from_utf8_lossy(&version)
            );
        }
        self.version = version;
        String::new()
    }
}

fn api_mismatch(assembly: &str, errors: &HostErrors) -> String {
    let mut s = format!("the C# API in {} does not match this vimp.asi", assembly);
    if !errors.is_empty() {
        s.push_str(": ");
        s.push_str(&errors.narrow());
    }
    s
}
impl Cs {
    fn give(&mut self, kind: i32, fields: Vec<Vec<u8>>, to: i32) {
        self.slot = Msg { kind, f: fields };
        self.turn = to;
    }

    fn take(&mut self) -> Msg {
        std::mem::replace(&mut self.slot, Msg::empty())
    }

    fn field(m: &Msg, i: usize) -> &[u8] {
        m.f.get(i).map(|v| v.as_slice()).unwrap_or(&[])
    }

    fn to_net_begin<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        fields: Vec<Vec<u8>>,
    ) -> Option<(bool, Vec<u8>)> {
        if !self.ready {
            return Some((false, ERR_NOT_RUNNING.as_bytes().to_vec()));
        }
        let what = if fields.len() > 1 {
            let mut w = Vec::new();
            w.extend_from_slice(&fields[1]);
            w.extend_from_slice(b": ");
            w.extend_from_slice(&fields[0]);
            w
        } else if !fields.is_empty() {
            fields[0].clone()
        } else {
            Vec::new()
        };
        self.give(K_CALL, fields, K_NET);
        let t0 = host.now_ms();
        self.pending = Some(Pending {
            what,
            t0,
            said: false,
        });
        None
    }

    fn to_net_resume<H: Host + ?Sized>(&mut self, host: &mut H) -> ToNetPoll {
        if self.pending.is_none() {
            return ToNetPoll::Waiting;
        }
        if self.turn != K_GAME {
            let mut fire = false;
            if let Some(p) = self.pending.as_ref() {
                if !p.said {
                    let now = host.now_ms();
                    if now.saturating_sub(p.t0) > K_TOO_LONG_MS {
                        fire = true;
                    }
                }
            }
            if fire {
                let what = {
                    let p = self.pending.as_mut().unwrap();
                    p.said = true;
                    String::from_utf8_lossy(&p.what).into_owned()
                };
                host.env_log(&format!(
                    "scripts: C# ({}) has run for more than 10 seconds; the game waits for it",
                    what
                ));
            }
            return ToNetPoll::Waiting;
        }
        let m = self.take();
        if m.kind == K_CALL {
            self.serve_on_game(host, m);
            return ToNetPoll::Waiting;
        }
        self.pending = None;
        ToNetPoll::Done(m.kind == K_REPLY, Self::field(&m, 0).to_vec())
    }

    fn apply_dispatch_step(&mut self, step: DispatchStep) {
        match step {
            DispatchStep::Done(rc, out) => {
                self.net_state = NetState::Idle;
                self.give(if rc == 0 { K_REPLY } else { K_FAIL }, vec![out], K_GAME);
            }
            DispatchStep::HostCall(fields) => {
                self.net_state = NetState::AwaitHostCall;
                self.give(K_CALL, fields, K_GAME);
            }
        }
    }

    fn net_step<H: Host + ?Sized>(&mut self, host: &mut H) -> bool {
        if self.net_state == NetState::AwaitHostCall {
            if self.turn != K_NET {
                return false;
            }
            let m = self.take();
            let ok = m.kind == K_REPLY;
            let out = Self::field(&m, 0).to_vec();
            let step = host.dispatch_continue(ok, &out);
            self.apply_dispatch_step(step);
            return true;
        }
        if self.turn != K_NET {
            return false;
        }
        let m = self.take();
        if m.kind != K_CALL {
            return true;
        }
        let dispatch = self.dispatch.unwrap_or(0);
        let step = host.dispatch_start(dispatch, &m.f);
        self.apply_dispatch_step(step);
        true
    }

    fn serve_on_game<H: Host + ?Sized>(&mut self, host: &mut H, m: Msg) {
        let res = Self::field(&m, 0).to_vec();
        let op = Self::field(&m, 1).to_vec();
        let a = Self::field(&m, 2).to_vec();
        let b = Self::field(&m, 3).to_vec();
        let payload = Self::field(&m, 4).to_vec();
        let mut out: Vec<u8> = Vec::new();
        let mut ok = true;
        let res_s = String::from_utf8_lossy(&res);
        let a_s = String::from_utf8_lossy(&a);
        if op.as_slice() == b"print" {
            host.env_print(&res_s, &a_s);
        } else if op.as_slice() == b"error" {
            host.env_error(&res_s, &a_s);
        } else if op.as_slice() == b"file" {
            let mut s = String::new();
            if host.env_file(&res_s, &a_s, &mut s) {
                out = s.into_bytes();
            } else {
                out.clear();
            }
        } else {
            let op_s = String::from_utf8_lossy(&op);
            let b_s = String::from_utf8_lossy(&b);
            let mut s = String::new();
            let got = host.env_lua(&res_s, &op_s, &a_s, &b_s, &payload, &mut s);
            out = s.into_bytes();
            ok = got;
        }
        self.give(if ok { K_REPLY } else { K_FAIL }, vec![out], K_NET);
    }

    fn to_net<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        fields: Vec<Vec<u8>>,
    ) -> (bool, Vec<u8>) {
        if let Some(done) = self.to_net_begin(host, fields) {
            return done;
        }
        loop {
            while self.net_step(host) {}
            match self.to_net_resume(host) {
                ToNetPoll::Done(ok, out) => return (ok, out),
                ToNetPoll::Waiting => {}
            }
        }
    }

    pub fn start<H: Host + ?Sized>(&mut self, host: &mut H, res: &str) -> String {
        let fields = vec![b"start".to_vec(), res.as_bytes().to_vec()];
        let (ok, out) = self.to_net(host, fields);
        if ok {
            String::new()
        } else {
            String::from_utf8_lossy(&out).into_owned()
        }
    }

    pub fn load<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        res: &str,
        file: &str,
        bytes: &[u8],
    ) -> String {
        let fields = vec![
            b"load".to_vec(),
            res.as_bytes().to_vec(),
            file.as_bytes().to_vec(),
            Vec::new(),
            bytes.to_vec(),
        ];
        let (ok, out) = self.to_net(host, fields);
        if ok {
            String::new()
        } else {
            String::from_utf8_lossy(&out).into_owned()
        }
    }

    pub fn stop<H: Host + ?Sized>(&mut self, host: &mut H, res: &str) {
        let fields = vec![b"stop".to_vec(), res.as_bytes().to_vec()];
        let (ok, out) = self.to_net(host, fields);
        if !ok {
            let line = format!("stop: {}", String::from_utf8_lossy(&out));
            host.env_print(res, &line);
        }
    }

    pub fn r#ref<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        res: &str,
        id: &str,
        src: &str,
        payload: &[u8],
        out: &mut String,
    ) -> bool {
        let fields = vec![
            b"ref".to_vec(),
            res.as_bytes().to_vec(),
            id.as_bytes().to_vec(),
            src.as_bytes().to_vec(),
            payload.to_vec(),
        ];
        let (ok, got) = self.to_net(host, fields);
        *out = String::from_utf8_lossy(&got).into_owned();
        ok
    }

    pub fn tick<H: Host + ?Sized>(&mut self, host: &mut H, res: &str) {
        let fields = vec![b"tick".to_vec(), res.as_bytes().to_vec()];
        let (ok, out) = self.to_net(host, fields);
        if !ok {
            let line = format!("tick: {}", String::from_utf8_lossy(&out));
            host.env_error(res, &line);
        }
    }
}

pub mod unavailable {
    use super::{NO_CSHARP, NO_CSHARP_WHY};

    pub const WHY: &str = NO_CSHARP_WHY;

    pub fn init() -> Result<(), String> {
        Err(WHY.to_string())
    }

    pub fn ready() -> bool {
        false
    }

    pub fn version() -> String {
        String::new()
    }

    pub fn start() -> String {
        NO_CSHARP.to_string()
    }

    pub fn load() -> String {
        NO_CSHARP.to_string()
    }

    pub fn stop() {}

    pub fn r#ref(out: &mut String) -> bool {
        *out = NO_CSHARP.to_string();
        false
    }

    pub fn tick() {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet, VecDeque};

    const DIR: &str = "C:\\vimp\\cs\\";
    const ASM: &str = "C:\\vimp\\cs\\CitizenFX.Core.Client.dll";
    const CFG: &str = "C:\\vimp\\cs\\CitizenFX.Core.Client.runtimeconfig.json";
    const DOTNET: &str = "C:\\dotnet";
    const FXR_DIR: &str = "C:\\dotnet\\host\\fxr";
    const FXR_VER: &str = "10.0.0";
    const FXR_DLL: &str = "C:\\dotnet\\host\\fxr\\10.0.0\\hostfxr.dll";
    const LIB: u64 = 0x100;
    const INIT: u64 = 0x101;
    const GET_DELEGATE: u64 = 0x102;
    const CLOSE: u64 = 0x103;
    const SET_ERRORS: u64 = 0x104;
    const CTX: u64 = 0x200;
    const LOAD: u64 = 0x300;
    const INIT_FN: u64 = 0x400;
    const DISPATCH_FN: u64 = 0x500;

    fn join_fields(fields: &[Vec<u8>]) -> String {
        fields
            .iter()
            .map(|f| String::from_utf8_lossy(f).into_owned())
            .collect::<Vec<_>>()
            .join("|")
    }

    fn join_refs(fields: &[&[u8]]) -> String {
        fields
            .iter()
            .map(|f| String::from_utf8_lossy(f).into_owned())
            .collect::<Vec<_>>()
            .join("|")
    }

    struct Mock {
        calls: Vec<String>,
        dotnet: String,
        env: BTreeMap<String, String>,
        registry: Option<String>,
        exists: BTreeSet<String>,
        dirs: BTreeMap<String, Vec<String>>,
        load_lib: Option<u64>,
        procs: BTreeMap<String, Option<u64>>,
        init_errors: Vec<String>,
        load_errors: Vec<String>,
        init_rc: i32,
        init_ctx: Option<u64>,
        delegate: Option<u64>,
        load_init: Option<u64>,
        load_dispatch: Option<u64>,
        api_init_rc: i32,
        hello_rc: i32,
        hello_out: Vec<u8>,
        dispatch_steps: VecDeque<DispatchStep>,
        dispatch_default: DispatchStep,
        dispatch_calls: Vec<Vec<Vec<u8>>>,
        continue_calls: Vec<(bool, Vec<u8>)>,
        lua_ok: bool,
        lua_out: String,
        file_ok: bool,
        file_out: String,
        prints: Vec<(String, String)>,
        errors_out: Vec<(String, String)>,
        logs: Vec<String>,
        now: u64,
        now_calls: usize,
        spawned: bool,
    }

    impl Mock {
        fn new() -> Self {
            let mut procs = BTreeMap::new();
            procs.insert(HOSTFXR_INIT.to_string(), Some(INIT));
            procs.insert(HOSTFXR_GET_DELEGATE.to_string(), Some(GET_DELEGATE));
            procs.insert(HOSTFXR_CLOSE.to_string(), Some(CLOSE));
            procs.insert(HOSTFXR_SET_ERROR_WRITER.to_string(), Some(SET_ERRORS));
            let mut dirs = BTreeMap::new();
            dirs.insert(FXR_DIR.to_string(), vec![FXR_VER.to_string()]);
            let mut exists = BTreeSet::new();
            exists.insert(FXR_DLL.to_string());
            exists.insert(ASM.to_string());
            Mock {
                calls: Vec::new(),
                dotnet: DOTNET.to_string(),
                env: BTreeMap::new(),
                registry: None,
                exists,
                dirs,
                load_lib: Some(LIB),
                procs,
                init_errors: Vec::new(),
                load_errors: Vec::new(),
                init_rc: 0,
                init_ctx: Some(CTX),
                delegate: Some(LOAD),
                load_init: Some(INIT_FN),
                load_dispatch: Some(DISPATCH_FN),
                api_init_rc: 0,
                hello_rc: 0,
                hello_out: b"10.0.0".to_vec(),
                dispatch_steps: VecDeque::new(),
                dispatch_default: DispatchStep::Done(0, Vec::new()),
                dispatch_calls: Vec::new(),
                continue_calls: Vec::new(),
                lua_ok: true,
                lua_out: String::new(),
                file_ok: true,
                file_out: String::new(),
                prints: Vec::new(),
                errors_out: Vec::new(),
                logs: Vec::new(),
                now: 0,
                now_calls: 0,
                spawned: false,
            }
        }

        fn booted() -> (Cs, Mock) {
            let mut m = Mock::new();
            let mut cs = Cs::new();
            cs.init(&mut m, DIR).unwrap();
            m.calls.clear();
            (cs, m)
        }
    }

    impl Host for Mock {
        fn dotnet_dir(&mut self) -> String {
            self.calls.push("dotnet_dir".to_string());
            self.dotnet.clone()
        }

        fn env_var(&mut self, name: &str) -> Option<String> {
            self.calls.push(format!("env_var:{}", name));
            self.env.get(name).cloned()
        }

        fn registry_install_location(&mut self) -> Option<String> {
            self.calls.push("registry".to_string());
            self.registry.clone()
        }

        fn exists(&mut self, path: &str) -> bool {
            self.calls.push(format!("exists:{}", path));
            self.exists.contains(path)
        }

        fn list_dir(&mut self, path: &str) -> Vec<String> {
            self.calls.push(format!("list_dir:{}", path));
            self.dirs.get(path).cloned().unwrap_or_default()
        }

        fn load_library(&mut self, path: &str, flags: u32) -> Option<u64> {
            self.calls
                .push(format!("load_library:{}:{}", path, flags));
            self.load_lib
        }

        fn get_proc(&mut self, lib: u64, name: &str) -> Option<u64> {
            self.calls.push(format!("get_proc:{}:{}", lib, name));
            self.procs.get(name).copied().flatten()
        }

        fn set_error_writer(&mut self, proc_handle: u64, enabled: bool, _errors: &mut HostErrors) {
            self.calls
                .push(format!("set_error_writer:{}:{}", proc_handle, enabled));
        }

        fn fxr_init(
            &mut self,
            init: u64,
            config: &str,
            dotnet_root: &str,
            errors: &mut HostErrors,
        ) -> (i32, Option<u64>) {
            self.calls
                .push(format!("fxr_init:{}:{}:{}", init, config, dotnet_root));
            for msg in &self.init_errors {
                errors.push(msg);
            }
            (self.init_rc, self.init_ctx)
        }

        fn fxr_get_delegate(
            &mut self,
            get_delegate: u64,
            ctx: u64,
            delegate_type: i32,
            _errors: &mut HostErrors,
        ) -> Option<u64> {
            self.calls.push(format!(
                "fxr_get_delegate:{}:{}:{}",
                get_delegate, ctx, delegate_type
            ));
            self.delegate
        }

        fn fxr_close(&mut self, close: u64, ctx: u64) {
            self.calls.push(format!("fxr_close:{}:{}", close, ctx));
        }

        fn load_api_fn(
            &mut self,
            load: u64,
            assembly: &str,
            type_name: &str,
            method: &str,
            delegate_type: i64,
            errors: &mut HostErrors,
        ) -> Option<u64> {
            self.calls.push(format!(
                "load_api_fn:{}:{}:{}:{}:{}",
                load, assembly, type_name, method, delegate_type
            ));
            let result = if method == "Init" {
                self.load_init
            } else if method == "Dispatch" {
                self.load_dispatch
            } else {
                None
            };
            if result.is_none() {
                for msg in &self.load_errors {
                    errors.push(msg);
                }
            }
            result
        }

        fn api_init(&mut self, init_fn: u64) -> i32 {
            self.calls.push(format!("api_init:{}", init_fn));
            self.api_init_rc
        }

        fn api_dispatch(&mut self, dispatch: u64, fields: &[&[u8]]) -> (i32, Vec<u8>) {
            self.calls
                .push(format!("api_dispatch:{}:{}", dispatch, join_refs(fields)));
            (self.hello_rc, self.hello_out.clone())
        }

        fn dispatch_start(&mut self, dispatch: u64, fields: &[Vec<u8>]) -> DispatchStep {
            self.calls
                .push(format!("dispatch_start:{}:{}", dispatch, join_fields(fields)));
            self.dispatch_calls.push(fields.to_vec());
            self.dispatch_steps
                .pop_front()
                .unwrap_or_else(|| self.dispatch_default.clone())
        }

        fn dispatch_continue(&mut self, host_call_ok: bool, out: &[u8]) -> DispatchStep {
            self.calls.push(format!(
                "dispatch_continue:{}:{}",
                host_call_ok,
                String::from_utf8_lossy(out)
            ));
            self.continue_calls
                .push((host_call_ok, out.to_vec()));
            self.dispatch_steps
                .pop_front()
                .unwrap_or_else(|| self.dispatch_default.clone())
        }

        fn env_lua(
            &mut self,
            res: &str,
            op: &str,
            a: &str,
            b: &str,
            payload: &[u8],
            out: &mut String,
        ) -> bool {
            self.calls.push(format!(
                "env_lua:{}:{}:{}:{}:{}",
                res,
                op,
                a,
                b,
                String::from_utf8_lossy(payload)
            ));
            *out = self.lua_out.clone();
            self.lua_ok
        }

        fn env_file(&mut self, res: &str, name: &str, out: &mut String) -> bool {
            self.calls.push(format!("env_file:{}:{}", res, name));
            *out = self.file_out.clone();
            self.file_ok
        }

        fn env_print(&mut self, res: &str, line: &str) {
            self.calls.push(format!("print:{}:{}", res, line));
            self.prints.push((res.to_string(), line.to_string()));
        }

        fn env_error(&mut self, res: &str, e: &str) {
            self.calls.push(format!("error:{}:{}", res, e));
            self.errors_out.push((res.to_string(), e.to_string()));
        }

        fn env_log(&mut self, line: &str) {
            self.calls.push(format!("log:{}", line));
            self.logs.push(line.to_string());
        }

        fn now_ms(&mut self) -> u64 {
            self.now_calls += 1;
            self.now
        }

        fn spawn_net_thread(&mut self) {
            self.calls.push("spawn_net_thread".to_string());
            self.spawned = true;
        }
    }

    #[test]
    fn version_compare_rules() {
        assert_eq!(version_parts("10.0.0"), [10, 0, 0, 1]);
        assert_eq!(version_parts("10.0.0-rc.1"), [10, 0, 0, 0]);
        assert_eq!(version_parts(""), [0, 0, 0, 1]);
        assert_eq!(version_parts("abc"), [0, 0, 0, 1]);
        assert_eq!(version_parts("1.2"), [1, 2, 0, 1]);
        assert_eq!(version_parts("1.2.3.4"), [1, 2, 3, 1]);
        assert_eq!(version_parts("1. 2.+3"), [1, 2, 3, 1]);
        assert_eq!(version_parts("1.-2"), [1, -2, 0, 0]);
        assert_eq!(version_parts("999999999999.0.0"), [i32::MAX, 0, 0, 1]);
        assert_eq!(version_parts("-999999999999.0"), [i32::MIN, 0, 0, 0]);
        assert_eq!(version_parts("2147483647.0.0"), [i32::MAX, 0, 0, 1]);
        assert_eq!(version_parts("2147483648.0.0"), [i32::MAX, 0, 0, 1]);
        assert_eq!(version_parts("-2147483648.0.0"), [i32::MIN, 0, 0, 0]);
        assert_eq!(version_parts("-2147483649.0.0"), [i32::MIN, 0, 0, 0]);
        assert!(newer("10.0.0", "9.0.0"));
        assert!(!newer("9.0.0", "10.0.0"));
        assert!(!newer("10.0.0", "10.0.0"));
        assert!(newer("10.0.0", "10.0.0-rc.1"));
        assert!(!newer("10.0.0-rc.1", "10.0.0"));
        assert!(!newer("10.0.0-rc.1", "10.0.0-preview"));
        assert!(newer("9.0.1", "9.0"));
        assert!(!newer("1.2.3.9", "1.2.3.1"));
        assert!(newer("9.0", "8.99.99"));
        assert!(newer("0.0.1", "0.0.0"));
    }

    #[test]
    fn win_join_rules() {
        assert_eq!(win_join("", "dotnet"), "dotnet");
        assert_eq!(win_join("C:\\dotnet", "host"), "C:\\dotnet\\host");
        assert_eq!(win_join("C:\\dotnet\\", "host"), "C:\\dotnet\\host");
        assert_eq!(win_join("C:/dotnet/", "host"), "C:/dotnet/host");
    }

    #[test]
    fn host_errors_cap_and_narrow() {
        let mut e = HostErrors::new();
        assert!(e.is_empty());
        assert_eq!(e.len(), 0);
        assert_eq!(e.narrow(), "");
        e.push("first");
        assert!(!e.is_empty());
        assert_eq!(e.len(), 6);
        assert_eq!(e.narrow(), "first ");
        e.push("sec\0ond");
        assert_eq!(e.narrow(), "first sec ");

        let mut capped = HostErrors::new();
        capped.push(&"a".repeat(3998));
        assert_eq!(capped.len(), 3999);
        capped.push("xyz");
        assert_eq!(capped.len(), 4003);
        assert!(capped.narrow().ends_with("xyz "));
        capped.push("ignored");
        assert_eq!(capped.len(), 4003);

        let mut over = HostErrors::new();
        over.push(&"b".repeat(4000));
        assert_eq!(over.len(), 4001);
        over.push("no");
        assert_eq!(over.len(), 4001);
    }

    #[test]
    fn dotnet_roots_order_and_env_length() {
        let mut m = Mock::new();
        m.env.insert("DOTNET_ROOT_X64".to_string(), "C:\\x64".to_string());
        m.env.insert("DOTNET_ROOT".to_string(), String::new());
        m.env
            .insert("ProgramFiles".to_string(), "C:\\Program Files".to_string());
        m.registry = Some("C:\\reg".to_string());
        let dotnet = m.dotnet_dir();
        m.calls.clear();
        let roots = dotnet_roots(&mut m, &dotnet);
        assert_eq!(
            roots,
            vec![
                "C:\\dotnet".to_string(),
                "C:\\x64".to_string(),
                "C:\\reg".to_string(),
                "C:\\Program Files\\dotnet".to_string(),
            ]
        );
        assert_eq!(
            m.calls,
            vec![
                "env_var:DOTNET_ROOT_X64".to_string(),
                "env_var:DOTNET_ROOT".to_string(),
                "registry".to_string(),
                "env_var:ProgramFiles".to_string(),
            ]
        );

        let mut m = Mock::new();
        m.dotnet = String::new();
        m.registry = None;
        m.env
            .insert("DOTNET_ROOT_X64".to_string(), "x".repeat(259));
        m.env
            .insert("DOTNET_ROOT".to_string(), "y".repeat(260));
        m.env
            .insert("ProgramFiles".to_string(), "z".repeat(258) + "\\");
        let dotnet = m.dotnet.clone();
        let roots = dotnet_roots(&mut m, &dotnet);
        assert_eq!(roots.len(), 2);
        assert_eq!(roots[0], "x".repeat(259));
        assert_eq!(roots[1], "z".repeat(258) + "\\dotnet");

        let mut m = Mock::new();
        m.dotnet = String::new();
        m.registry = None;
        m.env
            .insert("DOTNET_ROOT_X64".to_string(), "\u{1F600}".repeat(130));
        m.env
            .insert("DOTNET_ROOT".to_string(), "\u{1F600}".repeat(129));
        let dotnet = m.dotnet.clone();
        let roots = dotnet_roots(&mut m, &dotnet);
        assert_eq!(roots, vec!["\u{1F600}".repeat(129)]);
    }

    #[test]
    fn find_hostfxr_scans_roots_and_picks_newest() {
        let mut m = Mock::new();
        let root1 = "C:\\root1".to_string();
        let root2 = "C:\\root2".to_string();
        let fxr_dir = "C:\\root1\\host\\fxr";
        m.dirs.insert(
            fxr_dir.to_string(),
            vec![
                "9.0.0".to_string(),
                "10.0.0-rc.1".to_string(),
                "11.0.0".to_string(),
                "8.0.1".to_string(),
            ],
        );
        for v in ["9.0.0", "10.0.0-rc.1", "8.0.1"] {
            m.exists
                .insert(format!("{}\\{}\\hostfxr.dll", fxr_dir, v));
        }
        let roots = vec!["C:\\missing".to_string(), root1.clone(), root2.clone()];
        m.calls.clear();
        let (fxr, root) = find_hostfxr(&roots, &mut m);
        assert_eq!(fxr, "C:\\root1\\host\\fxr\\10.0.0-rc.1\\hostfxr.dll");
        assert_eq!(root, "C:\\root1");
        let expected_calls = vec![
            "list_dir:C:\\missing\\host\\fxr".to_string(),
            "list_dir:C:\\root1\\host\\fxr".to_string(),
            "exists:C:\\root1\\host\\fxr\\9.0.0\\hostfxr.dll".to_string(),
            "exists:C:\\root1\\host\\fxr\\10.0.0-rc.1\\hostfxr.dll".to_string(),
            "exists:C:\\root1\\host\\fxr\\11.0.0\\hostfxr.dll".to_string(),
            "exists:C:\\root1\\host\\fxr\\8.0.1\\hostfxr.dll".to_string(),
        ];
        assert_eq!(m.calls, expected_calls);

        m.dirs.insert(
            fxr_dir.to_string(),
            vec!["10.0.0-rc.1".to_string(), "10.0.0".to_string()],
        );
        m.exists
            .insert("C:\\root1\\host\\fxr\\10.0.0\\hostfxr.dll".to_string());
        let roots = vec![root1.clone(), root2.clone()];
        m.calls.clear();
        let (fxr, root) = find_hostfxr(&roots, &mut m);
        assert_eq!(fxr, "C:\\root1\\host\\fxr\\10.0.0\\hostfxr.dll");
        assert_eq!(root, "C:\\root1");
        assert_eq!(
            m.calls,
            vec![
                "list_dir:C:\\root1\\host\\fxr".to_string(),
                "exists:C:\\root1\\host\\fxr\\10.0.0-rc.1\\hostfxr.dll".to_string(),
                "exists:C:\\root1\\host\\fxr\\10.0.0\\hostfxr.dll".to_string(),
            ]
        );
    }

    #[test]
    fn find_hostfxr_equal_keeps_first_and_stops_at_first_root() {
        let mut m = Mock::new();
        let fxr_dir = "C:\\root1\\host\\fxr";
        m.dirs.insert(
            fxr_dir.to_string(),
            vec!["10.0.0".to_string(), "10.0.0".to_string()],
        );
        m.exists
            .insert("C:\\root1\\host\\fxr\\10.0.0\\hostfxr.dll".to_string());
        let roots = vec!["C:\\root1".to_string(), "C:\\root2".to_string()];
        m.calls.clear();
        let (fxr, root) = find_hostfxr(&roots, &mut m);
        assert_eq!(fxr, "C:\\root1\\host\\fxr\\10.0.0\\hostfxr.dll");
        assert_eq!(root, "C:\\root1");
        assert!(!m.calls.iter().any(|c| c.contains("root2")));
        assert_eq!(
            m.calls,
            vec![
                "list_dir:C:\\root1\\host\\fxr".to_string(),
                "exists:C:\\root1\\host\\fxr\\10.0.0\\hostfxr.dll".to_string(),
                "exists:C:\\root1\\host\\fxr\\10.0.0\\hostfxr.dll".to_string(),
            ]
        );
    }

    #[test]
    fn boot_missing_dotnet_and_library_errors() {
        let mut m = Mock::new();
        m.dotnet = String::new();
        let mut cs = Cs::new();
        assert_eq!(cs.init(&mut m, DIR), Err(ERR_NO_DOTNET.to_string()));
        assert!(!cs.ready());
        assert!(!m.spawned);
        assert_eq!(cs.version(), "");
        assert_eq!(
            m.calls,
            vec![
                "dotnet_dir".to_string(),
                "env_var:DOTNET_ROOT_X64".to_string(),
                "env_var:DOTNET_ROOT".to_string(),
                "registry".to_string(),
                "env_var:ProgramFiles".to_string(),
            ]
        );

        let mut m = Mock::new();
        m.load_lib = None;
        let mut cs = Cs::new();
        assert_eq!(
            cs.init(&mut m, DIR),
            Err(format!("cannot load {}", FXR_DLL))
        );
        assert!(!cs.ready());
        assert_eq!(
            m.calls.last().map(|s| s.as_str()),
            Some("load_library:C:\\dotnet\\host\\fxr\\10.0.0\\hostfxr.dll:4352")
        );
        assert!(!m.calls.iter().any(|c| c.starts_with("get_proc")));

        for missing in [HOSTFXR_INIT, HOSTFXR_GET_DELEGATE, HOSTFXR_CLOSE] {
            let mut m = Mock::new();
            m.procs.insert(missing.to_string(), None);
            let mut cs = Cs::new();
            assert_eq!(
                cs.init(&mut m, DIR),
                Err(format!("{}{}", FXR_DLL, ERR_TOO_OLD))
            );
            assert!(!cs.ready());
            let procs: Vec<&String> = m
                .calls
                .iter()
                .filter(|c| c.starts_with("get_proc:"))
                .collect();
            assert_eq!(procs.len(), 4);
            assert_eq!(procs[0], "get_proc:256:hostfxr_initialize_for_runtime_config");
            assert_eq!(procs[1], "get_proc:256:hostfxr_get_runtime_delegate");
            assert_eq!(procs[2], "get_proc:256:hostfxr_close");
            assert_eq!(procs[3], "get_proc:256:hostfxr_set_error_writer");
            assert!(!m.calls.iter().any(|c| c.starts_with("set_error_writer")));
        }
    }

    #[test]
    fn boot_assembly_and_runtime_start_errors() {
        let mut m = Mock::new();
        m.exists.remove(ASM);
        let mut cs = Cs::new();
        assert_eq!(
            cs.init(&mut m, DIR),
            Err(format!("the C# API is not there ({})", ASM))
        );
        assert_eq!(
            m.calls,
            vec![
                "dotnet_dir".to_string(),
                "env_var:DOTNET_ROOT_X64".to_string(),
                "env_var:DOTNET_ROOT".to_string(),
                "registry".to_string(),
                "env_var:ProgramFiles".to_string(),
                "list_dir:C:\\dotnet\\host\\fxr".to_string(),
                "exists:C:\\dotnet\\host\\fxr\\10.0.0\\hostfxr.dll".to_string(),
                "load_library:C:\\dotnet\\host\\fxr\\10.0.0\\hostfxr.dll:4352".to_string(),
                "get_proc:256:hostfxr_initialize_for_runtime_config".to_string(),
                "get_proc:256:hostfxr_get_runtime_delegate".to_string(),
                "get_proc:256:hostfxr_close".to_string(),
                "get_proc:256:hostfxr_set_error_writer".to_string(),
                "set_error_writer:260:true".to_string(),
                format!("exists:{}", ASM),
            ]
        );
        assert!(!m.calls.iter().any(|c| c.starts_with("fxr_init")));

        let mut m = Mock::new();
        m.init_rc = 0x80008083u32 as i32;
        m.init_ctx = Some(0x999);
        m.init_errors = vec!["boom".to_string(), "bad".to_string()];
        let mut cs = Cs::new();
        assert_eq!(
            cs.init(&mut m, DIR),
            Err(
                "the .NET runtime did not start (0x80008083): boom bad ".to_string()
            )
        );
        assert!(m.calls.contains(&"fxr_close:259:2457".to_string()));
        assert!(!m.calls.iter().any(|c| c.starts_with("fxr_get_delegate")));
        assert!(!m.calls.iter().any(|c| c.contains("set_error_writer:260:false")));
        assert!(!cs.ready());

        let mut m = Mock::new();
        m.init_rc = 0;
        m.init_ctx = None;
        let mut cs = Cs::new();
        assert_eq!(
            cs.init(&mut m, DIR),
            Err(format!(
                "the .NET runtime did not start (0x00000000): {}",
                ERR_RUNTIME_HINT
            ))
        );
        assert!(!m.calls.iter().any(|c| c.starts_with("fxr_close")));
        assert!(!m.calls.iter().any(|c| c.contains("set_error_writer:260:false")));
        assert!(!cs.ready());

        let mut m = Mock::new();
        m.init_rc = 7;
        let mut cs = Cs::new();
        assert_eq!(cs.init(&mut m, DIR), Ok(()));
        assert!(cs.ready());
    }

    #[test]
    fn boot_delegate_and_api_load_errors() {
        let mut m = Mock::new();
        m.delegate = None;
        let mut cs = Cs::new();
        assert_eq!(cs.init(&mut m, DIR), Err(ERR_NO_LOADER.to_string()));
        assert!(m
            .calls
            .contains(&"fxr_get_delegate:258:512:5".to_string()));
        assert!(m.calls.contains(&"fxr_close:259:512".to_string()));
        assert!(!m.calls.iter().any(|c| c.starts_with("load_api_fn")));
        assert!(!m.calls.iter().any(|c| c.contains("set_error_writer:260:false")));
        assert!(!cs.ready());

        let mut m = Mock::new();
        m.load_init = None;
        let mut cs = Cs::new();
        assert_eq!(
            cs.init(&mut m, DIR),
            Err(format!(
                "the C# API in {} does not match this vimp.asi",
                ASM
            ))
        );
        let loads: Vec<&String> = m
            .calls
            .iter()
            .filter(|c| c.starts_with("load_api_fn:"))
            .collect();
        assert_eq!(loads.len(), 1);
        assert!(loads[0].contains(":Init:-1"));
        assert!(!m.calls.iter().any(|c| c.contains(":Dispatch:")));
        assert!(!m.calls.iter().any(|c| c.contains("set_error_writer:260:false")));
        assert!(!m.calls.iter().any(|c| c.starts_with("api_init")));
        assert!(!cs.ready());

        let mut m = Mock::new();
        m.load_dispatch = None;
        m.load_errors = vec!["oops".to_string()];
        let mut cs = Cs::new();
        assert_eq!(
            cs.init(&mut m, DIR),
            Err(format!(
                "the C# API in {} does not match this vimp.asi: oops ",
                ASM
            ))
        );
        let loads: Vec<&String> = m
            .calls
            .iter()
            .filter(|c| c.starts_with("load_api_fn:"))
            .collect();
        assert_eq!(loads.len(), 2);
        assert_eq!(
            loads[0],
            "load_api_fn:768:C:\\vimp\\cs\\CitizenFX.Core.Client.dll:Vimp.Host.Game, CitizenFX.Core.Client:Init:-1"
        );
        assert_eq!(
            loads[1],
            "load_api_fn:768:C:\\vimp\\cs\\CitizenFX.Core.Client.dll:Vimp.Host.Game, CitizenFX.Core.Client:Dispatch:-1"
        );
        assert!(!m.calls.iter().any(|c| c.contains("set_error_writer:260:false")));
        assert!(!m.calls.iter().any(|c| c.starts_with("api_init")));
    }

    #[test]
    fn boot_success_order_and_init_guards() {
        let mut m = Mock::new();
        let mut cs = Cs::new();
        assert_eq!(cs.init(&mut m, DIR), Ok(()));
        assert!(cs.ready());
        assert_eq!(cs.version(), "10.0.0");
        assert!(m.spawned);
        assert_eq!(
            m.calls,
            vec![
                "dotnet_dir".to_string(),
                "env_var:DOTNET_ROOT_X64".to_string(),
                "env_var:DOTNET_ROOT".to_string(),
                "registry".to_string(),
                "env_var:ProgramFiles".to_string(),
                "list_dir:C:\\dotnet\\host\\fxr".to_string(),
                "exists:C:\\dotnet\\host\\fxr\\10.0.0\\hostfxr.dll".to_string(),
                "load_library:C:\\dotnet\\host\\fxr\\10.0.0\\hostfxr.dll:4352".to_string(),
                "get_proc:256:hostfxr_initialize_for_runtime_config".to_string(),
                "get_proc:256:hostfxr_get_runtime_delegate".to_string(),
                "get_proc:256:hostfxr_close".to_string(),
                "get_proc:256:hostfxr_set_error_writer".to_string(),
                "set_error_writer:260:true".to_string(),
                format!("exists:{}", ASM),
                format!(
                    "fxr_init:257:{}:{}",
                    CFG, DOTNET
                ),
                "fxr_get_delegate:258:512:5".to_string(),
                "fxr_close:259:512".to_string(),
                format!(
                    "load_api_fn:768:{}:{}:{}:{}",
                    ASM, GAME_TYPE, "Init", UNMANAGED_CALLERS_ONLY
                ),
                format!(
                    "load_api_fn:768:{}:{}:{}:{}",
                    ASM, GAME_TYPE, "Dispatch", UNMANAGED_CALLERS_ONLY
                ),
                "set_error_writer:260:false".to_string(),
                "api_init:1024".to_string(),
                "api_dispatch:1280:hello".to_string(),
                "spawn_net_thread".to_string(),
            ]
        );

        m.calls.clear();
        m.spawned = false;
        assert_eq!(cs.init(&mut m, DIR), Ok(()));
        assert!(m.calls.is_empty());
        assert!(!m.spawned);
        assert_eq!(cs.version(), "10.0.0");
    }

    #[test]
    fn boot_api_init_hello_failures_optional_error_writer_and_retry_history() {
        let mut m = Mock::new();
        m.api_init_rc = 1;
        let mut cs = Cs::new();
        assert_eq!(cs.init(&mut m, DIR), Err(ERR_INIT_FAILED.to_string()));
        assert!(!cs.ready());
        assert_eq!(cs.version(), "");
        assert!(!m.spawned);
        assert!(!m.calls.iter().any(|c| c.starts_with("api_dispatch")));
        let init_at = m.calls.iter().position(|c| c == "api_init:1024").unwrap();
        let off_at = m
            .calls
            .iter()
            .position(|c| c == "set_error_writer:260:false")
            .unwrap();
        assert!(off_at < init_at);

        let mut m = Mock::new();
        m.hello_rc = 2;
        m.hello_out = b"bad hello".to_vec();
        let mut cs = Cs::new();
        assert_eq!(
            cs.init(&mut m, DIR),
            Err("the C# API did not answer: bad hello".to_string())
        );
        assert!(!cs.ready());
        assert_eq!(cs.version(), "");
        assert!(!m.spawned);

        let mut m = Mock::new();
        m.procs.insert(HOSTFXR_SET_ERROR_WRITER.to_string(), None);
        let mut cs = Cs::new();
        assert_eq!(cs.init(&mut m, DIR), Ok(()));
        assert!(!m
            .calls
            .iter()
            .any(|c| c.starts_with("set_error_writer:")));
        assert!(cs.ready());
        assert_eq!(cs.version(), "10.0.0");

        let mut m = Mock::new();
        m.init_rc = -1;
        m.init_errors = vec!["first".to_string()];
        let mut cs = Cs::new();
        assert_eq!(
            cs.init(&mut m, DIR),
            Err("the .NET runtime did not start (0xFFFFFFFF): first ".to_string())
        );
        m.init_rc = 0;
        m.init_errors = vec!["second".to_string()];
        m.load_dispatch = None;
        assert_eq!(
            cs.init(&mut m, DIR),
            Err(format!(
                "the C# API in {} does not match this vimp.asi: first second ",
                ASM
            ))
        );
        assert!(cs.host_errors().narrow() == "first second ");
    }

    #[test]
    fn serve_on_game_ops_and_replies() {
        let mut cs = Cs::new();
        let mut m = Mock::new();

        cs.serve_on_game(
            &mut m,
            Msg {
                kind: K_CALL,
                f: vec![
                    b"res".to_vec(),
                    b"print".to_vec(),
                    b"hello".to_vec(),
                ],
            },
        );
        assert_eq!(m.prints, vec![("res".to_string(), "hello".to_string())]);
        assert_eq!(cs.turn, K_NET);
        let got = cs.take();
        assert_eq!(got.kind, K_REPLY);
        assert_eq!(got.f, vec![Vec::<u8>::new()]);

        cs.serve_on_game(
            &mut m,
            Msg {
                kind: K_CALL,
                f: vec![b"r2".to_vec(), b"error".to_vec(), b"oops".to_vec()],
            },
        );
        assert_eq!(
            m.errors_out,
            vec![("r2".to_string(), "oops".to_string())]
        );
        let got = cs.take();
        assert_eq!(got.kind, K_REPLY);
        assert_eq!(got.f, vec![Vec::<u8>::new()]);

        m.file_ok = true;
        m.file_out = "file-body".to_string();
        cs.serve_on_game(
            &mut m,
            Msg {
                kind: K_CALL,
                f: vec![
                    b"r".to_vec(),
                    b"file".to_vec(),
                    b"name.txt".to_vec(),
                    b"ignored".to_vec(),
                ],
            },
        );
        let got = cs.take();
        assert_eq!(got.kind, K_REPLY);
        assert_eq!(got.f, vec![b"file-body".to_vec()]);

        m.file_ok = false;
        m.file_out = "ignored".to_string();
        cs.serve_on_game(
            &mut m,
            Msg {
                kind: K_CALL,
                f: vec![b"r".to_vec(), b"file".to_vec(), b"bad.txt".to_vec()],
            },
        );
        let got = cs.take();
        assert_eq!(got.kind, K_REPLY);
        assert_eq!(got.f, vec![Vec::<u8>::new()]);

        m.lua_ok = true;
        m.lua_out = "lua-ok".to_string();
        cs.serve_on_game(
            &mut m,
            Msg {
                kind: K_CALL,
                f: vec![
                    b"r".to_vec(),
                    b"call".to_vec(),
                    b"a".to_vec(),
                    b"b".to_vec(),
                    b"pay".to_vec(),
                ],
            },
        );
        let got = cs.take();
        assert_eq!(got.kind, K_REPLY);
        assert_eq!(got.f, vec![b"lua-ok".to_vec()]);
        assert!(m.calls.iter().any(|c| c == "env_lua:r:call:a:b:pay"));

        m.lua_ok = false;
        m.lua_out = "partial".to_string();
        cs.serve_on_game(
            &mut m,
            Msg {
                kind: K_CALL,
                f: vec![b"r".to_vec(), b"call".to_vec()],
            },
        );
        let got = cs.take();
        assert_eq!(got.kind, K_FAIL);
        assert_eq!(got.f, vec![b"partial".to_vec()]);
        assert!(m.calls.iter().any(|c| c == "env_lua:r:call:::"));

        m.lua_out = String::new();
        cs.serve_on_game(&mut m, Msg { kind: K_CALL, f: vec![] });
        let got = cs.take();
        assert_eq!(got.kind, K_FAIL);
        assert_eq!(got.f, vec![Vec::<u8>::new()]);
        assert_eq!(cs.turn, K_NET);
    }

    #[test]
    fn to_net_not_ready_fallbacks_and_timeout_log() {
        let mut cs = Cs::new();
        let mut m = Mock::new();
        assert_eq!(cs.start(&mut m, "r"), ERR_NOT_RUNNING);
        assert_eq!(cs.load(&mut m, "r", "f", b"bytes"), ERR_NOT_RUNNING);
        let mut out = "old".to_string();
        assert!(!cs.r#ref(&mut m, "r", "id", "src", b"p", &mut out));
        assert_eq!(out, ERR_NOT_RUNNING);
        cs.stop(&mut m, "myres");
        cs.tick(&mut m, "myres");
        assert_eq!(
            m.prints,
            vec![("myres".to_string(), "stop: C# is not running here".to_string())]
        );
        assert_eq!(
            m.errors_out,
            vec![("myres".to_string(), "tick: C# is not running here".to_string())]
        );
        assert_eq!(m.now_calls, 0);
        assert!(m.dispatch_calls.is_empty());

        let (mut cs, mut m) = Mock::booted();
        m.calls.clear();
        let started = cs.to_net_begin(
            &mut m,
            vec![b"start".to_vec(), b"alpha".to_vec()],
        );
        assert!(started.is_none());
        assert_eq!(m.now_calls, 1);
        assert_eq!(cs.turn, K_NET);
        assert_eq!(cs.slot.kind, K_CALL);
        assert_eq!(
            cs.slot.f,
            vec![b"start".to_vec(), b"alpha".to_vec()]
        );
        m.now = 10_000;
        assert_eq!(cs.to_net_resume(&mut m), ToNetPoll::Waiting);
        assert!(m.logs.is_empty());
        m.now = 10_001;
        assert_eq!(cs.to_net_resume(&mut m), ToNetPoll::Waiting);
        assert_eq!(
            m.logs,
            vec!["scripts: C# (alpha: start) has run for more than 10 seconds; the game waits for it".to_string()]
        );
        assert_eq!(ERR_SLOW_LOG.replace("{}", "alpha: start"), m.logs[0]);
        let now_calls = m.now_calls;
        m.now = 50_000;
        assert_eq!(cs.to_net_resume(&mut m), ToNetPoll::Waiting);
        assert_eq!(m.now_calls, now_calls);
        assert_eq!(m.logs.len(), 1);
        m.dispatch_steps
            .push_back(DispatchStep::Done(0, b"ok".to_vec()));
        assert!(cs.net_step(&mut m));
        assert_eq!(cs.turn, K_GAME);
        assert_eq!(
            cs.to_net_resume(&mut m),
            ToNetPoll::Done(true, b"ok".to_vec())
        );
        assert!(cs.pending.is_none());

        let (mut cs, mut m) = Mock::booted();
        cs.to_net_begin(&mut m, vec![b"solo".to_vec()]);
        m.now = 10_001;
        assert_eq!(cs.to_net_resume(&mut m), ToNetPoll::Waiting);
        assert_eq!(
            m.logs,
            vec![
                "scripts: C# (solo) has run for more than 10 seconds; the game waits for it"
                    .to_string()
            ]
        );
        let (mut cs, mut m) = Mock::booted();
        cs.to_net_begin(&mut m, Vec::new());
        m.now = 10_001;
        assert_eq!(cs.to_net_resume(&mut m), ToNetPoll::Waiting);
        assert_eq!(
            m.logs,
            vec![
                "scripts: C# () has run for more than 10 seconds; the game waits for it"
                    .to_string()
            ]
        );
    }

    #[test]
    fn wrapper_fields_success_and_failures() {
        let (mut cs, mut m) = Mock::booted();

        m.dispatch_default = DispatchStep::Done(0, Vec::new());
        assert_eq!(cs.start(&mut m, "res"), "");
        assert_eq!(
            m.dispatch_calls.last().unwrap(),
            &vec![b"start".to_vec(), b"res".to_vec()]
        );

        m.dispatch_default = DispatchStep::Done(1, b"nope".to_vec());
        assert_eq!(cs.start(&mut m, "res"), "nope");

        m.dispatch_default = DispatchStep::Done(0, b"ignored".to_vec());
        assert_eq!(cs.load(&mut m, "res", "file.lua", b"bin\x00ary"), "");
        assert_eq!(
            m.dispatch_calls.last().unwrap(),
            &vec![
                b"load".to_vec(),
                b"res".to_vec(),
                b"file.lua".to_vec(),
                Vec::new(),
                b"bin\x00ary".to_vec()
            ]
        );

        m.dispatch_default = DispatchStep::Done(1, b"loaderr".to_vec());
        assert_eq!(cs.load(&mut m, "res", "f", b""), "loaderr");
        assert_eq!(
            m.dispatch_calls.last().unwrap(),
            &vec![
                b"load".to_vec(),
                b"res".to_vec(),
                b"f".to_vec(),
                Vec::new(),
                Vec::new()
            ]
        );

        m.prints.clear();
        m.dispatch_default = DispatchStep::Done(0, b"x".to_vec());
        cs.stop(&mut m, "rstop");
        assert!(m.prints.is_empty());
        assert_eq!(
            m.dispatch_calls.last().unwrap(),
            &vec![b"stop".to_vec(), b"rstop".to_vec()]
        );

        m.dispatch_default = DispatchStep::Done(2, b"badstop".to_vec());
        cs.stop(&mut m, "rstop");
        assert_eq!(
            m.prints.last(),
            Some(&("rstop".to_string(), "stop: badstop".to_string()))
        );

        m.dispatch_default = DispatchStep::Done(0, b"refout".to_vec());
        let mut out = String::new();
        assert!(cs.r#ref(&mut m, "rr", "id1", "src1", b"payload\x00", &mut out));
        assert_eq!(out, "refout");
        assert_eq!(
            m.dispatch_calls.last().unwrap(),
            &vec![
                b"ref".to_vec(),
                b"rr".to_vec(),
                b"id1".to_vec(),
                b"src1".to_vec(),
                b"payload\x00".to_vec()
            ]
        );

        m.dispatch_default = DispatchStep::Done(1, b"referr".to_vec());
        out = "old".to_string();
        assert!(!cs.r#ref(&mut m, "rr", "id1", "src1", b"", &mut out));
        assert_eq!(out, "referr");

        m.errors_out.clear();
        m.dispatch_default = DispatchStep::Done(0, b"ignored".to_vec());
        cs.tick(&mut m, "rtick");
        assert!(m.errors_out.is_empty());
        assert_eq!(
            m.dispatch_calls.last().unwrap(),
            &vec![b"tick".to_vec(), b"rtick".to_vec()]
        );

        m.dispatch_default = DispatchStep::Done(3, b"tickbad".to_vec());
        cs.tick(&mut m, "rtick");
        assert_eq!(
            m.errors_out.last(),
            Some(&("rtick".to_string(), "tick: tickbad".to_string()))
        );
    }

    #[test]
    fn dispatch_callbacks_roundtrip_and_failure_paths() {
        let (mut cs, mut m) = Mock::booted();
        m.dispatch_steps.push_back(DispatchStep::HostCall(vec![
            b"res".to_vec(),
            b"op".to_vec(),
            b"a".to_vec(),
            b"b".to_vec(),
            b"pay".to_vec(),
        ]));
        m.dispatch_steps
            .push_back(DispatchStep::Done(0, b"final".to_vec()));
        m.lua_ok = true;
        m.lua_out = "lua-out".to_string();
        let started = cs.to_net_begin(
            &mut m,
            vec![
                b"ref".to_vec(),
                b"res".to_vec(),
                b"id".to_vec(),
                b"src".to_vec(),
                b"p".to_vec(),
            ],
        );
        assert!(started.is_none());
        m.calls.clear();
        assert!(cs.net_step(&mut m));
        assert_eq!(cs.turn, K_GAME);
        assert_eq!(cs.slot.kind, K_CALL);
        assert_eq!(
            cs.slot.f,
            vec![
                b"res".to_vec(),
                b"op".to_vec(),
                b"a".to_vec(),
                b"b".to_vec(),
                b"pay".to_vec()
            ]
        );
        assert_eq!(cs.net_state, NetState::AwaitHostCall);
        assert_eq!(cs.to_net_resume(&mut m), ToNetPoll::Waiting);
        assert_eq!(
            m.calls,
            vec![
                "dispatch_start:1280:ref|res|id|src|p".to_string(),
                "env_lua:res:op:a:b:pay".to_string(),
            ]
        );
        assert_eq!(cs.turn, K_NET);
        assert_eq!(cs.slot.kind, K_REPLY);
        assert_eq!(cs.slot.f, vec![b"lua-out".to_vec()]);
        assert!(cs.net_step(&mut m));
        assert_eq!(m.continue_calls, vec![(true, b"lua-out".to_vec())]);
        assert_eq!(cs.turn, K_GAME);
        assert_eq!(cs.slot.kind, K_REPLY);
        assert_eq!(cs.slot.f, vec![b"final".to_vec()]);
        assert_eq!(cs.net_state, NetState::Idle);
        assert!(!cs.net_step(&mut m));
        assert_eq!(
            cs.to_net_resume(&mut m),
            ToNetPoll::Done(true, b"final".to_vec())
        );
        assert!(cs.pending.is_none());

        let (mut cs, mut m) = Mock::booted();
        m.dispatch_steps.push_back(DispatchStep::HostCall(vec![
            b"r".to_vec(),
            b"print".to_vec(),
            b"one".to_vec(),
        ]));
        m.dispatch_steps.push_back(DispatchStep::HostCall(vec![
            b"r".to_vec(),
            b"luaop".to_vec(),
            b"a".to_vec(),
            b"b".to_vec(),
            b"pay".to_vec(),
        ]));
        m.dispatch_steps
            .push_back(DispatchStep::Done(3, b"dispatch-fail".to_vec()));
        m.lua_ok = false;
        m.lua_out = "lua-err".to_string();
        m.prints.clear();
        let mut out = String::new();
        assert!(!cs.r#ref(&mut m, "rr", "id", "src", b"p", &mut out));
        assert_eq!(out, "dispatch-fail");
        assert_eq!(m.prints, vec![("r".to_string(), "one".to_string())]);
        assert_eq!(
            m.continue_calls,
            vec![
                (true, Vec::<u8>::new()),
                (false, b"lua-err".to_vec())
            ]
        );

        let (mut cs, mut m) = Mock::booted();
        m.calls.clear();
        cs.slot = Msg {
            kind: 77,
            f: vec![b"x".to_vec()],
        };
        cs.turn = K_NET;
        assert!(cs.net_step(&mut m));
        assert!(m.calls.is_empty());
        assert!(cs.slot.f.is_empty());
        assert_eq!(cs.slot.kind, 0);
    }

    #[test]
    fn unavailable_build_fallbacks() {
        assert_eq!(unavailable::WHY, NO_CSHARP_WHY);
        assert_eq!(
            unavailable::init(),
            Err(NO_CSHARP_WHY.to_string())
        );
        assert!(!unavailable::ready());
        assert_eq!(unavailable::version(), "");
        assert_eq!(unavailable::start(), NO_CSHARP);
        assert_eq!(unavailable::load(), NO_CSHARP);
        unavailable::stop();
        let mut out = String::new();
        assert!(!unavailable::r#ref(&mut out));
        assert_eq!(out, NO_CSHARP);
        unavailable::tick();
    }
}
