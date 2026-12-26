use vimp_proto::blob::{
    KIND_HELLO_BLANK_PLATES, KIND_HELLO_CACHE, KIND_HELLO_CHAT, KIND_HELLO_CS,
    KIND_HELLO_GLOBAL_BLIPS, KIND_HELLO_INTEGRITY, KIND_HELLO_JS, KIND_HELLO_LATENT,
    KIND_HELLO_NET, KIND_HELLO_PLATES, KIND_HELLO_PLAYERS, KIND_HELLO_SCRIPTS,
    KIND_HELLO_SEAL, KIND_HELLO_STREAM, KIND_HELLO_STREAM_LIVE, KIND_HELLO_VEHICLES,
    KIND_HELLO_VEH_HITS,
};

pub const NET_BATCH: u8 = 1 << 0;
pub const NET_QUANT: u8 = 1 << 1;
pub const NET_TOKEN: u8 = 1 << 3;
pub const NET_PLAYER_BASELINE: u8 = 1 << 4;
pub const NET_PACKED: u8 = 1 << 5;
pub const K_CAP_LAYER: u8 = 1;

pub trait Host {
    fn log(&mut self, line: String);
    fn log_open(&mut self) -> bool;
    fn write_log_origin_marker(&mut self);
    fn set_my_id(&mut self, id: u16);
    fn set_log_joined(&mut self);
    fn set_srv_global_blips(&mut self, on: bool);
    fn reset_global_blip_positions(&mut self);
    fn zero_global_blip_counts(&mut self);
    fn set_global_blips_log_at(&mut self, at: u64);
    fn scripts_reset(&mut self);
    fn reset_blob(&mut self);
    fn set_net_caps(&mut self, caps: u8);
    fn zero_session_token(&mut self);
    fn reset_quant_dec(&mut self);
    fn set_rel_send_modes(&mut self, rto: bool, fast_retransmit: bool);
    fn net_batch(&mut self) -> bool;
    fn net_quant(&mut self) -> bool;
    fn net_session_token(&mut self) -> bool;
    fn send_blob(&mut self, kind: u8, body: &[u8]);
    fn stream_revision(&mut self) -> Vec<u8>;
    fn platesync_reset(&mut self);
    fn scripts_enabled(&mut self) -> bool;
    fn scripts_caching(&mut self) -> bool;
    fn seal_hello(&mut self) -> Vec<u8>;
    fn scripts_javascript(&mut self) -> bool;
    fn scripts_csharp(&mut self) -> bool;
    fn cs_allowed(&mut self) -> bool;
    fn roster_reset(&mut self);
    fn increment_global_blips_sent(&mut self);
    fn reset_server_caps(&mut self);
    fn clear_veh_holds(&mut self);
    fn veh_state(&mut self) -> bool;
    fn veh_parts(&mut self) -> bool;
    fn tuningsync_hello(&mut self);
    fn deformationsync_hello(&mut self);
    fn csync_hello(&mut self);
    fn drops_hello(&mut self);
    fn logsend_hello(&mut self);
    fn integrity_stop(&mut self);
    fn npcsync_hello(&mut self);
    fn wsync_reset(&mut self);
    fn wsync_hello(&mut self);
    fn objsync_hello(&mut self);
    fn movedsync_reset(&mut self);
    fn propsync_hello(&mut self);
    fn pedactivity_reset(&mut self);
    fn trafficsync_hello(&mut self);
    fn crimesync_hello(&mut self);
    fn polishsync_reset(&mut self);
    fn carry_hello(&mut self);
    fn gearsync_hello(&mut self);
    fn lookat_hello(&mut self);
    fn grimesync_hello(&mut self);
    fn typingsync_hello(&mut self);
    fn ridesync_hello(&mut self);
    fn emotesync_hello(&mut self);
    fn indoorsync_hello(&mut self);
    fn towsync_hello(&mut self);
    fn fuelsync_hello(&mut self);
    fn clock_have(&mut self) -> bool;
    fn clock_rtt_ms(&mut self) -> i32;
    fn set_clock_first(&mut self, offset: i64);
    fn trace_emit(&mut self, category: &str, event: &str, message: &str, data: &str);
    fn reset_sent_state(&mut self);
    fn osync_reset(&mut self);
    fn reclaim_clear(&mut self);
    fn my_vehicles(&mut self) -> Vec<u16>;
    fn clear_my_vehicle_net(&mut self, local: u16) -> u16;
    fn add_reclaim(&mut self, was: u16, local: u16, now: u64);
    fn claim_anew(&mut self, local: u16);
    fn session(&mut self) -> u64;
    fn my_id(&mut self) -> i32;
    fn last_from_server(&mut self, now: u64);
    fn set_ever_joined(&mut self, joined: bool);
    fn connecting_clear(&mut self);
}

pub fn on_welcome<H: Host>(host: &mut H, payload: &[u8], now: u64) -> bool {
    if payload.len() < 12 {
        return false;
    }
    let id = u16::from_le_bytes([payload[0], payload[1]]);
    let _tick_rate = u16::from_le_bytes([payload[2], payload[3]]);
    let server_ms = u64::from_le_bytes([
        payload[4], payload[5], payload[6], payload[7], payload[8], payload[9], payload[10],
        payload[11],
    ]);
    if payload.len() - 12 >= 8 {
        let session = u64::from_le_bytes([
            payload[12], payload[13], payload[14], payload[15], payload[16], payload[17],
            payload[18], payload[19],
        ]);
        if session != host.session() {
            host.log(format!(
                "welcome: for an earlier start of ours (id {}): not taken",
                id
            ));
            return false;
        }
    }
    host.last_from_server(now);
    host.set_ever_joined(true);
    host.connecting_clear();
    if host.my_id() == id as i32 {
        return true;
    }
    host.set_my_id(id);
    host.set_log_joined();
    if host.log_open() {
        host.write_log_origin_marker();
    }
    host.set_srv_global_blips(false);
    host.reset_global_blip_positions();
    host.zero_global_blip_counts();
    host.set_global_blips_log_at(now);
    host.scripts_reset();
    host.reset_blob();
    host.set_net_caps(0);
    host.zero_session_token();
    host.reset_quant_dec();
    host.set_rel_send_modes(true, true);
    let mut net_want = NET_PLAYER_BASELINE;
    if host.net_batch() {
        net_want |= NET_BATCH;
    }
    if host.net_quant() {
        net_want |= NET_QUANT | NET_PACKED;
    }
    if host.net_session_token() {
        net_want |= NET_TOKEN;
    }
    if net_want != 0 {
        host.send_blob(KIND_HELLO_NET, &[net_want]);
    }
    host.platesync_reset();
    host.send_blob(KIND_HELLO_BLANK_PLATES, &[]);
    host.send_blob(KIND_HELLO_PLATES, &[]);
    let revision = host.stream_revision();
    host.send_blob(KIND_HELLO_STREAM, &revision);
    host.send_blob(KIND_HELLO_STREAM_LIVE, &[]);
    if host.scripts_enabled() {
        host.send_blob(KIND_HELLO_LATENT, &[]);
        if host.scripts_caching() {
            let seal = host.seal_hello();
            if !seal.is_empty() {
                host.send_blob(KIND_HELLO_SEAL, &seal);
            }
            host.send_blob(KIND_HELLO_CACHE, &[]);
        }
        if host.scripts_javascript() {
            host.send_blob(KIND_HELLO_JS, &[]);
        }
        if host.scripts_csharp() && host.cs_allowed() {
            host.send_blob(KIND_HELLO_CS, &[]);
        }
        host.send_blob(KIND_HELLO_SCRIPTS, &[]);
    }
    host.send_blob(KIND_HELLO_CHAT, &[]);
    host.roster_reset();
    host.send_blob(KIND_HELLO_PLAYERS, &[]);
    host.send_blob(KIND_HELLO_GLOBAL_BLIPS, &[]);
    host.increment_global_blips_sent();
    host.reset_server_caps();
    host.clear_veh_holds();
    host.send_blob(KIND_HELLO_VEHICLES, &[]);
    if host.veh_state() && host.veh_parts() {
        host.send_blob(KIND_HELLO_VEH_HITS, &[]);
    }
    host.tuningsync_hello();
    host.deformationsync_hello();
    host.csync_hello();
    host.drops_hello();
    host.logsend_hello();
    host.integrity_stop();
    host.send_blob(KIND_HELLO_INTEGRITY, &[K_CAP_LAYER]);
    host.npcsync_hello();
    host.wsync_reset();
    host.wsync_hello();
    host.objsync_hello();
    host.movedsync_reset();
    host.propsync_hello();
    host.pedactivity_reset();
    host.trafficsync_hello();
    host.crimesync_hello();
    host.polishsync_reset();
    host.carry_hello();
    host.gearsync_hello();
    host.lookat_hello();
    host.grimesync_hello();
    host.typingsync_hello();
    host.ridesync_hello();
    host.emotesync_hello();
    host.indoorsync_hello();
    host.towsync_hello();
    host.fuelsync_hello();
    if !host.clock_have() {
        let offset = server_ms as i64 - now as i64;
        host.set_clock_first(offset);
        let rtt = host.clock_rtt_ms();
        let data = format!(
            "{{\"offset_ms\":{},\"server_ms\":{},\"rtt_ms\":{}}}",
            offset, server_ms as u32, rtt
        );
        host.trace_emit("net", "clock.sync", "server clock synced", &data);
    }
    host.reset_sent_state();
    host.osync_reset();
    host.reclaim_clear();
    for local in host.my_vehicles() {
        let was = host.clear_my_vehicle_net(local);
        if was != 0 && was < 0xFF00 {
            host.add_reclaim(was, local, now);
            host.log(format!(
                "our vehicle {} was entity {}: asking for it back before claiming it anew",
                local, was
            ));
            continue;
        }
        host.claim_anew(local);
    }
    host.log(format!("welcome: we are player {}", id));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        calls: Vec<String>,
        blobs: Vec<(u8, Vec<u8>)>,
        logs: Vec<String>,
        session: u64,
        my_id: i32,
        open: bool,
        net_batch: bool,
        net_quant: bool,
        net_token: bool,
        revision: Vec<u8>,
        scripts: bool,
        caching: bool,
        seal: Vec<u8>,
        javascript: bool,
        csharp: bool,
        cs_allowed: bool,
        veh_state: bool,
        veh_parts: bool,
        clock_have: bool,
        rtt: i32,
        vehicles: Vec<u16>,
        net_of: Vec<(u16, u16)>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                calls: Vec::new(),
                blobs: Vec::new(),
                logs: Vec::new(),
                session: 77,
                my_id: -1,
                open: false,
                net_batch: false,
                net_quant: false,
                net_token: false,
                revision: Vec::new(),
                scripts: false,
                caching: false,
                seal: Vec::new(),
                javascript: false,
                csharp: false,
                cs_allowed: false,
                veh_state: false,
                veh_parts: false,
                clock_have: true,
                rtt: 0,
                vehicles: Vec::new(),
                net_of: Vec::new(),
            }
        }
    }

    macro_rules! rec {
        ($name:ident) => {
            fn $name(&mut self) {
                self.calls.push(stringify!($name).to_string());
            }
        };
    }

    macro_rules! getbool {
        ($name:ident, $field:ident) => {
            fn $name(&mut self) -> bool {
                self.calls.push(stringify!($name).to_string());
                self.$field
            }
        };
    }

    impl Host for Mock {
        fn log(&mut self, line: String) {
            self.logs.push(line.clone());
            self.calls.push(format!("log {}", line));
        }
        getbool!(log_open, open);
        rec!(write_log_origin_marker);
        fn set_my_id(&mut self, id: u16) {
            self.calls.push(format!("set_my_id {}", id));
            self.my_id = id as i32;
        }
        rec!(set_log_joined);
        fn set_srv_global_blips(&mut self, on: bool) {
            self.calls.push(format!("set_srv_global_blips {}", on));
        }
        rec!(reset_global_blip_positions);
        rec!(zero_global_blip_counts);
        fn set_global_blips_log_at(&mut self, at: u64) {
            self.calls.push(format!("set_global_blips_log_at {}", at));
        }
        rec!(scripts_reset);
        rec!(reset_blob);
        fn set_net_caps(&mut self, caps: u8) {
            self.calls.push(format!("set_net_caps {}", caps));
        }
        rec!(zero_session_token);
        rec!(reset_quant_dec);
        fn set_rel_send_modes(&mut self, rto: bool, fast_retransmit: bool) {
            self.calls
                .push(format!("set_rel_send_modes {} {}", rto, fast_retransmit));
        }
        getbool!(net_batch, net_batch);
        getbool!(net_quant, net_quant);
        getbool!(net_session_token, net_token);
        fn send_blob(&mut self, kind: u8, body: &[u8]) {
            self.calls.push(format!("send_blob {} {:?}", kind, body));
            self.blobs.push((kind, body.to_vec()));
        }
        fn stream_revision(&mut self) -> Vec<u8> {
            self.calls.push("stream_revision".into());
            self.revision.clone()
        }
        rec!(platesync_reset);
        getbool!(scripts_enabled, scripts);
        getbool!(scripts_caching, caching);
        fn seal_hello(&mut self) -> Vec<u8> {
            self.calls.push("seal_hello".into());
            self.seal.clone()
        }
        getbool!(scripts_javascript, javascript);
        getbool!(scripts_csharp, csharp);
        getbool!(cs_allowed, cs_allowed);
        rec!(roster_reset);
        rec!(increment_global_blips_sent);
        rec!(reset_server_caps);
        rec!(clear_veh_holds);
        getbool!(veh_state, veh_state);
        getbool!(veh_parts, veh_parts);
        rec!(tuningsync_hello);
        rec!(deformationsync_hello);
        rec!(csync_hello);
        rec!(drops_hello);
        rec!(logsend_hello);
        rec!(integrity_stop);
        rec!(npcsync_hello);
        rec!(wsync_reset);
        rec!(wsync_hello);
        rec!(objsync_hello);
        rec!(movedsync_reset);
        rec!(propsync_hello);
        rec!(pedactivity_reset);
        rec!(trafficsync_hello);
        rec!(crimesync_hello);
        rec!(polishsync_reset);
        rec!(carry_hello);
        rec!(gearsync_hello);
        rec!(lookat_hello);
        rec!(grimesync_hello);
        rec!(typingsync_hello);
        rec!(ridesync_hello);
        rec!(emotesync_hello);
        rec!(indoorsync_hello);
        rec!(towsync_hello);
        rec!(fuelsync_hello);
        getbool!(clock_have, clock_have);
        fn clock_rtt_ms(&mut self) -> i32 {
            self.calls.push("clock_rtt_ms".into());
            self.rtt
        }
        fn set_clock_first(&mut self, offset: i64) {
            self.calls.push(format!("set_clock_first {}", offset));
            self.clock_have = true;
        }
        fn trace_emit(&mut self, category: &str, event: &str, message: &str, data: &str) {
            self.calls.push(format!(
                "trace_emit {} {} {} {}",
                category, event, message, data
            ));
        }
        rec!(reset_sent_state);
        rec!(osync_reset);
        rec!(reclaim_clear);
        fn my_vehicles(&mut self) -> Vec<u16> {
            self.calls.push("my_vehicles".into());
            self.vehicles.clone()
        }
        fn clear_my_vehicle_net(&mut self, local: u16) -> u16 {
            self.calls.push(format!("clear_my_vehicle_net {}", local));
            self.net_of
                .iter()
                .find(|(k, _)| *k == local)
                .map(|(_, v)| *v)
                .unwrap_or(0)
        }
        fn add_reclaim(&mut self, was: u16, local: u16, now: u64) {
            self.calls
                .push(format!("add_reclaim {} {} {}", was, local, now));
        }
        fn claim_anew(&mut self, local: u16) {
            self.calls.push(format!("claim_anew {}", local));
        }
        fn session(&mut self) -> u64 {
            self.calls.push("session".into());
            self.session
        }
        fn my_id(&mut self) -> i32 {
            self.calls.push(format!("my_id {}", self.my_id));
            self.my_id
        }
        fn last_from_server(&mut self, now: u64) {
            self.calls.push(format!("last_from_server {}", now));
        }
        fn set_ever_joined(&mut self, joined: bool) {
            self.calls.push(format!("ever_joined {}", joined));
        }
        rec!(connecting_clear);
    }

    fn payload(id: u16, tick: u16, ms: u64, session: Option<u64>) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&tick.to_le_bytes());
        b.extend_from_slice(&ms.to_le_bytes());
        if let Some(s) = session {
            b.extend_from_slice(&s.to_le_bytes());
        }
        b
    }

    #[test]
    fn short_payload_is_ignored() {
        let mut h = Mock::new();
        assert!(!on_welcome(&mut h, &[1, 0, 2, 0, 0, 0], 50));
        assert!(h.calls.is_empty());
    }

    #[test]
    fn mismatched_session_logs_and_stops_before_touch() {
        let mut h = Mock::new();
        let p = payload(4, 30, 1000, Some(76));
        assert!(!on_welcome(&mut h, &p, 50));
        assert_eq!(
            h.logs,
            vec!["welcome: for an earlier start of ours (id 4): not taken".to_string()]
        );
        assert!(h.calls.iter().all(|c| c.starts_with("log ") || c == "session"));
    }

    #[test]
    fn welcome_without_session_field_is_accepted() {
        let mut h = Mock::new();
        h.my_id = 4;
        let p = payload(4, 30, 1000, None);
        assert!(on_welcome(&mut h, &p, 50));
        assert_eq!(
            h.calls,
            vec![
                "last_from_server 50".to_string(),
                "ever_joined true".to_string(),
                "connecting_clear".to_string(),
                "my_id 4".to_string(),
            ]
        );
    }

    #[test]
    fn same_player_id_only_updates_presence() {
        let mut h = Mock::new();
        h.my_id = 4;
        let p = payload(4, 30, 1000, Some(77));
        assert!(on_welcome(&mut h, &p, 99));
        assert_eq!(
            h.calls,
            vec![
                "session".to_string(),
                "last_from_server 99".to_string(),
                "ever_joined true".to_string(),
                "connecting_clear".to_string(),
                "my_id 4".to_string(),
            ]
        );
        assert!(h.logs.is_empty());
    }

    #[test]
    fn new_session_runs_reset_sequence_in_order() {
        let mut h = Mock::new();
        let p = payload(9, 30, 1000, Some(77));
        assert!(on_welcome(&mut h, &p, 500));
        assert_eq!(
            h.calls,
            vec![
                "session",
                "last_from_server 500",
                "ever_joined true",
                "connecting_clear",
                "my_id -1",
                "set_my_id 9",
                "set_log_joined",
                "log_open",
                "set_srv_global_blips false",
                "reset_global_blip_positions",
                "zero_global_blip_counts",
                "set_global_blips_log_at 500",
                "scripts_reset",
                "reset_blob",
                "set_net_caps 0",
                "zero_session_token",
                "reset_quant_dec",
                "set_rel_send_modes true true",
                "net_batch",
                "net_quant",
                "net_session_token",
                "send_blob 41 [16]",
                "platesync_reset",
                "send_blob 76 []",
                "send_blob 64 []",
                "stream_revision",
                "send_blob 55 []",
                "send_blob 56 []",
                "scripts_enabled",
                "send_blob 9 []",
                "roster_reset",
                "send_blob 30 []",
                "send_blob 52 []",
                "increment_global_blips_sent",
                "reset_server_caps",
                "clear_veh_holds",
                "send_blob 10 []",
                "veh_state",
                "tuningsync_hello",
                "deformationsync_hello",
                "csync_hello",
                "drops_hello",
                "logsend_hello",
                "integrity_stop",
                "send_blob 53 [1]",
                "npcsync_hello",
                "wsync_reset",
                "wsync_hello",
                "objsync_hello",
                "movedsync_reset",
                "propsync_hello",
                "pedactivity_reset",
                "trafficsync_hello",
                "crimesync_hello",
                "polishsync_reset",
                "carry_hello",
                "gearsync_hello",
                "lookat_hello",
                "grimesync_hello",
                "typingsync_hello",
                "ridesync_hello",
                "emotesync_hello",
                "indoorsync_hello",
                "towsync_hello",
                "fuelsync_hello",
                "clock_have",
                "reset_sent_state",
                "osync_reset",
                "reclaim_clear",
                "my_vehicles",
                "log welcome: we are player 9",
            ]
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>()
        );
        assert_eq!(h.logs.last().unwrap(), "welcome: we are player 9");
    }

    #[test]
    fn log_marker_written_only_when_log_open() {
        let mut h = Mock::new();
        h.open = true;
        let p = payload(9, 30, 1000, Some(77));
        assert!(on_welcome(&mut h, &p, 500));
        let pos = h
            .calls
            .iter()
            .position(|c| c == "write_log_origin_marker")
            .unwrap();
        assert_eq!(h.calls[pos - 1], "log_open");
    }

    #[test]
    fn scripts_block_orders_hellos_and_gates_each_part() {
        let mut h = Mock::new();
        h.scripts = true;
        h.caching = true;
        h.seal = b"sealed".to_vec();
        h.javascript = true;
        h.csharp = true;
        h.cs_allowed = true;
        let p = payload(9, 30, 1000, Some(77));
        assert!(on_welcome(&mut h, &p, 500));
        let kinds: Vec<u8> = h.blobs.iter().map(|(k, _)| *k).collect();
        let block: Vec<u8> = vec![14, 61, 32, 50, 51, 1];
        let start = kinds.iter().position(|k| *k == 14).unwrap();
        assert_eq!(&kinds[start..start + block.len()], &block[..]);
        assert_eq!(h.blobs[start + 1].1, b"sealed");
    }

    #[test]
    fn scripts_block_skips_empty_seal_and_disallowed_csharp() {
        let mut h = Mock::new();
        h.scripts = true;
        h.caching = true;
        h.csharp = true;
        h.cs_allowed = false;
        let p = payload(9, 30, 1000, Some(77));
        assert!(on_welcome(&mut h, &p, 500));
        assert!(!h.blobs.iter().any(|(k, _)| *k == KIND_HELLO_SEAL));
        assert!(!h.blobs.iter().any(|(k, _)| *k == KIND_HELLO_CS));
        let kinds: Vec<u8> = h.blobs.iter().map(|(k, _)| *k).collect();
        let cache = kinds.iter().position(|k| *k == KIND_HELLO_CACHE).unwrap();
        assert_eq!(kinds[cache + 1], KIND_HELLO_SCRIPTS);

        let mut h = Mock::new();
        h.scripts = true;
        h.csharp = false;
        assert!(on_welcome(&mut h, &payload(9, 30, 1000, Some(77)), 1));
        assert!(
            !h.calls.iter().any(|c| c == "cs_allowed"),
            "cs_allowed short-circuited"
        );
    }

    #[test]
    fn net_want_bits_reflect_config() {
        let cases = [
            (false, false, false, 16u8),
            (true, false, false, 16 | 1),
            (false, true, false, 16 | 2 | 32),
            (false, false, true, 16 | 8),
            (true, true, true, 16 | 1 | 2 | 32 | 8),
        ];
        for (batch, quant, token, want) in cases {
            let mut h = Mock::new();
            h.net_batch = batch;
            h.net_quant = quant;
            h.net_token = token;
            assert!(on_welcome(&mut h, &payload(9, 30, 1000, Some(77)), 1));
            let blob = h.blobs.iter().find(|(k, _)| *k == KIND_HELLO_NET).unwrap();
            assert_eq!(blob.1, vec![want], "{:?}", (batch, quant, token));
        }
    }

    #[test]
    fn veh_hits_requires_both_switches() {
        for (state, parts, sent) in [
            (false, false, false),
            (true, false, false),
            (false, true, false),
            (true, true, true),
        ] {
            let mut h = Mock::new();
            h.veh_state = state;
            h.veh_parts = parts;
            assert!(on_welcome(&mut h, &payload(9, 30, 1000, Some(77)), 1));
            let has = h.calls.iter().any(|c| c == "send_blob 68 []");
            assert_eq!(has, sent, "{:?}", (state, parts));
        }
    }

    #[test]
    fn first_clock_sync_sets_offset_and_emits_trace() {
        let mut h = Mock::new();
        h.clock_have = false;
        h.rtt = 42;
        assert!(on_welcome(
            &mut h,
            &payload(9, 30, 5_000_000_000, Some(77)),
            1000
        ));
        let pos = h
            .calls
            .iter()
            .position(|c| c == "set_clock_first 4999999000")
            .unwrap();
        assert_eq!(h.calls[pos + 1], "clock_rtt_ms");
        assert_eq!(
            h.calls[pos + 2],
            "trace_emit net clock.sync server clock synced {\"offset_ms\":4999999000,\"server_ms\":705032704,\"rtt_ms\":42}"
        );
    }

    #[test]
    fn existing_clock_skips_sync() {
        let mut h = Mock::new();
        h.clock_have = true;
        assert!(on_welcome(
            &mut h,
            &payload(9, 30, 5_000_000_000, Some(77)),
            1000
        ));
        assert!(h.calls.iter().all(|c| !c.starts_with("set_clock_first")));
        assert!(h.calls.iter().all(|c| !c.starts_with("trace_emit")));
    }

    #[test]
    fn vehicle_claims_and_reclaim_rules() {
        let mut h = Mock::new();
        h.vehicles = vec![1, 2, 3, 4];
        h.net_of = vec![(1, 0), (2, 40), (3, 0xFF00), (4, 0xFEFF)];
        assert!(on_welcome(&mut h, &payload(9, 30, 1000, Some(77)), 700));
        let from = h.calls.iter().position(|c| c == "my_vehicles").unwrap();
        assert_eq!(
            &h.calls[from..],
            &[
                "my_vehicles".to_string(),
                "clear_my_vehicle_net 1".to_string(),
                "claim_anew 1".to_string(),
                "clear_my_vehicle_net 2".to_string(),
                "add_reclaim 40 2 700".to_string(),
                "log our vehicle 2 was entity 40: asking for it back before claiming it anew"
                    .to_string(),
                "clear_my_vehicle_net 3".to_string(),
                "claim_anew 3".to_string(),
                "clear_my_vehicle_net 4".to_string(),
                "add_reclaim 65279 4 700".to_string(),
                "log our vehicle 4 was entity 65279: asking for it back before claiming it anew"
                    .to_string(),
                "log welcome: we are player 9".to_string(),
            ]
        );
        assert_eq!(
            h.logs[h.logs.len() - 3],
            "our vehicle 2 was entity 40: asking for it back before claiming it anew"
        );
    }
}
