use std::sync::Arc;

use crate::cs;
use crate::js;

pub type LuaBridge =
    Arc<dyn Fn(&str, &str, &str, &str, &[u8], &mut Vec<u8>) -> bool + Send + Sync>;
pub type FileBridge = Arc<dyn Fn(&str, &str) -> Option<Vec<u8>> + Send + Sync>;
pub type PrintBridge = Arc<dyn Fn(&str, &str) + Send + Sync>;
pub type ErrorBridge = Arc<dyn Fn(&str, &str, &str) + Send + Sync>;
pub type LogBridge = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Clone)]
pub struct Bridges {
    pub lua: LuaBridge,
    pub file: FileBridge,
    pub print: PrintBridge,
    pub error: ErrorBridge,
    pub log: LogBridge,
}

pub trait RuntimeHost: Send {
    fn js(&mut self) -> &mut dyn js::Host;
    fn cs(&mut self) -> &mut dyn cs::Host;
}

pub struct Runtimes {
    js: js::Js,
    cs: cs::Cs,
    host: Box<dyn RuntimeHost>,
}

impl Runtimes {
    pub fn new(host: Box<dyn RuntimeHost>) -> Self {
        Runtimes {
            js: js::Js::new(),
            cs: cs::Cs::new(),
            host,
        }
    }

    pub fn js_ready(&self) -> bool {
        self.js.ready()
    }

    pub fn cs_ready(&self) -> bool {
        self.cs.ready()
    }

    pub fn js_version(&mut self) -> String {
        let host = self.host.js();
        self.js.version(host)
    }

    pub fn cs_version(&self) -> String {
        self.cs.version()
    }

    pub fn init_js(&mut self, dir: &str) -> Result<String, String> {
        let host = self.host.js();
        self.js.init(host, dir)?;
        let host = self.host.js();
        Ok(self.js.version(host))
    }

    pub fn init_cs(&mut self, dir: &str) -> Result<String, String> {
        let host = self.host.cs();
        self.cs.init(host, dir)?;
        Ok(self.cs.version())
    }

    pub fn start_js(&mut self, res: &str) -> String {
        let host = self.host.js();
        self.js.start(host, res)
    }

    pub fn start_cs(&mut self, res: &str) -> String {
        let host = self.host.cs();
        self.cs.start(host, res)
    }

    pub fn run_js(&mut self, res: &str, file: &str, src: &str) -> String {
        let host = self.host.js();
        self.js.run(host, res, file, src)
    }

    pub fn load_cs(&mut self, res: &str, file: &str, bytes: &[u8]) -> String {
        let host = self.host.cs();
        self.cs.load(host, res, file, bytes)
    }

    pub fn stop_js(&mut self, res: &str) {
        let host = self.host.js();
        self.js.stop(host, res);
    }

    pub fn stop_cs(&mut self, res: &str) {
        let host = self.host.cs();
        self.cs.stop(host, res);
    }

    pub fn tick_js(&mut self, res: &str) {
        let host = self.host.js();
        self.js.tick(host, res);
    }

    pub fn tick_cs(&mut self, res: &str) {
        let host = self.host.cs();
        self.cs.tick(host, res);
    }

    pub fn ref_js(
        &mut self,
        res: &str,
        id: &str,
        src: &str,
        payload: &[u8],
        out: &mut Vec<u8>,
    ) -> bool {
        let host = self.host.js();
        self.js.r#ref(host, res, id, src, payload, out)
    }

    pub fn ref_cs(
        &mut self,
        res: &str,
        id: &str,
        src: &str,
        payload: &[u8],
        out: &mut Vec<u8>,
    ) -> bool {
        let host = self.host.cs();
        self.cs.r#ref(host, res, id, src, payload, out)
    }
}

#[cfg(test)]
pub(crate) mod mock {
    use super::*;
    use crate::cs::{DispatchStep, HostErrors};
    use crate::js::{ApiCall, CallResult, ErrorReport, RunResult};
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::Mutex;

    pub struct MockState {
        pub calls: Vec<String>,
        pub js_version: String,
        pub cs_version: String,
        pub js_fail_load_at: Option<usize>,
        pub js_load_err: u32,
        pub js_file_attrs_valid: bool,
        pub js_icu_ok: bool,
        pub js_v8_ok: bool,
        pub js_start_error: Option<String>,
        pub js_run_error: Option<String>,
        pub js_ref_error: Option<String>,
        pub js_ref_out: Vec<u8>,
        pub cs_dotnet: String,
        pub cs_dirs: BTreeMap<String, Vec<String>>,
        pub cs_exists: BTreeSet<String>,
        pub cs_start_error: Option<String>,
        pub cs_load_errors: BTreeMap<String, String>,
        pub cs_ref_error: Option<String>,
        pub cs_ref_out: Vec<u8>,
        pub cs_host_call_on_load: bool,
        pub cs_continue_out: Vec<u8>,
        pub lua_on_tick: bool,
        pub lua_calls: Vec<(String, String, String, String, Vec<u8>)>,
        pub lua_outs: Vec<Vec<u8>>,
        pub file_calls: Vec<(String, String)>,
        pub pending_continue: bool,
        pub js_print_on_start: Option<String>,
        pub cs_tick_error: Option<String>,
    }

    impl MockState {
        fn new() -> Self {
            let mut cs_dirs = BTreeMap::new();
            cs_dirs.insert(
                "C:\\dotnet\\host\\fxr".to_string(),
                vec!["10.0.0".to_string()],
            );
            let mut cs_exists = BTreeSet::new();
            cs_exists.insert("C:\\dotnet\\host\\fxr\\10.0.0\\hostfxr.dll".to_string());
            cs_exists.insert("C:\\vimp\\cs\\CitizenFX.Core.Client.dll".to_string());
            MockState {
                calls: Vec::new(),
                js_version: "13.0.0".to_string(),
                cs_version: "10.0.0".to_string(),
                js_fail_load_at: None,
                js_load_err: 0,
                js_file_attrs_valid: true,
                js_icu_ok: true,
                js_v8_ok: true,
                js_start_error: None,
                js_run_error: None,
                js_ref_error: None,
                js_ref_out: Vec::new(),
                cs_dotnet: "C:\\dotnet".to_string(),
                cs_dirs,
                cs_exists,
                cs_start_error: None,
                cs_load_errors: BTreeMap::new(),
                cs_ref_error: None,
                cs_ref_out: Vec::new(),
                cs_host_call_on_load: false,
                cs_continue_out: Vec::new(),
                lua_on_tick: false,
                lua_calls: Vec::new(),
                lua_outs: Vec::new(),
                file_calls: Vec::new(),
                pending_continue: false,
                js_print_on_start: None,
                cs_tick_error: None,
            }
        }
    }

    pub struct MockRt {
        pub state: Arc<Mutex<MockState>>,
        bridges: Bridges,
        js_load_calls: usize,
        terminating: bool,
        next_ctx: u64,
        now: u64,
    }

    fn err_report(msg: &str) -> ErrorReport {
        ErrorReport {
            terminated: false,
            stack: Some(msg.to_string()),
            exception: None,
            has_message: false,
            script_name: None,
            line: None,
        }
    }

    fn ok_call(v: u64) -> ApiCall {
        ApiCall {
            result: CallResult::Value(v),
            error: ErrorReport::default(),
        }
    }

    fn fail_call(msg: &str) -> ApiCall {
        ApiCall {
            result: CallResult::Empty,
            error: err_report(msg),
        }
    }

    impl MockRt {
        pub fn new(bridges: Bridges) -> (Self, Arc<Mutex<MockState>>) {
            let state = Arc::new(Mutex::new(MockState::new()));
            (
                MockRt {
                    state: state.clone(),
                    bridges,
                    js_load_calls: 0,
                    terminating: false,
                    next_ctx: 0x500,
                    now: 0,
                },
                state,
            )
        }

        fn bridge_lua(
            &mut self,
            res: &str,
            op: &str,
            a: &str,
            b: &str,
            payload: &[u8],
            out: &mut Vec<u8>,
        ) -> bool {
            let ok = (self.bridges.lua)(res, op, a, b, payload, out);
            let mut st = self.state.lock().unwrap();
            st.lua_calls.push((
                res.to_string(),
                op.to_string(),
                a.to_string(),
                b.to_string(),
                payload.to_vec(),
            ));
            st.lua_outs.push(out.clone());
            ok
        }

        fn bridge_file(&mut self, res: &str, name: &str, out: &mut Vec<u8>) -> bool {
            let got = (self.bridges.file)(res, name);
            let mut st = self.state.lock().unwrap();
            st.file_calls.push((res.to_string(), name.to_string()));
            match got {
                Some(bytes) => {
                    *out = bytes;
                    true
                }
                None => false,
            }
        }

        fn bridge_print(&mut self, res: &str, line: &str) {
            (self.bridges.print)(res, line);
            self.record(format!("print:{}:{}", res, line));
        }

        fn bridge_error(&mut self, runtime: &str, res: &str, e: &str) {
            (self.bridges.error)(runtime, res, e);
            self.record(format!("error:{}:{}:{}", runtime, res, e));
        }

        fn bridge_log(&mut self, line: &str) {
            (self.bridges.log)(line);
            self.record(format!("log:{}", line));
        }

        fn record(&self, line: String) {
            self.state.lock().unwrap().calls.push(line);
        }

        fn next_now(&mut self) -> u64 {
            let v = self.now;
            self.now += 1;
            v
        }

        fn cs_step(&mut self, fields: &[Vec<u8>]) -> DispatchStep {
            let field = |i: usize| {
                fields
                    .get(i)
                    .map(|f| String::from_utf8_lossy(f).into_owned())
                    .unwrap_or_default()
            };
            let op = field(0);
            let res = field(1);
            let file = field(2);
            let mut st = self.state.lock().unwrap();
            st.calls.push(format!("cs:{}:{}:{}", op, res, file));
            match op.as_str() {
                "start" => match st.cs_start_error.clone() {
                    Some(e) => DispatchStep::Done(1, e.into_bytes()),
                    None => DispatchStep::Done(0, Vec::new()),
                },
                "load" => {
                    if st.cs_host_call_on_load {
                        st.pending_continue = true;
                        return DispatchStep::HostCall(vec![
                            res.into_bytes(),
                            b"file".to_vec(),
                            file.into_bytes(),
                            Vec::new(),
                            Vec::new(),
                        ]);
                    }
                    match st.cs_load_errors.get(&file) {
                        Some(e) => DispatchStep::Done(1, e.clone().into_bytes()),
                        None => DispatchStep::Done(0, Vec::new()),
                    }
                }
                "ref" => match st.cs_ref_error.clone() {
                    Some(e) => DispatchStep::Done(1, e.into_bytes()),
                    None => DispatchStep::Done(0, st.cs_ref_out.clone()),
                },
                "tick" => match st.cs_tick_error.clone() {
                    Some(e) => DispatchStep::Done(1, e.into_bytes()),
                    None => DispatchStep::Done(0, Vec::new()),
                },
                _ => DispatchStep::Done(0, Vec::new()),
            }
        }
    }

    impl RuntimeHost for MockRt {
        fn js(&mut self) -> &mut dyn js::Host {
            self
        }

        fn cs(&mut self) -> &mut dyn cs::Host {
            self
        }
    }

    impl js::Host for MockRt {
        fn env_lua(
            &mut self,
            res: &str,
            op: &str,
            a: &str,
            b: &str,
            payload: &[u8],
            out: &mut Vec<u8>,
        ) -> bool {
            self.bridge_lua(res, op, a, b, payload, out)
        }

        fn env_print(&mut self, res: &str, line: &str) {
            self.bridge_print(res, line);
        }

        fn env_error(&mut self, res: &str, e: &str) {
            self.bridge_error("js", res, e);
        }

        fn env_log(&mut self, line: &str) {
            self.bridge_log(line);
        }

        fn load_library(&mut self, path: &str, flags: u32) -> Result<(), u32> {
            self.js_load_calls += 1;
            let n = self.js_load_calls;
            let mut st = self.state.lock().unwrap();
            st.calls.push(format!("js_load:{}:{}", path, flags));
            if st.js_fail_load_at == Some(n) {
                Err(st.js_load_err)
            } else {
                Ok(())
            }
        }

        fn file_attributes_valid(&mut self, dir: &str) -> bool {
            let mut st = self.state.lock().unwrap();
            st.calls.push(format!("js_file_attrs:{}", dir));
            st.js_file_attrs_valid
        }

        fn initialize_icu(&mut self, path: &str) -> bool {
            let mut st = self.state.lock().unwrap();
            st.calls.push(format!("js_icu:{}", path));
            st.js_icu_ok
        }

        fn initialize_platform(&mut self, threads: usize) {
            self.record(format!("js_platform:{}", threads));
        }

        fn initialize_v8(&mut self) -> bool {
            let mut st = self.state.lock().unwrap();
            st.calls.push("js_v8".to_string());
            st.js_v8_ok
        }

        fn create_isolate(&mut self, heap_limit: usize) -> u64 {
            self.record(format!("js_isolate:{}", heap_limit));
            0x100
        }

        fn create_host_context(&mut self, iso: u64) -> u64 {
            self.record(format!("js_host_ctx:{}", iso));
            0x200
        }

        fn run_script(&mut self, ctx: u64, name: &str, _src: &str) -> RunResult {
            let mut st = self.state.lock().unwrap();
            st.calls.push(format!("js_run:{}:{}", ctx, name));
            if name == js::K_JS_API_NAME || name == js::K_JS_CLIENT_NAME {
                return RunResult::Value(0x300);
            }
            match st.js_run_error.clone() {
                Some(e) => RunResult::Failed(err_report(&e)),
                None => RunResult::Value(0x301),
            }
        }

        fn value_is_object(&mut self, value: u64) -> bool {
            self.record(format!("js_is_object:{}", value));
            true
        }

        fn api_function(&mut self, api: u64, host_ctx: u64, name: &str) -> Option<u64> {
            self.record(format!("js_api_fn:{}:{}:{}", api, host_ctx, name));
            match name {
                "start" => Some(0x301),
                "stop" => Some(0x302),
                "ref" => Some(0x303),
                "tick" => Some(0x304),
                "native" => Some(0x305),
                _ => None,
            }
        }

        fn spawn_watch_thread(&mut self) {
            self.record("js_watch".to_string());
        }

        fn v8_version(&mut self) -> String {
            let mut st = self.state.lock().unwrap();
            st.calls.push("js_version".to_string());
            st.js_version.clone()
        }

        fn thread_stack(&mut self) -> (usize, usize) {
            self.record("js_stack".to_string());
            (0x1000, 0x5000)
        }

        fn set_stack_limit(&mut self, iso: u64, limit: usize) {
            self.record(format!("js_stack_limit:{}:{}", iso, limit));
        }

        fn now_ms(&mut self) -> u64 {
            self.next_now()
        }

        fn cancel_terminate_execution(&mut self, iso: u64) {
            self.terminating = false;
            self.record(format!("js_cancel_terminate:{}", iso));
        }

        fn terminate_execution(&mut self, iso: u64) {
            self.terminating = true;
            self.record(format!("js_terminate:{}", iso));
        }

        fn is_execution_terminating(&mut self, iso: u64) -> bool {
            self.record(format!("js_is_terminating:{}", iso));
            self.terminating
        }

        fn perform_microtask_checkpoint(&mut self, iso: u64) {
            self.record(format!("js_checkpoint:{}", iso));
        }

        fn sleep_ms(&mut self, ms: u64) {
            self.record(format!("js_sleep:{}", ms));
        }

        fn create_resource_context(&mut self, iso: u64, res: &str) -> u64 {
            self.record(format!("js_res_ctx:{}:{}", iso, res));
            let v = self.next_ctx;
            self.next_ctx += 1;
            v
        }

        fn set_security_token(&mut self, ctx: u64, host_ctx: u64) {
            self.record(format!("js_token:{}:{}", ctx, host_ctx));
        }

        fn context_global(&mut self, ctx: u64) -> u64 {
            self.record(format!("js_global:{}", ctx));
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
            let (err, print_line) = {
                let mut st = self.state.lock().unwrap();
                st.calls.push(format!(
                    "js_start:{}:{}:{}:{}:{}",
                    function, host_ctx, api, res, global
                ));
                (st.js_start_error.clone(), st.js_print_on_start.clone())
            };
            if let Some(line) = print_line {
                self.bridge_print(res, &line);
            }
            match err {
                Some(e) => fail_call(&e),
                None => ok_call(0x900),
            }
        }

        fn call_api_stop(
            &mut self,
            function: u64,
            host_ctx: u64,
            api: u64,
            res: &str,
        ) -> ApiCall {
            self.record(format!(
                "js_stop:{}:{}:{}:{}",
                function, host_ctx, api, res
            ));
            ok_call(0x901)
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
            let mut st = self.state.lock().unwrap();
            st.calls.push(format!(
                "js_ref:{}:{}:{}:{}:{}:{}:{}",
                function,
                host_ctx,
                api,
                res,
                id,
                src,
                String::from_utf8_lossy(payload)
            ));
            match st.js_ref_error.clone() {
                Some(e) => fail_call(&e),
                None => ok_call(0x990),
            }
        }

        fn call_api_tick(
            &mut self,
            function: u64,
            host_ctx: u64,
            api: u64,
            res: &str,
        ) -> ApiCall {
            let lua_tick = {
                let mut st = self.state.lock().unwrap();
                st.calls.push(format!(
                    "js_tick:{}:{}:{}:{}",
                    function, host_ctx, api, res
                ));
                st.lua_on_tick
            };
            if lua_tick {
                let mut out: Vec<u8> = Vec::new();
                let ok = self.bridge_lua(res, "tick", "", "", &[], &mut out);
                if !ok {
                    return fail_call(&String::from_utf8_lossy(&out));
                }
            }
            ok_call(0x903)
        }

        fn call_api_native(
            &mut self,
            function: u64,
            host_ctx: u64,
            api: u64,
            res: &str,
            prop: &str,
        ) -> ApiCall {
            self.record(format!(
                "js_native:{}:{}:{}:{}:{}",
                function, host_ctx, api, res, prop
            ));
            ok_call(0x904)
        }

        fn bytes_of(&mut self, value: u64) -> Vec<u8> {
            let mut st = self.state.lock().unwrap();
            st.calls.push(format!("js_bytes:{}", value));
            st.js_ref_out.clone()
        }

        fn value_is_function(&mut self, value: u64) -> bool {
            self.record(format!("js_is_fn:{}", value));
            true
        }

        fn current_context(&mut self, iso: u64) -> u64 {
            self.record(format!("js_current_ctx:{}", iso));
            0x777
        }

        fn create_data_property(
            &mut self,
            ctx: u64,
            holder: u64,
            prop: &str,
            function: u64,
        ) -> bool {
            self.record(format!(
                "js_prop:{}:{}:{}:{}",
                ctx, holder, prop, function
            ));
            true
        }

        fn creation_context(&mut self, value: u64) -> Option<u64> {
            self.record(format!("js_creation_ctx:{}", value));
            None
        }

        fn perf_frequency(&mut self) -> i64 {
            self.record("js_perf_freq".to_string());
            1_000_000
        }

        fn perf_counter(&mut self) -> i64 {
            self.record("js_perf_counter".to_string());
            250_000
        }
    }

    impl cs::Host for MockRt {
        fn dotnet_dir(&mut self) -> String {
            let mut st = self.state.lock().unwrap();
            st.calls.push("cs_dotnet_dir".to_string());
            st.cs_dotnet.clone()
        }

        fn env_var(&mut self, name: &str) -> Option<String> {
            self.record(format!("cs_env_var:{}", name));
            None
        }

        fn registry_install_location(&mut self) -> Option<String> {
            self.record("cs_registry".to_string());
            None
        }

        fn exists(&mut self, path: &str) -> bool {
            let mut st = self.state.lock().unwrap();
            st.calls.push(format!("cs_exists:{}", path));
            st.cs_exists.contains(path)
        }

        fn list_dir(&mut self, path: &str) -> Vec<String> {
            let mut st = self.state.lock().unwrap();
            st.calls.push(format!("cs_list_dir:{}", path));
            st.cs_dirs.get(path).cloned().unwrap_or_default()
        }

        fn load_library(&mut self, path: &str, flags: u32) -> Option<u64> {
            self.record(format!("cs_load_lib:{}:{}", path, flags));
            Some(0x100)
        }

        fn get_proc(&mut self, lib: u64, name: &str) -> Option<u64> {
            self.record(format!("cs_get_proc:{}:{}", lib, name));
            match name {
                cs::HOSTFXR_INIT => Some(0x101),
                cs::HOSTFXR_GET_DELEGATE => Some(0x102),
                cs::HOSTFXR_CLOSE => Some(0x103),
                cs::HOSTFXR_SET_ERROR_WRITER => Some(0x104),
                _ => None,
            }
        }

        fn set_error_writer(&mut self, proc_handle: u64, enabled: bool, _errors: &mut HostErrors) {
            self.record(format!("cs_error_writer:{}:{}", proc_handle, enabled));
        }

        fn fxr_init(
            &mut self,
            init: u64,
            config: &str,
            dotnet_root: &str,
            _errors: &mut HostErrors,
        ) -> (i32, Option<u64>) {
            self.record(format!(
                "cs_fxr_init:{}:{}:{}",
                init, config, dotnet_root
            ));
            (0, Some(0x200))
        }

        fn fxr_get_delegate(
            &mut self,
            get_delegate: u64,
            ctx: u64,
            delegate_type: i32,
            _errors: &mut HostErrors,
        ) -> Option<u64> {
            self.record(format!(
                "cs_fxr_get:{}:{}:{}",
                get_delegate, ctx, delegate_type
            ));
            Some(0x300)
        }

        fn fxr_close(&mut self, close: u64, ctx: u64) {
            self.record(format!("cs_fxr_close:{}:{}", close, ctx));
        }

        fn load_api_fn(
            &mut self,
            load: u64,
            assembly: &str,
            type_name: &str,
            method: &str,
            delegate_type: i64,
            _errors: &mut HostErrors,
        ) -> Option<u64> {
            self.record(format!(
                "cs_load_fn:{}:{}:{}:{}:{}",
                load, assembly, type_name, method, delegate_type
            ));
            match method {
                "Init" => Some(0x400),
                "Dispatch" => Some(0x500),
                _ => None,
            }
        }

        fn api_init(&mut self, init_fn: u64) -> i32 {
            self.record(format!("cs_api_init:{}", init_fn));
            0
        }

        fn api_dispatch(&mut self, dispatch: u64, fields: &[&[u8]]) -> (i32, Vec<u8>) {
            let mut st = self.state.lock().unwrap();
            let joined: String = fields
                .iter()
                .map(|f| String::from_utf8_lossy(f).into_owned())
                .collect::<Vec<_>>()
                .join("|");
            st.calls.push(format!("cs_api_dispatch:{}:{}", dispatch, joined));
            (0, st.cs_version.clone().into_bytes())
        }

        fn dispatch_start(&mut self, dispatch: u64, fields: &[Vec<u8>]) -> DispatchStep {
            self.record(format!("cs_dispatch:{}", dispatch));
            self.cs_step(fields)
        }

        fn dispatch_continue(&mut self, host_call_ok: bool, out: &[u8]) -> DispatchStep {
            let mut st = self.state.lock().unwrap();
            st.calls.push(format!(
                "cs_continue:{}:{}",
                host_call_ok,
                String::from_utf8_lossy(out)
            ));
            if st.pending_continue {
                st.pending_continue = false;
                if host_call_ok {
                    return DispatchStep::Done(0, st.cs_continue_out.clone());
                }
                return DispatchStep::Done(1, out.to_vec());
            }
            DispatchStep::Done(0, Vec::new())
        }

        fn env_lua(
            &mut self,
            res: &str,
            op: &str,
            a: &str,
            b: &str,
            payload: &[u8],
            out: &mut Vec<u8>,
        ) -> bool {
            self.bridge_lua(res, op, a, b, payload, out)
        }

        fn env_file(&mut self, res: &str, name: &str, out: &mut Vec<u8>) -> bool {
            self.bridge_file(res, name, out)
        }

        fn env_print(&mut self, res: &str, line: &str) {
            self.bridge_print(res, line);
        }

        fn env_error(&mut self, res: &str, e: &str) {
            self.bridge_error("cs", res, e);
        }

        fn env_log(&mut self, line: &str) {
            self.bridge_log(line);
        }

        fn now_ms(&mut self) -> u64 {
            self.next_now()
        }

        fn spawn_net_thread(&mut self) {
            self.record("cs_net_thread".to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::mock::*;
    use super::*;
    use mlua::{Lua, MultiValue, Value};

    fn plain_bridges() -> Bridges {
        Bridges {
            lua: Arc::new(|_, _, _, _, _, out| {
                out.clear();
                false
            }),
            file: Arc::new(|_, _| None),
            print: Arc::new(|_, _| {}),
            error: Arc::new(|_, _, _| {}),
            log: Arc::new(|_| {}),
        }
    }

    fn booted() -> (Runtimes, Arc<std::sync::Mutex<MockState>>) {
        let (host, state) = MockRt::new(plain_bridges());
        let mut rt = Runtimes::new(Box::new(host));
        assert_eq!(rt.init_js("C:\\vimp\\v8\\"), Ok("13.0.0".to_string()));
        assert_eq!(rt.init_cs("C:\\vimp\\cs\\"), Ok("10.0.0".to_string()));
        assert!(rt.js_ready());
        assert!(rt.cs_ready());
        (rt, state)
    }

    #[test]
    fn initializes_js_and_cs_and_reports_versions() {
        let (mut rt, state) = booted();
        assert_eq!(rt.js_version(), "13.0.0");
        assert_eq!(rt.cs_version(), "10.0.0");
        let calls = state.lock().unwrap().calls.clone();
        assert!(calls.contains(&"js_load:C:\\vimp\\v8\\v8.dll:8".to_string()), "{:?}", calls);
        assert!(
            calls.contains(&"js_load:C:\\vimp\\v8\\v8_libplatform.dll:8".to_string()),
            "{:?}",
            calls
        );
        assert!(
            calls.contains(&"js_icu:C:\\vimp\\v8\\icudtl.dat".to_string()),
            "{:?}",
            calls
        );
        assert!(calls.iter().any(|c| c.contains("vimp/js_api.js")), "{:?}", calls);
        assert!(calls.iter().any(|c| c.contains("vimp/js_client.js")), "{:?}", calls);
        assert!(calls.iter().any(|c| c.starts_with("cs_fxr_init:257:")), "{:?}", calls);
        assert!(calls.iter().any(|c| c.starts_with("cs_api_dispatch:1280:hello")), "{:?}", calls);
    }

    #[test]
    fn js_init_failure_returns_reason_and_stays_unready() {
        let (host, state) = MockRt::new(plain_bridges());
        {
            let mut st = state.lock().unwrap();
            st.js_fail_load_at = Some(1);
            st.js_load_err = 2;
            st.js_file_attrs_valid = false;
        }
        let mut rt = Runtimes::new(Box::new(host));
        let why = rt.init_js("C:\\vimp\\v8\\").unwrap_err();
        assert_eq!(
            why,
            "v8.dll did not load from C:\\vimp\\v8\\ (error 2): no v8 folder; extract the release's VI-MP-runtimes zip into VI:MP's folder: the v8 folder needs all its files, and Windows the Visual C++ 2015-2022 x64 runtime"
        );
        assert!(!rt.js_ready());
        assert_eq!(rt.js_version(), "");
        let calls = state.lock().unwrap().calls.clone();
        assert!(calls.contains(&"js_file_attrs:C:\\vimp\\v8\\".to_string()), "{:?}", calls);
    }

    #[test]
    fn cs_init_failure_reports_no_dotnet() {
        let (host, state) = MockRt::new(plain_bridges());
        {
            let mut st = state.lock().unwrap();
            st.cs_dirs.clear();
            st.cs_exists.clear();
        }
        let mut rt = Runtimes::new(Box::new(host));
        assert_eq!(rt.init_cs("C:\\vimp\\cs\\"), Err(cs::ERR_NO_DOTNET.to_string()));
        assert!(!rt.cs_ready());
        assert_eq!(rt.cs_version(), "");
    }

    #[test]
    fn resource_lifecycle_start_run_load_tick_ref_stop() {
        let (mut rt, state) = booted();
        assert_eq!(rt.start_js("demo"), "");
        assert_eq!(rt.start_cs("demo"), "");
        assert_eq!(rt.run_js("demo", "main.js", "console.log(1)"), "");
        assert_eq!(rt.load_cs("demo", "app.net.dll", b"asm"), "");
        rt.tick_js("demo");
        rt.tick_cs("demo");
        let mut out = Vec::new();
        {
            let mut st = state.lock().unwrap();
            st.js_ref_out = b"js-answer".to_vec();
            st.cs_ref_out = b"cs-answer".to_vec();
        }
        assert!(rt.ref_js("demo", "3", "src", b"pl", &mut out));
        assert_eq!(out, b"js-answer");
        out.clear();
        assert!(rt.ref_cs("demo", "4", "src", b"pl", &mut out));
        assert_eq!(out, b"cs-answer");
        rt.stop_js("demo");
        rt.stop_cs("demo");
        let calls = state.lock().unwrap().calls.clone();
        assert!(calls.iter().any(|c| c.starts_with("js_start:") && c.contains(":demo:")), "{:?}", calls);
        assert!(calls.iter().any(|c| c.ends_with("js_run:1280:demo/main.js")), "{:?}", calls);
        assert!(calls.iter().any(|c| c == "cs:start:demo:"), "{:?}", calls);
        assert!(calls.iter().any(|c| c == "cs:load:demo:app.net.dll"), "{:?}", calls);
        assert!(calls.iter().any(|c| c.starts_with("js_tick:") && c.ends_with(":demo")), "{:?}", calls);
        assert!(calls.iter().any(|c| c == "cs:tick:demo:"), "{:?}", calls);
        assert!(calls.iter().any(|c| c.starts_with("js_ref:") && c.contains(":demo:3:src:pl")), "{:?}", calls);
        assert!(calls.iter().any(|c| c == "cs:ref:demo:4"), "{:?}", calls);
        assert!(calls.iter().any(|c| c.starts_with("js_stop:") && c.ends_with(":demo")), "{:?}", calls);
        assert!(calls.iter().any(|c| c == "cs:stop:demo:"), "{:?}", calls);
    }

    #[test]
    fn runtime_errors_pass_through_verbatim() {
        let (mut rt, state) = booted();
        assert_eq!(rt.start_js("demo"), "");
        assert_eq!(rt.start_cs("demo"), "");
        {
            let mut st = state.lock().unwrap();
            st.js_run_error = Some("TypeError: boom".to_string());
            st.cs_load_errors
                .insert("bad.net.dll".to_string(), "BadImageFormat".to_string());
            st.js_ref_error = Some("js ref failed".to_string());
            st.cs_ref_error = Some("cs ref failed".to_string());
        }
        assert_eq!(rt.run_js("demo", "bad.js", "x"), "TypeError: boom");
        assert_eq!(
            rt.load_cs("demo", "bad.net.dll", b"x"),
            "BadImageFormat"
        );
        let mut out = Vec::new();
        assert!(!rt.ref_js("demo", "1", "", b"", &mut out));
        assert_eq!(out, b"js ref failed");
        out.clear();
        assert!(!rt.ref_cs("demo", "1", "", b"", &mut out));
        assert_eq!(out, b"cs ref failed");
        let (mut rt2, state2) = booted();
        {
            let mut st = state2.lock().unwrap();
            st.js_start_error = Some("its JS broke".to_string());
            st.cs_start_error = Some("its CS broke".to_string());
        }
        assert_eq!(rt2.start_js("other"), "its JS broke");
        assert_eq!(rt2.start_cs("other"), "its CS broke");
    }

    #[test]
    fn bridges_reach_lua_and_resource_files() {
        let lua = Lua::new();
        let lua2 = lua.clone();
        let f = lua
            .create_function(|_, (op, a): (String, String)| Ok(format!("lua:{}:{}", op, a)))
            .unwrap();
        lua.globals().set("__vimp_rt_in", f).unwrap();
        let lua_bridge: LuaBridge = Arc::new(move |_res, op, a, _b, _payload, out| {
            let globals = lua2.globals();
            let target: Value = match globals.get("__vimp_rt_in") {
                Ok(v) => v,
                Err(_) => return false,
            };
            let Value::Function(func) = target else {
                return false;
            };
            let (Ok(opv), Ok(av)) = (
                lua2.create_string(op.as_bytes()),
                lua2.create_string(a.as_bytes()),
            ) else {
                return false;
            };
            match func.call::<Value>(MultiValue::from_vec(vec![
                Value::String(opv),
                Value::String(av),
            ])) {
                Ok(Value::String(s)) => {
                    *out = s.as_bytes().to_vec();
                    true
                }
                Ok(_) => {
                    out.clear();
                    true
                }
                Err(e) => {
                    *out = e.to_string().into_bytes();
                    false
                }
            }
        });
        let file_bridge: FileBridge = Arc::new(|res, name| {
            if res == "demo" && name == "app.net.dll" {
                Some(b"file-bytes".to_vec())
            } else {
                None
            }
        });
        let (host, state) = MockRt::new(Bridges {
            lua: lua_bridge,
            file: file_bridge,
            print: Arc::new(|_, _| {}),
            error: Arc::new(|_, _, _| {}),
            log: Arc::new(|_| {}),
        });
        let mut rt = Runtimes::new(Box::new(host));
        assert_eq!(rt.init_js("C:\\vimp\\v8\\"), Ok("13.0.0".to_string()));
        assert_eq!(rt.init_cs("C:\\vimp\\cs\\"), Ok("10.0.0".to_string()));
        assert_eq!(rt.start_js("demo"), "");
        assert_eq!(rt.start_cs("demo"), "");
        {
            let mut st = state.lock().unwrap();
            st.lua_on_tick = true;
            st.cs_host_call_on_load = true;
        }
        rt.tick_js("demo");
        assert_eq!(rt.load_cs("demo", "app.net.dll", b"asm"), "");
        {
            let st = state.lock().unwrap();
            assert_eq!(
                st.lua_calls,
                vec![(
                    "demo".to_string(),
                    "tick".to_string(),
                    String::new(),
                    String::new(),
                    Vec::new()
                )]
            );
            assert_eq!(st.lua_outs, vec![b"lua:tick:".to_vec()]);
            assert_eq!(
                st.file_calls,
                vec![("demo".to_string(), "app.net.dll".to_string())]
            );
            assert!(
                st.calls.iter().any(|c| c == "cs_continue:true:file-bytes"),
                "{:?}",
                st.calls
            );
        }
    }

    #[test]
    fn print_error_and_log_forward_through_the_bridges() {
        let prints = Arc::new(std::sync::Mutex::new(Vec::<(String, String)>::new()));
        let errors = Arc::new(std::sync::Mutex::new(Vec::<(String, String, String)>::new()));
        let logs = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let p2 = prints.clone();
        let e2 = errors.clone();
        let l2 = logs.clone();
        let (host, state) = MockRt::new(Bridges {
            lua: Arc::new(|_, _, _, _, _, out| {
                out.clear();
                false
            }),
            file: Arc::new(|_, _| None),
            print: Arc::new(move |res, line| {
                p2.lock()
                    .unwrap()
                    .push((res.to_string(), line.to_string()));
            }),
            error: Arc::new(move |runtime, res, e| {
                e2.lock().unwrap().push((
                    runtime.to_string(),
                    res.to_string(),
                    e.to_string(),
                ));
            }),
            log: Arc::new(move |line| {
                l2.lock().unwrap().push(line.to_string());
            }),
        });
        let mut rt = Runtimes::new(Box::new(host));
        assert_eq!(rt.init_js("C:\\vimp\\v8\\"), Ok("13.0.0".to_string()));
        assert_eq!(rt.init_cs("C:\\vimp\\cs\\"), Ok("10.0.0".to_string()));
        {
            let mut st = state.lock().unwrap();
            st.js_print_on_start = Some("hello from js".to_string());
            st.cs_tick_error = Some("boom in cs".to_string());
        }
        assert_eq!(rt.start_js("demo"), "");
        assert_eq!(rt.start_cs("demo"), "");
        rt.tick_cs("demo");
        assert_eq!(
            prints.lock().unwrap().clone(),
            vec![("demo".to_string(), "hello from js".to_string())]
        );
        assert_eq!(
            errors.lock().unwrap().clone(),
            vec![(
                "cs".to_string(),
                "demo".to_string(),
                "tick: boom in cs".to_string()
            )]
        );
        assert!(logs.lock().unwrap().is_empty());
    }
}
