use std::collections::VecDeque;

use crate::animsync::K_MIRROR_ID;
use crate::anim;
use crate::diag_log::NetStats;
use crate::jitter;
use crate::polishsync;
use crate::remote_timing::{self, TimingConfig, TimingRemote};
use crate::wire;

pub const K_SKIP_LATE: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub struct FootEvent {
    pub t: u32,
    pub kind: u8,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EventRemote {
    pub name: String,
    pub kind: u8,
    pub ped: u64,
    pub events: VecDeque<FootEvent>,
    pub events_played: i32,
    pub net: NetStats,
    pub reload_ped: u64,
    pub reload_at: u64,
    pub reload_took: i32,
}

pub trait Host: remote_timing::Host {
    fn synctest_expire(&mut self, id: u16, t: u32);
    fn shot_skipped(&mut self, id: u16, skip: usize);
    fn melee_event(&mut self, id: u16, data: &[u8], now: u64);
    fn play_shot(&mut self, id: u16, event: &FootEvent, now: u64);
    fn play_reload(&mut self, id: u16, data: &[u8], late: i32) -> bool;
    fn log(&mut self, line: String);
}

pub fn drain_foot_events<H: Host>(
    host: &mut H,
    cfg: &TimingConfig,
    params: &jitter::Params,
    id: u16,
    rm: &mut EventRemote,
    timing: &TimingRemote,
    now: u64,
) -> bool {
    let rt = remote_timing::render_time(host, cfg, params, timing, now);
    let mut jump_now = false;
    while let Some(front) = rm.events.front() {
        if wire::tdiff(rt, front.t) < 0 {
            break;
        }
        let ev = rm.events.pop_front().unwrap();
        if wire::tdiff(rt, ev.t) > 2000 {
            if ev.kind == wire::EVENT_SHOOT {
                if id != K_MIRROR_ID && rm.kind == wire::ENTITY_PLAYER {
                    host.synctest_expire(id, ev.t);
                }
                host.shot_skipped(id, K_SKIP_LATE);
            }
            rm.net.events_dropped += 1;
            continue;
        }
        rm.events_played += 1;
        if ev.kind == wire::EVENT_JUMP {
            jump_now = true;
        }
        if ev.kind == anim::EVENT_MELEE {
            host.melee_event(id, &ev.data, now);
        }
        if ev.kind == wire::EVENT_SHOOT {
            host.play_shot(id, &ev, now);
        }
        if ev.kind == polishsync::EVENT_RELOAD
            && host.play_reload(id, &ev.data, wire::tdiff(rt, ev.t))
        {
            rm.reload_ped = rm.ped;
            rm.reload_at = now;
            rm.reload_took = -1;
        }
        if ev.kind == wire::EVENT_ENTER_VEHICLE || ev.kind == wire::EVENT_LEAVE_VEHICLE {
            host.log(format!(
                "player {} ({}) {} a vehicle",
                id,
                rm.name,
                if ev.kind == wire::EVENT_ENTER_VEHICLE {
                    "gets into"
                } else {
                    "gets out of"
                }
            ));
        }
    }
    jump_now
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        shared: u32,
        reload_ok: bool,
    }

    impl remote_timing::Host for Mock {
        fn shared_now(&mut self, _now: u64) -> u32 {
            self.shared
        }
        fn entity_speed(&mut self, _net: u16) -> f32 {
            0.0
        }
    }

    impl Host for Mock {
        fn synctest_expire(&mut self, id: u16, t: u32) {
            self.calls.push(format!("expire {} {}", id, t));
        }
        fn shot_skipped(&mut self, id: u16, skip: usize) {
            self.calls.push(format!("shot_skipped {} {}", id, skip));
        }
        fn melee_event(&mut self, id: u16, data: &[u8], now: u64) {
            self.calls
                .push(format!("melee {} {:?} {}", id, data, now));
        }
        fn play_shot(&mut self, id: u16, event: &FootEvent, now: u64) {
            self.calls
                .push(format!("shot {} {} {} {}", id, event.t, event.data.len(), now));
        }
        fn play_reload(&mut self, id: u16, data: &[u8], late: i32) -> bool {
            self.calls
                .push(format!("reload {} {:?} {}", id, data, late));
            self.reload_ok
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".into());
            self.logs.push(line);
        }
    }

    fn quiet_tcfg() -> TimingConfig {
        TimingConfig {
            adaptive_delay: false,
            delay_ms: 0,
            ..Default::default()
        }
    }

    fn event(t: u32, kind: u8) -> FootEvent {
        FootEvent {
            t,
            kind,
            data: Vec::new(),
        }
    }

    #[test]
    fn future_events_stop_the_drain_and_render_time_is_shared_now() {
        let mut h = Mock {
            shared: 1000,
            ..Default::default()
        };
        let mut rm = EventRemote {
            name: "ann".into(),
            kind: wire::ENTITY_PLAYER,
            ..Default::default()
        };
        rm.events.push_back(event(1001, wire::EVENT_JUMP));
        rm.events.push_back(event(900, wire::EVENT_JUMP));
        let timing = TimingRemote::default();
        let tcfg = quiet_tcfg();
        let params = jitter::Params::default();
        assert!(!drain_foot_events(&mut h, &tcfg, &params, 9, &mut rm, &timing, 50));
        assert_eq!(rm.events.len(), 2);
        assert_eq!(rm.events_played, 0);

        let mut h = Mock {
            shared: 1000,
            ..Default::default()
        };
        let mut rm = EventRemote {
            name: "ann".into(),
            kind: wire::ENTITY_PLAYER,
            ..Default::default()
        };
        rm.events.push_back(event(1000, wire::EVENT_JUMP));
        rm.events.push_back(event(1001, wire::EVENT_JUMP));
        assert!(drain_foot_events(&mut h, &tcfg, &params, 9, &mut rm, &timing, 50));
        assert_eq!(rm.events.len(), 1);
        assert_eq!(rm.events_played, 1);
        assert_eq!(rm.events.front().unwrap().t, 1001);
    }

    #[test]
    fn late_events_are_dropped_and_shoot_expiry_only_reports_for_players() {
        let mut h = Mock {
            shared: 5000,
            ..Default::default()
        };
        let mut rm = EventRemote {
            name: "ann".into(),
            kind: wire::ENTITY_PLAYER,
            ..Default::default()
        };
        rm.events.push_back(event(2999, wire::EVENT_SHOOT));
        rm.events.push_back(event(3000, wire::EVENT_SHOOT));
        rm.events.push_back(event(2000, wire::EVENT_JUMP));
        let timing = TimingRemote::default();
        let tcfg = quiet_tcfg();
        let params = jitter::Params::default();
        assert!(!drain_foot_events(&mut h, &tcfg, &params, 9, &mut rm, &timing, 50));
        assert_eq!(rm.events.len(), 0);
        assert_eq!(rm.net.events_dropped, 2);
        assert_eq!(rm.events_played, 1);
        assert_eq!(
            h.calls,
            vec!["expire 9 2999", "shot_skipped 9 6", "shot 9 3000 0 50"]
        );

        let mut h = Mock {
            shared: 5000,
            ..Default::default()
        };
        let mut rm = EventRemote {
            name: "car".into(),
            kind: wire::ENTITY_VEHICLE,
            ..Default::default()
        };
        rm.events.push_back(event(2999, wire::EVENT_SHOOT));
        drain_foot_events(&mut h, &tcfg, &params, 9, &mut rm, &timing, 50);
        assert_eq!(h.calls, vec!["shot_skipped 9 6"]);

        let mut h = Mock {
            shared: 5000,
            ..Default::default()
        };
        let mut rm = EventRemote {
            name: "mirror".into(),
            kind: wire::ENTITY_PLAYER,
            ..Default::default()
        };
        rm.events.push_back(event(2999, wire::EVENT_SHOOT));
        drain_foot_events(&mut h, &tcfg, &params, K_MIRROR_ID, &mut rm, &timing, 50);
        assert_eq!(h.calls, vec!["shot_skipped 65535 6"]);

        let mut h = Mock {
            shared: 5000,
            ..Default::default()
        };
        let mut rm = EventRemote {
            name: "ann".into(),
            kind: wire::ENTITY_PLAYER,
            ..Default::default()
        };
        rm.events.push_back(event(2998, wire::EVENT_JUMP));
        drain_foot_events(&mut h, &tcfg, &params, 9, &mut rm, &timing, 50);
        assert!(h.calls.is_empty());
        assert_eq!(rm.net.events_dropped, 1);
    }

    #[test]
    fn jump_melee_shoot_reload_and_vehicle_events_fire_in_order() {
        let mut h = Mock {
            shared: 1000,
            reload_ok: true,
            ..Default::default()
        };
        let mut rm = EventRemote {
            name: "ann".into(),
            kind: wire::ENTITY_PLAYER,
            ped: 77,
            reload_took: 5,
            ..Default::default()
        };
        rm.events.push_back(FootEvent {
            t: 1000,
            kind: wire::EVENT_JUMP,
            data: vec![],
        });
        rm.events.push_back(FootEvent {
            t: 1000,
            kind: anim::EVENT_MELEE,
            data: vec![1, 2],
        });
        rm.events.push_back(FootEvent {
            t: 1000,
            kind: wire::EVENT_SHOOT,
            data: vec![3, 4, 5],
        });
        rm.events.push_back(FootEvent {
            t: 990,
            kind: polishsync::EVENT_RELOAD,
            data: vec![6],
        });
        rm.events.push_back(event(1000, wire::EVENT_ENTER_VEHICLE));
        rm.events.push_back(event(1000, wire::EVENT_LEAVE_VEHICLE));
        let timing = TimingRemote::default();
        let tcfg = quiet_tcfg();
        let params = jitter::Params::default();
        assert!(drain_foot_events(&mut h, &tcfg, &params, 9, &mut rm, &timing, 42));
        assert_eq!(
            h.calls,
            vec![
                "melee 9 [1, 2] 42",
                "shot 9 1000 3 42",
                "reload 9 [6] 10",
                "log",
                "log",
            ]
        );
        assert_eq!(
            h.logs,
            vec![
                "player 9 (ann) gets into a vehicle",
                "player 9 (ann) gets out of a vehicle"
            ]
        );
        assert_eq!(rm.events_played, 6);
        assert_eq!(rm.reload_ped, 77);
        assert_eq!(rm.reload_at, 42);
        assert_eq!(rm.reload_took, -1);

        let mut h = Mock {
            shared: 1000,
            reload_ok: false,
            ..Default::default()
        };
        let mut rm = EventRemote {
            name: "ann".into(),
            kind: wire::ENTITY_PLAYER,
            ped: 77,
            reload_took: 9,
            ..Default::default()
        };
        rm.events.push_back(event(1000, polishsync::EVENT_RELOAD));
        drain_foot_events(&mut h, &tcfg, &params, 9, &mut rm, &timing, 42);
        assert_eq!(rm.reload_ped, 0);
        assert_eq!(rm.reload_at, 0);
        assert_eq!(rm.reload_took, 9);
    }
}
