use crate::combatsync::SKIP_NO_COPY;
use crate::syncreport::SyncCounts;
use crate::wire;
use std::collections::VecDeque;

pub const K_EVENT_EXPLOSION: u8 = 7;
pub const K_EVENT_PROJECTILE: u8 = 9;
pub const K_QUEUE_CAP: usize = 32;
pub const K_TELEPORT_CAP: usize = 4;

pub trait Host {
    fn render_time(&mut self, now: u64) -> u32;
    fn synctest_action(&mut self, stage: &str, actor: u16, t: u32);
    fn boom_play(&mut self, net: u16, data: &[u8], now: u64);
    fn polish_on_boom(&mut self, data: &[u8]);
    fn polish_on_event(&mut self, net: u16, event: u8, data: &[u8]);
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EventNetStats {
    pub events: i32,
    pub events_late: i32,
    pub event_late_max: i32,
    pub events_dropped: i32,
    pub event_late_sum: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub t: u32,
    pub kind: u8,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct RemoteEventState {
    pub kind: u8,
    pub local_clock: bool,
    pub events: VecDeque<Event>,
    pub teleports: VecDeque<u32>,
    pub net: EventNetStats,
    pub sync: SyncCounts,
}

impl Default for RemoteEventState {
    fn default() -> Self {
        RemoteEventState {
            kind: wire::ENTITY_PLAYER,
            local_clock: false,
            events: VecDeque::new(),
            teleports: VecDeque::new(),
            net: EventNetStats::default(),
            sync: SyncCounts::default(),
        }
    }
}

pub fn apply_event<H: Host>(
    host: &mut H,
    rm: Option<&mut RemoteEventState>,
    net: u16,
    event: u8,
    t: u32,
    data: &[u8],
    now: u64,
) {
    if event == K_EVENT_EXPLOSION {
        host.boom_play(net, data, now);
        host.polish_on_boom(data);
        return;
    }
    if event == K_EVENT_PROJECTILE {
        host.polish_on_event(net, event, data);
        return;
    }
    let player = match rm.as_ref() {
        Some(r) => r.kind == wire::ENTITY_PLAYER,
        None => true,
    };
    if event == wire::EVENT_SHOOT && player {
        host.synctest_action("recv", net, t);
        if rm.is_none() {
            host.synctest_action("no_replica", net, t);
        }
    }
    let Some(rm) = rm else {
        return;
    };
    if event == wire::EVENT_TELEPORT {
        rm.teleports.push_back(t);
        while rm.teleports.len() > K_TELEPORT_CAP {
            rm.teleports.pop_front();
        }
    }
    rm.events.push_back(Event {
        t,
        kind: event,
        data: data.to_vec(),
    });
    rm.net.events += 1;
    let late = if rm.local_clock {
        0
    } else {
        wire::tdiff(host.render_time(now), t)
    };
    if late > 0 {
        rm.net.events_late += 1;
        rm.net.event_late_sum += f64::from(late);
        if late > rm.net.event_late_max {
            rm.net.event_late_max = late;
        }
    }
    if event == wire::EVENT_SHOOT {
        rm.sync.got += 1;
        rm.sync.got_new += 1;
    }
    while rm.events.len() > K_QUEUE_CAP {
        if let Some(front) = rm.events.front() {
            if front.kind == wire::EVENT_SHOOT {
                if rm.kind == wire::ENTITY_PLAYER {
                    host.synctest_action("evict", net, front.t);
                }
                rm.sync.skipped += 1;
                rm.sync.skipped_new += 1;
                rm.sync.skip_why[SKIP_NO_COPY] += 1;
            }
        }
        rm.events.pop_front();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        render: u32,
        calls: Vec<String>,
    }

    impl Host for Mock {
        fn render_time(&mut self, _now: u64) -> u32 {
            self.render
        }
        fn synctest_action(&mut self, stage: &str, actor: u16, t: u32) {
            self.calls.push(format!("action {} {} {}", stage, actor, t));
        }
        fn boom_play(&mut self, net: u16, data: &[u8], now: u64) {
            self.calls
                .push(format!("boom {} {} {:?} {}", net, data.len(), data, now));
        }
        fn polish_on_boom(&mut self, data: &[u8]) {
            self.calls.push(format!("polish_boom {:?}", data));
        }
        fn polish_on_event(&mut self, net: u16, event: u8, data: &[u8]) {
            self.calls.push(format!("polish_event {} {} {:?}", net, event, data));
        }
    }

    fn mock() -> Mock {
        Mock {
            render: 1000,
            calls: Vec::new(),
        }
    }

    #[test]
    fn explosion_and_projectile_bypass_remote_lookup_and_queue() {
        let mut h = mock();
        let mut rm = RemoteEventState::default();
        apply_event(&mut h, Some(&mut rm), 7, K_EVENT_EXPLOSION, 50, &[1, 2, 3], 900);
        assert_eq!(h.calls, vec!["boom 7 3 [1, 2, 3] 900", "polish_boom [1, 2, 3]"]);
        apply_event(&mut h, None, 8, K_EVENT_PROJECTILE, 51, &[4, 5], 910);
        assert_eq!(h.calls[2], "polish_event 8 9 [4, 5]");
        assert!(rm.events.is_empty());
        assert_eq!(rm.net, EventNetStats::default());
        assert_eq!(rm.teleports.len(), 0);
    }

    #[test]
    fn shoot_without_remote_reports_recv_and_no_replica() {
        let mut h = mock();
        apply_event(&mut h, None, 12, wire::EVENT_SHOOT, 400, &[], 900);
        assert_eq!(
            h.calls,
            vec!["action recv 12 400", "action no_replica 12 400"]
        );
        h.calls.clear();
        apply_event(&mut h, None, 12, 5, 401, &[], 900);
        assert!(h.calls.is_empty());
        h.calls.clear();
        let mut rm = RemoteEventState::default();
        rm.kind = wire::ENTITY_VEHICLE;
        apply_event(&mut h, Some(&mut rm), 12, wire::EVENT_SHOOT, 402, &[], 900);
        assert!(h.calls.is_empty());
        assert_eq!(rm.sync.got, 1);
        assert_eq!(rm.events.len(), 1);
    }

    #[test]
    fn events_track_late_timing_and_preserve_data() {
        let mut h = mock();
        let mut rm = RemoteEventState::default();
        apply_event(&mut h, Some(&mut rm), 3, wire::EVENT_SHOOT, 1100, &[9, 8], 50);
        assert_eq!(rm.net.events, 1);
        assert_eq!(rm.net.events_late, 0);
        assert_eq!(rm.sync.got, 1);
        assert_eq!(rm.sync.got_new, 1);
        assert_eq!(rm.events.back().unwrap().data, vec![9, 8]);
        apply_event(&mut h, Some(&mut rm), 3, 5, 900, &[], 60);
        assert_eq!(rm.net.events, 2);
        assert_eq!(rm.net.events_late, 1);
        assert_eq!(rm.net.event_late_sum, 100.0);
        assert_eq!(rm.net.event_late_max, 100);
        apply_event(&mut h, Some(&mut rm), 3, 5, 950, &[], 70);
        assert_eq!(rm.net.events_late, 2);
        assert_eq!(rm.net.event_late_sum, 150.0);
        assert_eq!(rm.net.event_late_max, 100);
        apply_event(&mut h, Some(&mut rm), 3, wire::EVENT_SHOOT, 800, &[], 71);
        assert_eq!(rm.net.events_late, 3);
        assert_eq!(rm.net.event_late_sum, 350.0);
        assert_eq!(rm.net.event_late_max, 200);
        assert_eq!(rm.sync.got, 2);
        assert_eq!(rm.sync.got_new, 2);
        assert_eq!(h.calls, vec!["action recv 3 1100", "action recv 3 800"]);
    }

    #[test]
    fn local_clock_ignores_late_events() {
        let mut h = mock();
        let mut rm = RemoteEventState::default();
        rm.local_clock = true;
        apply_event(&mut h, Some(&mut rm), 3, wire::EVENT_SHOOT, 500, &[], 80);
        assert_eq!(rm.net.events, 1);
        assert_eq!(rm.net.events_late, 0);
        assert_eq!(rm.net.event_late_sum, 0.0);
        assert_eq!(rm.net.event_late_max, 0);
        assert_eq!(rm.sync.got, 1);
    }

    #[test]
    fn teleport_marks_keep_last_four_times() {
        let mut h = mock();
        let mut rm = RemoteEventState::default();
        for t in [1u32, 2, 3, 4, 5, 6] {
            apply_event(&mut h, Some(&mut rm), 3, wire::EVENT_TELEPORT, t, &[], 100);
        }
        let times: Vec<u32> = rm.teleports.iter().copied().collect();
        assert_eq!(times, vec![3, 4, 5, 6]);
        assert_eq!(rm.events.len(), 6);
        assert_eq!(rm.events.front().unwrap().kind, wire::EVENT_TELEPORT);
        assert_eq!(rm.net.events, 6);
    }

    #[test]
    fn event_queue_caps_at_32_and_counts_evicted_shots() {
        let mut h = mock();
        let mut rm = RemoteEventState::default();
        apply_event(&mut h, Some(&mut rm), 4, wire::EVENT_SHOOT, 1, &[], 100);
        apply_event(&mut h, Some(&mut rm), 4, 5, 2, &[], 100);
        for i in 0..30 {
            apply_event(&mut h, Some(&mut rm), 4, 5, 100 + i, &[], 100);
        }
        assert_eq!(rm.events.len(), 32);
        assert_eq!(rm.sync.skipped, 0);
        assert_eq!(h.calls, vec!["action recv 4 1"]);

        apply_event(&mut h, Some(&mut rm), 4, 5, 999, &[], 100);
        assert_eq!(rm.events.len(), 32);
        assert_eq!(h.calls, vec!["action recv 4 1", "action evict 4 1"]);
        assert_eq!(rm.sync.skipped, 1);
        assert_eq!(rm.sync.skipped_new, 1);
        assert_eq!(rm.sync.skip_why[SKIP_NO_COPY], 1);
        assert_eq!(rm.events.front().unwrap().t, 2);

        apply_event(&mut h, Some(&mut rm), 4, 5, 1000, &[], 100);
        assert_eq!(rm.events.len(), 32);
        assert_eq!(rm.sync.skipped, 1);
        assert_eq!(h.calls.len(), 2);
        assert_eq!(rm.events.front().unwrap().t, 100);

        let mut rv = RemoteEventState::default();
        rv.kind = wire::ENTITY_VEHICLE;
        apply_event(&mut h, Some(&mut rv), 4, wire::EVENT_SHOOT, 1, &[], 100);
        for i in 0..32 {
            apply_event(&mut h, Some(&mut rv), 4, 5, 100 + i, &[], 100);
        }
        apply_event(&mut h, Some(&mut rv), 4, 5, 999, &[], 100);
        assert_eq!(rv.sync.skipped, 1);
        assert_eq!(rv.sync.skipped_new, 1);
        assert_eq!(rv.sync.skip_why[SKIP_NO_COPY], 1);
        assert_eq!(rv.events.len(), 32);
        assert_eq!(h.calls.len(), 2);
        assert_eq!(rv.events.front().unwrap().t, 101);
    }
}
