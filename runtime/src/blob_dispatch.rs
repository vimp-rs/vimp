use crate::blob_frame::{self, K_INTEGRITY_LINE};
use crate::globalblips;
use crate::roster;

pub const K_KIND_CHAT: u8 = 8;
pub const K_KIND_ROSTER: u8 = roster::KIND_PLAYERS;
pub const K_KIND_RESMON: u8 = blob_frame::K_KIND_RESMON;
pub const K_KIND_STREAM_CHANGED: u8 = blob_frame::K_KIND_STREAM_CHANGED;
pub const K_KIND_DEVTOOLS: u8 = blob_frame::K_KIND_DEVTOOLS;
pub const K_KIND_HELLO_KEYS: u8 = blob_frame::K_KIND_HELLO_KEYS;
pub const K_KIND_HELLO_NET: u8 = blob_frame::K_KIND_HELLO_NET;
pub const K_KIND_HELLO_INTEGRITY: u8 = blob_frame::K_KIND_HELLO_INTEGRITY;
pub const K_KIND_CONVAR: u8 = blob_frame::K_KIND_CONVAR;
pub const K_KIND_GLOBAL_BLIPS_HELLO: u8 = globalblips::K_HELLO;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlobDispatchState {
    pub srv_global_blips: bool,
    pub global_blip_resets: u64,
    pub net_want: u8,
    pub net_caps: u8,
    pub session_token: u32,
    pub sync_read_at: u64,
    pub scripts_enabled: bool,
}

impl Default for BlobDispatchState {
    fn default() -> Self {
        BlobDispatchState {
            srv_global_blips: false,
            global_blip_resets: 0,
            net_want: 0,
            net_caps: 0,
            session_token: 0,
            sync_read_at: 0,
            scripts_enabled: true,
        }
    }
}

pub trait Host {
    fn chat_blob(&mut self, body: &[u8]);
    fn tuning_receive(&mut self, kind: u8, body: &[u8]);
    fn deformation_receive(&mut self, kind: u8, body: &[u8]);
    fn roster_blob(&mut self, body: &[u8]);
    fn resmon_blob(&mut self, body: &[u8]);
    fn stream_changed(&mut self, body: &[u8]);
    fn devtools_blob(&mut self, body: &[u8]);
    fn vehicle_blob(&mut self, kind: u8, body: &[u8], now: u64) -> bool;
    fn combat_blob(&mut self, kind: u8, body: &[u8], now: u64) -> bool;
    fn drops_blob(&mut self, kind: u8, body: &[u8], now: u64) -> bool;
    fn logsend_blob(&mut self, kind: u8, now: u64) -> bool;
    fn integrity_ask(&mut self);
    fn npcsync_blob(&mut self, kind: u8, body: &[u8]) -> bool;
    fn world_blob(&mut self, kind: u8, body: &[u8], now: u64) -> bool;
    fn objects_blob(&mut self, kind: u8, body: &[u8]) -> bool;
    fn moved_blob(&mut self, kind: u8, body: &[u8], now: u64) -> bool;
    fn props_blob(&mut self, kind: u8, body: &[u8], now: u64) -> bool;
    fn traffic_blob(&mut self, kind: u8, body: &[u8]) -> bool;
    fn crime_blob(&mut self, kind: u8, body: &[u8]) -> bool;
    fn scripts_blob(&mut self, kind: u8, body: &[u8]);
    fn log(&mut self, line: String);
}

pub fn dispatch_blob<H: Host>(
    host: &mut H,
    st: &mut BlobDispatchState,
    kind: u8,
    body: &[u8],
    now: u64,
) {
    if kind == K_KIND_CHAT {
        host.chat_blob(body);
        return;
    }
    if kind == crate::tuningsync::KIND_HELLO_TUNING
        || kind == crate::tuningsync::KIND_TUNING
        || kind == crate::tuningsync::KIND_TUNING_ASK
    {
        host.tuning_receive(kind, body);
        return;
    }
    if kind == crate::deformationsync::KIND_HELLO_DEFORMATION
        || kind == crate::deformationsync::KIND_DEFORMATION
    {
        host.deformation_receive(kind, body);
        return;
    }
    if kind == K_KIND_ROSTER {
        host.roster_blob(body);
        return;
    }
    if kind == K_KIND_GLOBAL_BLIPS_HELLO && body.is_empty() {
        st.srv_global_blips = true;
        st.global_blip_resets += 1;
        host.log("blips: global player positions negotiated".to_string());
        return;
    }
    if kind == K_KIND_RESMON {
        host.resmon_blob(body);
        return;
    }
    if kind == K_KIND_STREAM_CHANGED {
        host.stream_changed(body);
        return;
    }
    if kind == K_KIND_DEVTOOLS {
        host.devtools_blob(body);
        return;
    }
    if host.vehicle_blob(kind, body, now) {
        return;
    }
    if host.combat_blob(kind, body, now) {
        return;
    }
    if host.drops_blob(kind, body, now) {
        return;
    }
    if host.logsend_blob(kind, now) {
        return;
    }
    if kind == K_KIND_HELLO_INTEGRITY {
        host.integrity_ask();
        host.log(K_INTEGRITY_LINE.to_string());
        return;
    }
    if host.npcsync_blob(kind, body) {
        return;
    }
    if host.world_blob(kind, body, now) {
        return;
    }
    if kind == K_KIND_HELLO_KEYS {
        if let Some(line) = blob_frame::server_keys_line(body) {
            host.log(line);
        }
        return;
    }
    if kind == K_KIND_HELLO_NET {
        if !body.is_empty() {
            let hn = blob_frame::hello_net(body, st.net_want, st.session_token);
            if let Some(caps) = hn.caps {
                st.net_caps = caps;
            }
            if let Some(tok) = hn.token {
                st.session_token = tok;
            }
            if let Some(line) = hn.line {
                host.log(line);
            }
        }
        return;
    }
    if host.objects_blob(kind, body) {
        return;
    }
    if host.moved_blob(kind, body, now) {
        return;
    }
    if host.props_blob(kind, body, now) {
        return;
    }
    if host.traffic_blob(kind, body) {
        return;
    }
    if host.crime_blob(kind, body) {
        return;
    }
    if st.scripts_enabled {
        host.scripts_blob(kind, body);
        if kind == K_KIND_CONVAR {
            st.sync_read_at = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deformationsync;
    use crate::tuningsync;
    use crate::wire;

    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        results: Vec<String>,
    }

    impl Default for Mock {
        fn default() -> Self {
            Mock {
                calls: Vec::new(),
                logs: Vec::new(),
                results: Vec::new(),
            }
        }
    }

    impl Mock {
        fn hit(&mut self, name: &str) -> bool {
            self.calls.push(name.to_string());
            self.results.iter().any(|r| r == name)
        }
    }

    impl Host for Mock {
        fn chat_blob(&mut self, body: &[u8]) {
            self.calls.push(format!("chat {:?}", body));
        }
        fn tuning_receive(&mut self, kind: u8, body: &[u8]) {
            self.calls
                .push(format!("tuning {} {:?}", kind, body));
        }
        fn deformation_receive(&mut self, kind: u8, body: &[u8]) {
            self.calls
                .push(format!("deformation {} {:?}", kind, body));
        }
        fn roster_blob(&mut self, body: &[u8]) {
            self.calls.push(format!("roster {:?}", body));
        }
        fn resmon_blob(&mut self, body: &[u8]) {
            self.calls.push(format!("resmon {:?}", body));
        }
        fn stream_changed(&mut self, body: &[u8]) {
            self.calls.push(format!("stream {:?}", body));
        }
        fn devtools_blob(&mut self, body: &[u8]) {
            self.calls.push(format!("devtools {:?}", body));
        }
        fn vehicle_blob(&mut self, kind: u8, body: &[u8], now: u64) -> bool {
            self.hit(&format!("vehicle {} {:?} {}", kind, body, now))
        }
        fn combat_blob(&mut self, kind: u8, body: &[u8], now: u64) -> bool {
            self.hit(&format!("combat {} {:?} {}", kind, body, now))
        }
        fn drops_blob(&mut self, kind: u8, body: &[u8], now: u64) -> bool {
            self.hit(&format!("drops {} {:?} {}", kind, body, now))
        }
        fn logsend_blob(&mut self, kind: u8, now: u64) -> bool {
            self.hit(&format!("logsend {} {}", kind, now))
        }
        fn integrity_ask(&mut self) {
            self.calls.push("integrity_ask".to_string());
        }
        fn npcsync_blob(&mut self, kind: u8, body: &[u8]) -> bool {
            self.hit(&format!("npc {} {:?}", kind, body))
        }
        fn world_blob(&mut self, kind: u8, body: &[u8], now: u64) -> bool {
            self.hit(&format!("world {} {:?} {}", kind, body, now))
        }
        fn objects_blob(&mut self, kind: u8, body: &[u8]) -> bool {
            self.hit(&format!("objects {} {:?}", kind, body))
        }
        fn moved_blob(&mut self, kind: u8, body: &[u8], now: u64) -> bool {
            self.hit(&format!("moved {} {:?} {}", kind, body, now))
        }
        fn props_blob(&mut self, kind: u8, body: &[u8], now: u64) -> bool {
            self.hit(&format!("props {} {:?} {}", kind, body, now))
        }
        fn traffic_blob(&mut self, kind: u8, body: &[u8]) -> bool {
            self.hit(&format!("traffic {} {:?}", kind, body))
        }
        fn crime_blob(&mut self, kind: u8, body: &[u8]) -> bool {
            self.hit(&format!("crime {} {:?}", kind, body))
        }
        fn scripts_blob(&mut self, kind: u8, body: &[u8]) {
            self.calls.push(format!("scripts {} {:?}", kind, body));
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".to_string());
            self.logs.push(line);
        }
    }

    #[test]
    fn chat_tuning_and_deformation_route_first() {
        let mut st = BlobDispatchState::default();
        for kind in [
            tuningsync::KIND_HELLO_TUNING,
            tuningsync::KIND_TUNING,
            tuningsync::KIND_TUNING_ASK,
        ] {
            let mut h = Mock::default();
            dispatch_blob(&mut h, &mut st, kind, &[1, 2], 55);
            assert_eq!(h.calls, vec![format!("tuning {} [1, 2]", kind)]);
        }
        for kind in [
            deformationsync::KIND_HELLO_DEFORMATION,
            deformationsync::KIND_DEFORMATION,
        ] {
            let mut h = Mock::default();
            dispatch_blob(&mut h, &mut st, kind, &[3], 55);
            assert_eq!(h.calls, vec![format!("deformation {} [3]", kind)]);
        }
        let mut h = Mock::default();
        dispatch_blob(&mut h, &mut st, K_KIND_CHAT, b"hi", 55);
        assert_eq!(h.calls, vec!["chat [104, 105]".to_string()]);
        assert_eq!(K_KIND_CHAT, blob_frame::K_KIND_CHAT);
    }

    #[test]
    fn roster_global_blips_resmon_stream_and_devtools_route() {
        let mut st = BlobDispatchState::default();
        let mut h = Mock::default();
        dispatch_blob(&mut h, &mut st, K_KIND_ROSTER, &[9], 10);
        assert_eq!(h.calls, vec!["roster [9]".to_string()]);
        assert_eq!(K_KIND_ROSTER, 31);

        let mut h = Mock::default();
        dispatch_blob(&mut h, &mut st, K_KIND_GLOBAL_BLIPS_HELLO, &[1], 10);
        assert!(h.logs.is_empty());
        assert_eq!(h.calls.last().unwrap(), "scripts 52 [1]");
        assert!(!st.srv_global_blips);
        assert_eq!(st.global_blip_resets, 0);

        let mut h = Mock::default();
        dispatch_blob(&mut h, &mut st, K_KIND_GLOBAL_BLIPS_HELLO, &[], 10);
        assert_eq!(h.calls, vec!["log".to_string()]);
        assert_eq!(
            h.logs,
            vec!["blips: global player positions negotiated".to_string()]
        );
        assert!(st.srv_global_blips);
        assert_eq!(st.global_blip_resets, 1);
        assert_eq!(K_KIND_GLOBAL_BLIPS_HELLO, 52);

        let mut h = Mock::default();
        dispatch_blob(&mut h, &mut st, K_KIND_RESMON, &[4], 10);
        assert_eq!(h.calls, vec!["resmon [4]".to_string()]);
        assert_eq!(K_KIND_RESMON, 37);

        let mut h = Mock::default();
        dispatch_blob(&mut h, &mut st, K_KIND_STREAM_CHANGED, &[5], 10);
        assert_eq!(h.calls, vec!["stream [5]".to_string()]);
        assert_eq!(K_KIND_STREAM_CHANGED, 57);

        let mut h = Mock::default();
        dispatch_blob(&mut h, &mut st, K_KIND_DEVTOOLS, &[6], 10);
        assert_eq!(h.calls, vec!["devtools [6]".to_string()]);
        assert_eq!(K_KIND_DEVTOOLS, 59);
    }

    #[test]
    fn vehicle_combat_drops_and_logsend_short_circuit_in_order() {
        let mut st = BlobDispatchState::default();
        let mut h = Mock {
            results: vec!["vehicle 99 [7] 100".to_string()],
            ..Default::default()
        };
        dispatch_blob(&mut h, &mut st, 99, &[7], 100);
        assert_eq!(h.calls, vec!["vehicle 99 [7] 100".to_string()]);

        let mut h = Mock {
            results: vec!["combat 99 [7] 100".to_string()],
            ..Default::default()
        };
        dispatch_blob(&mut h, &mut st, 99, &[7], 100);
        assert_eq!(
            h.calls,
            vec![
                "vehicle 99 [7] 100".to_string(),
                "combat 99 [7] 100".to_string()
            ]
        );

        let mut h = Mock {
            results: vec!["drops 99 [7] 100".to_string()],
            ..Default::default()
        };
        dispatch_blob(&mut h, &mut st, 99, &[7], 100);
        assert_eq!(
            h.calls,
            vec![
                "vehicle 99 [7] 100".to_string(),
                "combat 99 [7] 100".to_string(),
                "drops 99 [7] 100".to_string()
            ]
        );

        let mut h = Mock {
            results: vec!["logsend 99 100".to_string()],
            ..Default::default()
        };
        dispatch_blob(&mut h, &mut st, 99, &[7], 100);
        assert_eq!(
            h.calls,
            vec![
                "vehicle 99 [7] 100".to_string(),
                "combat 99 [7] 100".to_string(),
                "drops 99 [7] 100".to_string(),
                "logsend 99 100".to_string()
            ]
        );
        assert!(h.logs.is_empty());
    }

    #[test]
    fn integrity_and_npc_and_world_chain() {
        let mut st = BlobDispatchState::default();
        let mut h = Mock::default();
        dispatch_blob(&mut h, &mut st, K_KIND_HELLO_INTEGRITY, &[1], 40);
        assert_eq!(
            h.calls,
            vec![
                "vehicle 53 [1] 40".to_string(),
                "combat 53 [1] 40".to_string(),
                "drops 53 [1] 40".to_string(),
                "logsend 53 40".to_string(),
                "integrity_ask".to_string(),
                "log".to_string()
            ]
        );
        assert_eq!(h.logs, vec![K_INTEGRITY_LINE.to_string()]);
        assert_eq!(K_KIND_HELLO_INTEGRITY, 53);

        let mut h = Mock {
            results: vec!["npc 88 [3]".to_string()],
            ..Default::default()
        };
        dispatch_blob(&mut h, &mut st, 88, &[3], 40);
        assert_eq!(h.calls.last().unwrap(), "npc 88 [3]");

        let mut h = Mock {
            results: vec!["world 88 [3] 40".to_string()],
            ..Default::default()
        };
        dispatch_blob(&mut h, &mut st, 88, &[3], 40);
        assert_eq!(
            &h.calls[h.calls.len() - 2..],
            &["npc 88 [3]".to_string(), "world 88 [3] 40".to_string()]
        );
    }

    #[test]
    fn server_keys_greeting_logs_only_known_codes() {
        let mut st = BlobDispatchState::default();
        let mut h = Mock::default();
        dispatch_blob(&mut h, &mut st, K_KIND_HELLO_KEYS, &[], 1);
        dispatch_blob(&mut h, &mut st, K_KIND_HELLO_KEYS, &[3], 1);
        assert!(h.logs.is_empty());
        assert!(!h.calls.iter().any(|c| c == "log" || c.starts_with("scripts ")));

        let expected = [
            "server keys: the server knows us: a license of its own on this server",
            "server keys: the server knows us: the license from before, linked to this server's key now",
            "server keys: the server knows us: the license from before, by this server's key",
        ];
        for (i, line) in expected.iter().enumerate() {
            let mut h = Mock::default();
            dispatch_blob(&mut h, &mut st, K_KIND_HELLO_KEYS, &[i as u8], 1);
            assert_eq!(h.logs, vec![(*line).to_string()]);
        }
        assert_eq!(K_KIND_HELLO_KEYS, 49);
    }

    #[test]
    fn hello_net_negotiates_caps_and_token_with_log_gate() {
        let mut st = BlobDispatchState {
            net_want: wire::NET_BATCH | wire::NET_TOKEN | wire::NET_PLAYER_BASELINE,
            session_token: 77,
            ..Default::default()
        };
        let mut h = Mock::default();
        dispatch_blob(&mut h, &mut st, K_KIND_HELLO_NET, &[], 1);
        assert!(h.logs.is_empty());
        assert_eq!(h.calls.last().unwrap(), "world 41 [] 1");
        assert_eq!(st.net_caps, 0);
        assert_eq!(st.session_token, 77);

        let mut h = Mock::default();
        dispatch_blob(&mut h, &mut st, K_KIND_HELLO_NET, &[0xFF], 1);
        assert_eq!(st.net_caps, wire::NET_BATCH | wire::NET_TOKEN | wire::NET_PLAYER_BASELINE);
        assert_eq!(st.session_token, 77);
        assert_eq!(
            h.logs,
            vec!["net: Phase 0 caps negotiated (batch=1 quant=0 delta=0 token=1 player_baseline=1)"]
        );

        let body = [wire::NET_TOKEN, 9, 0, 0, 0];
        let mut h = Mock::default();
        dispatch_blob(&mut h, &mut st, K_KIND_HELLO_NET, &body, 1);
        assert_eq!(st.net_caps, wire::NET_TOKEN);
        assert_eq!(st.session_token, 9);
        assert_eq!(
            h.logs,
            vec!["net: Phase 0 caps negotiated (batch=0 quant=0 delta=0 token=1 player_baseline=0)"]
        );

        let mut h = Mock::default();
        dispatch_blob(&mut h, &mut st, K_KIND_HELLO_NET, &[wire::NET_BATCH], 1);
        assert_eq!(st.net_caps, wire::NET_BATCH);
        assert_eq!(st.session_token, 9);
        assert_eq!(
            h.logs,
            vec!["net: Phase 0 caps negotiated (batch=1 quant=0 delta=0 token=0 player_baseline=0)"]
        );
        assert_eq!(K_KIND_HELLO_NET, 41);
    }

    #[test]
    fn objects_moved_props_traffic_and_crime_chain_short_circuits() {
        let mut st = BlobDispatchState::default();
        let mut h = Mock {
            results: vec!["crime 5 [1]".to_string()],
            ..Default::default()
        };
        dispatch_blob(&mut h, &mut st, 5, &[1], 20);
        assert_eq!(
            h.calls,
            vec![
                "vehicle 5 [1] 20".to_string(),
                "combat 5 [1] 20".to_string(),
                "drops 5 [1] 20".to_string(),
                "logsend 5 20".to_string(),
                "npc 5 [1]".to_string(),
                "world 5 [1] 20".to_string(),
                "objects 5 [1]".to_string(),
                "moved 5 [1] 20".to_string(),
                "props 5 [1] 20".to_string(),
                "traffic 5 [1]".to_string(),
                "crime 5 [1]".to_string()
            ]
        );
        assert!(h.logs.is_empty());

        let mut h = Mock {
            results: vec!["moved 5 [1] 20".to_string()],
            ..Default::default()
        };
        dispatch_blob(&mut h, &mut st, 5, &[1], 20);
        assert_eq!(
            h.calls.last().unwrap(),
            "moved 5 [1] 20"
        );
        assert_eq!(h.calls.len(), 8);

        let mut h = Mock::default();
        dispatch_blob(&mut h, &mut st, 5, &[1], 20);
        assert_eq!(
            h.calls.last().unwrap(),
            "scripts 5 [1]"
        );
        assert_eq!(h.calls.len(), 12);
    }

    #[test]
    fn scripts_gate_and_convar_sync_read_reset() {
        let mut st = BlobDispatchState {
            sync_read_at: 1234,
            scripts_enabled: true,
            ..Default::default()
        };
        let mut h = Mock::default();
        dispatch_blob(&mut h, &mut st, 7, &[2], 50);
        assert_eq!(h.calls.last().unwrap(), "scripts 7 [2]");
        assert_eq!(h.calls.iter().filter(|c| c.starts_with("scripts ")).count(), 1);
        assert_eq!(st.sync_read_at, 0);

        let mut st = BlobDispatchState {
            sync_read_at: 1234,
            scripts_enabled: true,
            ..Default::default()
        };
        let mut h = Mock::default();
        dispatch_blob(&mut h, &mut st, 200, &[2], 50);
        assert_eq!(h.calls.last().unwrap(), "scripts 200 [2]");
        assert_eq!(st.sync_read_at, 1234);

        let mut st = BlobDispatchState {
            sync_read_at: 1234,
            scripts_enabled: false,
            ..Default::default()
        };
        let mut h = Mock::default();
        dispatch_blob(&mut h, &mut st, 7, &[2], 50);
        assert!(h.calls.iter().all(|c| !c.starts_with("scripts ")));
        assert_eq!(st.sync_read_at, 1234);
        assert_eq!(K_KIND_CONVAR, 7);
    }

    #[test]
    fn unknown_kind_falls_through_to_scripts_only() {
        let mut st = BlobDispatchState::default();
        let mut h = Mock::default();
        dispatch_blob(&mut h, &mut st, 200, &[], 3);
        assert_eq!(h.calls.last().unwrap(), "scripts 200 []");
        assert!(h.logs.is_empty());

        let mut h = Mock {
            results: vec!["crime 201 []".to_string()],
            ..Default::default()
        };
        dispatch_blob(&mut h, &mut st, 201, &[], 3);
        assert_eq!(h.calls.last().unwrap(), "crime 201 []");
        assert_eq!(h.calls.len(), 11);
        assert!(!h.calls.iter().any(|c| c.starts_with("scripts ")));
    }
}
