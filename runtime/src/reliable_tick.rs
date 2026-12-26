use crate::wire::{self, QuantDecoder, RelRecv, RelSend};

pub trait Host {
    fn send_msg(&mut self, msg: Vec<u8>);
}

pub fn reliable_tick<H: Host>(
    host: &mut H,
    now: u64,
    max_dgram_bytes: i32,
    my_id: i32,
    net_caps: u8,
    rel_send: &mut RelSend,
    rel_recv: &mut RelRecv,
    quant: &mut QuantDecoder,
) {
    if my_id >= 0 {
        if net_caps & wire::NET_BATCH != 0 {
            let (u, m) = rel_recv.ack_pair();
            let max_bytes = if max_dgram_bytes < 0 {
                0
            } else {
                max_dgram_bytes as usize
            };
            if rel_send.due_batches(now, 32, max_bytes, u, m, |w| host.send_msg(w.b.clone())) > 0
            {
                rel_recv.ack_due = false;
            }
        } else {
            rel_send.due(now, 32, |w| host.send_msg(w.b.clone()));
        }
    }
    if rel_recv.ack_due {
        if net_caps & wire::NET_DELTA != 0 && quant.has_snap_tick {
            let w = rel_recv.ack_with_snap(quant.last_snap_tick);
            host.send_msg(w.b);
            quant.has_snap_tick = false;
        } else {
            let w = rel_recv.ack();
            host.send_msg(w.b);
        }
        rel_recv.ack_due = false;
    } else if net_caps & wire::NET_DELTA != 0 && quant.has_snap_tick {
        let w = rel_recv.ack_with_snap(quant.last_snap_tick);
        host.send_msg(w.b);
        quant.has_snap_tick = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{Item, Reader};

    #[derive(Default)]
    struct Mock {
        msgs: Vec<Vec<u8>>,
    }

    impl Host for Mock {
        fn send_msg(&mut self, msg: Vec<u8>) {
            self.msgs.push(msg);
        }
    }

    fn item(event: u8) -> Item {
        Item {
            kind: wire::ITEM_EVENT,
            net: 4,
            t: 700,
            event,
            ..Default::default()
        }
    }

    fn parse_ack(msg: &[u8]) -> (u32, u32, Option<u32>) {
        assert_eq!(&msg[..3], &[b'V', b'M', wire::ACK]);
        let mut r = Reader::new(&msg[3..]);
        let upto = r.get_u32();
        let mask = r.get_u32();
        let snap = if r.p.is_empty() {
            None
        } else {
            let v = r.get_u32();
            assert!(r.p.is_empty());
            Some(v)
        };
        assert!(r.ok);
        (upto, mask, snap)
    }

    #[test]
    fn sends_due_reliable_items_up_to_32_and_nothing_when_offline() {
        let mut h = Mock::default();
        let mut send = RelSend::default();
        let mut recv = RelRecv::default();
        let mut q = QuantDecoder::default();
        for i in 0..34 {
            send.push(item(i as u8 + 1));
        }
        reliable_tick(&mut h, 1000, 1200, -1, 0, &mut send, &mut recv, &mut q);
        assert!(h.msgs.is_empty());
        assert!(!recv.ack_due);

        reliable_tick(&mut h, 1000, 1200, 5, 0, &mut send, &mut recv, &mut q);
        assert_eq!(h.msgs.len(), 32);
        for (i, m) in h.msgs.iter().enumerate() {
            assert_eq!(&m[..3], &[b'V', b'M', wire::REL]);
            let mut r = Reader::new(&m[3..]);
            assert_eq!(r.get_u32(), i as u32 + 1);
            assert!(r.ok);
        }
        assert_eq!(send.pending.len(), 34);

        h.msgs.clear();
        reliable_tick(&mut h, 1001, 1200, 5, 0, &mut send, &mut recv, &mut q);
        assert_eq!(h.msgs.len(), 2);
        assert_eq!(Reader::new(&h.msgs[0][3..]).get_u32(), 33);
        assert_eq!(Reader::new(&h.msgs[1][3..]).get_u32(), 34);
        h.msgs.clear();
        reliable_tick(&mut h, 1002, 1200, 5, 0, &mut send, &mut recv, &mut q);
        assert!(h.msgs.is_empty());
    }

    #[test]
    fn batch_lane_carries_ack_pair_and_clears_ack_due_only_when_sent() {
        let mut h = Mock::default();
        let mut send = RelSend::default();
        let mut recv = RelRecv::default();
        let mut q = QuantDecoder::default();
        send.push(item(1));
        send.push(item(2));
        recv.on_rel(3, item(9), 1000);
        assert!(recv.ack_due);
        reliable_tick(
            &mut h,
            1000,
            1200,
            5,
            wire::NET_BATCH,
            &mut send,
            &mut recv,
            &mut q,
        );
        assert_eq!(h.msgs.len(), 1);
        assert!(!recv.ack_due);
        let m = &h.msgs[0];
        assert_eq!(&m[..3], &[b'V', b'M', wire::REL_BATCH]);
        let mut r = Reader::new(&m[3..]);
        assert_eq!(r.get_u32(), 0);
        assert_eq!(r.get_u32(), 2);
        assert_eq!(r.get_u8(), 2);
        assert!(r.p.len() > 8);
        assert!(r.ok);
    }

    #[test]
    fn batch_lane_with_nothing_due_falls_through_to_plain_ack() {
        let mut h = Mock::default();
        let mut send = RelSend::default();
        let mut recv = RelRecv::default();
        let mut q = QuantDecoder::default();
        recv.on_rel(3, item(9), 1000);
        recv.ack_due = true;
        send.push(item(1));
        send.due(1000, 32, |_| {});
        reliable_tick(
            &mut h,
            1001,
            1200,
            5,
            wire::NET_BATCH,
            &mut send,
            &mut recv,
            &mut q,
        );
        assert_eq!(h.msgs.len(), 1);
        assert!(!recv.ack_due);
        let (upto, mask, snap) = parse_ack(&h.msgs[0]);
        assert_eq!((upto, mask, snap), (0, 2, None));

        let mut h = Mock::default();
        let mut send = RelSend::default();
        let mut recv = RelRecv::default();
        let mut q = QuantDecoder::default();
        recv.on_rel(3, item(9), 1000);
        reliable_tick(
            &mut h,
            1000,
            1200,
            -1,
            wire::NET_BATCH,
            &mut send,
            &mut recv,
            &mut q,
        );
        assert_eq!(h.msgs.len(), 1);
        assert_eq!(&h.msgs[0][..3], &[b'V', b'M', wire::ACK]);
        assert!(!recv.ack_due);
    }

    #[test]
    fn delta_ack_includes_snapshot_tick_and_clears_the_flag() {
        let mut h = Mock::default();
        let mut send = RelSend::default();
        let mut recv = RelRecv::default();
        let mut q = QuantDecoder {
            last_snap_tick: 4242,
            has_snap_tick: true,
            ..Default::default()
        };
        recv.ack_due = true;
        reliable_tick(
            &mut h,
            1000,
            1200,
            -1,
            wire::NET_DELTA,
            &mut send,
            &mut recv,
            &mut q,
        );
        assert_eq!(h.msgs.len(), 1);
        assert_eq!(parse_ack(&h.msgs[0]), (0, 0, Some(4242)));
        assert!(!recv.ack_due);
        assert!(!q.has_snap_tick);
        assert_eq!(q.last_snap_tick, 4242);

        let mut h = Mock::default();
        let mut recv = RelRecv::default();
        let mut q = QuantDecoder {
            last_snap_tick: 77,
            has_snap_tick: true,
            ..Default::default()
        };
        reliable_tick(
            &mut h,
            1000,
            1200,
            -1,
            wire::NET_DELTA,
            &mut send,
            &mut recv,
            &mut q,
        );
        assert_eq!(h.msgs.len(), 1);
        assert_eq!(parse_ack(&h.msgs[0]), (0, 0, Some(77)));
        assert!(!q.has_snap_tick);

        let mut h = Mock::default();
        let mut recv = RelRecv::default();
        let mut q = QuantDecoder {
            last_snap_tick: 88,
            has_snap_tick: true,
            ..Default::default()
        };
        recv.ack_due = true;
        reliable_tick(
            &mut h,
            1000,
            1200,
            -1,
            wire::NET_DELTA | wire::NET_BATCH,
            &mut send,
            &mut recv,
            &mut q,
        );
        assert_eq!(h.msgs.len(), 1);
        assert_eq!(parse_ack(&h.msgs[0]), (0, 0, Some(88)));
    }

    #[test]
    fn plain_ack_keeps_snapshot_tick_when_delta_not_negotiated() {
        let mut h = Mock::default();
        let mut send = RelSend::default();
        let mut recv = RelRecv::default();
        let mut q = QuantDecoder {
            last_snap_tick: 55,
            has_snap_tick: true,
            ..Default::default()
        };
        recv.ack_due = true;
        reliable_tick(
            &mut h,
            1000,
            1200,
            3,
            wire::NET_QUANT,
            &mut send,
            &mut recv,
            &mut q,
        );
        assert_eq!(h.msgs.len(), 1);
        assert_eq!(parse_ack(&h.msgs[0]), (0, 0, None));
        assert!(q.has_snap_tick);
        assert!(!recv.ack_due);
    }
}
