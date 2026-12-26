use crate::blob_dispatch::{self, BlobDispatchState};
use crate::blob_frame::BlobAssembler;
use crate::wire;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemDispatchState {
    pub blobs: BlobAssembler,
    pub blob: BlobDispatchState,
}

pub trait Host: blob_dispatch::Host {
    fn entity_item(&mut self, net: u16, owner: u16, kind: u8, local: u16, now: u64);
    fn gone_item(&mut self, net: u16, now: u64);
    fn player_baseline_item(&mut self, net: u16, t: u32, baseline: wire::Pose, now: u64);
    fn node_item(&mut self, net: u16, node: u8, version: u16, data: &[u8], now: u64);
    fn event_item(&mut self, net: u16, t: u32, event: u8, data: &[u8], now: u64);
}

pub fn dispatch_item<H: Host>(
    host: &mut H,
    st: &mut ItemDispatchState,
    it: &wire::Item,
    now: u64,
) {
    match it.kind {
        wire::ITEM_ENTITY => {
            host.entity_item(it.net, it.owner, it.entity_kind, it.local, now);
        }
        wire::ITEM_GONE => {
            host.gone_item(it.net, now);
        }
        wire::ITEM_PLAYER_BASELINE => {
            host.player_baseline_item(it.net, it.t, it.baseline, now);
        }
        wire::ITEM_NODE => {
            host.node_item(it.net, it.node, it.version, &it.data, now);
        }
        wire::ITEM_BLOB => {
            if let Some((kind, body)) = st.blobs.push(it.blob_kind, &it.data, it.more != 0) {
                blob_dispatch::dispatch_blob(host, &mut st.blob, kind, &body, now);
            }
        }
        wire::ITEM_EVENT => {
            host.event_item(it.net, it.t, it.event, &it.data, now);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
    }

    impl blob_dispatch::Host for Mock {
        fn chat_blob(&mut self, body: &[u8]) {
            self.calls.push(format!("chat {:?}", body));
        }
        fn tuning_receive(&mut self, kind: u8, body: &[u8]) {
            self.calls.push(format!("tuning {} {:?}", kind, body));
        }
        fn deformation_receive(&mut self, kind: u8, body: &[u8]) {
            self.calls.push(format!("deformation {} {:?}", kind, body));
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
            self.calls
                .push(format!("vehicle {} {:?} {}", kind, body, now));
            false
        }
        fn combat_blob(&mut self, kind: u8, body: &[u8], now: u64) -> bool {
            self.calls.push(format!("combat {} {:?} {}", kind, body, now));
            false
        }
        fn drops_blob(&mut self, kind: u8, body: &[u8], now: u64) -> bool {
            self.calls.push(format!("drops {} {:?} {}", kind, body, now));
            false
        }
        fn logsend_blob(&mut self, kind: u8, now: u64) -> bool {
            self.calls.push(format!("logsend {} {}", kind, now));
            false
        }
        fn integrity_ask(&mut self) {
            self.calls.push("integrity_ask".to_string());
        }
        fn npcsync_blob(&mut self, kind: u8, body: &[u8]) -> bool {
            self.calls.push(format!("npc {} {:?}", kind, body));
            false
        }
        fn world_blob(&mut self, kind: u8, body: &[u8], now: u64) -> bool {
            self.calls.push(format!("world {} {:?} {}", kind, body, now));
            false
        }
        fn objects_blob(&mut self, kind: u8, body: &[u8]) -> bool {
            self.calls.push(format!("objects {} {:?}", kind, body));
            false
        }
        fn moved_blob(&mut self, kind: u8, body: &[u8], now: u64) -> bool {
            self.calls.push(format!("moved {} {:?} {}", kind, body, now));
            false
        }
        fn props_blob(&mut self, kind: u8, body: &[u8], now: u64) -> bool {
            self.calls.push(format!("props {} {:?} {}", kind, body, now));
            false
        }
        fn traffic_blob(&mut self, kind: u8, body: &[u8]) -> bool {
            self.calls.push(format!("traffic {} {:?}", kind, body));
            false
        }
        fn crime_blob(&mut self, kind: u8, body: &[u8]) -> bool {
            self.calls.push(format!("crime {} {:?}", kind, body));
            false
        }
        fn scripts_blob(&mut self, kind: u8, body: &[u8]) {
            self.calls.push(format!("scripts {} {:?}", kind, body));
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".to_string());
            self.logs.push(line);
        }
    }

    impl Host for Mock {
        fn entity_item(&mut self, net: u16, owner: u16, kind: u8, local: u16, now: u64) {
            self.calls
                .push(format!("entity {} {} {} {} {}", net, owner, kind, local, now));
        }
        fn gone_item(&mut self, net: u16, now: u64) {
            self.calls.push(format!("gone {} {}", net, now));
        }
        fn player_baseline_item(&mut self, net: u16, t: u32, baseline: wire::Pose, now: u64) {
            self.calls.push(format!(
                "baseline {} {} {:.2} {}",
                net, t, baseline.heading, now
            ));
        }
        fn node_item(&mut self, net: u16, node: u8, version: u16, data: &[u8], now: u64) {
            self.calls
                .push(format!("node {} {} {} {:?} {}", net, node, version, data, now));
        }
        fn event_item(&mut self, net: u16, t: u32, event: u8, data: &[u8], now: u64) {
            self.calls
                .push(format!("event {} {} {} {:?} {}", net, t, event, data, now));
        }
    }

    fn blob(blob_kind: u8, more: u8, data: &[u8]) -> wire::Item {
        wire::Item {
            kind: wire::ITEM_BLOB,
            blob_kind,
            more,
            data: data.to_vec(),
            ..Default::default()
        }
    }

    #[test]
    fn entity_routes_all_fields() {
        let mut st = ItemDispatchState::default();
        let mut h = Mock::default();
        let it = wire::Item {
            kind: wire::ITEM_ENTITY,
            net: 11,
            owner: 22,
            entity_kind: wire::ENTITY_VEHICLE,
            local: 33,
            ..Default::default()
        };
        dispatch_item(&mut h, &mut st, &it, 500);
        assert_eq!(h.calls, vec!["entity 11 22 2 33 500"]);
    }

    #[test]
    fn gone_and_baseline_route() {
        let mut st = ItemDispatchState::default();
        let mut h = Mock::default();
        let gone = wire::Item {
            kind: wire::ITEM_GONE,
            net: 7,
            ..Default::default()
        };
        dispatch_item(&mut h, &mut st, &gone, 90);
        let mut baseline = wire::Item {
            kind: wire::ITEM_PLAYER_BASELINE,
            net: 8,
            t: 123,
            ..Default::default()
        };
        baseline.baseline.heading = 45.0;
        dispatch_item(&mut h, &mut st, &baseline, 91);
        assert_eq!(h.calls, vec!["gone 7 90", "baseline 8 123 45.00 91"]);
    }

    #[test]
    fn node_and_event_route_payload() {
        let mut st = ItemDispatchState::default();
        let mut h = Mock::default();
        let node = wire::Item {
            kind: wire::ITEM_NODE,
            net: 4,
            node: 2,
            version: 9,
            data: vec![1, 2],
            ..Default::default()
        };
        dispatch_item(&mut h, &mut st, &node, 10);
        let event = wire::Item {
            kind: wire::ITEM_EVENT,
            net: 5,
            t: 44,
            event: 7,
            data: vec![3],
            ..Default::default()
        };
        dispatch_item(&mut h, &mut st, &event, 11);
        assert_eq!(
            h.calls,
            vec!["node 4 2 9 [1, 2] 10", "event 5 44 7 [3] 11"]
        );
    }

    #[test]
    fn unknown_and_claim_items_are_ignored() {
        let mut st = ItemDispatchState::default();
        let mut h = Mock::default();
        for kind in [0, wire::ITEM_CLAIM, 200] {
            dispatch_item(
                &mut h,
                &mut st,
                &wire::Item {
                    kind,
                    net: 1,
                    ..Default::default()
                },
                5,
            );
        }
        assert!(h.calls.is_empty());
        assert_eq!(h.logs.len(), 0);
    }

    #[test]
    fn partial_blob_fragments_accumulate_until_final() {
        let mut st = ItemDispatchState::default();
        let mut h = Mock::default();
        dispatch_item(&mut h, &mut st, &blob(8, 1, b"he"), 20);
        assert!(h.calls.is_empty());
        assert_eq!(st.blobs.blob, b"he".to_vec());
        assert_eq!(st.blobs.kind, 8);
        dispatch_item(&mut h, &mut st, &blob(8, 0, b"llo"), 21);
        assert_eq!(h.calls, vec!["chat [104, 101, 108, 108, 111]"]);
        assert_eq!(st.blobs.kind, 0);
        assert!(st.blobs.blob.is_empty());
    }

    #[test]
    fn switching_blob_kind_drops_stale_fragments() {
        let mut st = ItemDispatchState::default();
        let mut h = Mock::default();
        dispatch_item(&mut h, &mut st, &blob(8, 1, b"old"), 1);
        dispatch_item(&mut h, &mut st, &blob(8, 1, b"x"), 2);
        dispatch_item(&mut h, &mut st, &blob(37, 0, b"new"), 3);
        assert_eq!(h.calls, vec!["resmon [110, 101, 119]"]);
        assert_eq!(st.blobs.kind, 0);
    }

    #[test]
    fn final_blob_uses_dispatch_state_for_greeting_and_scripts() {
        let mut st = ItemDispatchState::default();
        let mut h = Mock::default();
        dispatch_item(&mut h, &mut st, &blob(52, 0, b""), 30);
        assert!(st.blob.srv_global_blips);
        assert_eq!(st.blob.global_blip_resets, 1);
        assert_eq!(h.logs, vec!["blips: global player positions negotiated"]);

        let mut st = ItemDispatchState {
            blob: BlobDispatchState {
                sync_read_at: 99,
                ..Default::default()
            },
            ..Default::default()
        };
        dispatch_item(&mut h, &mut st, &blob(7, 0, b"z"), 31);
        assert_eq!(st.blob.sync_read_at, 0);
        assert_eq!(h.calls.last().unwrap(), "scripts 7 [122]");
    }

    #[test]
    fn fragment_chunking_and_zero_kind_reset_work() {
        let mut st = ItemDispatchState::default();
        let mut h = Mock::default();
        dispatch_item(&mut h, &mut st, &blob(0, 0, b"zz"), 1);
        assert_eq!(h.calls.len(), 12);
        assert!(h.calls.iter().any(|c| c == "scripts 0 [122, 122]"));
        h.calls.clear();
        dispatch_item(&mut h, &mut st, &blob(8, 0, b"a"), 2);
        assert_eq!(h.calls, vec!["chat [97]"]);
    }
}
