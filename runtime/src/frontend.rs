pub use crate::mapreveal::{
    K_BUILD, K_LAUNCH_UI_APP_RVA, K_PARAMS_INIT_RVA, K_UI_APP_INIT_RVA, K_UI_APP_MGR_PTR_RVA,
};

pub const K_PAUSE_APP: u32 = 0x01C4_6AD2;
pub const K_SETTINGS_APP: u32 = 0x7241_7E17;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub ask: u32,
    pub ready: i32,
    pub opened: i32,
}

impl Default for State {
    fn default() -> Self {
        State {
            ask: 0,
            ready: -1,
            opened: 0,
        }
    }
}

#[derive(Debug, Default)]
pub struct Frontend {
    state: State,
}

pub trait Host {
    fn game_version(&mut self) -> u32;
    fn log(&mut self, line: String);
    fn bad_site(&mut self) -> Option<String>;
    fn base(&mut self) -> u64;
    fn ui_app_init(&mut self, addr: u64) -> bool;
    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool;
    fn params_init(&mut self, addr: u64, params: &mut [u8; 32], value: u32) -> bool;
    fn launch_ui_app(
        &mut self,
        addr: u64,
        mgr: u64,
        app: u32,
        sub: u32,
        params: &[u8; 32],
        close_existing: bool,
        direct: bool,
    ) -> Option<i32>;
}

pub fn name_of(app: u32) -> &'static str {
    if app == K_SETTINGS_APP {
        "settings screen"
    } else {
        "pause menu"
    }
}

pub fn guarded_launch<H: Host + ?Sized>(
    host: &mut H,
    base: u64,
    app: u32,
) -> (bool, i32) {
    if !host.ui_app_init(base.wrapping_add(u64::from(K_UI_APP_INIT_RVA))) {
        return (false, -1);
    }
    let mut raw = [0u8; 8];
    if !host.read_bytes(base.wrapping_add(u64::from(K_UI_APP_MGR_PTR_RVA)), &mut raw) {
        return (false, -1);
    }
    let mgr = u64::from_le_bytes(raw);
    if mgr == 0 || mgr < 0x10000 {
        return (false, -1);
    }
    let mut params = [0u8; 32];
    if !host.params_init(
        base.wrapping_add(u64::from(K_PARAMS_INIT_RVA)),
        &mut params,
        0,
    ) {
        return (false, -1);
    }
    match host.launch_ui_app(
        base.wrapping_add(u64::from(K_LAUNCH_UI_APP_RVA)),
        mgr,
        app,
        0,
        &params,
        false,
        false,
    ) {
        Some(result) => (true, result),
        None => (false, -1),
    }
}

impl Frontend {
    pub fn new() -> Self {
        Frontend::default()
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn ready<H: Host + ?Sized>(&mut self, host: &mut H) -> bool {
        if self.state.ready < 0 {
            self.state.ready = 0;
            let version = host.game_version();
            if version != K_BUILD {
                host.log(format!(
                    "pause: this game build ({}) is not 1.0.2.1: ActivateFrontendMenu opens nothing",
                    version
                ));
            } else if let Some(bad) = host.bad_site() {
                host.log(format!(
                    "pause: {} is not what build 1.0.2.1 has there: ActivateFrontendMenu opens nothing",
                    bad
                ));
            } else {
                self.state.ready = 1;
            }
        }
        self.state.ready == 1
    }

    pub fn open(&mut self, settings: bool) {
        self.state.ask = if settings {
            K_SETTINGS_APP
        } else {
            K_PAUSE_APP
        };
    }

    pub fn step<H: Host + ?Sized>(&mut self, host: &mut H) {
        if self.state.ask == 0 {
            return;
        }
        let app = self.state.ask;
        self.state.ask = 0;
        if !self.ready(host) {
            return;
        }
        let base = host.base();
        let (ok, res) = guarded_launch(host, base, app);
        if !ok {
            self.state.ready = 0;
            host.log(format!(
                "pause: opening the game's {} faulted: ActivateFrontendMenu opens nothing from now on",
                name_of(app)
            ));
            return;
        }
        self.state.opened += 1;
        if self.state.opened <= 3 || self.state.opened % 50 == 0 {
            host.log(format!(
                "pause: the game's {} asked to open (the game answered {}; {} so far)",
                name_of(app),
                res,
                self.state.opened
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const BASE: u64 = 0x1_4000_0000;
    const MGR: u64 = 0x2_1234_5678;

    struct Mock {
        version: u32,
        bad_site: Option<String>,
        base: u64,
        mem: BTreeMap<u64, u8>,
        read_fault: bool,
        ui_fault: bool,
        params_fault: bool,
        launch_result: Option<i32>,
        logs: Vec<String>,
        events: Vec<&'static str>,
        version_calls: usize,
        bad_calls: usize,
        base_calls: usize,
        ui_addrs: Vec<u64>,
        read_addrs: Vec<(u64, usize)>,
        params_addrs: Vec<(u64, u32)>,
        params_seen: Vec<[u8; 32]>,
        launch_calls: Vec<(u64, u64, u32, u32, [u8; 32], bool, bool)>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                version: K_BUILD,
                bad_site: None,
                base: BASE,
                mem: BTreeMap::new(),
                read_fault: false,
                ui_fault: false,
                params_fault: false,
                launch_result: Some(0),
                logs: Vec::new(),
                events: Vec::new(),
                version_calls: 0,
                bad_calls: 0,
                base_calls: 0,
                ui_addrs: Vec::new(),
                read_addrs: Vec::new(),
                params_addrs: Vec::new(),
                params_seen: Vec::new(),
                launch_calls: Vec::new(),
            }
        }

        fn put_u64(&mut self, addr: u64, value: u64) {
            for (i, b) in value.to_le_bytes().iter().enumerate() {
                self.mem.insert(addr + i as u64, *b);
            }
        }

        fn with_mgr(value: u64) -> Self {
            let mut host = Mock::new();
            host.put_u64(BASE + u64::from(K_UI_APP_MGR_PTR_RVA), value);
            host
        }
    }

    impl Host for Mock {
        fn game_version(&mut self) -> u32 {
            self.version_calls += 1;
            self.version
        }

        fn log(&mut self, line: String) {
            self.logs.push(line);
        }

        fn bad_site(&mut self) -> Option<String> {
            self.bad_calls += 1;
            self.bad_site.clone()
        }

        fn base(&mut self) -> u64 {
            self.base_calls += 1;
            self.base
        }

        fn ui_app_init(&mut self, addr: u64) -> bool {
            self.events.push("ui_init");
            self.ui_addrs.push(addr);
            !self.ui_fault
        }

        fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
            self.events.push("read");
            self.read_addrs.push((addr, out.len()));
            if self.read_fault {
                return false;
            }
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

        fn params_init(&mut self, addr: u64, params: &mut [u8; 32], value: u32) -> bool {
            self.events.push("params");
            self.params_addrs.push((addr, value));
            self.params_seen.push(*params);
            if self.params_fault {
                return false;
            }
            params[0] = 0x5A;
            params[31] = 0xA5;
            true
        }

        fn launch_ui_app(
            &mut self,
            addr: u64,
            mgr: u64,
            app: u32,
            sub: u32,
            params: &[u8; 32],
            close_existing: bool,
            direct: bool,
        ) -> Option<i32> {
            self.events.push("launch");
            self.launch_calls
                .push((addr, mgr, app, sub, *params, close_existing, direct));
            self.launch_result
        }
    }

    #[test]
    fn name_of_maps_settings_and_everything_else() {
        assert_eq!(K_PAUSE_APP, 0x01C4_6AD2);
        assert_eq!(K_SETTINGS_APP, 0x7241_7E17);
        assert_eq!(K_BUILD, 1_794_606_036);
        assert_eq!(name_of(K_PAUSE_APP), "pause menu");
        assert_eq!(name_of(K_SETTINGS_APP), "settings screen");
        assert_eq!(name_of(0), "pause menu");
        assert_eq!(name_of(0xFFFF_FFFF), "pause menu");
        assert_eq!(Frontend::new().state(), State { ask: 0, ready: -1, opened: 0 });
    }

    #[test]
    fn ready_caches_version_and_bad_site_results() {
        let mut host = Mock::new();
        host.version = 123;
        let mut front = Frontend::new();
        assert!(!front.ready(&mut host));
        assert_eq!(front.state().ready, 0);
        assert_eq!(host.version_calls, 1);
        assert_eq!(host.bad_calls, 0);
        assert_eq!(
            host.logs,
            vec!["pause: this game build (123) is not 1.0.2.1: ActivateFrontendMenu opens nothing"]
        );
        host.version = K_BUILD;
        assert!(!front.ready(&mut host));
        assert_eq!(host.version_calls, 1);
        assert_eq!(host.bad_calls, 0);
        assert_eq!(host.logs.len(), 1);

        let mut host = Mock::new();
        host.bad_site = Some("CLOSE_UI_APP".to_string());
        let mut front = Frontend::new();
        assert!(!front.ready(&mut host));
        assert_eq!(front.state().ready, 0);
        assert_eq!(host.version_calls, 1);
        assert_eq!(host.bad_calls, 1);
        assert_eq!(
            host.logs,
            vec!["pause: CLOSE_UI_APP is not what build 1.0.2.1 has there: ActivateFrontendMenu opens nothing"]
        );
        host.bad_site = None;
        assert!(!front.ready(&mut host));
        assert_eq!(host.bad_calls, 1);

        let mut host = Mock::new();
        let mut front = Frontend::new();
        assert!(front.ready(&mut host));
        assert_eq!(front.state().ready, 1);
        assert_eq!(host.version_calls, 1);
        assert_eq!(host.bad_calls, 1);
        assert!(host.logs.is_empty());
        assert!(front.ready(&mut host));
        assert_eq!(host.version_calls, 1);
        assert_eq!(host.bad_calls, 1);
        assert!(host.logs.is_empty());
    }

    #[test]
    fn open_sets_ask_and_step_returns_when_idle_or_unready() {
        let mut front = Frontend::new();
        let mut host = Mock::new();
        front.step(&mut host);
        assert!(host.events.is_empty());
        assert_eq!(host.version_calls, 0);
        assert_eq!(host.base_calls, 0);

        front.open(false);
        assert_eq!(front.state().ask, K_PAUSE_APP);
        front.open(true);
        assert_eq!(front.state().ask, K_SETTINGS_APP);
        front.open(false);
        assert_eq!(front.state().ask, K_PAUSE_APP);

        host.version = 7;
        front.open(true);
        front.step(&mut host);
        assert_eq!(front.state().ask, 0);
        assert_eq!(front.state().opened, 0);
        assert_eq!(host.version_calls, 1);
        assert_eq!(host.base_calls, 0);
        assert!(host.events.is_empty());
        assert_eq!(
            host.logs,
            vec!["pause: this game build (7) is not 1.0.2.1: ActivateFrontendMenu opens nothing"]
        );
        front.open(true);
        front.step(&mut host);
        assert_eq!(host.version_calls, 1);
        assert_eq!(front.state().ask, 0);
        assert_eq!(host.logs.len(), 1);
    }

    #[test]
    fn guarded_launch_checks_manager_and_calls_functions_in_order() {
        let mut host = Mock::with_mgr(MGR);
        let (ok, res) = guarded_launch(&mut host, BASE, K_SETTINGS_APP);
        assert!(ok);
        assert_eq!(res, 0);
        assert_eq!(host.events, vec!["ui_init", "read", "params", "launch"]);
        assert_eq!(host.ui_addrs, vec![BASE + u64::from(K_UI_APP_INIT_RVA)]);
        assert_eq!(
            host.read_addrs,
            vec![(BASE + u64::from(K_UI_APP_MGR_PTR_RVA), 8)]
        );
        assert_eq!(
            host.params_addrs,
            vec![(BASE + u64::from(K_PARAMS_INIT_RVA), 0)]
        );
        assert_eq!(host.params_seen, vec![[0u8; 32]]);
        let mut want_params = [0u8; 32];
        want_params[0] = 0x5A;
        want_params[31] = 0xA5;
        assert_eq!(
            host.launch_calls,
            vec![(
                BASE + u64::from(K_LAUNCH_UI_APP_RVA),
                MGR,
                K_SETTINGS_APP,
                0,
                want_params,
                false,
                false
            )]
        );

        let mut host = Mock::with_mgr(MGR);
        host.launch_result = Some(42);
        assert_eq!(guarded_launch(&mut host, BASE, K_PAUSE_APP), (true, 42));
        assert_eq!(host.launch_calls[0].2, K_PAUSE_APP);

        let mut host = Mock::new();
        host.put_u64(BASE + u64::from(K_UI_APP_MGR_PTR_RVA), 0);
        assert_eq!(guarded_launch(&mut host, BASE, K_PAUSE_APP), (false, -1));
        assert_eq!(host.events, vec!["ui_init", "read"]);
        assert!(host.params_addrs.is_empty());
        assert!(host.launch_calls.is_empty());

        let mut host = Mock::new();
        host.put_u64(BASE + u64::from(K_UI_APP_MGR_PTR_RVA), 0xFFFF);
        assert_eq!(guarded_launch(&mut host, BASE, K_PAUSE_APP), (false, -1));
        assert!(host.params_addrs.is_empty());

        let mut host = Mock::with_mgr(0x10000);
        assert_eq!(guarded_launch(&mut host, BASE, K_PAUSE_APP), (true, 0));
        assert_eq!(host.launch_calls[0].1, 0x10000);
    }

    #[test]
    fn guarded_launch_turns_each_fault_into_false_and_minus_one() {
        let mut host = Mock::with_mgr(MGR);
        host.ui_fault = true;
        assert_eq!(guarded_launch(&mut host, BASE, K_PAUSE_APP), (false, -1));
        assert_eq!(host.events, vec!["ui_init"]);

        let mut host = Mock::with_mgr(MGR);
        host.read_fault = true;
        assert_eq!(guarded_launch(&mut host, BASE, K_PAUSE_APP), (false, -1));
        assert_eq!(host.events, vec!["ui_init", "read"]);
        assert!(host.params_addrs.is_empty());

        let mut host = Mock::with_mgr(MGR);
        host.params_fault = true;
        assert_eq!(guarded_launch(&mut host, BASE, K_PAUSE_APP), (false, -1));
        assert_eq!(host.events, vec!["ui_init", "read", "params"]);
        assert!(host.launch_calls.is_empty());

        let mut host = Mock::with_mgr(MGR);
        host.launch_result = None;
        assert_eq!(guarded_launch(&mut host, BASE, K_PAUSE_APP), (false, -1));
        assert_eq!(host.events, vec!["ui_init", "read", "params", "launch"]);

        let mut host = Mock::with_mgr(MGR);
        host.mem.clear();
        assert_eq!(guarded_launch(&mut host, BASE, K_PAUSE_APP), (false, -1));
        assert_eq!(host.events, vec!["ui_init", "read"]);

        let mut host = Mock::new();
        host.base = 0;
        host.put_u64(u64::from(K_UI_APP_MGR_PTR_RVA), MGR);
        let (ok, _) = guarded_launch(&mut host, 0, K_PAUSE_APP);
        assert!(ok);
        assert_eq!(host.ui_addrs, vec![u64::from(K_UI_APP_INIT_RVA)]);
        assert_eq!(host.launch_calls[0].0, u64::from(K_LAUNCH_UI_APP_RVA));
    }

    #[test]
    fn step_launches_and_logs_first_three_and_every_fiftieth() {
        let mut host = Mock::with_mgr(MGR);
        host.launch_result = Some(7);
        let mut front = Frontend::new();
        for _ in 0..3 {
            front.open(false);
            front.step(&mut host);
        }
        assert_eq!(front.state().opened, 3);
        assert_eq!(host.version_calls, 1);
        assert_eq!(host.base_calls, 3);
        assert_eq!(host.launch_calls.len(), 3);
        assert_eq!(
            host.logs,
            vec![
                "pause: the game's pause menu asked to open (the game answered 7; 1 so far)",
                "pause: the game's pause menu asked to open (the game answered 7; 2 so far)",
                "pause: the game's pause menu asked to open (the game answered 7; 3 so far)",
            ]
        );

        for _ in 4..=49 {
            front.open(false);
            front.step(&mut host);
        }
        assert_eq!(front.state().opened, 49);
        assert_eq!(host.logs.len(), 3);

        front.open(true);
        host.launch_result = Some(-1);
        front.step(&mut host);
        assert_eq!(front.state().opened, 50);
        assert_eq!(host.launch_calls.len(), 50);
        assert_eq!(host.launch_calls[49].2, K_SETTINGS_APP);
        assert_eq!(
            host.logs[3],
            "pause: the game's settings screen asked to open (the game answered -1; 50 so far)"
        );

        front.open(false);
        front.step(&mut host);
        assert_eq!(front.state().opened, 51);
        assert_eq!(host.logs.len(), 4);
        assert_eq!(front.state().ask, 0);
        assert_eq!(host.version_calls, 1);
    }

    #[test]
    fn step_fault_disables_frontend_and_logs_once() {
        let mut host = Mock::with_mgr(MGR);
        host.launch_result = None;
        let mut front = Frontend::new();
        front.open(true);
        front.step(&mut host);
        assert_eq!(front.state().ready, 0);
        assert_eq!(front.state().opened, 0);
        assert_eq!(front.state().ask, 0);
        assert_eq!(host.version_calls, 1);
        assert_eq!(
            host.logs,
            vec!["pause: opening the game's settings screen faulted: ActivateFrontendMenu opens nothing from now on"]
        );

        front.open(false);
        front.step(&mut host);
        assert_eq!(front.state().ready, 0);
        assert_eq!(front.state().opened, 0);
        assert_eq!(host.version_calls, 1);
        assert_eq!(host.base_calls, 1);
        assert_eq!(host.launch_calls.len(), 1);
        assert_eq!(host.logs.len(), 1);

        let mut host = Mock::new();
        host.put_u64(BASE + u64::from(K_UI_APP_MGR_PTR_RVA), 0);
        let mut front = Frontend::new();
        front.open(false);
        front.step(&mut host);
        assert_eq!(front.state().ready, 0);
        assert_eq!(front.state().opened, 0);
        assert_eq!(
            host.logs,
            vec!["pause: opening the game's pause menu faulted: ActivateFrontendMenu opens nothing from now on"]
        );
    }
}
