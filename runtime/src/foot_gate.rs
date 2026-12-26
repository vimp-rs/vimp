use crate::animsync::K_MIRROR_ID;
use crate::taskgate;
use crate::wire::Pose;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FootGateCfg {
    pub teleport_m: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GateRemote {
    pub name: String,
    pub ped: u64,
    pub stance: i32,
    pub up_at: u64,
    pub follow_last_issued: u64,
    pub follow_last_task: u64,
    pub follow_standing: bool,
    pub ps_at: u64,
    pub ps_stopping: bool,
    pub stand_pending: bool,
    pub last_jump: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GateState {
    pub gated: u32,
}

pub trait Host {
    fn task_gate_ask(&mut self, c: taskgate::Cond) -> i32;
    fn stance_remote(&mut self, id: u16, pose: &Pose, now: u64) -> bool;
    fn is_entity_dead(&mut self, ped: u64) -> bool;
    fn is_ped_in_any_vehicle(&mut self, ped: u64) -> bool;
    fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3]);
    fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3]);
    fn log(&mut self, line: String);
}

pub fn foot_task_gate<H: Host>(
    host: &mut H,
    st: &mut GateState,
    id: u16,
    rm: &mut GateRemote,
    p: &Pose,
    cur: [f32; 3],
    now: u64,
    cfg: &FootGateCfg,
) -> bool {
    if id == K_MIRROR_ID {
        return false;
    }
    let fall_ok = now.wrapping_sub(rm.last_jump) < 1500;
    let why = taskgate::block(|c| host.task_gate_ask(c), fall_ok);
    if let Some(why) = why {
        if (rm.stance == 1 || rm.up_at != 0)
            && !host.is_entity_dead(rm.ped)
            && host.stance_remote(id, p, now)
        {
            return true;
        }
        st.gated = st.gated.wrapping_add(1);
        if st.gated <= 8 || (st.gated & (st.gated - 1)) == 0 {
            host.log(format!(
                "task gate: player {} ({}) is {}: no order for it ({} so far)",
                id, rm.name, why, st.gated
            ));
        }
        rm.follow_last_issued = 0;
        rm.follow_last_task = 0;
        rm.follow_standing = false;
        rm.ps_at = 0;
        rm.ps_stopping = false;
        rm.stand_pending = false;
        let dx = p.pos[0] - cur[0];
        let dy = p.pos[1] - cur[1];
        if dx.hypot(dy) > cfg.teleport_m && !host.is_ped_in_any_vehicle(rm.ped) {
            host.blackbox(id, "gate-place", p.pos);
            host.set_entity_coords_no_offset(rm.ped, p.pos);
        }
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        answers: std::collections::BTreeMap<&'static str, i32>,
        stance_ok: bool,
        dead: bool,
        in_vehicle: bool,
        asked: Vec<String>,
    }

    impl Default for Mock {
        fn default() -> Self {
            let mut answers = std::collections::BTreeMap::new();
            for c in taskgate::Cond::ALL {
                let key = match c {
                    taskgate::Cond::Dead => "dead",
                    taskgate::Cond::Ragdoll => "ragdoll",
                    taskgate::Cond::Falling => "falling",
                    taskgate::Cond::GettingUp => "getting_up",
                };
                answers.insert(key, taskgate::NO);
            }
            Mock {
                calls: Vec::new(),
                logs: Vec::new(),
                answers,
                stance_ok: true,
                dead: false,
                in_vehicle: false,
                asked: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn task_gate_ask(&mut self, c: taskgate::Cond) -> i32 {
            let key = match c {
                taskgate::Cond::Dead => "dead",
                taskgate::Cond::Ragdoll => "ragdoll",
                taskgate::Cond::Falling => "falling",
                taskgate::Cond::GettingUp => "getting_up",
            };
            self.calls.push(format!("ask {}", key));
            self.asked.push(key.into());
            *self.answers.get(key).unwrap()
        }
        fn stance_remote(&mut self, id: u16, _pose: &Pose, now: u64) -> bool {
            self.calls.push(format!("stance {} {}", id, now));
            self.stance_ok
        }
        fn is_entity_dead(&mut self, ped: u64) -> bool {
            self.calls.push(format!("dead {}", ped));
            self.dead
        }
        fn is_ped_in_any_vehicle(&mut self, ped: u64) -> bool {
            self.calls.push(format!("in_vehicle {}", ped));
            self.in_vehicle
        }
        fn blackbox(&mut self, id: u16, tag: &str, pos: [f32; 3]) {
            self.calls
                .push(format!("bb {} {} {:.1},{:.1},{:.1}", id, tag, pos[0], pos[1], pos[2]));
        }
        fn set_entity_coords_no_offset(&mut self, ped: u64, pos: [f32; 3]) {
            self.calls
                .push(format!("set_coords {} {:.1},{:.1},{:.1}", ped, pos[0], pos[1], pos[2]));
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".into());
            self.logs.push(line);
        }
    }

    fn remote() -> GateRemote {
        GateRemote {
            name: "ann".into(),
            ped: 77,
            ps_at: 500,
            ps_stopping: true,
            stand_pending: true,
            follow_last_issued: 100,
            follow_last_task: 200,
            follow_standing: true,
            last_jump: 100,
            ..Default::default()
        }
    }

    fn pose_at(x: f32, y: f32) -> Pose {
        Pose {
            pos: [x, y, 0.0],
            ..Default::default()
        }
    }

    #[test]
    fn mirror_and_unblocked_remotes_pass_through_without_changes() {
        let mut h = Mock::default();
        let mut st = GateState::default();
        let mut rm = remote();
        let p = pose_at(50.0, 0.0);
        let cfg = FootGateCfg { teleport_m: 8.0 };
        assert!(!foot_task_gate(
            &mut h,
            &mut st,
            K_MIRROR_ID,
            &mut rm,
            &p,
            [0.0; 3],
            5000,
            &cfg
        ));
        assert!(h.asked.is_empty());

        assert!(!foot_task_gate(&mut h, &mut st, 9, &mut rm, &p, [0.0; 3], 5000, &cfg));
        assert_eq!(h.asked, vec!["dead", "ragdoll", "falling", "getting_up"]);
        assert_eq!(rm.ps_at, 500);
        assert!(rm.ps_stopping);
        assert!(rm.stand_pending);
        assert_eq!(h.logs.len(), 0);
        assert_eq!(st.gated, 0);
    }

    #[test]
    fn recent_jump_skips_falling_check() {
        let mut h = Mock::default();
        let mut st = GateState::default();
        let mut rm = remote();
        rm.last_jump = 4000;
        let p = pose_at(0.0, 0.0);
        let cfg = FootGateCfg { teleport_m: 8.0 };
        assert!(!foot_task_gate(&mut h, &mut st, 9, &mut rm, &p, [0.0; 3], 5499, &cfg));
        assert_eq!(h.asked, vec!["dead", "ragdoll", "getting_up"]);

        h.asked.clear();
        assert!(!foot_task_gate(&mut h, &mut st, 9, &mut rm, &p, [0.0; 3], 5500, &cfg));
        assert_eq!(h.asked, vec!["dead", "ragdoll", "falling", "getting_up"]);
    }

    #[test]
    fn blocked_remote_logs_capped_resets_orders_and_places_when_far() {
        let mut h = Mock::default();
        h.answers.insert("ragdoll", taskgate::YES);
        let mut st = GateState::default();
        let mut rm = remote();
        let p = pose_at(20.0, 0.0);
        let cfg = FootGateCfg { teleport_m: 8.0 };
        let cur = [10.0, 0.0, 0.0];
        assert!(foot_task_gate(&mut h, &mut st, 9, &mut rm, &p, cur, 5000, &cfg));
        assert_eq!(st.gated, 1);
        assert_eq!(
            h.logs,
            vec!["task gate: player 9 (ann) is ragdoll: no order for it (1 so far)"]
        );
        assert_eq!(rm.follow_last_issued, 0);
        assert_eq!(rm.follow_last_task, 0);
        assert!(!rm.follow_standing);
        assert_eq!(rm.ps_at, 0);
        assert!(!rm.ps_stopping);
        assert!(!rm.stand_pending);
        assert!(h.calls.contains(&"bb 9 gate-place 20.0,0.0,0.0".to_string()));
        assert!(h
            .calls
            .contains(&"set_coords 77 20.0,0.0,0.0".to_string()));

        for _ in 0..1 {
            foot_task_gate(&mut h, &mut st, 9, &mut rm, &p, cur, 5000, &cfg);
        }
        assert_eq!(h.logs.len(), 2);
        for i in 3..=15 {
            foot_task_gate(&mut h, &mut st, 9, &mut rm, &p, cur, 5000, &cfg);
            assert_eq!(st.gated, i);
        }
        assert_eq!(h.logs.len(), 8);
        foot_task_gate(&mut h, &mut st, 9, &mut rm, &p, cur, 5000, &cfg);
        assert_eq!(st.gated, 16);
        assert_eq!(h.logs.len(), 9);
        assert_eq!(
            h.logs[8],
            "task gate: player 9 (ann) is ragdoll: no order for it (16 so far)"
        );
        for _ in 0..15 {
            foot_task_gate(&mut h, &mut st, 9, &mut rm, &p, cur, 5000, &cfg);
        }
        assert_eq!(st.gated, 31);
        assert_eq!(h.logs.len(), 9);
        foot_task_gate(&mut h, &mut st, 9, &mut rm, &p, cur, 5000, &cfg);
        assert_eq!(st.gated, 32);
        assert_eq!(h.logs.len(), 10);
        assert_eq!(
            h.logs[9],
            "task gate: player 9 (ann) is ragdoll: no order for it (32 so far)"
        );
    }

    #[test]
    fn blocked_remote_within_teleport_or_in_vehicle_is_not_placed() {
        let mut h = Mock::default();
        h.answers.insert("dead", taskgate::UNREADABLE);
        let mut st = GateState::default();
        let mut rm = remote();
        let p = pose_at(8.0, 0.0);
        let cfg = FootGateCfg { teleport_m: 8.0 };
        assert!(foot_task_gate(&mut h, &mut st, 9, &mut rm, &p, [0.0; 3], 5000, &cfg));
        assert_eq!(
            h.logs,
            vec!["task gate: player 9 (ann) is unreadable: no order for it (1 so far)"]
        );
        assert!(!h.calls.iter().any(|c| c.starts_with("bb")));
        assert!(!h.calls.iter().any(|c| c.starts_with("set_coords")));

        h.calls.clear();
        h.in_vehicle = true;
        let p2 = pose_at(100.0, 0.0);
        assert!(foot_task_gate(&mut h, &mut st, 9, &mut rm, &p2, [0.0; 3], 5000, &cfg));
        assert!(!h.calls.iter().any(|c| c.starts_with("bb")));
        assert!(h.calls.contains(&"in_vehicle 77".to_string()));
        assert_eq!(h.asked, vec!["dead", "dead"]);
    }

    #[test]
    fn downed_stance_tries_stance_order_before_gating() {
        let mut h = Mock::default();
        h.answers.insert("ragdoll", taskgate::YES);
        let mut st = GateState::default();
        let mut rm = remote();
        rm.stance = 1;
        let p = pose_at(1.0, 0.0);
        let cfg = FootGateCfg { teleport_m: 8.0 };
        assert!(foot_task_gate(&mut h, &mut st, 9, &mut rm, &p, [0.0; 3], 7000, &cfg));
        assert!(h.calls.contains(&"stance 9 7000".to_string()));
        assert_eq!(st.gated, 0);
        assert_eq!(h.logs.len(), 0);
        assert_eq!(rm.ps_at, 500);
        assert!(rm.ps_stopping);
        assert!(rm.stand_pending);

        rm.stance = 0;
        rm.up_at = 50;
        h.stance_ok = false;
        assert!(foot_task_gate(&mut h, &mut st, 9, &mut rm, &p, [0.0; 3], 7000, &cfg));
        assert_eq!(st.gated, 1);
        assert_eq!(h.logs.len(), 1);

        rm.stance = 1;
        rm.up_at = 0;
        h.dead = true;
        assert!(foot_task_gate(&mut h, &mut st, 9, &mut rm, &p, [0.0; 3], 7000, &cfg));
        assert_eq!(st.gated, 2);
        assert_eq!(h.calls.iter().filter(|c| c.starts_with("stance")).count(), 2);
    }
}
