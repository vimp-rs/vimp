use std::collections::{BTreeMap, BTreeSet};

pub const K_TOO_LONG_MS: u64 = 10_000;
pub const K_HEAP_LIMIT: usize = 1024 << 20;
pub const K_PLATFORM_THREADS: usize = 2;
pub const K_WATCH_SLEEP_MS: u64 = 500;
pub const K_NEAR_HEAP_GROWTH: usize = 64 << 20;
pub const K_STACK_MARGIN: usize = 256 * 1024;
pub const ERROR_MOD_NOT_FOUND: u32 = 2;
pub const LOAD_WITH_ALTERED_SEARCH_PATH: u32 = 0x8;
pub const K_DLLS: [&str; 2] = ["v8.dll", "v8_libplatform.dll"];
pub const K_API_FNS: [&str; 5] = ["start", "stop", "ref", "tick", "native"];
pub const K_JS_API_NAME: &str = "vimp/js_api.js";
pub const K_JS_CLIENT_NAME: &str = "vimp/js_client.js";
pub const K_ICU_FILE: &str = "icudtl.dat";
pub const ERR_NOT_RUNNING: &str = "JavaScript is not running";
pub const ERR_DID_NOT_START: &str = "its JavaScript did not start";
pub const ERR_CLIENT_NO_API: &str = "vimp/js_client.js gave no API";
pub const ERR_CLIENT_NO_FN: &str = "vimp/js_client.js has no ";
pub const NO_JS: &str = "JavaScript is not in this vimp.asi";
pub const NO_JS_WHY: &str = "this vimp.asi was built without it (VIMP_JS)";
pub const K_UNHANDLED_PREFIX: &str = "[js] unhandled promise rejection: ";
pub const K_STOPPED: &str = "stopped: it ran for more than 10 seconds";
pub const K_JS_API_SRC: &str = include_str!("../../server/src/js_api.js");
pub const K_JS_CLIENT_SRC: &str = include_str!("../../client/js_client.js");

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ErrorReport {
    pub terminated: bool,
    pub stack: Option<String>,
    pub exception: Option<String>,
    pub has_message: bool,
    pub script_name: Option<String>,
    pub line: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunResult {
    Value(u64),
    TooBig,
    Failed(ErrorReport),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallResult {
    Empty,
    Value(u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiCall {
    pub result: CallResult,
    pub error: ErrorReport,
}

impl ApiCall {
    pub fn empty() -> Self {
        ApiCall {
            result: CallResult::Empty,
            error: ErrorReport::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejected {
    pub promise: u64,
    pub res: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RejectValue {
    Empty,
    Object {
        stack: Option<String>,
        fallback: String,
    },
    Plain(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RejectMessage {
    NoHandler {
        promise: u64,
        value: RejectValue,
    },
    HandlerAdded {
        promise: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostCallOutcome {
    ReturnBytes(Vec<u8>),
    Throw(String),
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LazyNative {
    NotIntercepted,
    Handled(u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Res {
    pub ctx: u64,
    pub missing: BTreeSet<String>,
}

pub trait Host {
    fn env_lua(
        &mut self,
        res: &str,
        op: &str,
        a: &str,
        b: &str,
        payload: &[u8],
        out: &mut Vec<u8>,
    ) -> bool;
    fn env_print(&mut self, res: &str, line: &str);
    fn env_error(&mut self, res: &str, e: &str);
    fn env_log(&mut self, line: &str);
    fn has_lua(&self) -> bool {
        true
    }
    fn has_print(&self) -> bool {
        true
    }
    fn has_error(&self) -> bool {
        true
    }
    fn has_log(&self) -> bool {
        true
    }
    fn load_library(&mut self, path: &str, flags: u32) -> Result<(), u32>;
    fn file_attributes_valid(&mut self, dir: &str) -> bool;
    fn initialize_icu(&mut self, path: &str) -> bool;
    fn initialize_platform(&mut self, threads: usize);
    fn initialize_v8(&mut self) -> bool;
    fn create_isolate(&mut self, heap_limit: usize) -> u64;
    fn create_host_context(&mut self, iso: u64) -> u64;
    fn run_script(&mut self, ctx: u64, name: &str, src: &str) -> RunResult;
    fn value_is_object(&mut self, value: u64) -> bool;
    fn api_function(&mut self, api: u64, host_ctx: u64, name: &str) -> Option<u64>;
    fn spawn_watch_thread(&mut self);
    fn v8_version(&mut self) -> String;
    fn thread_stack(&mut self) -> (usize, usize);
    fn set_stack_limit(&mut self, iso: u64, limit: usize);
    fn now_ms(&mut self) -> u64;
    fn cancel_terminate_execution(&mut self, iso: u64);
    fn terminate_execution(&mut self, iso: u64);
    fn is_execution_terminating(&mut self, iso: u64) -> bool;
    fn perform_microtask_checkpoint(&mut self, iso: u64);
    fn sleep_ms(&mut self, ms: u64);
    fn create_resource_context(&mut self, iso: u64, res: &str) -> u64;
    fn set_security_token(&mut self, ctx: u64, host_ctx: u64);
    fn context_global(&mut self, ctx: u64) -> u64;
    fn call_api_start(
        &mut self,
        function: u64,
        host_ctx: u64,
        api: u64,
        res: &str,
        global: u64,
    ) -> ApiCall;
    fn call_api_stop(
        &mut self,
        function: u64,
        host_ctx: u64,
        api: u64,
        res: &str,
    ) -> ApiCall;
    fn call_api_ref(
        &mut self,
        function: u64,
        host_ctx: u64,
        api: u64,
        res: &str,
        id: &str,
        src: &str,
        payload: &[u8],
    ) -> ApiCall;
    fn call_api_tick(
        &mut self,
        function: u64,
        host_ctx: u64,
        api: u64,
        res: &str,
    ) -> ApiCall;
    fn call_api_native(
        &mut self,
        function: u64,
        host_ctx: u64,
        api: u64,
        res: &str,
        prop: &str,
    ) -> ApiCall;
    fn bytes_of(&mut self, value: u64) -> Vec<u8>;
    fn value_is_function(&mut self, value: u64) -> bool;
    fn current_context(&mut self, iso: u64) -> u64;
    fn create_data_property(&mut self, ctx: u64, holder: u64, prop: &str, function: u64) -> bool;
    fn creation_context(&mut self, value: u64) -> Option<u64>;
    fn perf_frequency(&mut self) -> i64;
    fn perf_counter(&mut self) -> i64;
}

pub struct Js {
    ready: bool,
    isolate: u64,
    host_ctx: u64,
    api: u64,
    fns: BTreeMap<String, u64>,
    res: BTreeMap<String, Res>,
    depth: i32,
    since: u64,
    killed: bool,
    rejected: Vec<Rejected>,
    perf_freq: Option<i64>,
}

impl Default for Js {
    fn default() -> Self {
        Self::new()
    }
}

impl Js {
    pub fn new() -> Self {
        Js {
            ready: false,
            isolate: 0,
            host_ctx: 0,
            api: 0,
            fns: BTreeMap::new(),
            res: BTreeMap::new(),
            depth: 0,
            since: 0,
            killed: false,
            rejected: Vec::new(),
            perf_freq: None,
        }
    }

    pub fn ready(&self) -> bool {
        self.ready
    }

    pub fn version<H: Host + ?Sized>(&mut self, host: &mut H) -> String {
        if self.ready {
            host.v8_version()
        } else {
            String::new()
        }
    }
}

pub fn err_text(report: &ErrorReport) -> String {
    if report.terminated {
        return K_STOPPED.to_string();
    }
    let mut out = report.stack.clone().unwrap_or_default();
    if out.is_empty() {
        out = report.exception.clone().unwrap_or_default();
    }
    if report.has_message && !out.contains("\n    at ") {
        let where_ = report.script_name.clone().unwrap_or_default();
        let line = report.line.unwrap_or(0);
        if !where_.is_empty() {
            out = format!("{}:{}: {}", where_, line, out);
        }
    }
    out
}

pub fn stack_margin(lo: usize, sp: usize) -> usize {
    std::cmp::min(K_STACK_MARGIN, sp.wrapping_sub(lo) / 2)
}

pub fn utf8_builtin(text: &str) -> Vec<u8> {
    text.as_bytes().to_vec()
}

pub fn text_builtin(view: Option<&[u8]>) -> String {
    match view {
        None => String::new(),
        Some(bytes) => String::from_utf8_lossy(bytes).into_owned(),
    }
}

pub fn now_builtin(counter: i64, frequency: i64) -> f64 {
    (counter as f64) * 1000.0 / (frequency as f64)
}

impl Js {
    pub fn builtin_now<H: Host + ?Sized>(&mut self, host: &mut H) -> f64 {
        let freq = match self.perf_freq {
            Some(f) => f,
            None => {
                let f = host.perf_frequency();
                self.perf_freq = Some(f);
                f
            }
        };
        let counter = host.perf_counter();
        now_builtin(counter, freq)
    }

    fn enter<H: Host + ?Sized>(&mut self, host: &mut H) {
        let old = self.depth;
        self.depth += 1;
        if old == 0 {
            let (lo, sp) = host.thread_stack();
            let margin = stack_margin(lo, sp);
            host.set_stack_limit(self.isolate, lo.wrapping_add(margin));
            self.since = host.now_ms();
            self.killed = false;
            host.cancel_terminate_execution(self.isolate);
        }
    }

    fn exit_enter<H: Host + ?Sized>(&mut self, host: &mut H) {
        if self.depth == 1 {
            if !host.is_execution_terminating(self.isolate) {
                host.perform_microtask_checkpoint(self.isolate);
                self.report_rejections(host);
            }
            if host.is_execution_terminating(self.isolate) {
                host.cancel_terminate_execution(self.isolate);
            }
            self.since = 0;
        }
        self.depth -= 1;
    }

    fn report_rejections<H: Host + ?Sized>(&mut self, host: &mut H) {
        if self.rejected.is_empty() {
            return;
        }
        let list = std::mem::take(&mut self.rejected);
        for r in list {
            if r.res.is_empty() || !host.has_error() {
                if host.has_log() {
                    host.env_log(&format!("{}{}", K_UNHANDLED_PREFIX, r.text));
                }
            } else {
                host.env_error(
                    &r.res,
                    &format!("unhandled promise rejection: {}", r.text),
                );
            }
        }
    }

    fn owner_of_context(&self, ctx: Option<u64>) -> String {
        let Some(ctx) = ctx else {
            return String::new();
        };
        for (name, r) in &self.res {
            if r.ctx == ctx {
                return name.clone();
            }
        }
        String::new()
    }

    pub fn on_reject<H: Host + ?Sized>(&mut self, host: &mut H, msg: RejectMessage) {
        match msg {
            RejectMessage::NoHandler { promise, value } => {
                let mut t = String::new();
                match value {
                    RejectValue::Empty => {}
                    RejectValue::Object { stack, fallback } => {
                        if let Some(s) = stack {
                            t = s;
                        }
                        if t.is_empty() {
                            t = fallback;
                        }
                    }
                    RejectValue::Plain(v) => {
                        t = v;
                    }
                }
                let ctx = host.creation_context(promise);
                let res = self.owner_of_context(ctx);
                self.rejected.push(Rejected {
                    promise,
                    res,
                    text: t,
                });
            }
            RejectMessage::HandlerAdded { promise } => {
                self.rejected.retain(|r| r.promise != promise);
            }
        }
    }

    pub fn host_call<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        op: &str,
        res: &str,
        a: &str,
        b: &str,
        payload: &[u8],
    ) -> HostCallOutcome {
        if op == "print" {
            if host.has_print() {
                host.env_print(res, a);
            }
            return HostCallOutcome::ReturnBytes(Vec::new());
        }
        if op == "error" {
            if host.has_error() {
                host.env_error(res, a);
            }
            if !host.is_execution_terminating(self.isolate) {
                return HostCallOutcome::ReturnBytes(Vec::new());
            }
            return HostCallOutcome::None;
        }
        let mut out: Vec<u8> = b"no Lua state".to_vec();
        let ok = if host.has_lua() {
            host.env_lua(res, op, a, b, payload, &mut out)
        } else {
            false
        };
        if host.is_execution_terminating(self.isolate) {
            return HostCallOutcome::None;
        }
        if !ok {
            return HostCallOutcome::Throw(String::from_utf8_lossy(&out).into_owned());
        }
        HostCallOutcome::ReturnBytes(out)
    }

    pub fn lazy_native<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        prop_is_string: bool,
        prop: &str,
        res: &str,
        holder: u64,
    ) -> LazyNative {
        if !prop_is_string {
            return LazyNative::NotIntercepted;
        }
        let bytes = prop.as_bytes();
        if bytes.is_empty() || bytes[0] < b'A' || bytes[0] > b'Z' {
            return LazyNative::NotIntercepted;
        }
        let Some(existing) = self.res.get(res) else {
            return LazyNative::NotIntercepted;
        };
        if existing.missing.contains(prop) {
            return LazyNative::NotIntercepted;
        }
        let ctx = host.current_context(self.isolate);
        let call = match self.fns.get("native").copied() {
            Some(f) => host.call_api_native(f, self.host_ctx, self.api, res, prop),
            None => ApiCall::empty(),
        };
        let function = match call.result {
            CallResult::Value(v) if host.value_is_function(v) => Some(v),
            _ => None,
        };
        let Some(function) = function else {
            if !host.is_execution_terminating(self.isolate) {
                if let Some(r) = self.res.get_mut(res) {
                    r.missing.insert(prop.to_string());
                }
            }
            return LazyNative::NotIntercepted;
        };
        host.create_data_property(ctx, holder, prop, function);
        LazyNative::Handled(function)
    }

    pub fn near_heap_limit<H: Host + ?Sized>(&mut self, host: &mut H, current: usize) -> usize {
        if host.has_log() {
            host.env_log(&format!(
                "[js] the scripts' memory reached {} MB: the script that runs is stopped",
                current >> 20
            ));
        }
        host.terminate_execution(self.isolate);
        current.wrapping_add(K_NEAR_HEAP_GROWTH)
    }

    pub fn fatal<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        where_: Option<&str>,
        message: Option<&str>,
    ) {
        if host.has_log() {
            let w = where_.unwrap_or("?");
            let m = message.unwrap_or("?");
            host.env_log(&format!("[js] V8 failed: {}: {}", w, m));
        }
    }

    pub fn out_of_memory<H: Host + ?Sized>(&mut self, host: &mut H, where_: Option<&str>) {
        if host.has_log() {
            let w = where_.unwrap_or("?");
            host.env_log(&format!("[js] V8 ran out of memory: {}", w));
        }
    }

    pub fn watch_step<H: Host + ?Sized>(&mut self, host: &mut H) -> bool {
        host.sleep_ms(K_WATCH_SLEEP_MS);
        let since = self.since;
        if since != 0
            && host.now_ms().saturating_sub(since) > K_TOO_LONG_MS
            && !self.killed
        {
            self.killed = true;
            host.terminate_execution(self.isolate);
            return true;
        }
        false
    }

    pub fn watch<H: Host + ?Sized>(&mut self, host: &mut H) {
        loop {
            self.watch_step(host);
        }
    }
}

pub fn run_script_result<H: Host + ?Sized>(
    host: &mut H,
    ctx: u64,
    name: &str,
    src: &str,
) -> Result<u64, String> {
    match host.run_script(ctx, name, src) {
        RunResult::Value(v) => Ok(v),
        RunResult::TooBig => Err(format!("{}: the file is too big", name)),
        RunResult::Failed(report) => Err(err_text(&report)),
    }
}

impl Js {
    pub fn init<H: Host + ?Sized>(&mut self, host: &mut H, dir: &str) -> Result<(), String> {
        if self.ready {
            return Ok(());
        }
        for dll in K_DLLS {
            let path = format!("{}{}", dir, dll);
            if let Err(e) = host.load_library(&path, LOAD_WITH_ALTERED_SEARCH_PATH) {
                let mut why = format!("{} did not load from {} (error {})", dll, dir, e);
                if !host.file_attributes_valid(dir) {
                    why.push_str(
                        ": no v8 folder; extract the release's VI-MP-runtimes zip into VI:MP's folder",
                    );
                }
                if e == ERROR_MOD_NOT_FOUND {
                    why.push_str(
                        ": the v8 folder needs all its files, and Windows the Visual C++ 2015-2022 x64 runtime",
                    );
                }
                return Err(why);
            }
        }
        let icu = format!("{}{}", dir, K_ICU_FILE);
        if !host.initialize_icu(&icu) {
            return Err(format!("icudtl.dat did not load from {}", dir));
        }
        host.initialize_platform(K_PLATFORM_THREADS);
        if !host.initialize_v8() {
            return Err("V8 did not start".to_string());
        }
        self.isolate = host.create_isolate(K_HEAP_LIMIT);
        self.enter(host);
        self.host_ctx = host.create_host_context(self.isolate);
        if let Err(why) = run_script_result(host, self.host_ctx, K_JS_API_NAME, K_JS_API_SRC) {
            self.exit_enter(host);
            return Err(why);
        }
        let api = match run_script_result(host, self.host_ctx, K_JS_CLIENT_NAME, K_JS_CLIENT_SRC) {
            Ok(v) => v,
            Err(why) => {
                self.exit_enter(host);
                return Err(why);
            }
        };
        if !host.value_is_object(api) {
            self.exit_enter(host);
            return Err(ERR_CLIENT_NO_API.to_string());
        }
        self.api = api;
        for f in K_API_FNS {
            match host.api_function(self.api, self.host_ctx, f) {
                Some(handle) => {
                    self.fns.insert(f.to_string(), handle);
                }
                None => {
                    self.exit_enter(host);
                    return Err(format!("{}{}", ERR_CLIENT_NO_FN, f));
                }
            }
        }
        host.spawn_watch_thread();
        self.ready = true;
        self.exit_enter(host);
        Ok(())
    }

    pub fn start<H: Host + ?Sized>(&mut self, host: &mut H, res: &str) -> String {
        if !self.ready {
            return ERR_NOT_RUNNING.to_string();
        }
        self.stop(host, res);
        self.enter(host);
        let ctx = host.create_resource_context(self.isolate, res);
        host.set_security_token(ctx, self.host_ctx);
        self.res.insert(
            res.to_string(),
            Res {
                ctx,
                missing: BTreeSet::new(),
            },
        );
        let global = host.context_global(ctx);
        let call = match self.fns.get("start").copied() {
            Some(f) => host.call_api_start(f, self.host_ctx, self.api, res, global),
            None => ApiCall::empty(),
        };
        let failed = call.result == CallResult::Empty;
        let e = if failed {
            err_text(&call.error)
        } else {
            String::new()
        };
        if failed {
            self.res.remove(res);
        }
        self.exit_enter(host);
        e
    }

    pub fn run<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        res: &str,
        file: &str,
        src: &str,
    ) -> String {
        if !self.ready || !self.res.contains_key(res) {
            return ERR_DID_NOT_START.to_string();
        }
        let ctx = self.res.get(res).map(|r| r.ctx).unwrap_or(0);
        self.enter(host);
        let name = format!("{}/{}", res, file);
        let result = run_script_result(host, ctx, &name, src);
        self.exit_enter(host);
        result.err().unwrap_or_default()
    }

    pub fn stop<H: Host + ?Sized>(&mut self, host: &mut H, res: &str) {
        if !self.ready || !self.res.contains_key(res) {
            return;
        }
        self.enter(host);
        if let Some(f) = self.fns.get("stop").copied() {
            let _ = host.call_api_stop(f, self.host_ctx, self.api, res);
        }
        self.exit_enter(host);
        self.res.remove(res);
    }

    pub fn r#ref<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        res: &str,
        id: &str,
        src: &str,
        payload: &[u8],
        out: &mut Vec<u8>,
    ) -> bool {
        if !self.ready {
            *out = ERR_NOT_RUNNING.as_bytes().to_vec();
            return false;
        }
        self.enter(host);
        let call = match self.fns.get("ref").copied() {
            Some(f) => host.call_api_ref(f, self.host_ctx, self.api, res, id, src, payload),
            None => ApiCall::empty(),
        };
        let (ok, text) = match call.result {
            CallResult::Value(v) => (true, host.bytes_of(v)),
            CallResult::Empty => (false, err_text(&call.error).into_bytes()),
        };
        *out = text;
        self.exit_enter(host);
        ok
    }

    pub fn tick<H: Host + ?Sized>(&mut self, host: &mut H, res: &str) {
        if !self.ready || !self.res.contains_key(res) {
            return;
        }
        self.enter(host);
        let call = match self.fns.get("tick").copied() {
            Some(f) => host.call_api_tick(f, self.host_ctx, self.api, res),
            None => ApiCall::empty(),
        };
        let err = match call.result {
            CallResult::Value(_) => String::new(),
            CallResult::Empty => err_text(&call.error),
        };
        self.exit_enter(host);
        if !err.is_empty() && host.has_error() {
            host.env_error(res, &err);
        }
    }
}

pub mod unavailable {
    use super::NO_JS;

    pub const WHY: &str = super::NO_JS_WHY;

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
        NO_JS.to_string()
    }

    pub fn run() -> String {
        NO_JS.to_string()
    }

    pub fn stop() {}

    pub fn r#ref(out: &mut Vec<u8>) -> bool {
        *out = NO_JS.as_bytes().to_vec();
        false
    }

    pub fn tick() {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    const DIR: &str = "C:\\vimp\\v8\\";
    const ISO: u64 = 0x100;
    const HOST_CTX: u64 = 0x200;
    const F_START: u64 = 0x301;
    const F_STOP: u64 = 0x302;
    const F_REF: u64 = 0x303;
    const F_TICK: u64 = 0x304;
    const F_NATIVE: u64 = 0x305;

    fn ok_call(v: u64) -> ApiCall {
        ApiCall {
            result: CallResult::Value(v),
            error: ErrorReport::default(),
        }
    }

    fn empty_call(error: ErrorReport) -> ApiCall {
        ApiCall {
            result: CallResult::Empty,
            error,
        }
    }

    fn report(stack: Option<&str>, exception: Option<&str>) -> ErrorReport {
        ErrorReport {
            terminated: false,
            stack: stack.map(|s| s.to_string()),
            exception: exception.map(|s| s.to_string()),
            has_message: false,
            script_name: None,
            line: None,
        }
    }

    struct Mock {
        calls: Vec<String>,
        has_lua: bool,
        has_print: bool,
        has_error: bool,
        has_log: bool,
        lua_ok: bool,
        lua_out: String,
        terminate_on_lua: bool,
        prints: Vec<(String, String)>,
        errors_out: Vec<(String, String)>,
        logs: Vec<String>,
        fail_load_at: Option<usize>,
        load_err: u32,
        load_calls: usize,
        file_attrs_valid: bool,
        icu_ok: bool,
        v8_ok: bool,
        isolate: u64,
        host_ctx: u64,
        run_scripts: Vec<(u64, String, String)>,
        script_results: BTreeMap<String, VecDeque<RunResult>>,
        non_object_values: BTreeSet<u64>,
        api_fns: BTreeMap<String, Option<u64>>,
        version: String,
        thread_stack: (usize, usize),
        now: u64,
        terminate_on_microtask: bool,
        terminating: bool,
        start_call: ApiCall,
        stop_call: ApiCall,
        ref_call: ApiCall,
        tick_call: ApiCall,
        native_call: ApiCall,
        non_function_values: BTreeSet<u64>,
        bytes_results: BTreeMap<u64, Vec<u8>>,
        current_ctx: u64,
        create_property_ok: bool,
        creation_ctx: BTreeMap<u64, Option<u64>>,
        perf_freq: i64,
        perf_counter: i64,
        perf_freq_calls: usize,
        perf_counter_calls: usize,
        next_resource_ctx: u64,
        watch_spawned: bool,
    }

    impl Mock {
        fn new() -> Self {
            let mut api_fns = BTreeMap::new();
            api_fns.insert("start".to_string(), Some(F_START));
            api_fns.insert("stop".to_string(), Some(F_STOP));
            api_fns.insert("ref".to_string(), Some(F_REF));
            api_fns.insert("tick".to_string(), Some(F_TICK));
            api_fns.insert("native".to_string(), Some(F_NATIVE));
            Mock {
                calls: Vec::new(),
                has_lua: true,
                has_print: true,
                has_error: true,
                has_log: true,
                lua_ok: true,
                lua_out: String::new(),
                terminate_on_lua: false,
                prints: Vec::new(),
                errors_out: Vec::new(),
                logs: Vec::new(),
                fail_load_at: None,
                load_err: 0,
                load_calls: 0,
                file_attrs_valid: true,
                icu_ok: true,
                v8_ok: true,
                isolate: ISO,
                host_ctx: HOST_CTX,
                run_scripts: Vec::new(),
                script_results: BTreeMap::new(),
                non_object_values: BTreeSet::new(),
                api_fns,
                version: "13.0.0".to_string(),
                thread_stack: (0x1000, 0x5000),
                now: 0,
                terminate_on_microtask: false,
                terminating: false,
                start_call: ok_call(0x900),
                stop_call: ok_call(0x901),
                ref_call: ok_call(0x902),
                tick_call: ok_call(0x903),
                native_call: ok_call(0x904),
                non_function_values: BTreeSet::new(),
                bytes_results: BTreeMap::new(),
                current_ctx: 0x777,
                create_property_ok: true,
                creation_ctx: BTreeMap::new(),
                perf_freq: 1_000_000,
                perf_counter: 250_000,
                perf_freq_calls: 0,
                perf_counter_calls: 0,
                next_resource_ctx: 0x500,
                watch_spawned: false,
            }
        }

        fn booted() -> (Js, Mock) {
            let mut m = Mock::new();
            let mut js = Js::new();
            js.init(&mut m, DIR).unwrap();
            m.calls.clear();
            (js, m)
        }

        fn count_call(&self, prefix: &str) -> usize {
            self.calls.iter().filter(|c| c.starts_with(prefix)).count()
        }
    }

    impl Host for Mock {
        fn env_lua(
            &mut self,
            res: &str,
            op: &str,
            a: &str,
            b: &str,
            payload: &[u8],
            out: &mut Vec<u8>,
        ) -> bool {
            self.calls.push(format!(
                "env_lua:{}:{}:{}:{}:{}",
                res,
                op,
                a,
                b,
                String::from_utf8_lossy(payload)
            ));
            *out = self.lua_out.clone().into_bytes();
            if self.terminate_on_lua {
                self.terminating = true;
            }
            self.lua_ok
        }

        fn env_print(&mut self, res: &str, line: &str) {
            self.calls.push(format!("env_print:{}:{}", res, line));
            self.prints.push((res.to_string(), line.to_string()));
        }

        fn env_error(&mut self, res: &str, e: &str) {
            self.calls.push(format!("env_error:{}:{}", res, e));
            self.errors_out.push((res.to_string(), e.to_string()));
        }

        fn env_log(&mut self, line: &str) {
            self.calls.push(format!("env_log:{}", line));
            self.logs.push(line.to_string());
        }

        fn has_lua(&self) -> bool {
            self.has_lua
        }

        fn has_print(&self) -> bool {
            self.has_print
        }

        fn has_error(&self) -> bool {
            self.has_error
        }

        fn has_log(&self) -> bool {
            self.has_log
        }

        fn load_library(&mut self, path: &str, flags: u32) -> Result<(), u32> {
            self.load_calls += 1;
            self.calls.push(format!("load_library:{}:{}", path, flags));
            if self.fail_load_at == Some(self.load_calls) {
                Err(self.load_err)
            } else {
                Ok(())
            }
        }

        fn file_attributes_valid(&mut self, dir: &str) -> bool {
            self.calls.push(format!("file_attributes_valid:{}", dir));
            self.file_attrs_valid
        }

        fn initialize_icu(&mut self, path: &str) -> bool {
            self.calls.push(format!("initialize_icu:{}", path));
            self.icu_ok
        }

        fn initialize_platform(&mut self, threads: usize) {
            self.calls.push(format!("initialize_platform:{}", threads));
        }

        fn initialize_v8(&mut self) -> bool {
            self.calls.push("initialize_v8".to_string());
            self.v8_ok
        }

        fn create_isolate(&mut self, heap_limit: usize) -> u64 {
            self.calls.push(format!("create_isolate:{}", heap_limit));
            self.isolate
        }

        fn create_host_context(&mut self, iso: u64) -> u64 {
            self.calls.push(format!("create_host_context:{}", iso));
            self.host_ctx
        }

        fn run_script(&mut self, ctx: u64, name: &str, src: &str) -> RunResult {
            self.calls
                .push(format!("run_script:{}:{}:{}", ctx, name, src.len()));
            self.run_scripts
                .push((ctx, name.to_string(), src.to_string()));
            let queue = self.script_results.entry(name.to_string()).or_default();
            queue
                .pop_front()
                .unwrap_or(RunResult::Value(0x300))
        }

        fn value_is_object(&mut self, value: u64) -> bool {
            self.calls.push(format!("value_is_object:{}", value));
            !self.non_object_values.contains(&value)
        }

        fn api_function(&mut self, api: u64, host_ctx: u64, name: &str) -> Option<u64> {
            self.calls
                .push(format!("api_function:{}:{}:{}", api, host_ctx, name));
            self.api_fns.get(name).copied().flatten()
        }

        fn spawn_watch_thread(&mut self) {
            self.calls.push("spawn_watch_thread".to_string());
            self.watch_spawned = true;
        }

        fn v8_version(&mut self) -> String {
            self.calls.push("v8_version".to_string());
            self.version.clone()
        }

        fn thread_stack(&mut self) -> (usize, usize) {
            self.calls.push("thread_stack".to_string());
            self.thread_stack
        }

        fn set_stack_limit(&mut self, iso: u64, limit: usize) {
            self.calls.push(format!("set_stack_limit:{}:{}", iso, limit));
        }

        fn now_ms(&mut self) -> u64 {
            self.calls.push(format!("now_ms:{}", self.now));
            self.now
        }

        fn cancel_terminate_execution(&mut self, iso: u64) {
            self.calls.push(format!("cancel_terminate:{}", iso));
            self.terminating = false;
        }

        fn terminate_execution(&mut self, iso: u64) {
            self.calls.push(format!("terminate:{}", iso));
            self.terminating = true;
        }

        fn is_execution_terminating(&mut self, iso: u64) -> bool {
            self.calls.push(format!("is_terminating:{}", iso));
            self.terminating
        }

        fn perform_microtask_checkpoint(&mut self, iso: u64) {
            self.calls.push(format!("checkpoint:{}", iso));
            if self.terminate_on_microtask {
                self.terminating = true;
            }
        }

        fn sleep_ms(&mut self, ms: u64) {
            self.calls.push(format!("sleep:{}", ms));
        }

        fn create_resource_context(&mut self, iso: u64, res: &str) -> u64 {
            self.calls
                .push(format!("create_resource_context:{}:{}", iso, res));
            let v = self.next_resource_ctx;
            self.next_resource_ctx += 1;
            v
        }

        fn set_security_token(&mut self, ctx: u64, host_ctx: u64) {
            self.calls
                .push(format!("set_security_token:{}:{}", ctx, host_ctx));
        }

        fn context_global(&mut self, ctx: u64) -> u64 {
            self.calls.push(format!("context_global:{}", ctx));
            ctx + 0x10
        }

        fn call_api_start(
            &mut self,
            function: u64,
            host_ctx: u64,
            api: u64,
            res: &str,
            global: u64,
        ) -> ApiCall {
            self.calls.push(format!(
                "call_api_start:{}:{}:{}:{}:{}",
                function, host_ctx, api, res, global
            ));
            self.start_call.clone()
        }

        fn call_api_stop(
            &mut self,
            function: u64,
            host_ctx: u64,
            api: u64,
            res: &str,
        ) -> ApiCall {
            self.calls
                .push(format!("call_api_stop:{}:{}:{}:{}", function, host_ctx, api, res));
            self.stop_call.clone()
        }

        fn call_api_ref(
            &mut self,
            function: u64,
            host_ctx: u64,
            api: u64,
            res: &str,
            id: &str,
            src: &str,
            payload: &[u8],
        ) -> ApiCall {
            self.calls.push(format!(
                "call_api_ref:{}:{}:{}:{}:{}:{}:{}",
                function,
                host_ctx,
                api,
                res,
                id,
                src,
                String::from_utf8_lossy(payload)
            ));
            self.ref_call.clone()
        }

        fn call_api_tick(
            &mut self,
            function: u64,
            host_ctx: u64,
            api: u64,
            res: &str,
        ) -> ApiCall {
            self.calls
                .push(format!("call_api_tick:{}:{}:{}:{}", function, host_ctx, api, res));
            self.tick_call.clone()
        }

        fn call_api_native(
            &mut self,
            function: u64,
            host_ctx: u64,
            api: u64,
            res: &str,
            prop: &str,
        ) -> ApiCall {
            self.calls.push(format!(
                "call_api_native:{}:{}:{}:{}:{}",
                function, host_ctx, api, res, prop
            ));
            self.native_call.clone()
        }

        fn bytes_of(&mut self, value: u64) -> Vec<u8> {
            self.calls.push(format!("bytes_of:{}", value));
            self.bytes_results.get(&value).cloned().unwrap_or_default()
        }

        fn value_is_function(&mut self, value: u64) -> bool {
            self.calls.push(format!("value_is_function:{}", value));
            !self.non_function_values.contains(&value)
        }

        fn current_context(&mut self, iso: u64) -> u64 {
            self.calls.push(format!("current_context:{}", iso));
            self.current_ctx
        }

        fn create_data_property(
            &mut self,
            ctx: u64,
            holder: u64,
            prop: &str,
            function: u64,
        ) -> bool {
            self.calls.push(format!(
                "create_data_property:{}:{}:{}:{}",
                ctx, holder, prop, function
            ));
            self.create_property_ok
        }

        fn creation_context(&mut self, value: u64) -> Option<u64> {
            self.calls.push(format!("creation_context:{}", value));
            self.creation_ctx.get(&value).copied().flatten()
        }

        fn perf_frequency(&mut self) -> i64 {
            self.perf_freq_calls += 1;
            self.calls.push("perf_frequency".to_string());
            self.perf_freq
        }

        fn perf_counter(&mut self) -> i64 {
            self.perf_counter_calls += 1;
            self.calls.push("perf_counter".to_string());
            self.perf_counter
        }
    }

    fn test_report(terminated: bool, stack: Option<&str>, exception: Option<&str>) -> ErrorReport {
        ErrorReport {
            terminated,
            stack: stack.map(|s| s.to_string()),
            exception: exception.map(|s| s.to_string()),
            has_message: false,
            script_name: None,
            line: None,
        }
    }

    fn start_cs(res: &str) -> (Js, Mock) {
        let (mut js, mut m) = Mock::booted();
        assert_eq!(js.start(&mut m, res), "");
        assert!(js.res.contains_key(res));
        m.calls.clear();
        (js, m)
    }

    #[test]
    fn err_text_rules() {
        let stopped = test_report(true, Some("stack"), Some("ex"));
        assert_eq!(
            err_text(&stopped),
            "stopped: it ran for more than 10 seconds"
        );
        assert_eq!(
            err_text(&test_report(false, Some("Error: boom\n    at f"), Some("ex"))),
            "Error: boom\n    at f"
        );
        assert_eq!(
            err_text(&test_report(false, None, Some("TypeError: x"))),
            "TypeError: x"
        );
        let mut with_place = test_report(false, Some("Error: x"), None);
        with_place.has_message = true;
        with_place.script_name = Some("shop/a.js".to_string());
        with_place.line = Some(7);
        assert_eq!(err_text(&with_place), "shop/a.js:7: Error: x");
        with_place.script_name = None;
        assert_eq!(err_text(&with_place), "Error: x");
        with_place.script_name = Some(String::new());
        with_place.line = None;
        assert_eq!(err_text(&with_place), "Error: x");
    }

    #[test]
    fn stack_margin_and_builtins() {
        assert_eq!(stack_margin(0x1000, 0x100000), 256 * 1024); assert_eq!(stack_margin(0x1000, 0x11000), 32768);
        assert_eq!(stack_margin(0x1000, 0x21000), 0x10000);
        assert_eq!(stack_margin(0x1000, 0x1000), 0);
        assert_eq!(utf8_builtin("hé"), vec![0x68, 0xc3, 0xa9]);
        assert_eq!(text_builtin(None), "");
        assert_eq!(text_builtin(Some(b"abc")), "abc");
        assert_eq!(text_builtin(Some(&[0xff])), "\u{fffd}");
        assert_eq!(now_builtin(250_000, 1_000_000), 250.0);
        let mut m = Mock::new();
        let mut js = Js::new();
        assert_eq!(js.builtin_now(&mut m), 250.0);
        assert_eq!(js.builtin_now(&mut m), 250.0);
        assert_eq!(m.perf_freq_calls, 1);
        assert_eq!(m.perf_counter_calls, 2);
    }

    #[test]
    fn host_call_ops() {
        let mut m = Mock::new();
        let mut js = Js::new();
        assert_eq!(
            js.host_call(&mut m, "print", "a", "hi", "", &[]),
            HostCallOutcome::ReturnBytes(Vec::new())
        );
        assert_eq!(m.prints, vec![("a".to_string(), "hi".to_string())]);
        assert_eq!(
            js.host_call(&mut m, "error", "a", "bad", "", &[]),
            HostCallOutcome::ReturnBytes(Vec::new())
        );
        assert_eq!(m.errors_out, vec![("a".to_string(), "bad".to_string())]);
        m.lua_out = "result".to_string();
        assert_eq!(
            js.host_call(&mut m, "lua", "a", "op", "b", b"pay"),
            HostCallOutcome::ReturnBytes(b"result".to_vec())
        );
        assert!(m.calls.contains(&"env_lua:a:lua:op:b:pay".to_string()));
        m.lua_ok = false;
        m.lua_out = "lua error".to_string();
        assert_eq!(
            js.host_call(&mut m, "lua", "a", "op", "b", b""),
            HostCallOutcome::Throw("lua error".to_string())
        );
        m.has_lua = false;
        assert_eq!(
            js.host_call(&mut m, "lua", "a", "op", "b", b""),
            HostCallOutcome::Throw("no Lua state".to_string())
        );
        m.terminate_on_lua = true;
        m.has_lua = true;
        assert_eq!(
            js.host_call(&mut m, "lua", "a", "op", "b", b""),
            HostCallOutcome::None
        );
        m.terminate_on_lua = false;
        m.terminating = true;
        assert_eq!(
            js.host_call(&mut m, "error", "a", "bad", "", &[]),
            HostCallOutcome::None
        );
        m.has_print = false;
        m.terminating = false;
        let before = m.prints.len();
        assert_eq!(
            js.host_call(&mut m, "print", "a", "x", "", &[]),
            HostCallOutcome::ReturnBytes(Vec::new())
        );
        assert_eq!(m.prints.len(), before);
    }

    #[test]
    fn lazy_native_rules() {
        let mut m = Mock::new();
        let mut js = Js::new();
        assert_eq!(
            js.lazy_native(&mut m, false, "Bool", "r", 1),
            LazyNative::NotIntercepted
        );
        assert_eq!(
            js.lazy_native(&mut m, true, "lower", "r", 1),
            LazyNative::NotIntercepted
        );
        assert_eq!(
            js.lazy_native(&mut m, true, "", "r", 1),
            LazyNative::NotIntercepted
        );
        assert_eq!(
            js.lazy_native(&mut m, true, "Ped", "missingres", 1),
            LazyNative::NotIntercepted
        );
        let (mut js, mut m) = start_cs("shop");
        js.res.get_mut("shop").unwrap().missing.insert("Cached".to_string());
        assert_eq!(
            js.lazy_native(&mut m, true, "Cached", "shop", 0x55),
            LazyNative::NotIntercepted
        );
        assert_eq!(m.count_call("call_api_native"), 0);
        m.native_call = ok_call(0xABC);
        m.calls.clear();
        assert_eq!(
            js.lazy_native(&mut m, true, "GiveWeapon", "shop", 0x55),
            LazyNative::Handled(0xABC)
        );
        assert_eq!(m.calls[0], "current_context:256");
        assert_eq!(m.calls[1], "call_api_native:773:512:768:shop:GiveWeapon");
        assert!(m.calls.contains(&"current_context:256".to_string()));
        assert!(m.calls.contains(&"create_data_property:1911:85:GiveWeapon:2748".to_string()));
        m.native_call = ok_call(0xDEF);
        m.non_function_values.insert(0xDEF);
        m.calls.clear();
        assert_eq!(
            js.lazy_native(&mut m, true, "Bad", "shop", 0x55),
            LazyNative::NotIntercepted
        );
        assert!(js.res["shop"].missing.contains("Bad"));
        m.terminating = true;
        m.calls.clear();
        assert_eq!(
            js.lazy_native(&mut m, true, "Term", "shop", 0x55),
            LazyNative::NotIntercepted
        );
        assert!(!js.res["shop"].missing.contains("Term"));
        assert!(m.calls.iter().any(|c| c.starts_with("value_is_function")));
    }

    #[test]
    fn rejections_rules() {
        let mut m = Mock::new();
        let mut js = Js::new();
        js.res.insert(
            "shop".to_string(),
            Res {
                ctx: 0x99,
                missing: BTreeSet::new(),
            },
        );
        m.creation_ctx.insert(0x11, Some(0x99));
        m.creation_ctx.insert(0x22, None);
        js.on_reject(
            &mut m,
            RejectMessage::NoHandler {
                promise: 0x11,
                value: RejectValue::Object {
                    stack: Some("Error: nope".to_string()),
                    fallback: "ignored".to_string(),
                },
            },
        );
        js.on_reject(
            &mut m,
            RejectMessage::NoHandler {
                promise: 0x12,
                value: RejectValue::Object {
                    stack: None,
                    fallback: "fallback text".to_string(),
                },
            },
        );
        js.on_reject(
            &mut m,
            RejectMessage::NoHandler {
                promise: 0x13,
                value: RejectValue::Plain("plain".to_string()),
            },
        );
        js.on_reject(
            &mut m,
            RejectMessage::NoHandler {
                promise: 0x14,
                value: RejectValue::Empty,
            },
        );
        assert_eq!(js.rejected.len(), 4);
        js.on_reject(&mut m, RejectMessage::HandlerAdded { promise: 0x13 });
        assert_eq!(js.rejected.len(), 3);
        assert!(js.rejected.iter().all(|r| r.promise != 0x13));
        m.errors_out.clear();
        m.logs.clear();
        m.has_error = true;
        js.report_rejections(&mut m);
        assert!(js.rejected.is_empty());
        assert_eq!(
            m.errors_out,
            vec![("shop".to_string(), "unhandled promise rejection: Error: nope".to_string())]
        );
        assert_eq!(
            m.logs,
            vec![
                "[js] unhandled promise rejection: fallback text".to_string(),
                "[js] unhandled promise rejection: ".to_string(),
            ]
        );
        js.rejected.push(Rejected {
            promise: 1,
            res: "shop".to_string(),
            text: "x".to_string(),
        });
        m.has_error = false;
        m.logs.clear();
        js.report_rejections(&mut m);
        assert_eq!(m.logs, vec!["[js] unhandled promise rejection: x".to_string()]);
        m.has_log = false;
        m.logs.clear();
        js.rejected.push(Rejected {
            promise: 1,
            res: String::new(),
            text: "y".to_string(),
        });
        js.report_rejections(&mut m);
        assert!(m.logs.is_empty());
        assert_eq!(js.owner_of_context(None), "");
        assert_eq!(js.owner_of_context(Some(0x99)), "shop");
    }

    #[test]
    fn enter_exit_rules() {
        let (mut js, mut m) = start_cs("shop");
        let ctx = js.res["shop"].ctx;
        m.creation_ctx.insert(0x77, Some(ctx));
        m.calls.clear();
        js.enter(&mut m);
        assert_eq!(js.depth, 1);
        assert!(m.calls.contains(&"thread_stack".to_string()));
        assert!(m.calls.contains(&"set_stack_limit:256:12288".to_string()));
        assert!(m.calls.contains(&"now_ms:0".to_string()));
        assert!(m.calls.contains(&"cancel_terminate:256".to_string()));
        assert_eq!(js.since, 0);
        js.enter(&mut m);
        assert_eq!(js.depth, 2);
        assert_eq!(m.count_call("thread_stack"), 1);
        js.on_reject(
            &mut m,
            RejectMessage::NoHandler {
                promise: 0x77,
                value: RejectValue::Plain("late".to_string()),
            },
        );
        m.calls.clear();
        js.exit_enter(&mut m);
        assert_eq!(js.depth, 1);
        assert_eq!(m.count_call("checkpoint"), 0);
        js.exit_enter(&mut m);
        assert_eq!(js.depth, 0);
        assert_eq!(m.count_call("checkpoint"), 1);
        assert!(m.calls.contains(&"checkpoint:256".to_string()));
        assert!(m.errors_out.contains(&("shop".to_string(), "unhandled promise rejection: late".to_string())));
        m.calls.clear();
        js.enter(&mut m);
        m.terminate_on_microtask = true;
        m.calls.clear();
        js.exit_enter(&mut m);
        assert!(m.calls.contains(&"cancel_terminate:256".to_string()));
        assert_eq!(m.count_call("checkpoint"), 1);
        assert_eq!(js.since, 0);
        m.terminate_on_microtask = false;
    }

    #[test]
    fn near_heap_and_logs() {
        let mut m = Mock::new();
        let mut js = Js::new();
        let ret = js.near_heap_limit(&mut m, (150 << 20) + 123);
        assert_eq!(ret, (214 << 20) + 123);
        assert_eq!(
            m.logs,
            vec!["[js] the scripts' memory reached 150 MB: the script that runs is stopped".to_string()]
        );
        assert!(m.terminating);
        assert!(m.calls.contains(&"terminate:0".to_string()));
        m.has_log = false;
        js.fatal(&mut m, Some("here"), Some("boom"));
        js.out_of_memory(&mut m, None);
        assert_eq!(m.logs.len(), 1);
        m.has_log = true;
        js.fatal(&mut m, None, None);
        js.out_of_memory(&mut m, None);
        js.out_of_memory(&mut m, Some("alloc"));
        assert!(m.logs.contains(&"[js] V8 failed: ?: ?".to_string()));
        assert!(m.logs.contains(&"[js] V8 ran out of memory: ?".to_string()));
        assert!(m.logs.contains(&"[js] V8 ran out of memory: alloc".to_string()));
    }

    #[test]
    fn watch_rules() {
        let mut m = Mock::new();
        let mut js = Js::new();
        assert!(!js.watch_step(&mut m));
        js.since = 5_000;
        m.now = 15_000;
        assert!(!js.watch_step(&mut m));
        js.since = 5_000;
        m.now = 15_001;
        m.calls.clear();
        assert!(js.watch_step(&mut m));
        assert!(m.calls.contains(&"sleep:500".to_string()));
        assert!(m.calls.contains(&"terminate:0".to_string()));
        assert!(js.killed);
        m.calls.clear();
        m.now = 99_999;
        assert!(!js.watch_step(&mut m));
        assert_eq!(m.count_call("terminate"), 0);
        assert!(m.calls.contains(&"sleep:500".to_string()));
    }

    #[test]
    fn init_dll_and_icu_failures() {
        let mut js = Js::new();
        let mut m = Mock::new();
        m.fail_load_at = Some(2);
        m.load_err = 126;
        m.file_attrs_valid = false;
        let err = js.init(&mut m, DIR).unwrap_err();
        assert_eq!(
            err,
            "v8_libplatform.dll did not load from C:\\vimp\\v8\\ (error 126): no v8 folder; extract the release's VI-MP-runtimes zip into VI:MP's folder"
        );
        assert!(!js.ready());
        assert!(!m.calls.iter().any(|c| c.starts_with("initialize_icu")));
        let mut js = Js::new();
        let mut m = Mock::new();
        m.fail_load_at = Some(1);
        m.load_err = 2;
        let err = js.init(&mut m, DIR).unwrap_err();
        assert_eq!(
            err,
            "v8.dll did not load from C:\\vimp\\v8\\ (error 2): the v8 folder needs all its files, and Windows the Visual C++ 2015-2022 x64 runtime"
        );
        assert_eq!(m.count_call("load_library"), 1);
        let mut m = Mock::new();
        m.icu_ok = false;
        let mut js = Js::new();
        assert_eq!(
            js.init(&mut m, DIR).unwrap_err(),
            "icudtl.dat did not load from C:\\vimp\\v8\\"
        );
        assert!(m.calls.contains(&"initialize_icu:C:\\vimp\\v8\\icudtl.dat".to_string()));
        let mut m = Mock::new();
        m.v8_ok = false;
        let mut js = Js::new();
        assert_eq!(js.init(&mut m, DIR).unwrap_err(), "V8 did not start");
        assert!(m.calls.contains(&"initialize_platform:2".to_string()));
    }

    #[test]
    fn init_script_and_api_failures() {
        let mut m = Mock::new();
        m.script_results
            .entry("vimp/js_api.js".to_string())
            .or_default()
            .push_back(RunResult::Failed(report(Some("stack text"), Some("ex"))));
        let mut js = Js::new();
        assert_eq!(js.init(&mut m, DIR).unwrap_err(), "stack text");
        assert!(!js.ready());
        assert_eq!(m.count_call("api_function"), 0);
        assert!(m.calls.contains(&"checkpoint:256".to_string()));
        assert!(m.calls.contains(&"cancel_terminate:256".to_string()));

        let mut m = Mock::new();
        m.script_results
            .entry("vimp/js_api.js".to_string())
            .or_default()
            .push_back(RunResult::TooBig);
        let mut js = Js::new();
        assert_eq!(
            js.init(&mut m, DIR).unwrap_err(),
            "vimp/js_api.js: the file is too big"
        );

        let mut m = Mock::new();
        m.script_results
            .entry("vimp/js_client.js".to_string())
            .or_default()
            .push_back(RunResult::Failed(report(None, Some("client boom"))));
        let mut js = Js::new();
        assert_eq!(js.init(&mut m, DIR).unwrap_err(), "client boom");
        assert_eq!(m.count_call("api_function"), 0);

        let mut m = Mock::new();
        m.non_object_values.insert(0x300);
        let mut js = Js::new();
        assert_eq!(
            js.init(&mut m, DIR).unwrap_err(),
            "vimp/js_client.js gave no API"
        );
        assert_eq!(m.count_call("api_function"), 0);

        let mut m = Mock::new();
        m.api_fns.insert("tick".to_string(), None);
        let mut js = Js::new();
        assert_eq!(
            js.init(&mut m, DIR).unwrap_err(),
            "vimp/js_client.js has no tick"
        );
        assert_eq!(m.count_call("api_function"), 4);
        assert!(!js.ready());
        assert_eq!(m.count_call("spawn_watch_thread"), 0);
    }

    #[test]
    fn init_success_and_idempotent() {
        let mut m = Mock::new();
        let mut js = Js::new();
        assert_eq!(js.init(&mut m, DIR), Ok(()));
        assert!(js.ready());
        assert_eq!(js.version(&mut m), "13.0.0");
        assert_eq!(
            m.calls[0],
            "load_library:C:\\vimp\\v8\\v8.dll:8"
        );
        assert_eq!(
            m.calls[1],
            "load_library:C:\\vimp\\v8\\v8_libplatform.dll:8"
        );
        assert_eq!(m.calls[2], "initialize_icu:C:\\vimp\\v8\\icudtl.dat");
        assert_eq!(m.calls[3], "initialize_platform:2");
        assert_eq!(m.calls[4], "initialize_v8");
        assert_eq!(m.calls[5], "create_isolate:1073741824");
        assert_eq!(m.calls[6], "thread_stack");
        assert_eq!(m.calls[7], "set_stack_limit:256:12288");
        assert_eq!(m.calls[8], "now_ms:0");
        assert_eq!(m.calls[9], "cancel_terminate:256");
        assert_eq!(m.calls[10], "create_host_context:256");
        assert_eq!(m.run_scripts[0].1, "vimp/js_api.js");
        assert_eq!(m.run_scripts[1].1, "vimp/js_client.js");
        assert_eq!(m.run_scripts[0].2.len(), K_JS_API_SRC.len());
        assert_eq!(m.run_scripts[1].2.len(), K_JS_CLIENT_SRC.len());
        assert!(m.calls.contains(&"api_function:768:512:native".to_string()));
        assert!(m.calls.contains(&"spawn_watch_thread".to_string()));
        assert_eq!(js.isolate, 256);
        assert_eq!(js.host_ctx, 512);
        assert_eq!(js.api, 768);
        assert_eq!(js.fns["tick"], F_TICK);
        assert!(m.calls.contains(&"checkpoint:256".to_string()));
        let count = m.calls.len();
        assert_eq!(js.init(&mut m, DIR), Ok(()));
        assert_eq!(m.calls.len(), count);
        let mut fresh = Js::new();
        assert_eq!(fresh.version(&mut m), "");
        assert_eq!(m.calls.len(), count);
    }

    #[test]
    fn start_and_stop_rules() {
        let mut m = Mock::new();
        let mut js = Js::new();
        assert_eq!(js.start(&mut m, "shop"), "JavaScript is not running");
        assert_eq!(m.count_call("create_resource_context"), 0);
        let (mut js, mut m) = start_cs("shop");
        m.start_call = empty_call(report(None, Some("start failed")));
        m.calls.clear();
        assert_eq!(js.start(&mut m, "other"), "start failed");
        assert!(!js.res.contains_key("other"));
        assert!(js.res.contains_key("shop"));
        m.start_call = ok_call(0x900);
        m.calls.clear();
        assert_eq!(js.start(&mut m, "other"), "");
        assert!(js.res.contains_key("other"));
        assert_eq!(m.calls[0], "thread_stack");
        assert!(m.calls.contains(&"set_security_token:1282:512".to_string()));
        assert!(m.calls.contains(&"context_global:1282".to_string()));
        assert!(m.calls.contains(&"call_api_start:769:512:768:other:1298".to_string()));
        assert!(m.calls.contains(&"checkpoint:256".to_string()));
        m.calls.clear();
        js.stop(&mut m, "other");
        assert!(m.calls.contains(&"call_api_stop:770:512:768:other".to_string()));
        assert!(!js.res.contains_key("other"));
        assert!(m.calls.contains(&"checkpoint:256".to_string()));
        m.calls.clear();
        js.stop(&mut m, "other");
        assert!(m.calls.is_empty());
        js.ready = false;
        m.calls.clear();
        js.stop(&mut m, "shop");
        assert!(m.calls.is_empty());
    }

    #[test]
    fn run_ref_and_tick_rules() {
        let mut m = Mock::new();
        let mut js = Js::new();
        assert_eq!(js.run(&mut m, "shop", "a.js", ""), "its JavaScript did not start");
        let mut m = Mock::new();
        let mut js = Js::new();
        js.init(&mut m, DIR).unwrap();
        assert_eq!(js.run(&mut m, "shop", "a.js", "x"), "its JavaScript did not start");
        let (mut js, mut m) = start_cs("shop");
        let ctx = js.res["shop"].ctx;
        m.calls.clear();
        assert_eq!(js.run(&mut m, "shop", "a.js", "let a = 1;"), "");
        let entry = m.run_scripts.last().unwrap();
        assert_eq!(entry.0, ctx);
        assert_eq!(entry.1, "shop/a.js");
        assert_eq!(entry.2, "let a = 1;");
        assert!(m.calls.contains(&"checkpoint:256".to_string()));
        m.script_results
            .entry("shop/b.js".to_string())
            .or_default()
            .push_back(RunResult::Failed(report(None, Some("run fail"))));
        assert_eq!(js.run(&mut m, "shop", "b.js", "x"), "run fail");

        let mut fresh = Js::new();
        let mut out = b"old".to_vec();
        assert!(!fresh.r#ref(&mut m, "shop", "id", "src", b"p", &mut out));
        assert_eq!(out, ERR_NOT_RUNNING.as_bytes());
        let (mut js, mut m) = start_cs("shop");
        m.calls.clear();
        m.ref_call = ok_call(0x999);
        m.bytes_results.insert(0x999, b"out bytes".to_vec());
        let mut out = Vec::new();
        assert!(js.r#ref(&mut m, "shop", "id1", "file.js", b"pay", &mut out));
        assert_eq!(out, b"out bytes");
        assert!(m.calls.contains(&"call_api_ref:771:512:768:shop:id1:file.js:pay".to_string()));
        assert!(m.calls.contains(&"bytes_of:2457".to_string()));
        m.ref_call = empty_call(report(None, Some("ref failed")));
        out.clear();
        assert!(!js.r#ref(&mut m, "shop", "id", "src", b"", &mut out));
        assert_eq!(out, b"ref failed");
        m.ref_call = empty_call(test_report(true, None, None));
        assert!(!js.r#ref(&mut m, "shop", "id", "src", b"", &mut out));
        assert_eq!(out, b"stopped: it ran for more than 10 seconds");

        m.calls.clear();
        js.tick(&mut m, "nope");
        assert!(m.calls.is_empty());
        js.tick(&mut m, "shop");
        assert!(m.calls.contains(&"call_api_tick:772:512:768:shop".to_string()));
        assert!(m.errors_out.is_empty());
        m.tick_call = empty_call(report(None, Some("tick fail")));
        m.calls.clear();
        m.errors_out.clear();
        js.tick(&mut m, "shop");
        assert_eq!(m.errors_out, vec![("shop".to_string(), "tick fail".to_string())]);
        assert!(m.calls.contains(&"checkpoint:256".to_string()));
        m.tick_call = empty_call(test_report(true, None, None));
        m.errors_out.clear();
        js.tick(&mut m, "shop");
        assert_eq!(
            m.errors_out,
            vec![("shop".to_string(), "stopped: it ran for more than 10 seconds".to_string())]
        );
        m.tick_call = empty_call(report(None, None));
        m.errors_out.clear();
        js.tick(&mut m, "shop");
        assert!(m.errors_out.is_empty());
    }

    #[test]
    fn unavailable_build_fallbacks() {
        assert!(!unavailable::ready());
        assert_eq!(unavailable::version(), "");
        assert_eq!(unavailable::init(), Err(NO_JS_WHY.to_string()));
        assert_eq!(unavailable::start(), NO_JS);
        assert_eq!(unavailable::run(), NO_JS);
        unavailable::stop();
        let mut out = Vec::new();
        assert!(!unavailable::r#ref(&mut out));
        assert_eq!(out, NO_JS.as_bytes());
        unavailable::tick();
        assert_eq!(NO_JS, "JavaScript is not in this vimp.asi");
    }
}
