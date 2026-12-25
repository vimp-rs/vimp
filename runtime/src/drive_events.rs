use crate::polishsync::EVENT_RELOAD;
use crate::remote_event::{Event, EventNetStats};
use crate::wire;
use crate::wire::ENTITY_PLAYER;
use std::collections::VecDeque;

pub const K_MIRROR_ID: u16 = 0xFFFF;
pub const SKIP_BAD: usize = 4;
pub const SKIP_LATE: usize = 6;

pub trait Host {
    fn render_time(&mut self, now: u64) -> u32;
    fn shot_sync_on(&mut self) -> bool;
    fn observe(&mut self) -> bool;
    fn shot_play(&mut self, id: u16, rm: &mut DriveEventRemote, at: [f32; 3], now: u64);
    fn burst_start(
        &mut self,
        id: u16,
        rm: &mut DriveEventRemote,
        count: i32,
        gap: u32,
        at: [f32; 3],
        now: u64,
    );
    fn shot_skipped(&mut self, id: u16, rm: &mut DriveEventRemote, why: usize);
    fn play_reload(&mut self, id: u16, rm: &mut DriveEventRemote, data: &[u8], late: i32);
    fn synctest_action(&mut self, stage: &str, actor: u16, t: u32);
    fn log(&mut self, line: String);
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DriveShotSync {
    pub shown: u32,
    pub shot_t: u32,
}

#[derive(Clone, Debug, Default)]
pub struct DriveEventRemote {
    pub kind: u8,
    pub name: String,
    pub sync: DriveShotSync,
    pub net: EventNetStats,
    pub events: VecDeque<Event>,
    pub events_played: i32,
    pub last_shot: u64,
    pub shots_logged: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DriveEventFlow {
    pub shots_in: i32,
}

fn shot_at(data: &[u8]) -> Option<[f32; 3]> {
    if data.len() < 12 {
        return None;
    }
    let mut at = [0.0f32; 3];
    for i in 0..3 {
        let o = i * 4;
        at[i] = f32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]);
    }
    Some(at)
}

pub fn play_shot<H: Host>(
    host: &mut H,
    flow: &mut DriveEventFlow,
    id: u16,
    rm: &mut DriveEventRemote,
    ev: &Event,
    now: u64,
) {
    rm.last_shot = now;
    let trace_shot = id != K_MIRROR_ID && rm.kind == ENTITY_PLAYER;
    let trace_shown_before = rm.sync.shown;
    if let Some(at) = shot_at(&ev.data) {
        let prev_t = rm.sync.shot_t;
        rm.sync.shot_t = ev.t;
        let shown_before = rm.sync.shown;
        host.shot_play(id, rm, at, now);
        let count = if ev.data.len() >= 13 {
            i32::from(ev.data[12])
        } else {
            1
        };
        if count > 1 && rm.sync.shown != shown_before {
            let dt = wire::tdiff(ev.t, prev_t);
            let gap = if prev_t != 0 && dt > 0 { dt as u32 } else { 0 };
            host.burst_start(id, rm, count, gap, at, now);
        }
    } else if id != K_MIRROR_ID && rm.kind == ENTITY_PLAYER {
        host.shot_skipped(id, rm, SKIP_BAD);
    }
    if trace_shot {
        let stage = if ev.data.len() < 12 || !host.shot_sync_on() {
            "unsupported"
        } else if rm.sync.shown != trace_shown_before {
            "submit"
        } else {
            "skip"
        };
        host.synctest_action(stage, id, ev.t);
    }
    if id == K_MIRROR_ID || (host.observe() && rm.kind == ENTITY_PLAYER) {
        flow.shots_in += 1;
    }
    let logged = rm.shots_logged;
    rm.shots_logged = rm.shots_logged.wrapping_add(1);
    if logged < 20 {
        if let Some(at) = shot_at(&ev.data) {
            host.log(format!(
                "player {} ({}) shoots at {:.1} {:.1} {:.1}",
                id, rm.name, at[0], at[1], at[2]
            ));
        }
    }
}

pub fn play_seated_events<H: Host>(
    host: &mut H,
    flow: &mut DriveEventFlow,
    id: u16,
    rm: &mut DriveEventRemote,
    now: u64,
) {
    let rt = host.render_time(now);
    while let Some(front) = rm.events.front() {
        if wire::tdiff(rt, front.t) < 0 {
            break;
        }
        let ev = rm.events.pop_front().unwrap();
        if wire::tdiff(rt, ev.t) > 2000 {
            if ev.kind == wire::EVENT_SHOOT {
                if id != K_MIRROR_ID && rm.kind == ENTITY_PLAYER {
                    host.synctest_action("expire", id, ev.t);
                }
                host.shot_skipped(id, rm, SKIP_LATE);
            }
            rm.net.events_dropped += 1;
            continue;
        }
        rm.events_played += 1;
        if ev.kind == wire::EVENT_SHOOT {
            play_shot(host, flow, id, rm, &ev, now);
        }
        if ev.kind == EVENT_RELOAD {
            host.play_reload(id, rm, &ev.data, wire::tdiff(rt, ev.t));
        }
        if ev.kind == wire::EVENT_ENTER_VEHICLE || ev.kind == wire::EVENT_LEAVE_VEHICLE {
            let motion = if ev.kind == wire::EVENT_ENTER_VEHICLE {
                "gets into"
            } else {
                "gets out of"
            };
            host.log(format!(
                "player {} ({}) {} a vehicle",
                id, rm.name, motion
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        render: u32,
        render_calls: u32,
        shot_sync: bool,
        observe: bool,
        shot_shows: bool,
        calls: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                render: 0,
                render_calls: 0,
                shot_sync: true,
                observe: false,
                shot_shows: true,
                calls: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn render_time(&mut self, _now: u64) -> u32 {
            self.render_calls += 1;
            self.render
        }
        fn shot_sync_on(&mut self) -> bool {
            self.shot_sync
        }
        fn observe(&mut self) -> bool {
            self.observe
        }
        fn shot_play(&mut self, id: u16, rm: &mut DriveEventRemote, at: [f32; 3], now: u64) {
            self.calls.push(format!(
                "shot_play {} {:.1} {:.1} {:.1} {}",
                id, at[0], at[1], at[2], now
            ));
            if self.shot_shows {
                rm.sync.shown = rm.sync.shown.wrapping_add(1);
            }
        }
        fn burst_start(
            &mut self,
            id: u16,
            _rm: &mut DriveEventRemote,
            count: i32,
            gap: u32,
            at: [f32; 3],
            now: u64,
        ) {
            self.calls.push(format!(
                "burst {} {} {} {:.1} {:.1} {:.1} {}",
                id, count, gap, at[0], at[1], at[2], now
            ));
        }
        fn shot_skipped(&mut self, id: u16, _rm: &mut DriveEventRemote, why: usize) {
            self.calls.push(format!("skip {} {}", id, why));
        }
        fn play_reload(&mut self, id: u16, _rm: &mut DriveEventRemote, data: &[u8], late: i32) {
            self.calls
                .push(format!("reload {} {:?} {}", id, data, late));
        }
        fn synctest_action(&mut self, stage: &str, actor: u16, t: u32) {
            self.calls.push(format!("trace {} {} {}", stage, actor, t));
        }
        fn log(&mut self, line: String) {
            self.calls.push(format!("log {}", line));
        }
    }

    fn xyz(at: [f32; 3], extra: Option<u8>) -> Vec<u8> {
        let mut out = Vec::new();
        for v in at {
            out.extend_from_slice(&v.to_le_bytes());
        }
        if let Some(b) = extra {
            out.push(b);
        }
        out
    }

    fn rm(kind: u8, name: &str) -> DriveEventRemote {
        DriveEventRemote {
            kind,
            name: name.to_string(),
            ..DriveEventRemote::default()
        }
    }

    fn ev(t: u32, kind: u8, data: Vec<u8>) -> Event {
        Event { t, kind, data }
    }

    #[test]
    fn play_shot_plays_traces_counts_and_logs_a_valid_shot() {
        let mut h = Mock::new();
        h.observe = true;
        let mut flow = DriveEventFlow::default();
        let mut r = rm(ENTITY_PLAYER, "bob");
        let e = ev(500, wire::EVENT_SHOOT, xyz([1.25, -2.5, 3.0], None));
        play_shot(&mut h, &mut flow, 5, &mut r, &e, 1000);
        assert_eq!(r.last_shot, 1000);
        assert_eq!(r.sync.shot_t, 500);
        assert_eq!(r.sync.shown, 1);
        assert_eq!(r.shots_logged, 1);
        assert_eq!(flow.shots_in, 1);
        assert_eq!(
            h.calls,
            vec![
                "shot_play 5 1.2 -2.5 3.0 1000",
                "trace submit 5 500",
                "log player 5 (bob) shoots at 1.2 -2.5 3.0",
            ]
        );
    }

    #[test]
    fn play_shot_bursts_only_when_shown_changed_with_count_above_one() {
        let mut h = Mock::new();
        let mut flow = DriveEventFlow::default();
        let mut r = rm(ENTITY_PLAYER, "bob");
        r.sync.shot_t = 700;
        let e = ev(1000, wire::EVENT_SHOOT, xyz([1.0, 2.0, 3.0], Some(4)));
        play_shot(&mut h, &mut flow, 5, &mut r, &e, 9000);
        assert_eq!(h.calls[0], "shot_play 5 1.0 2.0 3.0 9000");
        assert_eq!(h.calls[1], "burst 5 4 300 1.0 2.0 3.0 9000");
        assert_eq!(h.calls[2], "trace submit 5 1000");
        assert_eq!(h.calls[3], "log player 5 (bob) shoots at 1.0 2.0 3.0");
        assert_eq!(r.sync.shot_t, 1000);

        let mut h2 = Mock::new();
        h2.shot_shows = false;
        let mut r2 = rm(ENTITY_PLAYER, "bob");
        r2.sync.shot_t = 900;
        let e2 = ev(1000, wire::EVENT_SHOOT, xyz([0.0; 3], Some(3)));
        play_shot(&mut h2, &mut flow, 5, &mut r2, &e2, 9000);
        assert!(!h2.calls.iter().any(|c| c.starts_with("burst")));
        assert_eq!(h2.calls[1], "trace skip 5 1000");

        let mut h3 = Mock::new();
        let mut r3 = rm(ENTITY_PLAYER, "bob");
        r3.sync.shot_t = 1200;
        let e3 = ev(1000, wire::EVENT_SHOOT, xyz([0.0; 3], Some(2)));
        play_shot(&mut h3, &mut flow, 5, &mut r3, &e3, 9000);
        assert_eq!(h3.calls[1], "burst 5 2 0 0.0 0.0 0.0 9000");

        let mut h4 = Mock::new();
        let mut r4 = rm(ENTITY_PLAYER, "bob");
        let e4 = ev(1000, wire::EVENT_SHOOT, xyz([0.0; 3], Some(2)));
        play_shot(&mut h4, &mut flow, 5, &mut r4, &e4, 9000);
        assert_eq!(h4.calls[1], "burst 5 2 0 0.0 0.0 0.0 9000");
    }

    #[test]
    fn play_shot_skips_bad_data_and_picks_trace_stage() {
        let mut h = Mock::new();
        let mut flow = DriveEventFlow::default();
        let mut r = rm(ENTITY_PLAYER, "bob");
        let bad = ev(400, wire::EVENT_SHOOT, vec![1, 2, 3]);
        play_shot(&mut h, &mut flow, 5, &mut r, &bad, 100);
        assert_eq!(
            h.calls,
            vec!["skip 5 4", "trace unsupported 5 400"]
        );
        assert_eq!(r.sync.shot_t, 0);
        assert_eq!(r.shots_logged, 1);

        let mut h2 = Mock::new();
        h2.shot_sync = false;
        let mut r2 = rm(ENTITY_PLAYER, "bob");
        let good = ev(400, wire::EVENT_SHOOT, xyz([0.0; 3], None));
        play_shot(&mut h2, &mut flow, 5, &mut r2, &good, 100);
        assert_eq!(h2.calls[0], "shot_play 5 0.0 0.0 0.0 100");
        assert_eq!(h2.calls[1], "trace unsupported 5 400");
        assert_eq!(h2.calls[2], "log player 5 (bob) shoots at 0.0 0.0 0.0");

        h2.shot_sync = true;
        h2.shot_shows = false;
        let mut r3 = rm(ENTITY_PLAYER, "bob");
        play_shot(&mut h2, &mut flow, 5, &mut r3, &good, 100);
        assert!(h2.calls.contains(&"trace skip 5 400".to_string()));

        let mut h3 = Mock::new();
        let mut r4 = rm(wire::ENTITY_PED, "ped");
        play_shot(&mut h3, &mut flow, 6, &mut r4, &bad, 100);
        assert!(h3.calls.is_empty());
        assert_eq!(r4.shots_logged, 1);
        assert_eq!(r4.sync.shot_t, 0);
    }

    #[test]
    fn play_shot_counts_mirror_and_observed_players_only() {
        let mut h = Mock::new();
        let mut flow = DriveEventFlow::default();
        let good = ev(10, wire::EVENT_SHOOT, xyz([0.0; 3], None));

        let mut m = rm(ENTITY_PLAYER, "mirror");
        play_shot(&mut h, &mut flow, K_MIRROR_ID, &mut m, &good, 1);
        assert_eq!(flow.shots_in, 1);
        assert!(!h.calls.iter().any(|c| c.starts_with("trace")));
        assert!(!h.calls.iter().any(|c| c.starts_with("skip")));

        h.observe = false;
        let mut p = rm(ENTITY_PLAYER, "bob");
        play_shot(&mut h, &mut flow, 5, &mut p, &good, 1);
        assert_eq!(flow.shots_in, 1);

        h.observe = true;
        let mut p2 = rm(ENTITY_PLAYER, "bob");
        play_shot(&mut h, &mut flow, 5, &mut p2, &good, 1);
        assert_eq!(flow.shots_in, 2);

        let mut ped = rm(wire::ENTITY_PED, "ped");
        play_shot(&mut h, &mut flow, 6, &mut ped, &good, 1);
        assert_eq!(flow.shots_in, 2);
        assert!(h.calls.iter().any(|c| c.starts_with("shot_play 6 ")));
    }

    #[test]
    fn play_shot_logs_only_the_first_twenty_shots() {
        let mut h = Mock::new();
        let mut flow = DriveEventFlow::default();
        let mut r = rm(ENTITY_PLAYER, "bob");
        let good = ev(10, wire::EVENT_SHOOT, xyz([0.0; 3], None));
        for _ in 0..21 {
            play_shot(&mut h, &mut flow, K_MIRROR_ID, &mut r, &good, 1);
        }
        assert_eq!(r.shots_logged, 21);
        assert_eq!(
            h.calls.iter().filter(|c| c.starts_with("log ")).count(),
            20
        );
        assert_eq!(flow.shots_in, 21);
    }

    #[test]
    fn play_seated_events_drops_events_more_than_two_seconds_late() {
        let mut h = Mock::new();
        h.render = 10000;
        let mut flow = DriveEventFlow::default();
        let mut r = rm(ENTITY_PLAYER, "bob");
        r.events.push_back(ev(7999, wire::EVENT_SHOOT, xyz([0.0; 3], None)));
        r.events.push_back(ev(8000, wire::EVENT_SHOOT, xyz([1.0, 2.0, 3.0], None)));
        r.events.push_back(ev(10001, wire::EVENT_SHOOT, xyz([4.0, 5.0, 6.0], None)));
        play_seated_events(&mut h, &mut flow, 5, &mut r, 2000);
        assert_eq!(h.render_calls, 1);
        assert_eq!(r.events.len(), 1);
        assert_eq!(r.events.front().unwrap().t, 10001);
        assert_eq!(r.net.events_dropped, 1);
        assert_eq!(r.events_played, 1);
        assert_eq!(h.calls[0], "trace expire 5 7999");
        assert_eq!(h.calls[1], "skip 5 6");
        assert_eq!(h.calls[2], "shot_play 5 1.0 2.0 3.0 2000");
        assert_eq!(h.calls[3], "trace submit 5 8000");
        assert_eq!(h.calls[4], "log player 5 (bob) shoots at 1.0 2.0 3.0");
    }

    #[test]
    fn play_seated_events_plays_shoot_reload_and_vehicle_logs_in_order() {
        let mut h = Mock::new();
        h.render = 6000;
        let mut flow = DriveEventFlow::default();
        let mut r = rm(ENTITY_PLAYER, "bob");
        r.events.push_back(ev(5900, wire::EVENT_SHOOT, xyz([0.5, 1.5, 2.5], None)));
        r.events.push_back(ev(5800, EVENT_RELOAD, vec![7, 8]));
        r.events.push_back(ev(5750, wire::EVENT_ENTER_VEHICLE, vec![1]));
        r.events.push_back(ev(5700, wire::EVENT_LEAVE_VEHICLE, vec![2]));
        r.events.push_back(ev(5600, 99, vec![3]));
        play_seated_events(&mut h, &mut flow, 5, &mut r, 9999);
        assert!(r.events.is_empty());
        assert_eq!(r.events_played, 5);
        assert_eq!(r.net.events_dropped, 0);
        assert_eq!(
            h.calls,
            vec![
                "shot_play 5 0.5 1.5 2.5 9999",
                "trace submit 5 5900",
                "log player 5 (bob) shoots at 0.5 1.5 2.5",
                "reload 5 [7, 8] 200",
                "log player 5 (bob) gets into a vehicle",
                "log player 5 (bob) gets out of a vehicle",
            ]
        );
    }

    #[test]
    fn play_seated_events_late_non_shots_drop_and_mirror_skips_expire() {
        let mut h = Mock::new();
        h.render = 10000;
        let mut flow = DriveEventFlow::default();
        let mut r = rm(ENTITY_PLAYER, "mirror");
        r.events.push_back(ev(100, EVENT_RELOAD, vec![1]));
        r.events.push_back(ev(200, wire::EVENT_SHOOT, vec![1]));
        r.events.push_back(ev(9000, 99, vec![1]));
        play_seated_events(&mut h, &mut flow, K_MIRROR_ID, &mut r, 3000);
        assert_eq!(r.net.events_dropped, 2);
        assert_eq!(r.events_played, 1);
        assert_eq!(h.calls, vec!["skip 65535 6"]);
        assert_eq!(r.shots_logged, 0);
    }
}
