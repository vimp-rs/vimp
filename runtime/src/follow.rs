#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Task,
    Blend,
    Set,
    Lead,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    pub teleport_m: f32,
    pub far_place_every_ms: u32,
    pub slide_from_m: f32,
    pub slide_part: f32,
    pub gain: f32,
    pub max_fix: f32,
    pub ahead_s: f32,
    pub lead_ahead_s: f32,
    pub max_rate: f32,
    pub min_rate: f32,
    pub catchup_rate: f32,
    pub catchup_from_m: f32,
    pub catchup_to_m: f32,
    pub catchup_moving_from_m: f32,
    pub catchup_moving_to_m: f32,
    pub catchup_moving_s: f32,
    pub catchup_moving_every: i32,
    pub trim_max_m: f32,
    pub trim_gain: f32,
    pub task_every_ms: u32,
    pub retask_turn_deg: f32,
    pub retask_max_ms: u32,
    pub retask_slow_share: f32,
    pub rate_cap: f32,
    pub lead_goal_min_m: f32,
    pub blend_gain: f32,
    pub blend_max_up: f32,
    pub blend_max_down: f32,
    pub snap: bool,
    pub snap_behind_m: f32,
    pub snap_behind_ms: u32,
    pub snap_stand_m: f32,
    pub snap_stand_ms: u32,
    pub snap_fast_speed: f32,
    pub snap_fast_m: f32,
    pub snap_fast_ms: u32,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            teleport_m: 8.0,
            far_place_every_ms: 250,
            slide_from_m: 1.5,
            slide_part: 0.15,
            gain: 2.5,
            max_fix: 4.0,
            ahead_s: 0.6,
            lead_ahead_s: 1.0,
            max_rate: 1.4,
            min_rate: 0.8,
            catchup_rate: 0.0,
            catchup_from_m: 1.0,
            catchup_to_m: 0.4,
            catchup_moving_from_m: 2.5,
            catchup_moving_to_m: 1.5,
            catchup_moving_s: 0.0,
            catchup_moving_every: 1,
            trim_max_m: 0.0,
            trim_gain: 0.12,
            task_every_ms: 200,
            retask_turn_deg: 0.0,
            retask_max_ms: 1200,
            retask_slow_share: 0.0,
            rate_cap: 0.0,
            lead_goal_min_m: 0.0,
            blend_gain: 0.0,
            blend_max_up: 1.0,
            blend_max_down: 0.4,
            snap: false,
            snap_behind_m: 5.0,
            snap_behind_ms: 1500,
            snap_stand_m: 0.6,
            snap_stand_ms: 3000,
            snap_fast_speed: 3.5,
            snap_fast_m: 4.0,
            snap_fast_ms: 750,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Target {
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub heading: f32,
    pub gait: i32,
    pub have_ahead: bool,
    pub ahead: [f32; 3],
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct State {
    pub last_step: u64,
    pub last_task: u64,
    pub standing: bool,
    pub last_issued: u64,
    pub last_goal: [f32; 2],
    pub last_blend: f32,
    pub skipped: i32,
    pub issued: i32,
    pub catching: bool,
    pub catch_frames: i32,
    pub last_cur: [f32; 2],
    pub last_cur_at: u64,
    pub own_speed: f32,
    pub slow_retasks: i32,
    pub last_slide: u64,
    pub blend_adj: f32,
    pub far_since: u64,
    pub off_since: u64,
    pub snaps: i32,
    pub last_far_place: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    pub place: bool,
    pub caught: bool,
    pub trim: bool,
    pub place_pos: [f32; 3],
    pub set_vel: bool,
    pub vel: [f32; 3],
    pub task: bool,
    pub goal: [f32; 3],
    pub blend: f32,
    pub arrive: f32,
    pub stand: bool,
    pub heading: bool,
    pub move_rate: f32,
    pub move_blend: f32,
    pub behind: f32,
    pub err: f32,
}

impl Default for Step {
    fn default() -> Self {
        Step {
            place: false,
            caught: false,
            trim: false,
            place_pos: [0.0; 3],
            set_vel: false,
            vel: [0.0; 3],
            task: false,
            goal: [0.0; 3],
            blend: 1.0,
            arrive: 2.0,
            stand: false,
            heading: false,
            move_rate: 0.0,
            move_blend: 0.0,
            behind: 0.0,
            err: 0.0,
        }
    }
}

fn place_at(o: &mut Step, s: &mut State, at: [f32; 3]) {
    o.place = true;
    o.place_pos = at;
    o.heading = true;
    s.last_task = 0;
    s.standing = false;
}

pub fn step(
    mode: Mode,
    k: &Params,
    s: &mut State,
    t: &Target,
    cur: [f32; 3],
    cur_vel: [f32; 3],
    now: u64,
) -> Step {
    let mut o = Step::default();
    let dx = t.pos[0] - cur[0];
    let dy = t.pos[1] - cur[1];
    let dz = t.pos[2] - cur[2];
    o.err = (dx * dx + dy * dy + dz * dz).sqrt();
    let herr = (dx * dx + dy * dy).sqrt();
    let speed = (t.vel[0] * t.vel[0] + t.vel[1] * t.vel[1]).sqrt();
    if s.last_cur_at != 0 && now > s.last_cur_at {
        let sdt = (now - s.last_cur_at) as f32 / 1000.0;
        if sdt >= 0.1 {
            let mx = cur[0] - s.last_cur[0];
            let my = cur[1] - s.last_cur[1];
            let m = (mx * mx + my * my).sqrt() / sdt;
            s.own_speed = s.own_speed * 0.5 + m * 0.5;
            s.last_cur = [cur[0], cur[1]];
            s.last_cur_at = now;
        }
    } else {
        s.last_cur = [cur[0], cur[1]];
        s.last_cur_at = now;
    }
    if mode == Mode::Set {
        place_at(&mut o, s, t.pos);
        return o;
    }
    if o.err > k.teleport_m {
        if s.last_far_place == 0 || now - s.last_far_place >= k.far_place_every_ms as u64 {
            s.last_far_place = now;
            place_at(&mut o, s, t.pos);
        }
        return o;
    }
    if speed > 0.5 {
        o.behind = (dx * t.vel[0] + dy * t.vel[1]) / speed;
    }
    if mode == Mode::Lead && k.snap {
        let goes = speed > 0.5;
        let fast = speed > k.snap_fast_speed;
        let gap_m = if fast { k.snap_fast_m } else { k.snap_behind_m };
        let gap_ms = if fast { k.snap_fast_ms } else { k.snap_behind_ms };
        let gap_moving = goes && herr > gap_m;
        let gap_standing = !goes && herr > k.snap_stand_m;
        s.far_since = if gap_moving {
            if s.far_since != 0 { s.far_since } else { now }
        } else {
            0
        };
        s.off_since = if gap_standing {
            if s.off_since != 0 { s.off_since } else { now }
        } else {
            0
        };
        if (gap_moving && now - s.far_since >= gap_ms as u64)
            || (gap_standing && now - s.off_since >= k.snap_stand_ms as u64)
        {
            place_at(&mut o, s, t.pos);
            s.far_since = 0;
            s.off_since = 0;
            s.snaps += 1;
        }
    } else if mode == Mode::Lead && k.catchup_rate <= 0.0 && herr > 3.0 {
        if now - s.last_task >= k.task_every_ms as u64 {
            let at = [cur[0] + dx * 0.5, cur[1] + dy * 0.5, t.pos[2]];
            place_at(&mut o, s, at);
            o.heading = false;
        }
    }
    let moving = speed > 0.3 || herr > if mode == Mode::Blend || mode == Mode::Lead { 0.6 } else { 1.5 };
    if moving {
        if now - s.last_task >= k.task_every_ms as u64 {
            let mut ahead = if mode == Mode::Lead { k.lead_ahead_s } else { k.ahead_s };
            if mode == Mode::Lead && speed > 0.5 {
                ahead += (o.behind / speed).clamp(0.0, 1.5);
            }
            for i in 0..2 {
                o.goal[i] = t.pos[i] + t.vel[i] * ahead;
            }
            if mode == Mode::Lead && t.have_ahead {
                let extra = (o.behind / speed.max(0.5)).clamp(0.0, 1.0);
                for i in 0..2 {
                    o.goal[i] = t.ahead[i] + t.vel[i] * extra;
                }
            }
            if mode == Mode::Lead && k.lead_goal_min_m > 0.0 && speed > 0.5 {
                let gx = o.goal[0] - cur[0];
                let gy = o.goal[1] - cur[1];
                let gl = (gx * gx + gy * gy).sqrt();
                if gl < k.lead_goal_min_m {
                    let ux = if gl > 0.05 { gx / gl } else { t.vel[0] / speed };
                    let uy = if gl > 0.05 { gy / gl } else { t.vel[1] / speed };
                    o.goal[0] = cur[0] + ux * k.lead_goal_min_m;
                    o.goal[1] = cur[1] + uy * k.lead_goal_min_m;
                }
            }
            o.goal[2] = t.pos[2];
            o.blend = if t.gait != 0 {
                t.gait as f32
            } else if speed < 2.2 {
                1.0
            } else if speed < 4.5 {
                2.0
            } else {
                3.0
            };
            o.task = true;
            if mode == Mode::Lead
                && k.retask_turn_deg > 0.0
                && s.last_issued != 0
                && s.last_blend == o.blend
                && now - s.last_issued < k.retask_max_ms as u64
            {
                let ox = s.last_goal[0] - cur[0];
                let oy = s.last_goal[1] - cur[1];
                let nx = o.goal[0] - cur[0];
                let ny = o.goal[1] - cur[1];
                let ol = (ox * ox + oy * oy).sqrt();
                let nl = (nx * nx + ny * ny).sqrt();
                let cos_a = if ol > 0.01 && nl > 0.01 {
                    (ox * nx + oy * ny) / (ol * nl)
                } else {
                    -1.0
                };
                let slow = k.retask_slow_share > 0.0 && speed > 0.5 && s.own_speed < speed * k.retask_slow_share;
                if slow && ol > 2.0 {
                    s.slow_retasks += 1;
                }
                if !slow && ol > 2.0 && cos_a > (k.retask_turn_deg * 0.017_453_292_52).cos() {
                    o.task = false;
                    s.skipped += 1;
                }
            }
            if o.task {
                s.last_goal[0] = o.goal[0];
                s.last_goal[1] = o.goal[1];
                s.last_blend = o.blend;
                s.last_issued = now;
                s.issued += 1;
            }
            if mode == Mode::Lead {
                o.arrive = 0.2;
            }
            s.last_task = now;
            s.standing = false;
        }
    } else if !s.standing {
        o.stand = true;
        o.heading = true;
        s.standing = true;
    }
    let mut trimmed = false;
    if mode == Mode::Lead
        && k.trim_max_m > 0.0
        && moving
        && !o.task
        && !o.place
        && s.last_issued != 0
        && herr > 0.05
        && herr <= k.catchup_moving_from_m
        && s.last_step != 0
        && now > s.last_step
    {
        let cs = (cur_vel[0] * cur_vel[0] + cur_vel[1] * cur_vel[1]).sqrt();
        if cs >= 0.25 {
            let dt = ((now - s.last_step) as f32 / 1000.0).min(0.1);
            let scale = (dt * 60.0).clamp(0.25, 2.0);
            let st = (herr * k.trim_gain * scale).min(k.trim_max_m).min(herr * 0.5);
            let f = st / herr;
            o.place = true;
            o.caught = true;
            o.trim = true;
            o.place_pos[0] = cur[0] + dx * f;
            o.place_pos[1] = cur[1] + dy * f;
            o.place_pos[2] = cur[2] + if dz.abs() >= 0.25 { dz * f } else { 0.0 };
            s.catching = false;
            trimmed = true;
        }
    }
    if mode == Mode::Lead && k.catchup_rate > 0.0 && !trimmed && !k.snap {
        let goes = speed > 0.5;
        let mut from = if goes { k.catchup_moving_from_m } else { k.catchup_from_m };
        let mut to = if goes { k.catchup_moving_to_m } else { k.catchup_to_m };
        if goes && k.catchup_moving_s > 0.0 {
            from = from.max(speed * k.catchup_moving_s);
            to = to.max(speed * k.catchup_moving_s * 0.6);
        }
        s.catching = if s.catching { herr > to } else { herr > from };
        let mut skip = false;
        let mut since = s.last_step;
        if s.catching && goes && k.catchup_moving_every > 1 {
            s.catch_frames += 1;
            skip = s.catch_frames < k.catchup_moving_every;
            if !skip {
                s.catch_frames = 0;
                if s.last_slide != 0 && since.saturating_sub(s.last_slide) < 1000 {
                    since = s.last_slide;
                }
            }
        }
        if !s.catching {
            s.catch_frames = 0;
        }
        if s.catching && !skip && !o.place && s.last_step != 0 && now > since {
            let every = if k.catchup_moving_every > 1 { k.catchup_moving_every } else { 1 };
            let dt = ((now - since) as f32 / 1000.0).min(0.1 * every as f32);
            s.last_slide = now;
            let mut part = 1.0 - (-k.catchup_rate * dt).exp();
            if goes && k.catchup_moving_every > 1 && herr * part > 0.3 {
                part = 0.3 / herr;
            }
            o.place = true;
            o.caught = true;
            o.place_pos[0] = cur[0] + dx * part;
            o.place_pos[1] = cur[1] + dy * part;
            o.place_pos[2] = cur[2];
        }
    }
    let prev_step = s.last_step;
    s.last_step = now;
    if mode == Mode::Lead && k.blend_gain > 0.0 {
        if moving && speed > 0.5 {
            let dt = if prev_step != 0 && now > prev_step {
                ((now - prev_step) as f32 / 1000.0).min(0.1)
            } else {
                0.0
            };
            let own = (cur_vel[0] * cur_vel[0] + cur_vel[1] * cur_vel[1]).sqrt();
            let miss = (speed - own) / speed + 0.25 * o.behind / speed.max(1.0);
            s.blend_adj += k.blend_gain * miss * dt;
            if s.blend_adj > k.blend_max_up {
                s.blend_adj = k.blend_max_up;
            }
            if s.blend_adj < -k.blend_max_down {
                s.blend_adj = -k.blend_max_down;
            }
            let g = if t.gait != 0 {
                t.gait as f32
            } else if speed < 2.2 {
                1.0
            } else if speed < 4.5 {
                2.0
            } else {
                3.0
            };
            let b = g + s.blend_adj;
            o.move_blend = b.clamp(1.0, 3.0);
            if o.task {
                o.blend = o.move_blend;
            }
        } else {
            s.blend_adj *= 0.5;
        }
    }
    if mode == Mode::Lead {
        o.move_rate = if moving && speed > 0.5 {
            (1.0 + 0.3 * o.behind).clamp(k.min_rate, k.max_rate)
        } else {
            1.0
        };
        if k.rate_cap > 0.0 && o.move_rate > k.rate_cap {
            o.move_rate = k.rate_cap;
        }
        return o;
    }
    if mode != Mode::Blend {
        return o;
    }
    if herr > k.slide_from_m {
        let at = [cur[0] + dx * k.slide_part, cur[1] + dy * k.slide_part, t.pos[2]];
        o.place = true;
        o.place_pos = at;
    }
    if moving || herr > 0.25 {
        let mut fx = dx * k.gain;
        let mut fy = dy * k.gain;
        let f = (fx * fx + fy * fy).sqrt();
        if f > k.max_fix {
            fx *= k.max_fix / f;
            fy *= k.max_fix / f;
        }
        o.set_vel = true;
        o.vel[0] = (if moving { t.vel[0] } else { 0.0 }) + fx;
        o.vel[1] = (if moving { t.vel[1] } else { 0.0 }) + fy;
        o.vel[2] = cur_vel[2];
    }
    o
}

pub fn stand_converge(cur: [f32; 3], pose: [f32; 3], dt_s: f32) -> Option<[f32; 3]> {
    stand_converge_tuned(cur, pose, dt_s, 0.12, 4.0, 0.5)
}

pub fn stand_converge_tuned(
    cur: [f32; 3],
    pose: [f32; 3],
    mut dt_s: f32,
    dead_m: f32,
    gain: f32,
    max_mps: f32,
) -> Option<[f32; 3]> {
    let dx = pose[0] - cur[0];
    let dy = pose[1] - cur[1];
    let err = (dx * dx + dy * dy).sqrt();
    if !err.is_finite() || err <= dead_m || !(dt_s > 0.0) {
        return None;
    }
    if dt_s > 0.1 {
        dt_s = 0.1;
    }
    let st = (err * gain * dt_s).min(max_mps * dt_s).min(err * 0.5);
    if st <= 1e-4 {
        return None;
    }
    let f = st / err;
    Some([cur[0] + dx * f, cur[1] + dy * f, cur[2]])
}

pub fn heading_gate(diff_rad: f32, min_deg: f32, turning: &mut bool) -> bool {
    if !(min_deg > 0.0) {
        return true;
    }
    let d = crate::interp::remainder(diff_rad, 6.283_185_3).abs() * 57.295_78;
    if !d.is_finite() {
        return false;
    }
    if d > min_deg {
        *turning = true;
    } else if d < 1.0 {
        *turning = false;
    }
    *turning
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OrderBudget {
    pub left: i32,
    pub unlimited: bool,
    pub deferred: u32,
}

impl OrderBudget {
    pub fn reset(&mut self, cap: i32) {
        self.unlimited = cap <= 0;
        self.left = cap;
    }

    pub fn take(&mut self) -> bool {
        if self.unlimited {
            return true;
        }
        if self.left <= 0 {
            self.deferred += 1;
            return false;
        }
        self.left -= 1;
        true
    }
}

pub fn name(m: Mode) -> &'static str {
    match m {
        Mode::Task => "task",
        Mode::Blend => "blend",
        Mode::Lead => "lead",
        Mode::Set => "set",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap_step_at(s: &mut State, behind: f32, speed: f32, t: u64) -> Step {
        let mut k = Params::default();
        k.snap = true;
        k.catchup_rate = 3.0;
        k.lead_goal_min_m = 5.0;
        let tg = Target {
            pos: [100.0, 0.0, 0.0],
            vel: [speed, 0.0, 0.0],
            gait: if speed > 0.5 { 2 } else { 0 },
            ..Default::default()
        };
        let cur = [100.0 - behind, 0.0, 0.0];
        step(Mode::Lead, &k, s, &tg, cur, [0.0; 3], t)
    }

    #[test]
    fn snap_places_only_when_gap_lasts() {
        let mut s = State::default();
        let mut early = false;
        let mut slid = false;
        let mut t = 1000u64;
        while t < 2400 {
            let o = snap_step_at(&mut s, 6.0, 3.0, t);
            early = early || o.place;
            slid = slid || o.caught;
            t += 33;
        }
        let o = snap_step_at(&mut s, 6.0, 3.0, 2520);
        assert!(!early && !slid);
        assert!(o.place && !o.caught && (o.place_pos[0] - 100.0).abs() < 0.01 && s.snaps == 1);

        let mut s = State::default();
        let mut placed = false;
        let mut t = 1000u64;
        while t < 2000 {
            placed |= snap_step_at(&mut s, 6.0, 3.0, t).place;
            t += 33;
        }
        while t < 2300 {
            placed |= snap_step_at(&mut s, 2.0, 3.0, t).place;
            t += 33;
        }
        while t < 3300 {
            placed |= snap_step_at(&mut s, 6.0, 3.0, t).place;
            t += 33;
        }
        assert!(!placed);

        let mut s = State::default();
        let mut any = false;
        let mut t = 1000u64;
        while t < 6000 {
            any |= snap_step_at(&mut s, 3.0, 3.0, t).place;
            t += 33;
        }
        assert!(!any);

        let mut s = State::default();
        let mut s2 = State::default();
        let mut early = false;
        let mut near = false;
        let mut t = 1000u64;
        while t < 3950 {
            early |= snap_step_at(&mut s, 1.0, 0.0, t).place;
            near |= snap_step_at(&mut s2, 0.5, 0.0, t).place;
            t += 33;
        }
        let late = snap_step_at(&mut s, 1.0, 0.0, 4050).place;
        while t < 9000 {
            near |= snap_step_at(&mut s2, 0.5, 0.0, t).place;
            t += 33;
        }
        assert!(!early && late && !near);

        let mut s = State::default();
        let mut early = false;
        let mut t = 1000u64;
        while t < 1700 {
            early |= snap_step_at(&mut s, 4.5, 6.0, t).place;
            t += 33;
        }
        let o = snap_step_at(&mut s, 4.5, 6.0, 1790);
        assert!(!early && o.place && !o.caught);

        let mut s = State::default();
        let mut any = false;
        let mut t = 1000u64;
        while t < 6000 {
            any |= snap_step_at(&mut s, 4.5, 2.0, t).place;
            t += 33;
        }
        assert!(!any);
    }

    #[test]
    fn far_teleports_are_paced_and_immediate() {
        let mut k = Params::default();
        k.snap = true;
        k.catchup_rate = 3.0;
        k.lead_goal_min_m = 5.0;
        k.snap = false;
        let mut s = State::default();
        let tg = Target { pos: [100.0, 0.0, 0.0], ..Default::default() };
        let cur = [90.0, 0.0, 0.0];
        let mut placed = 0;
        let mut first = false;
        let mut t = 1000u64;
        while t < 2000 {
            let o = step(Mode::Lead, &k, &mut s, &tg, cur, [0.0; 3], t);
            if o.place {
                placed += 1;
            }
            if t == 1000 {
                first = o.place;
            }
            t += 33;
        }
        assert!(first && (3..=5).contains(&placed));

        let mut s = State::default();
        let k2 = Params::default();
        let tg = Target { pos: [100.0, 0.0, 0.0], vel: [4.0, 0.0, 0.0], gait: 2, ..Default::default() };
        assert!(step(Mode::Lead, &k2, &mut s, &tg, [91.0, 0.0, 0.0], [0.0; 3], 1000).place);
    }

    #[test]
    fn trim_moves_a_moving_copy_only_a_little() {
        let mut k = Params::default();
        k.catchup_rate = 3.0;
        k.trim_max_m = 0.05;
        let tg = Target { pos: [10.0, 0.0, 0.0], vel: [5.0, 0.0, 0.0], gait: 2, ..Default::default() };
        let cur = [9.4, 0.0, 0.0];
        let run_vel = [4.6, 0.0, 0.0];
        let still = [0.0; 3];
        let base = || {
            let mut b = State::default();
            b.last_issued = 1000;
            b.last_task = 1000;
            b.last_step = 1000;
            b.last_goal[0] = 30.0;
            b.last_blend = 2.0;
            b
        };
        let mut s = base();
        k.retask_turn_deg = 20.0;
        let o = step(Mode::Lead, &k, &mut s, &tg, cur, run_vel, 1033);
        assert!(o.place && o.caught && o.trim);
        let moved = ((o.place_pos[0] - cur[0]).powi(2) + (o.place_pos[1] - cur[1]).powi(2)).sqrt();
        assert!(moved > 0.0 && moved <= 0.05 + 1e-4);
        assert!(o.place_pos[0] > cur[0]);

        let mut s2 = base();
        let o = step(Mode::Lead, &k, &mut s2, &tg, cur, still, 1033);
        assert!(!o.trim);

        let mut off = k;
        off.trim_max_m = 0.0;
        let mut s3 = base();
        let o = step(Mode::Lead, &off, &mut s3, &tg, cur, run_vel, 1033);
        assert!(!o.trim && !o.place);

        let mut s4 = State::default();
        let o = step(Mode::Lead, &k, &mut s4, &tg, cur, run_vel, 1033);
        assert!(o.task && !o.trim);

        let mut s5 = base();
        let o = step(Mode::Lead, &k, &mut s5, &tg, [6.0, 0.0, 0.0], run_vel, 1033);
        assert!(o.place && o.caught && !o.trim);

        let mut s6 = base();
        let o = step(Mode::Lead, &k, &mut s6, &tg, [9.97, 0.0, 0.0], run_vel, 1033);
        assert!(!o.trim);
    }

    #[test]
    fn converge_gate_and_budget() {
        let cur = [0.0, 0.0, 5.0];
        let pose = [0.5, 0.0, 5.0];
        let out = stand_converge(cur, pose, 0.016).unwrap();
        assert!(out[0] > 0.0 && out[0] < 0.01 && out[2] == 5.0);
        assert!(stand_converge(cur, [0.05, 0.0, 5.0], 0.016).is_none());
        let far = stand_converge(cur, [40.0, 0.0, 5.0], 0.016).unwrap();
        assert!(far[0] < 0.01);
        assert!(stand_converge(cur, [f32::NAN, 0.0, 5.0], 0.016).is_none());
        assert!(stand_converge(cur, pose, 0.0).is_none());

        let mut turning = false;
        assert!(heading_gate(0.01, 0.0, &mut turning));
        assert!(!heading_gate(0.05, 6.0, &mut turning));
        assert!(heading_gate(0.15, 6.0, &mut turning) && turning);
        assert!(heading_gate(0.05, 6.0, &mut turning));
        assert!(!heading_gate(0.01, 6.0, &mut turning) && !turning);
        assert!(heading_gate(6.283_185_3 - 0.2, 6.0, &mut turning));

        let mut b = OrderBudget::default();
        b.reset(3);
        let mut got = 0;
        for _ in 0..5 {
            got += b.take() as i32;
        }
        assert!(got == 3 && b.deferred == 2);
        b.reset(3);
        assert!(b.take());
        b.reset(0);
        for _ in 0..100 {
            assert!(b.take());
        }
        assert_eq!(name(Mode::Task), "task");
        assert_eq!(name(Mode::Blend), "blend");
        assert_eq!(name(Mode::Set), "set");
        assert_eq!(name(Mode::Lead), "lead");
    }

    #[test]
    fn task_blend_and_lead_paths_behave_and_bound() {
        let k = Params::default();
        let tg = Target {
            pos: [10.0, 0.0, 1.0],
            vel: [4.0, 0.0, 0.0],
            gait: 2,
            have_ahead: true,
            ahead: [11.0, 0.0, 1.0],
            ..Default::default()
        };
        let mut s = State::default();
        let o = step(Mode::Task, &k, &mut s, &tg, [9.0, 0.0, 1.0], [0.0; 3], 1000);
        assert!(o.task && !o.place && o.blend == 2.0 && o.goal[0] > 10.0 && o.move_rate == 0.0);
        assert_eq!(o.arrive, 2.0);

        let mut s = State::default();
        let o = step(Mode::Blend, &k, &mut s, &tg, [9.0, 0.0, 1.0], [0.0, 0.0, 0.5], 1000);
        assert!(o.task && o.set_vel && o.vel[0] > 4.0 && o.vel[2] == 0.5 && !o.place);
        assert!((o.err - 1.0).abs() < 0.01);

        let mut s = State::default();
        let o = step(Mode::Blend, &k, &mut s, &tg, [8.4, 0.0, 1.0], [0.0; 3], 1000);
        assert!(o.place && (o.place_pos[0] - 8.64).abs() < 0.01 && (o.place_pos[2] - 1.0).abs() < 1e-6);

        let mut s = State::default();
        let still = Target { pos: [0.0, 0.0, 0.0], ..Default::default() };
        let o = step(Mode::Blend, &k, &mut s, &still, [0.5, 0.0, 0.0], [0.0; 3], 1000);
        assert!(o.stand && o.heading && !o.task);

        let mut k = Params::default();
        k.lead_goal_min_m = 5.0;
        k.blend_gain = 2.0;
        k.rate_cap = 1.15;
        let mut s = State::default();
        let tg = Target {
            pos: [10.0, 0.0, 1.0],
            vel: [4.0, 0.0, 0.0],
            gait: 2,
            have_ahead: true,
            ahead: [11.0, 0.0, 1.0],
            ..Default::default()
        };
        let o = step(Mode::Lead, &k, &mut s, &tg, [8.5, 0.0, 1.0], [3.0, 0.0, 0.0], 1000);
        assert!(o.task && o.arrive == 0.2);
        let gx = o.goal[0] - 8.5;
        let gy = o.goal[1];
        assert!((gx * gx + gy * gy).sqrt() >= 5.0 - 1e-3);
        assert!(o.move_rate > 1.0 && o.move_rate <= 1.15);
        assert!(o.move_blend >= 1.0 && o.move_blend <= 3.0);
        let o = step(Mode::Lead, &k, &mut s, &tg, [8.5, 0.0, 1.0], [3.0, 0.0, 0.0], 1033);
        assert!(o.move_blend >= 1.0 && o.move_blend <= 3.0);
        assert!(o.move_rate <= 1.15);

        let mut s = State::default();
        let o = step(Mode::Set, &k, &mut s, &tg, [0.0; 3], [0.0; 3], 1000);
        assert!(o.place && o.heading && o.place_pos == tg.pos && !o.task);
    }

    #[test]
    fn lead_catchup_retask_and_stopping() {
        let mut k = Params::default();
        k.catchup_rate = 1.5;
        k.retask_turn_deg = 12.0;
        let mut s = State::default();
        let tg = Target { pos: [10.0, 0.0, 0.0], vel: [4.0, 0.0, 0.0], gait: 2, ..Default::default() };
        let o0 = step(Mode::Lead, &k, &mut s, &tg, [7.0, 0.0, 0.0], [4.0, 0.0, 0.0], 1000);
        assert!(o0.task && !o0.place);
        let o1 = step(Mode::Lead, &k, &mut s, &tg, [7.0, 0.0, 0.0], [4.0, 0.0, 0.0], 1033);
        assert!(o1.place && o1.caught && !o1.trim);
        assert!(o1.place_pos[0] > 7.0 && o1.place_pos[0] < 8.0);
        assert!(!o1.task);
        let mut s2 = State::default();
        s2.last_issued = 1000;
        s2.last_blend = 2.0;
        s2.last_goal = [15.1, 0.0];
        let o2 = step(Mode::Lead, &k, &mut s2, &tg, [8.9, 0.1, 0.0], [4.0, 0.0, 0.0], 1033);
        assert!(!o2.task && s2.skipped == 1);

        let mut k = Params::default();
        k.retask_slow_share = 0.6;
        k.retask_turn_deg = 12.0;
        let mut s = State::default();
        s.last_issued = 1000;
        s.last_blend = 2.0;
        s.last_goal = [15.1, 0.0];
        s.own_speed = 1.0;
        let o = step(Mode::Lead, &k, &mut s, &tg, [8.9, 0.1, 0.0], [4.0, 0.0, 0.0], 1033);
        assert!(o.task && s.slow_retasks == 1);

        let mut k = Params::default();
        k.catchup_rate = 1.5;
        let mut s = State::default();
        s.last_step = 1000;
        let mut k2 = k;
        k2.catchup_moving_every = 4;
        let o = step(Mode::Lead, &k2, &mut s, &tg, [7.0, 0.0, 0.0], [4.0, 0.0, 0.0], 1000);
        assert!(o.task && !o.place);
        let o = step(Mode::Lead, &k2, &mut s, &tg, [7.0, 0.0, 0.0], [4.0, 0.0, 0.0], 1033);
        assert!(!o.place);
        let o = step(Mode::Lead, &k2, &mut s, &tg, [7.0, 0.0, 0.0], [4.0, 0.0, 0.0], 1066);
        assert!(!o.place);
        let o = step(Mode::Lead, &k2, &mut s, &tg, [7.0, 0.0, 0.0], [4.0, 0.0, 0.0], 1099);
        assert!(o.place && o.caught);

        let mut s = State::default();
        let still = Target { pos: [0.0, 0.0, 0.0], ..Default::default() };
        let o = step(Mode::Lead, &k, &mut s, &still, [0.5, 0.0, 0.0], [0.0; 3], 1000);
        assert!(o.stand && o.move_rate == 1.0);
        let o = step(Mode::Lead, &k, &mut s, &still, [0.5, 0.0, 0.0], [0.0; 3], 1016);
        assert!(!o.stand && !o.task);
    }
}
