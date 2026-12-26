use crate::diag_log::MoveDiag;
use crate::follow;
use crate::gait;
use crate::turns;

pub const K_BLEND_MAX: f32 = 3.0;
pub const K_BACK_DOT: f32 = -0.17;
pub const K_SLOW_SPEED_MPS: f32 = 0.5;
pub const K_SLOW_ERR_MAX: f32 = 4.0;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BlendRemote {
    pub ped: u64,
    pub ps_at: u64,
    pub ps_stopping: bool,
    pub diag_move: MoveDiag,
}

pub trait Host {
    fn set_ped_max_move_blend_ratio(&mut self, ped: u64, ratio: f32);
    fn set_ped_desired_move_blend_ratio(&mut self, ped: u64, ratio: f32);
    fn set_ped_move_rate_override(&mut self, ped: u64, rate: f32);
    fn set_entity_velocity(&mut self, ped: u64, vel: [f32; 3]);
}

pub fn foot_blend<H: Host>(
    host: &mut H,
    rm: &mut BlendRemote,
    o: &follow::Step,
    straight_mbr: f32,
    aim_holds: bool,
    brakes: bool,
    sp_now: f32,
    newest_sp: f32,
    lead_sp: f32,
    lead_off: [f32; 2],
    lead_vel: [f32; 2],
    own_vel_read: bool,
    own_vel: [f32; 3],
    last_vel: [f32; 2],
) {
    if !brakes
        && rm.ps_at != 0
        && sp_now > K_SLOW_SPEED_MPS
        && !aim_holds
        && !rm.ps_stopping
    {
        host.set_ped_max_move_blend_ratio(rm.ped, K_BLEND_MAX);
        host.set_ped_desired_move_blend_ratio(rm.ped, straight_mbr);
        rm.diag_move.blend_n += 1;
        rm.diag_move.blend_sum += straight_mbr as f64;
    }
    if o.move_blend > 0.0 && !aim_holds && rm.ps_at == 0 {
        host.set_ped_max_move_blend_ratio(rm.ped, K_BLEND_MAX);
        host.set_ped_desired_move_blend_ratio(rm.ped, o.move_blend);
        rm.diag_move.blend_n += 1;
        rm.diag_move.blend_sum += o.move_blend as f64;
    }
    if o.move_rate > 0.0 && !aim_holds {
        rm.diag_move.rate_n += 1;
        rm.diag_move.rate_sum += o.move_rate as f64;
        host.set_ped_move_rate_override(rm.ped, o.move_rate);
    }
    if own_vel_read
        && sp_now > K_SLOW_SPEED_MPS
        && newest_sp < gait::K_RUN_MPS
        && lead_sp > K_SLOW_SPEED_MPS
        && o.err < K_SLOW_ERR_MAX
    {
        let own = own_vel[0].hypot(own_vel[1]);
        let back = own_vel[0] * last_vel[0] + own_vel[1] * last_vel[1]
            < K_BACK_DOT * own * newest_sp;
        let behind = (lead_off[0] * lead_vel[0] + lead_off[1] * lead_vel[1]) / lead_sp;
        let k = turns::slow_to(own, turns::walk_limit(lead_sp, behind), back);
        if k < 1.0 {
            host.set_entity_velocity(
                rm.ped,
                [own_vel[0] * k, own_vel[1] * k, own_vel[2]],
            );
        }
    }
    if o.set_vel {
        host.set_entity_velocity(rm.ped, o.vel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
    }

    impl Host for Mock {
        fn set_ped_max_move_blend_ratio(&mut self, ped: u64, ratio: f32) {
            self.calls.push(format!("max_blend {} {:.1}", ped, ratio));
        }
        fn set_ped_desired_move_blend_ratio(&mut self, ped: u64, ratio: f32) {
            self.calls
                .push(format!("desired_blend {} {:.3}", ped, ratio));
        }
        fn set_ped_move_rate_override(&mut self, ped: u64, rate: f32) {
            self.calls.push(format!("move_rate {} {:.3}", ped, rate));
        }
        fn set_entity_velocity(&mut self, ped: u64, vel: [f32; 3]) {
            self.calls.push(format!(
                "vel {} {:.4},{:.4},{:.4}",
                ped, vel[0], vel[1], vel[2]
            ));
        }
    }

    fn remote() -> BlendRemote {
        BlendRemote {
            ped: 77,
            ..Default::default()
        }
    }

    fn args() -> (f32, f32, f32, [f32; 2], [f32; 2], bool, [f32; 3], [f32; 2]) {
        (
            1.0,
            1.0,
            1.0,
            [0.0, 0.0],
            [1.0, 0.0],
            false,
            [0.0; 3],
            [1.0, 0.0],
        )
    }

    #[test]
    fn go_straight_blend_hold_gates_and_records_diag() {
        let (sp, newest, lead_sp, lead_off, lead_vel, read, own, last) = args();
        let o = follow::Step::default();
        for (brakes, ps_stopping, aim, sp_now) in [
            (true, false, false, 1.0),
            (false, true, false, 1.0),
            (false, false, true, 1.0),
            (false, false, false, 0.5),
        ] {
            let mut h = Mock::default();
            let mut rm = remote();
            rm.ps_at = 100;
            rm.ps_stopping = ps_stopping;
            foot_blend(
                &mut h,
                &mut rm,
                &o,
                1.75,
                aim,
                brakes,
                sp_now,
                newest,
                lead_sp,
                lead_off,
                lead_vel,
                read,
                own,
                last,
            );
            assert!(h.calls.is_empty());
            assert_eq!(rm.diag_move.blend_n, 0);
        }

        let mut h = Mock::default();
        let mut rm = remote();
        rm.ps_at = 100;
        foot_blend(
            &mut h, &mut rm, &o, 1.75, false, false, sp, newest, lead_sp, lead_off, lead_vel,
            read, own, last,
        );
        assert_eq!(
            h.calls,
            vec!["max_blend 77 3.0", "desired_blend 77 1.750"]
        );
        assert_eq!(rm.diag_move.blend_n, 1);
        assert!((rm.diag_move.blend_sum - 1.75).abs() < 1e-9);
    }

    #[test]
    fn move_blend_gates_on_ps_at_aim_and_positive_value() {
        let (sp, newest, lead_sp, lead_off, lead_vel, read, own, last) = args();
        let mut o = follow::Step::default();
        o.move_blend = 2.25;

        let mut h = Mock::default();
        let mut rm = remote();
        rm.ps_at = 50;
        foot_blend(
            &mut h, &mut rm, &o, 1.0, false, false, 0.0, newest, lead_sp, lead_off, lead_vel,
            read, own, last,
        );
        assert!(h.calls.is_empty());

        let mut h = Mock::default();
        let mut rm = remote();
        foot_blend(
            &mut h, &mut rm, &o, 1.0, true, false, sp, newest, lead_sp, lead_off, lead_vel,
            read, own, last,
        );
        assert!(h.calls.is_empty());

        o.move_blend = 0.0;
        let mut h = Mock::default();
        let mut rm = remote();
        foot_blend(
            &mut h, &mut rm, &o, 1.0, false, false, sp, newest, lead_sp, lead_off, lead_vel,
            read, own, last,
        );
        assert!(h.calls.is_empty());

        o.move_blend = 2.25;
        let mut h = Mock::default();
        let mut rm = remote();
        foot_blend(
            &mut h, &mut rm, &o, 1.0, false, false, sp, newest, lead_sp, lead_off, lead_vel,
            read, own, last,
        );
        assert_eq!(
            h.calls,
            vec!["max_blend 77 3.0", "desired_blend 77 2.250"]
        );
        assert_eq!(rm.diag_move.blend_n, 1);
        assert!((rm.diag_move.blend_sum - 2.25).abs() < 1e-9);
    }

    #[test]
    fn move_rate_counts_and_sets_override_unless_aiming() {
        let (sp, newest, lead_sp, lead_off, lead_vel, read, own, last) = args();
        let mut o = follow::Step::default();
        o.move_rate = 1.25;

        let mut h = Mock::default();
        let mut rm = remote();
        foot_blend(
            &mut h, &mut rm, &o, 1.0, true, false, sp, newest, lead_sp, lead_off, lead_vel,
            read, own, last,
        );
        assert!(h.calls.is_empty());
        assert_eq!(rm.diag_move.rate_n, 0);

        let mut h = Mock::default();
        let mut rm = remote();
        foot_blend(
            &mut h, &mut rm, &o, 1.0, false, false, sp, newest, lead_sp, lead_off, lead_vel,
            read, own, last,
        );
        assert_eq!(h.calls, vec!["move_rate 77 1.250"]);
        assert_eq!(rm.diag_move.rate_n, 1);
        assert!((rm.diag_move.rate_sum - 1.25).abs() < 1e-9);

        o.move_rate = 0.0;
        let mut h = Mock::default();
        let mut rm = remote();
        foot_blend(
            &mut h, &mut rm, &o, 1.0, false, false, sp, newest, lead_sp, lead_off, lead_vel,
            read, own, last,
        );
        assert!(h.calls.is_empty());

        o.move_rate = -1.0;
        foot_blend(
            &mut h, &mut rm, &o, 1.0, false, false, sp, newest, lead_sp, lead_off, lead_vel,
            read, own, last,
        );
        assert!(h.calls.is_empty());
        assert_eq!(rm.diag_move.rate_n, 0);
    }

    #[test]
    fn slow_to_gate_conditions_skip_velocity_set() {
        let base = follow::Step::default();
        let cases: [(bool, f32, f32, f32, f32); 5] = [
            (false, 1.0, 1.0, 1.0, 0.0),
            (true, 0.5, 1.0, 1.0, 0.0),
            (true, 1.0, 2.4, 1.0, 0.0),
            (true, 1.0, 1.0, 0.5, 0.0),
            (true, 1.0, 1.0, 1.0, 4.0),
        ];
        for (read, sp, newest, lead_sp, err) in cases {
            let mut o = base.clone();
            o.err = err;
            let mut h = Mock::default();
            let mut rm = remote();
            foot_blend(
                &mut h,
                &mut rm,
                &o,
                1.0,
                false,
                false,
                sp,
                newest,
                lead_sp,
                [1.0, 0.0],
                [1.0, 0.0],
                read,
                [2.0, 0.0, 0.0],
                [1.0, 0.0],
            );
            assert!(h.calls.is_empty());
        }
    }

    #[test]
    fn slow_to_scales_velocity_with_behind_limit_and_z_kept() {
        let mut o = follow::Step {
            err: 1.0,
            ..Default::default()
        };
        let mut h = Mock::default();
        let mut rm = remote();
        foot_blend(
            &mut h,
            &mut rm,
            &o,
            1.0,
            false,
            false,
            2.0,
            1.0,
            1.0,
            [0.0, 0.0],
            [1.0, 0.0],
            true,
            [2.0, 0.0, 7.0],
            [1.0, 0.0],
        );
        assert_eq!(h.calls, vec!["vel 77 1.0000,0.0000,7.0000"]);

        let mut h = Mock::default();
        let mut rm = remote();
        foot_blend(
            &mut h,
            &mut rm,
            &o,
            1.0,
            false,
            false,
            2.5,
            1.0,
            1.0,
            [1.0, 0.0],
            [1.0, 0.0],
            true,
            [2.5, 0.0, 0.5],
            [1.0, 0.0],
        );
        assert_eq!(h.calls, vec!["vel 77 2.0000,0.0000,0.5000"]);

        let mut h = Mock::default();
        let mut rm = remote();
        foot_blend(
            &mut h,
            &mut rm,
            &o,
            1.0,
            false,
            false,
            2.5,
            1.0,
            1.0,
            [-1.0, 0.0],
            [1.0, 0.0],
            true,
            [1.5, 0.0, 0.0],
            [1.0, 0.0],
        );
        assert_eq!(h.calls, vec!["vel 77 0.5000,0.0000,0.0000"]);

        o.err = 1.0;
        let mut h = Mock::default();
        let mut rm = remote();
        foot_blend(
            &mut h,
            &mut rm,
            &o,
            1.0,
            false,
            false,
            2.5,
            1.0,
            1.0,
            [0.0, 0.0],
            [1.0, 0.0],
            true,
            [1.3, 0.0, 0.0],
            [1.0, 0.0],
        );
        assert!(h.calls.is_empty());
    }

    #[test]
    fn back_direction_skips_slow_and_set_vel_runs_after() {
        let mut o = follow::Step {
            err: 1.0,
            set_vel: true,
            vel: [3.0, 4.0, 5.0],
            ..Default::default()
        };
        let mut h = Mock::default();
        let mut rm = remote();
        foot_blend(
            &mut h,
            &mut rm,
            &o,
            1.0,
            false,
            false,
            2.0,
            1.0,
            1.0,
            [0.0, 0.0],
            [1.0, 0.0],
            true,
            [2.0, 0.0, 1.0],
            [-1.0, 0.0],
        );
        assert_eq!(h.calls, vec!["vel 77 3.0000,4.0000,5.0000"]);

        let mut h = Mock::default();
        let mut rm = remote();
        foot_blend(
            &mut h,
            &mut rm,
            &o,
            1.0,
            false,
            false,
            2.0,
            1.0,
            1.0,
            [0.0, 0.0],
            [1.0, 0.0],
            true,
            [2.0, 0.0, 1.0],
            [1.0, 0.0],
        );
        assert_eq!(
            h.calls,
            vec![
                "vel 77 1.0000,0.0000,1.0000",
                "vel 77 3.0000,4.0000,5.0000"
            ]
        );

        o.set_vel = false;
        let mut h = Mock::default();
        let mut rm = remote();
        foot_blend(
            &mut h,
            &mut rm,
            &o,
            1.0,
            false,
            false,
            2.0,
            1.0,
            1.0,
            [0.0, 0.0],
            [1.0, 0.0],
            true,
            [1.0, 0.0, 1.0],
            [1.0, 0.0],
        );
        assert!(h.calls.is_empty());
    }
}
