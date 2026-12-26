use std::collections::BTreeMap;

use crate::reliable_tick;
use crate::stale_remotes::{self, SweepRemote};
use crate::wire::{QuantDecoder, RelRecv, RelSend};

pub trait Host: reliable_tick::Host + stale_remotes::Host {
    fn max_dgram_bytes(&mut self) -> i32;
    fn my_id(&mut self) -> i32;
    fn net_caps(&mut self) -> u8;
}

pub fn tick_lane<H: Host>(
    host: &mut H,
    rel_send: &mut RelSend,
    rel_recv: &mut RelRecv,
    quant: &mut QuantDecoder,
    remotes: &mut BTreeMap<u16, SweepRemote>,
    now: u64,
) {
    let max_dgram_bytes = host.max_dgram_bytes();
    let my_id = host.my_id();
    let net_caps = host.net_caps();
    reliable_tick::reliable_tick(
        host,
        now,
        max_dgram_bytes,
        my_id,
        net_caps,
        rel_send,
        rel_recv,
        quant,
    );
    stale_remotes::sweep_remotes(host, remotes, now);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blend;
    use crate::wire::{self, Item, QuantDecoder, Reader, RelRecv, RelSend};

    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        msgs: Vec<Vec<u8>>,
        max_dgram_bytes: i32,
        my_id: i32,
        net_caps: u8,
        occurrence: u32,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                calls: Vec::new(),
                logs: Vec::new(),
                msgs: Vec::new(),
                max_dgram_bytes: 1200,
                my_id: 5,
                net_caps: 0,
                occurrence: 0,
            }
        }
    }

    impl reliable_tick::Host for Mock {
        fn send_msg(&mut self, msg: Vec<u8>) {
            self.calls.push(format!("send {}", msg.len()));
            self.msgs.push(msg);
        }
    }

    impl stale_remotes::Host for Mock {
        fn log(&mut self, line: String) {
            self.calls.push("log".into());
            self.logs.push(line);
        }
        fn suspend_phone(&mut self, id: u16, now: u64) {
            self.calls.push(format!("suspend_phone {} {}", id, now));
        }
        fn delete_ped(&mut self, id: u16) {
            self.calls.push(format!("delete_ped {}", id));
        }
        fn bump_player_occurrence(&mut self) -> u32 {
            self.occurrence = self.occurrence.wrapping_add(1);
            self.calls.push(format!("occurrence {}", self.occurrence));
            self.occurrence
        }
        fn csync_forget(&mut self, id: u16) {
            self.calls.push(format!("csync_forget {}", id));
        }
    }

    impl Host for Mock {
        fn max_dgram_bytes(&mut self) -> i32 {
            self.max_dgram_bytes
        }
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn net_caps(&mut self) -> u8 {
            self.net_caps
        }
    }

    fn rel_item(event: u8) -> Item {
        Item {
            kind: wire::ITEM_EVENT,
            net: 4,
            t: 700,
            event,
            ..Default::default()
        }
    }

    fn remote(name: &str, kind: u8, last_seen: u64) -> SweepRemote {
        SweepRemote {
            name: name.into(),
            kind,
            last_seen,
            samples: vec![100],
            events: vec![150],
            teleports: vec![175],
            blend: blend::Offset {
                off: [1.0, 2.0, 3.0],
                at: 500,
                have: true,
                blends: 4,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn offline_lane_sends_nothing_and_sweep_still_prunes() {
        let mut h = Mock::new();
        h.my_id = -1;
        let mut send = RelSend::default();
        send.push(rel_item(1));
        let mut recv = RelRecv::default();
        let mut quant = QuantDecoder::default();
        let mut remotes = BTreeMap::new();
        remotes.insert(7, remote("ann", wire::ENTITY_PLAYER, 1000));
        tick_lane(&mut h, &mut send, &mut recv, &mut quant, &mut remotes, 6001);
        assert!(h.msgs.is_empty());
        assert_eq!(remotes.len(), 1);
        assert!(remotes[&7].stale);
        assert_eq!(remotes[&7].stale_since, 6001);
        assert_eq!(remotes[&7].player_spawn_epoch, 1);
        assert_eq!(
            h.calls,
            vec![
                "log".to_string(),
                "suspend_phone 7 6001".to_string(),
                "delete_ped 7".to_string(),
                "occurrence 1".to_string(),
                "csync_forget 7".to_string(),
            ]
        );
    }

    #[test]
    fn reliable_send_runs_before_the_sweep_and_before_mirror_is_kept() {
        let mut h = Mock::new();
        h.net_caps = wire::NET_BATCH;
        let mut send = RelSend::default();
        send.push(rel_item(3));
        let mut recv = RelRecv::default();
        recv.on_rel(0, rel_item(9), 1000);
        let mut quant = QuantDecoder::default();
        let mut remotes = BTreeMap::new();
        remotes.insert(7, remote("ann", wire::ENTITY_PLAYER, 1000));
        remotes.insert(stale_remotes::K_MIRROR_ID, remote("mirror", wire::ENTITY_VEHICLE, 1));
        tick_lane(&mut h, &mut send, &mut recv, &mut quant, &mut remotes, 6001);
        assert_eq!(h.msgs.len(), 1);
        assert_eq!(&h.msgs[0][..3], &[b'V', b'M', wire::REL_BATCH]);
        let mut r = Reader::new(&h.msgs[0][3..]);
        assert_eq!(r.get_u32(), 0);
        assert_eq!(r.get_u32(), 0);
        assert!(r.ok);
        assert!(!recv.ack_due);
        assert!(remotes.contains_key(&stale_remotes::K_MIRROR_ID));
        assert!(!remotes[&stale_remotes::K_MIRROR_ID].stale);
        assert!(remotes[&7].stale);
        assert!(h.calls[0].starts_with("send "));
        assert_eq!(h.calls[1], "log");
        assert_eq!(h.calls[2], "suspend_phone 7 6001");
    }

    #[test]
    fn stale_mirror_never_swept_and_old_stale_remote_forgotten() {
        let mut h = Mock::new();
        let mut send = RelSend::default();
        let mut recv = RelRecv::default();
        let mut quant = QuantDecoder::default();
        let mut remotes = BTreeMap::new();
        let mut old = remote("bob", wire::ENTITY_VEHICLE, 1000);
        old.stale = true;
        old.stale_since = 1000;
        remotes.insert(8, old);
        let mut mirror = remote("mirror", wire::ENTITY_VEHICLE, 1);
        mirror.stale = false;
        mirror.stale_since = 0;
        mirror.left = false;
        remotes.insert(stale_remotes::K_MIRROR_ID, mirror);
        tick_lane(&mut h, &mut send, &mut recv, &mut quant, &mut remotes, 61001);
        assert!(!remotes.contains_key(&8));
        assert!(remotes.contains_key(&stale_remotes::K_MIRROR_ID));
        assert!(!remotes[&stale_remotes::K_MIRROR_ID].stale);
        assert_eq!(h.calls, vec!["delete_ped 8".to_string()]);
        assert_eq!(h.calls.iter().filter(|c| *c == "delete_ped 8").count(), 1);
    }
}
