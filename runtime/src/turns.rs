use crate::gait;

pub const K_ORDER_REST_MS: u64 = 60;
pub const K_CLOSE_GAIN: f32 = 0.6;
pub const K_SLOWEST: f32 = 0.35;
pub const K_PIVOT_S: f32 = 0.4;
pub const K_COAST_S: f32 = 0.25;
pub const K_LEAVE_GAP_M: f32 = 0.8;
pub const K_OVER_MPS: f32 = 0.3;
pub const K_KEEP_MPS: f32 = 0.5;

pub fn newest_leads(drawn: [f32; 2], newest: [f32; 2]) -> bool {
    let d = (drawn[0] * drawn[0] + drawn[1] * drawn[1]).sqrt();
    let n = (newest[0] * newest[0] + newest[1] * newest[1]).sqrt();
    n > 0.5 && d > 0.1 && (drawn[0] * newest[0] + drawn[1] * newest[1]) / (d * n) < 0.94
}

pub fn leaves_order(order: [f32; 2], newest: [f32; 2], order_age_ms: u64) -> bool {
    let n = (newest[0] * newest[0] + newest[1] * newest[1]).sqrt();
    order_age_ms >= K_ORDER_REST_MS
        && n > 0.5
        && (order[0] * newest[0] + order[1] * newest[1]) / n < 0.9
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Way {
    pub dir: [f32; 2],
    pub mps: f32,
    pub bends: bool,
}

impl Default for Way {
    fn default() -> Self {
        Way { dir: [0.0; 2], mps: 0.0, bends: false }
    }
}

pub fn way_to(off: [f32; 2], vel: [f32; 2]) -> Way {
    let mut w = Way::default();
    let v = (vel[0] * vel[0] + vel[1] * vel[1]).sqrt();
    if !(v > 0.5) {
        return w;
    }
    let x = vel[0] + K_CLOSE_GAIN * off[0];
    let y = vel[1] + K_CLOSE_GAIN * off[1];
    let l = (x * x + y * y).sqrt();
    let cap = if v < gait::K_RUN_MPS {
        gait::K_WALK_CATCH_FAR * v
    } else {
        1.4 * v + 1.0
    };
    w.mps = l.max(K_SLOWEST * v).min(cap);
    w.dir = [vel[0] / v, vel[1] / v];
    if l > K_SLOWEST * v {
        w.dir = [x / l, y / l];
        w.bends = (x * vel[0] + y * vel[1]) / (l * v) < 0.985;
    }
    w
}

pub fn short_of_corner(order: [f32; 2], off: [f32; 2], newest: [f32; 2], own_mps: f32) -> bool {
    let n = (newest[0] * newest[0] + newest[1] * newest[1]).sqrt();
    if !(n > 0.5) || !(own_mps > 0.5) {
        return false;
    }
    let x = newest[0] / n;
    let y = newest[1] / n;
    if x * order[0] + y * order[1] >= -0.17 {
        return false;
    }
    off[0] * x + off[1] * y + K_PIVOT_S * n + K_COAST_S * own_mps < K_LEAVE_GAP_M
}

pub fn walk_limit(mps: f32, behind_m: f32) -> f32 {
    (mps + if behind_m > 0.0 { 1.0 } else { 0.8 } * behind_m)
        .max(K_SLOWEST * mps)
        .min(2.2 * mps + 0.4)
}

pub fn slow_to(own_mps: f32, limit_mps: f32, goes_back: bool) -> f32 {
    if goes_back || !(own_mps > limit_mps + K_OVER_MPS) {
        return 1.0;
    }
    (limit_mps.max(K_KEEP_MPS) / own_mps).min(1.0)
}
