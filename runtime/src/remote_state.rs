use crate::jitter;
use crate::wire;
use std::collections::VecDeque;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MirrorStats {
    pub since: u64,
    pub n: i32,
    pub gait_match: i32,
    pub placed: i32,
    pub err_sum: f64,
    pub err_max: f64,
    pub head_sum: f64,
    pub shots_out: i32,
    pub shots_in: i32,
    pub aim_frames: i32,
    pub weapon_changes: i32,
    pub veh_frames: i32,
    pub veh_match: i32,
    pub car_n: i32,
    pub car_err_sum: f64,
    pub car_err_max: f64,
    pub car_rise_max: f64,
    pub car_driver_n: i32,
    pub car_driver_in: i32,
    pub aim_n: i32,
    pub aim_err_sum: f64,
    pub lag_n: i32,
    pub lag_sum: f64,
    pub speed_sum: f64,
    pub want_speed_sum: f64,
    pub gm: [[i32; 4]; 4],
    pub gs: [[i32; 4]; 4],
    pub gait_speed_match: i32,
}

pub const K_GAIT_NAMES: [&str; 4] = ["still", "walk", "run", "sprint"];

pub fn gait_matrix(m: &MirrorStats, base: Option<&MirrorStats>, by_speed: bool) -> String {
    let mut out = String::new();
    for w in 0..4 {
        let mut row = [0i32; 4];
        let mut tot = 0i32;
        for g in 0..4 {
            let cur = if by_speed { m.gs[w][g] } else { m.gm[w][g] };
            let prev = match base {
                Some(b) => {
                    if by_speed {
                        b.gs[w][g]
                    } else {
                        b.gm[w][g]
                    }
                }
                None => 0,
            };
            row[g] = cur - prev;
            tot += row[g];
        }
        if tot < 10 {
            continue;
        }
        if !out.is_empty() {
            out.push_str(" | ");
        }
        out.push_str(&format!(
            "{} {}: {}/{}/{}/{}%",
            K_GAIT_NAMES[w],
            tot,
            row[0] * 100 / tot,
            row[1] * 100 / tot,
            row[2] * 100 / tot,
            row[3] * 100 / tot
        ));
    }
    if out.is_empty() {
        "-".to_string()
    } else {
        out
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PoseStats {
    pub poses: i32,
    pub gaps: i32,
    pub gap_max: i32,
}

pub fn push_sample(
    samples: &mut VecDeque<(u32, wire::Pose)>,
    interval: &mut jitter::Interval,
    net: &mut PoseStats,
    last_data: &mut u64,
    now: u64,
    t: u32,
    p: wire::Pose,
    cap: usize,
) -> bool {
    *last_data = now;
    let mut idx = samples.len();
    while idx > 0 && wire::tdiff(samples[idx - 1].0, t) > 0 {
        idx -= 1;
    }
    if idx > 0 && samples[idx - 1].0 == t {
        return false;
    }
    if idx == 0 && samples.len() >= cap {
        return false;
    }
    if idx == samples.len() && !samples.is_empty() {
        let gap = wire::tdiff(t, samples.back().unwrap().0);
        if interval.add(gap) {
            net.gaps += 1;
            if gap > net.gap_max {
                net.gap_max = gap;
            }
        }
    }
    net.poses += 1;
    samples.insert(idx, (t, p));
    while samples.len() > cap {
        samples.pop_front();
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(rows: [[i32; 4]; 4]) -> MirrorStats {
        MirrorStats {
            gm: rows,
            ..MirrorStats::default()
        }
    }

    #[test]
    fn gait_matrix_formats_rows_with_at_least_ten_frames() {
        let m = stats([
            [5, 2, 1, 0],
            [2, 15, 3, 0],
            [0, 4, 40, 6],
            [0, 0, 1, 30],
        ]);
        assert_eq!(
            gait_matrix(&m, None, false),
            "walk 20: 10/75/15/0% | run 50: 0/8/80/12% | sprint 31: 0/0/3/96%"
        );
        let m2 = stats([
            [0; 4],
            [0, 0, 0, 0],
            [0, 0, 9, 0],
            [0, 0, 0, 10],
        ]);
        assert_eq!(gait_matrix(&m2, None, false), "sprint 10: 0/0/0/100%");
        let empty = MirrorStats::default();
        assert_eq!(gait_matrix(&empty, None, false), "-");
        let small = stats([[3, 3, 3, 0], [0; 4], [0; 4], [0; 4]]);
        assert_eq!(gait_matrix(&small, None, false), "-");
    }

    #[test]
    fn gait_matrix_subtracts_base_and_picks_by_speed() {
        let base = stats([
            [1, 1, 0, 0],
            [0, 10, 0, 0],
            [0, 0, 20, 0],
            [0, 0, 0, 10],
        ]);
        let mut m = base.clone();
        m.gm[1] = [0, 18, 2, 0];
        m.gm[2] = [0, 0, 25, 5];
        assert_eq!(
            gait_matrix(&m, Some(&base), false),
            "walk 10: 0/80/20/0% | run 10: 0/0/50/50%"
        );
        assert_eq!(gait_matrix(&m, Some(&base), true), "-");
        let mut m = base.clone();
        m.gs[0] = [10, 5, 0, 0];
        m.gs[3] = [0, 0, 0, 10];
        assert_eq!(
            gait_matrix(&m, Some(&base), true),
            "still 15: 66/33/0/0% | sprint 10: 0/0/0/100%"
        );
        assert_eq!(gait_matrix(&m, Some(&base), false), "-");
        assert_eq!(gait_matrix(&m, None, true), "still 15: 66/33/0/0% | sprint 10: 0/0/0/100%");
    }

    fn pose(tag: f32) -> wire::Pose {
        wire::Pose {
            pos: [tag, 0.0, 0.0],
            ..wire::Pose::default()
        }
    }

    #[test]
    fn push_sample_inserts_in_time_order_and_rejects_repeats_or_old() {
        let mut samples = VecDeque::new();
        let mut interval = jitter::Interval::default();
        let mut net = PoseStats::default();
        let mut last = 0u64;
        assert!(push_sample(
            &mut samples,
            &mut interval,
            &mut net,
            &mut last,
            100,
            10,
            pose(1.0),
            4
        ));
        assert_eq!(last, 100);
        assert_eq!(net.poses, 1);
        assert!(push_sample(
            &mut samples,
            &mut interval,
            &mut net,
            &mut last,
            110,
            12,
            pose(2.0),
            4
        ));
        assert!(push_sample(
            &mut samples,
            &mut interval,
            &mut net,
            &mut last,
            120,
            11,
            pose(3.0),
            4
        ));
        let order: Vec<u32> = samples.iter().map(|s| s.0).collect();
        assert_eq!(order, vec![10, 11, 12]);
        assert_eq!(samples[1].1.pos[0], 3.0);
        assert_eq!(net.poses, 3);

        assert!(!push_sample(
            &mut samples,
            &mut interval,
            &mut net,
            &mut last,
            130,
            11,
            pose(9.0),
            4
        ));
        assert_eq!(net.poses, 3);
        assert_eq!(samples.len(), 3);
        assert_eq!(last, 130);
        assert_eq!(samples[1].1.pos[0], 3.0);

        assert!(push_sample(
            &mut samples,
            &mut interval,
            &mut net,
            &mut last,
            140,
            13,
            pose(4.0),
            4
        ));
        assert!(push_sample(
            &mut samples,
            &mut interval,
            &mut net,
            &mut last,
            150,
            14,
            pose(5.0),
            4
        ));
        assert_eq!(samples.len(), 4);
        let order: Vec<u32> = samples.iter().map(|s| s.0).collect();
        assert_eq!(order, vec![11, 12, 13, 14]);

        assert!(!push_sample(
            &mut samples,
            &mut interval,
            &mut net,
            &mut last,
            160,
            10,
            pose(6.0),
            4
        ));
        assert_eq!(net.poses, 5);
        assert_eq!(samples.front().unwrap().0, 11);
    }

    #[test]
    fn push_sample_gap_calls_interval_and_tracks_longest_gap() {
        let mut samples = VecDeque::new();
        let mut interval = jitter::Interval::default();
        let mut net = PoseStats::default();
        let mut last = 0u64;
        for t in [0u32, 50, 100, 150, 200, 250] {
            assert!(push_sample(
                &mut samples,
                &mut interval,
                &mut net,
                &mut last,
                0,
                t,
                pose(1.0),
                16
            ));
        }
        assert_eq!(interval.add(-5), false);
        assert_eq!(net.gaps, 0);
        assert_eq!(net.poses, 6);
        assert!(push_sample(
            &mut samples,
            &mut interval,
            &mut net,
            &mut last,
            0,
            400,
            pose(2.0),
            16
        ));
        assert_eq!(net.gaps, 1);
        assert_eq!(net.gap_max, 150);
        assert!(push_sample(
            &mut samples,
            &mut interval,
            &mut net,
            &mut last,
            0,
            500,
            pose(3.0),
            16
        ));
        assert_eq!(net.gaps, 2);
        assert_eq!(net.gap_max, 150);
    }

    #[test]
    fn push_sample_past_sample_does_not_count_as_gap() {
        let mut samples = VecDeque::new();
        let mut interval = jitter::Interval::default();
        let mut net = PoseStats::default();
        let mut last = 0u64;
        for t in [100u32, 150, 200, 250, 300, 350] {
            assert!(push_sample(
                &mut samples,
                &mut interval,
                &mut net,
                &mut last,
                1,
                t,
                pose(1.0),
                16
            ));
        }
        assert!(push_sample(
            &mut samples,
            &mut interval,
            &mut net,
            &mut last,
            2,
            175,
            pose(2.0),
            16
        ));
        assert_eq!(net.gaps, 0);
        assert_eq!(net.gap_max, 0);
        let order: Vec<u32> = samples.iter().map(|s| s.0).collect();
        assert_eq!(order, vec![100, 150, 175, 200, 250, 300, 350]);
        assert_eq!(wire::tdiff(10, 350), 10i32.wrapping_sub(350) as i32);
    }
}
