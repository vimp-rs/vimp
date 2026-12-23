use std::collections::VecDeque;
use vimp_wire::Pose;

const TAU: f32 = std::f32::consts::TAU;
const PI: f32 = std::f32::consts::PI;

pub fn tdiff(a: u32, b: u32) -> i32 {
    a.wrapping_sub(b) as i32
}

fn wrap_angle(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

#[derive(Debug, Clone)]
pub struct PoseTimeline {
    samples: VecDeque<(u32, Pose)>,
    pub max_extrapolate_ms: u32,
    pub hermite: bool,
    cap: usize,
}

impl Default for PoseTimeline {
    fn default() -> Self {
        PoseTimeline { samples: VecDeque::new(), max_extrapolate_ms: 250, hermite: false, cap: 64 }
    }
}

impl PoseTimeline {
    pub fn push(&mut self, t: u32, pose: Pose) -> bool {
        let i = self.samples.partition_point(|(s, _)| tdiff(*s, t) < 0);
        if self.samples.get(i).is_some_and(|(s, _)| *s == t) {
            return false;
        }
        if i == 0 && self.samples.len() >= self.cap {
            return false;
        }
        self.samples.insert(i, (t, pose));
        while self.samples.len() > self.cap {
            self.samples.pop_front();
        }
        true
    }

    pub fn keep(&mut self, n: usize) {
        self.cap = n.max(2);
        while self.samples.len() > self.cap {
            self.samples.pop_front();
        }
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn last_t(&self) -> Option<u32> {
        self.samples.back().map(|(t, _)| *t)
    }

    pub fn last(&self) -> Option<Pose> {
        self.samples.back().map(|(_, pose)| *pose)
    }

    pub fn nth(&self, i: usize) -> Option<(u32, Pose)> {
        self.samples.get(i).copied()
    }

    pub fn at(&self, t: u32) -> Option<Pose> {
        let (first_t, first) = *self.samples.front()?;
        let (last_t, last) = *self.samples.back()?;
        if tdiff(t, last_t) >= 0 {
            let dt = (tdiff(t, last_t) as u32).min(self.max_extrapolate_ms) as f32 / 1000.0;
            let mut out = last;
            for k in 0..3 {
                out.pos[k] += last.vel[k] * dt;
            }
            return Some(out);
        }
        if tdiff(t, first_t) <= 0 {
            return Some(first);
        }
        let i = self.samples.partition_point(|(s, _)| tdiff(*s, t) <= 0);
        let (ta, a) = self.samples[i - 1];
        let (tb, b) = self.samples[i];
        let span_ms = tdiff(tb, ta).max(1) as f32;
        let span_s = span_ms / 1000.0;
        let f = (tdiff(t, ta) as f32 / span_ms).clamp(0.0, 1.0);
        let mut out = b;
        let mut curved = false;
        if self.hermite && span_s > 0.0 && span_s <= 0.4 {
            let mut d2 = 0.0f32;
            for k in 0..3 {
                let d = b.pos[k] - a.pos[k];
                d2 += d * d;
            }
            if d2 <= 64.0 {
                let mut sec = [0.0f32; 3];
                let mut s2 = 0.0f32;
                for k in 0..3 {
                    sec[k] = (b.pos[k] - a.pos[k]) / span_s;
                    s2 += sec[k] * sec[k];
                }
                let slack = 3.0 + s2.sqrt();
                let fit = |v: [f32; 3]| -> [f32; 3] {
                    let mut dd = 0.0f32;
                    for k in 0..3 {
                        let d = v[k] - sec[k];
                        dd += d * d;
                    }
                    if dd.is_finite() && dd <= slack * slack { v } else { sec }
                };
                let m0 = fit(a.vel);
                let m1 = fit(b.vel);
                let f2 = f * f;
                let f3 = f2 * f;
                let (h00, h10, h01, h11) =
                    (2.0 * f3 - 3.0 * f2 + 1.0, f3 - 2.0 * f2 + f, -2.0 * f3 + 3.0 * f2, f3 - f2);
                let (d00, d10, d01, d11) =
                    (6.0 * f2 - 6.0 * f, 3.0 * f2 - 4.0 * f + 1.0, -6.0 * f2 + 6.0 * f, 3.0 * f2 - 2.0 * f);
                for k in 0..3 {
                    out.pos[k] = h00 * a.pos[k] + h10 * span_s * m0[k] + h01 * b.pos[k] + h11 * span_s * m1[k];
                    out.vel[k] = (d00 * a.pos[k] + d10 * span_s * m0[k] + d01 * b.pos[k] + d11 * span_s * m1[k]) / span_s;
                }
                curved = true;
            }
        }
        if !curved {
            for k in 0..3 {
                out.pos[k] = a.pos[k] + (b.pos[k] - a.pos[k]) * f;
                out.vel[k] = a.vel[k] + (b.vel[k] - a.vel[k]) * f;
            }
        }
        let d = wrap_angle(b.heading - a.heading);
        out.heading = (a.heading + d * f).rem_euclid(TAU);
        for k in 0..2 {
            out.rot[k] = a.rot[k] + (b.rot[k] - a.rot[k]) * f;
        }
        out.flags = if f < 0.5 { a.flags } else { b.flags };
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wire_pose(x: f32, vx: f32, heading: f32) -> Pose {
        Pose { pos: [x, 0.0, 0.0], heading, vel: [vx, 0.0, 0.0], flags: 0, rot: [0.0, 0.0] }
    }

    #[test]
    fn interpolates_in_time_order_and_ignores_repeats() {
        let mut tl = PoseTimeline::default();
        tl.push(100, wire_pose(1.0, 0.0, 0.0));
        tl.push(0, wire_pose(0.0, 0.0, 0.0));
        tl.push(100, wire_pose(9.0, 0.0, 0.0));
        assert_eq!(tl.len(), 2);
        assert!((tl.at(50).unwrap().pos[0] - 0.5).abs() < 1e-5);
        assert_eq!(tl.at(0).unwrap().pos[0], 0.0);
        assert_eq!(tl.at(100).unwrap().pos[0], 1.0);
    }

    #[test]
    fn extrapolates_only_up_to_the_cap() {
        let mut tl = PoseTimeline::default();
        tl.push(1000, wire_pose(0.0, 2.0, 0.0));
        assert!((tl.at(1100).unwrap().pos[0] - 0.2).abs() < 1e-5);
        assert!((tl.at(5000).unwrap().pos[0] - 0.5).abs() < 1e-5);
    }

    #[test]
    fn heading_takes_the_short_way_across_the_wrap() {
        let mut tl = PoseTimeline::default();
        tl.push(0, wire_pose(0.0, 0.0, TAU - 0.1));
        tl.push(100, wire_pose(0.0, 0.0, 0.1));
        let h = tl.at(50).unwrap().heading;
        assert!(h < 0.01 || (TAU - h) < 0.01, "heading {h}");
    }

    #[test]
    fn works_across_clock_wrap() {
        let mut tl = PoseTimeline::default();
        tl.push(u32::MAX - 49, wire_pose(0.0, 0.0, 0.0));
        tl.push(50, wire_pose(1.0, 0.0, 0.0));
        assert!((tl.at(0).unwrap().pos[0] - 0.5).abs() < 0.02);
    }

    #[test]
    fn hermite_curves_through_turns() {
        let mut tl = PoseTimeline { hermite: true, ..PoseTimeline::default() };
        tl.push(0, Pose { pos: [1.0, 0.0, 0.0], heading: 0.0, vel: [0.0, 15.7, 0.0], flags: 0, rot: [0.0, 0.0] });
        tl.push(100, Pose { pos: [0.0, 1.0, 0.0], heading: 0.0, vel: [-15.7, 0.0, 0.0], flags: 0, rot: [0.0, 0.0] });
        let mid = tl.at(50).unwrap();
        assert!(mid.pos[0] > 0.6 && mid.pos[1] > 0.6, "pos {:?}", mid.pos);
    }

    #[test]
    fn keep_bounds_the_buffer() {
        let mut tl = PoseTimeline::default();
        for i in 0..10u32 {
            tl.push(i * 10, wire_pose(i as f32, 0.0, 0.0));
        }
        tl.keep(4);
        assert_eq!(tl.len(), 4);
        assert_eq!(tl.nth(0).unwrap().0, 60);
        assert_eq!(tl.last_t(), Some(90));
    }
}
