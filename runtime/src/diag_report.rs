use std::collections::BTreeMap;

use crate::wire;

pub const K_DIAG_EVERY_MS: u64 = 5000;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DiagRemote {
    pub name: String,
    pub kind: u8,
    pub spawned: bool,
    pub ped: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DiagState {
    pub last_diag: u64,
}

pub trait Host {
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn final_rendered_cam_coord(&mut self) -> [f32; 3];
    fn is_entity_visible(&mut self, entity: u64) -> bool;
    fn is_entity_on_screen(&mut self, entity: u64) -> bool;
    fn entity_alpha(&mut self, entity: u64) -> i32;
    fn does_entity_exist(&mut self, entity: u64) -> bool;
    fn is_entity_dead(&mut self, entity: u64) -> bool;
    fn world_to_screen(&mut self, pos: [f32; 3]) -> Option<(f32, f32)>;
    fn tag_height(&mut self) -> f32;
    fn log(&mut self, line: String);
}

pub fn diag_report<H: Host>(
    host: &mut H,
    st: &mut DiagState,
    me: Option<u64>,
    remotes: &BTreeMap<u16, DiagRemote>,
    now: u64,
) {
    let Some(me) = me else {
        return;
    };
    if now.wrapping_sub(st.last_diag) < K_DIAG_EVERY_MS {
        return;
    }
    st.last_diag = now;
    let mp = host.entity_coords(me);
    let cam = host.final_rendered_cam_coord();
    let visible = host.is_entity_visible(me) as i32;
    let onscreen = host.is_entity_on_screen(me) as i32;
    let alpha = host.entity_alpha(me);
    host.log(format!(
        "diag: me {:.1} {:.1} {:.1} visible {} onscreen {} alpha {} | cam {:.1} {:.1} {:.1}",
        mp[0], mp[1], mp[2], visible, onscreen, alpha, cam[0], cam[1], cam[2]
    ));
    let tag_height = host.tag_height();
    for (&id, rm) in remotes.iter() {
        if !rm.spawned || rm.kind == wire::ENTITY_PED {
            continue;
        }
        let pp = host.entity_coords(rm.ped);
        let dx = pp[0] - mp[0];
        let dy = pp[1] - mp[1];
        let dz = pp[2] - mp[2];
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        let mut head = pp;
        head[2] += tag_height;
        let (tag, sx, sy) = match host.world_to_screen(head) {
            Some((sx, sy)) => (true, sx, sy),
            None => (false, -1.0, -1.0),
        };
        let exists = host.does_entity_exist(rm.ped) as i32;
        let vis = host.is_entity_visible(rm.ped) as i32;
        let on = host.is_entity_on_screen(rm.ped) as i32;
        let ra = host.entity_alpha(rm.ped);
        let dead = host.is_entity_dead(rm.ped) as i32;
        host.log(format!(
            "diag: player {} ({}) ped {:.1} {:.1} {:.1}, {:.1} m from me, exists {} visible {} onscreen {} alpha {} dead {}, tag {} at {:.2} {:.2}",
            id, rm.name, pp[0], pp[1], pp[2], dist, exists, vis, on, ra, dead, tag as i32, sx, sy
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        coords: BTreeMap<u64, [f32; 3]>,
        cam: [f32; 3],
        visible: BTreeMap<u64, bool>,
        onscreen: BTreeMap<u64, bool>,
        alpha: BTreeMap<u64, i32>,
        exists: BTreeMap<u64, bool>,
        dead: BTreeMap<u64, bool>,
        screen: BTreeMap<u64, Option<(f32, f32)>>,
        tag_height: f32,
    }

    impl Host for Mock {
        fn entity_coords(&mut self, entity: u64) -> [f32; 3] {
            self.calls.push(format!("coords {}", entity));
            *self.coords.get(&entity).unwrap_or(&[0.0; 3])
        }
        fn final_rendered_cam_coord(&mut self) -> [f32; 3] {
            self.calls.push("cam".into());
            self.cam
        }
        fn is_entity_visible(&mut self, entity: u64) -> bool {
            self.calls.push(format!("visible {}", entity));
            *self.visible.get(&entity).unwrap_or(&false)
        }
        fn is_entity_on_screen(&mut self, entity: u64) -> bool {
            self.calls.push(format!("onscreen {}", entity));
            *self.onscreen.get(&entity).unwrap_or(&false)
        }
        fn entity_alpha(&mut self, entity: u64) -> i32 {
            self.calls.push(format!("alpha {}", entity));
            *self.alpha.get(&entity).unwrap_or(&255)
        }
        fn does_entity_exist(&mut self, entity: u64) -> bool {
            self.calls.push(format!("exists {}", entity));
            *self.exists.get(&entity).unwrap_or(&true)
        }
        fn is_entity_dead(&mut self, entity: u64) -> bool {
            self.calls.push(format!("dead {}", entity));
            *self.dead.get(&entity).unwrap_or(&false)
        }
        fn world_to_screen(&mut self, pos: [f32; 3]) -> Option<(f32, f32)> {
            self.calls.push(format!("w2s {:.1} {:.1} {:.1}", pos[0], pos[1], pos[2]));
            self.screen
                .get(&((pos[2] * 10.0) as u64))
                .copied()
                .flatten()
        }
        fn tag_height(&mut self) -> f32 {
            self.calls.push("tag_height".into());
            self.tag_height
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".into());
            self.logs.push(line);
        }
    }

    fn remote(name: &str, kind: u8, spawned: bool, ped: u64) -> DiagRemote {
        DiagRemote {
            name: name.into(),
            kind,
            spawned,
            ped,
        }
    }

    #[test]
    fn cadence_waits_for_local_player_and_strict_five_seconds() {
        let mut h = Mock::default();
        let mut st = DiagState::default();
        let remotes = BTreeMap::new();
        diag_report(&mut h, &mut st, None, &remotes, 5000);
        assert!(h.calls.is_empty());
        assert_eq!(st.last_diag, 0);

        diag_report(&mut h, &mut st, Some(9), &remotes, 4999);
        assert!(h.calls.is_empty());
        assert_eq!(st.last_diag, 0);

        diag_report(&mut h, &mut st, Some(9), &remotes, 5000);
        assert_eq!(st.last_diag, 5000);
        assert_eq!(h.logs.len(), 1);

        h.calls.clear();
        diag_report(&mut h, &mut st, Some(9), &remotes, 9999);
        assert!(h.calls.is_empty());
        assert_eq!(st.last_diag, 5000);

        diag_report(&mut h, &mut st, Some(9), &remotes, 10000);
        assert_eq!(st.last_diag, 10000);
        assert_eq!(h.logs.len(), 2);
    }

    #[test]
    fn local_player_line_matches_legacy_format_and_call_order() {
        let mut h = Mock {
            cam: [-10.25, 20.5, 30.75],
            ..Default::default()
        };
        h.coords.insert(9, [1.24, 2.25, 3.86]);
        h.visible.insert(9, true);
        h.onscreen.insert(9, false);
        h.alpha.insert(9, 200);
        let mut st = DiagState::default();
        let remotes = BTreeMap::new();
        diag_report(&mut h, &mut st, Some(9), &remotes, 5000);
        assert_eq!(
            h.logs,
            vec!["diag: me 1.2 2.2 3.9 visible 1 onscreen 0 alpha 200 | cam -10.2 20.5 30.8"]
        );
        assert_eq!(
            h.calls,
            vec![
                "coords 9",
                "cam",
                "visible 9",
                "onscreen 9",
                "alpha 9",
                "log",
                "tag_height"
            ]
        );
    }

    #[test]
    fn unspawned_and_npc_remotes_are_skipped_others_reported_in_id_order() {
        let mut h = Mock {
            tag_height: 2.0,
            ..Default::default()
        };
        h.coords.insert(1, [0.0, 0.0, 0.0]);
        h.coords.insert(13, [3.0, 4.0, 0.0]);
        h.coords.insert(14, [0.0, 0.0, 0.0]);
        h.calls.clear();
        let mut remotes = BTreeMap::new();
        remotes.insert(2, remote("ped", wire::ENTITY_PED, true, 11));
        remotes.insert(5, remote("unspawned", wire::ENTITY_PLAYER, false, 12));
        remotes.insert(10, remote("veh", wire::ENTITY_VEHICLE, true, 13));
        remotes.insert(20, remote("pl", wire::ENTITY_PLAYER, true, 14));
        let mut st = DiagState::default();
        diag_report(&mut h, &mut st, Some(1), &remotes, 5000);
        let diag_lines: Vec<&String> = h.logs.iter().skip(1).collect();
        assert_eq!(diag_lines.len(), 2);
        assert!(diag_lines[0].starts_with("diag: player 10 (veh) ped 3.0 4.0 0.0, 5.0 m from me,"));
        assert!(diag_lines[1].starts_with("diag: player 20 (pl) ped 0.0 0.0 0.0, 0.0 m from me,"));
        assert!(!h.calls.iter().any(|c| c == "coords 11"));
        assert!(!h.calls.iter().any(|c| c == "coords 12"));
        assert!(h.calls.contains(&"w2s 3.0 4.0 2.0".to_string()));
        assert_eq!(
            h.calls.iter().filter(|c| c.starts_with("w2s")).count(),
            2
        );
    }

    #[test]
    fn player_line_carries_entity_state_and_screen_coordinates() {
        let mut h = Mock {
            tag_height: 1.5,
            ..Default::default()
        };
        h.coords.insert(1, [100.0, 0.0, 0.0]);
        h.coords.insert(30, [103.0, 4.0, 0.0]);
        h.visible.insert(30, true);
        h.onscreen.insert(30, true);
        h.alpha.insert(30, 128);
        h.exists.insert(30, true);
        h.dead.insert(30, false);
        h.screen.insert(15, Some((0.5, 0.25)));
        let mut remotes = BTreeMap::new();
        remotes.insert(7, remote("ann", wire::ENTITY_PLAYER, true, 30));
        let mut st = DiagState::default();
        diag_report(&mut h, &mut st, Some(1), &remotes, 5000);
        let line = &h.logs[1];
        assert_eq!(
            line,
            "diag: player 7 (ann) ped 103.0 4.0 0.0, 5.0 m from me, exists 1 visible 1 onscreen 1 alpha 128 dead 0, tag 1 at 0.50 0.25"
        );
        let detail: Vec<&str> = h
            .calls
            .iter()
            .map(String::as_str)
            .filter(|c| {
                *c == "w2s 103.0 4.0 1.5"
                    || *c == "exists 30"
                    || *c == "visible 30"
                    || *c == "onscreen 30"
                    || *c == "alpha 30"
                    || *c == "dead 30"
            })
            .collect();
        assert_eq!(
            detail,
            vec![
                "w2s 103.0 4.0 1.5",
                "exists 30",
                "visible 30",
                "onscreen 30",
                "alpha 30",
                "dead 30"
            ]
        );
    }

    #[test]
    fn failed_projection_reports_tag_zero_at_minus_one() {
        let mut h = Mock {
            tag_height: 1.0,
            ..Default::default()
        };
        h.coords.insert(1, [0.0; 3]);
        h.coords.insert(40, [10.0, 0.0, 0.0]);
        h.exists.insert(40, false);
        h.dead.insert(40, true);
        let mut remotes = BTreeMap::new();
        remotes.insert(8, remote("bob", wire::ENTITY_VEHICLE, true, 40));
        let mut st = DiagState::default();
        diag_report(&mut h, &mut st, Some(1), &remotes, 5000);
        let line = &h.logs[1];
        assert!(line.ends_with("exists 0 visible 0 onscreen 0 alpha 255 dead 1, tag 0 at -1.00 -1.00"));
    }
}
