use crate::animsync::K_MIRROR_ID;
use crate::jitter;
use crate::own_state::flag_text;
use crate::playback::tdiff;
use crate::wire;

#[derive(Clone, Debug, PartialEq)]
pub struct MoveDiag {
    pub n: i32,
    pub places: i32,
    pub rate_n: i32,
    pub caught: i32,
    pub trimmed: i32,
    pub orders: i32,
    pub held: i32,
    pub slow_orders: i32,
    pub behind_sum: f64,
    pub beside_sum: f64,
    pub rate_sum: f64,
    pub blend_n: i32,
    pub blend_sum: f64,
    pub held_base: i32,
    pub slow_base: i32,
}

impl Default for MoveDiag {
    fn default() -> Self {
        MoveDiag {
            n: 0,
            places: 0,
            rate_n: 0,
            caught: 0,
            trimmed: 0,
            orders: 0,
            held: 0,
            slow_orders: 0,
            behind_sum: 0.0,
            beside_sum: 0.0,
            rate_sum: 0.0,
            blend_n: 0,
            blend_sum: 0.0,
            held_base: -1,
            slow_base: -1,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NetStats {
    pub poses: i32,
    pub gaps: i32,
    pub gap_max: i32,
    pub events: i32,
    pub events_late: i32,
    pub event_late_max: i32,
    pub events_dropped: i32,
    pub event_late_sum: f64,
    pub motions: i32,
    pub motion_early_sum: f64,
    pub behind_min: i32,
    pub behind_max: i32,
    pub frames: i32,
    pub starved: i32,
}

impl Default for NetStats {
    fn default() -> NetStats {
        NetStats {
            poses: 0,
            gaps: 0,
            gap_max: 0,
            events: 0,
            events_late: 0,
            event_late_max: 0,
            events_dropped: 0,
            event_late_sum: 0.0,
            motions: 0,
            motion_early_sum: 0.0,
            behind_min: 1 << 30,
            behind_max: 0,
            frames: 0,
            starved: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DiagRemote {
    pub id: u16,
    pub name: String,
    pub owner: u16,
    pub kind: u8,
    pub local_clock: bool,
    pub stale: bool,
    pub spawned: bool,
    pub ped: u64,
    pub veh_net: u16,
    pub seat: i32,
    pub state: String,
    pub interval_ms: i32,
    pub interval_extra: i32,
    pub last_err: f32,
    pub last_data: u64,
    pub sample_times: Vec<u32>,
    pub render_time: u32,
    pub last_motion: [f32; 3],
    pub last_flags: u8,
    pub follow_snaps: i32,
    pub ps_given: i32,
    pub ps_kept: i32,
    pub ps_dead: i32,
    pub ps_why: [i32; 7],
    pub ps_reset: [i32; 3],
    pub ps_at: u64,
    pub ps_dir: [f32; 2],
    pub ps_target: [f32; 2],
    pub ps_mbr: f32,
    pub diag_move: MoveDiag,
    pub diag_frames: i32,
    pub diag_err_sum: f64,
    pub diag_err_max: f64,
    pub diag_prev: [f32; 3],
    pub diag_last: u64,
    pub starved: i32,
    pub net: NetStats,
}

impl DiagRemote {
    pub fn new(id: u16, kind: u8) -> DiagRemote {
        DiagRemote {
            id,
            name: String::new(),
            owner: 0,
            kind,
            local_clock: false,
            stale: false,
            spawned: false,
            ped: 0,
            veh_net: 0,
            seat: 0,
            state: String::new(),
            interval_ms: 50,
            interval_extra: 0,
            last_err: 0.0,
            last_data: 0,
            sample_times: Vec::new(),
            render_time: 0,
            last_motion: [0.0; 3],
            last_flags: 0,
            follow_snaps: 0,
            ps_given: 0,
            ps_kept: 0,
            ps_dead: 0,
            ps_why: [0; 7],
            ps_reset: [0; 3],
            ps_at: 0,
            ps_dir: [0.0; 2],
            ps_target: [0.0; 2],
            ps_mbr: -1.0,
            diag_move: MoveDiag::default(),
            diag_frames: 0,
            diag_err_sum: 0.0,
            diag_err_max: 0.0,
            diag_prev: [0.0; 3],
            diag_last: 0,
            starved: 0,
            net: NetStats::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NetDiag {
    pub sent: u32,
    pub got: u32,
    pub sent_bytes: u64,
    pub got_bytes: u64,
    pub resent: u32,
    pub resend_after: u64,
    pub pending: usize,
    pub recv_stalls: u32,
    pub recv_stall_sum: u64,
    pub recv_stall_max: u64,
    pub held_since: u64,
    pub rtt_ms: i32,
    pub clock_have: bool,
    pub clock_offset: i64,
}

impl Default for NetDiag {
    fn default() -> NetDiag {
        NetDiag {
            sent: 0,
            got: 0,
            sent_bytes: 0,
            got_bytes: 0,
            resent: 0,
            resend_after: 0,
            pending: 0,
            recv_stalls: 0,
            recv_stall_sum: 0,
            recv_stall_max: 0,
            held_since: 0,
            rtt_ms: -1,
            clock_have: false,
            clock_offset: 0,
        }
    }
}

pub trait Host {
    fn log(&mut self, line: String);
    fn chat_note(&mut self, tag: &str, text: &str);
    fn my_id(&mut self) -> i32;
    fn sync_log(&mut self) -> bool;
    fn adaptive_delay(&mut self) -> bool;
    fn mirror_delay_ms(&mut self) -> i32;
    fn pose_ms(&mut self) -> i32;
    fn jitter_interval_ms(&mut self) -> i32;
    fn lateness_pct(&mut self, owner: u16, q: f32) -> Option<i32>;
    fn diag_remotes(&mut self) -> Vec<DiagRemote>;
    fn store_diag(&mut self, rm: DiagRemote);
    fn me_valid(&mut self, me: u64) -> bool;
    fn entity_coords(&mut self, e: u64) -> [f32; 3];
    fn in_any_vehicle(&mut self, ped: u64) -> bool;
    fn last_local_flags(&mut self) -> u8;
    fn announce_line(&mut self, me: u64) -> String;
    fn entity_exists(&mut self, e: u64) -> bool;
    fn height_above_ground(&mut self, e: u64, flag: bool) -> f32;
    fn render_time(&mut self, id: u16, now: u64) -> u32;
    fn pose_at(&mut self, id: u16, t: u32) -> Option<([f32; 3], [f32; 3], u8)>;
    fn shared_now(&mut self, now: u64) -> u32;
    fn net_diag(&mut self) -> NetDiag;
    fn reset_net_diag(&mut self);
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiagState {
    pub last: u64,
    pub sync_last: u64,
    pub me_last: u64,
    pub me_prev: [u32; 3],
    pub resent_seen: u32,
}

impl DiagState {
    pub fn new() -> DiagState {
        DiagState::default()
    }
}

fn interval_extra(rm: &DiagRemote, jitter_interval_ms: i32) -> i32 {
    (rm.interval_ms - jitter_interval_ms).clamp(0, 200)
}

fn sender_interval_ms(rm: &DiagRemote) -> i32 {
    let times = &rm.sample_times;
    let start = times.len().saturating_sub(24);
    jitter::sender_interval(&times[start..])
}

pub fn move_text(rm: &DiagRemote) -> String {
    let m = &rm.diag_move;
    if m.n == 0 {
        return String::new();
    }
    let rate = if m.rate_n != 0 {
        m.rate_sum / f64::from(m.rate_n)
    } else {
        0.0
    };
    let blend = if m.blend_n != 0 {
        m.blend_sum / f64::from(m.blend_n)
    } else {
        0.0
    };
    format!(
        " | moving: {:.2} m behind, {:.2} m beside, placed {}, caught up {} frames, trimmed {}, rate {:.2}, orders {} ({} held back, {} as it went slow), pace {:.2} | straight {} given {} kept {} dead, snaps {} | renew first/3s/turn/near/off/dead/gait {}/{}/{}/{}/{}/{}/{}, forgot stop/place/stand {}/{}/{}",
        m.behind_sum / f64::from(m.n),
        m.beside_sum / f64::from(m.n),
        m.places,
        m.caught,
        m.trimmed,
        rate,
        m.orders,
        m.held,
        m.slow_orders,
        blend,
        rm.ps_given,
        rm.ps_kept,
        rm.ps_dead,
        rm.follow_snaps,
        rm.ps_why[0],
        rm.ps_why[1],
        rm.ps_why[2],
        rm.ps_why[3],
        rm.ps_why[4],
        rm.ps_why[5],
        rm.ps_why[6],
        rm.ps_reset[0],
        rm.ps_reset[1],
        rm.ps_reset[2]
    )
}

pub fn sync_line<H: Host>(host: &mut H, state: &mut DiagState, now: u64) {
    if state.sync_last == 0 {
        state.sync_last = now;
    }
    if !host.sync_log() || now.wrapping_sub(state.sync_last) < 10000 {
        return;
    }
    let secs = now.wrapping_sub(state.sync_last) as f64 / 1000.0;
    state.sync_last = now;
    let mut people_n = 0i64;
    let mut people_poses = 0i64;
    let mut people_gaps = 0i64;
    let mut people_gap_max = 0i32;
    let mut people_frames = 0i64;
    let mut people_starved = 0i64;
    let mut people_interval = 0i64;
    let mut remotes = host.diag_remotes();
    for rm in remotes.iter_mut() {
        if rm.id == K_MIRROR_ID || rm.local_clock || rm.kind == wire::ENTITY_VEHICLE || rm.stale {
            continue;
        }
        if rm.kind == wire::ENTITY_PED {
            let s = &rm.net;
            people_n += 1;
            people_poses += i64::from(s.poses);
            people_gaps += i64::from(s.gaps);
            people_gap_max = people_gap_max.max(s.gap_max);
            people_frames += i64::from(s.frames);
            people_starved += i64::from(s.starved);
            people_interval += i64::from(rm.interval_ms);
            rm.net = NetStats::default();
            continue;
        }
        let p50 = host.lateness_pct(rm.owner, 0.5);
        let p90 = host.lateness_pct(rm.owner, 0.9);
        let late = match p50 {
            Some(p50) => format!("late p50 {} p90 {} ms", p50, p90.unwrap_or(i32::MIN)),
            None => "late -".to_string(),
        };
        let interval_used = if host.adaptive_delay() {
            sender_interval_ms(rm)
        } else {
            host.pose_ms() + interval_extra(rm, host.jitter_interval_ms())
        };
        let s = rm.net.clone();
        let poses_per_sec = f64::from(s.poses) / secs;
        let behind_min = if s.frames != 0 { s.behind_min } else { 0 };
        let starved_pct = if s.frames != 0 {
            s.starved * 100 / s.frames
        } else {
            0
        };
        let avg_late = if s.events_late != 0 {
            s.event_late_sum / f64::from(s.events_late)
        } else {
            0.0
        };
        let avg_early = if s.motions != 0 {
            s.motion_early_sum / f64::from(s.motions)
        } else {
            0.0
        };
        host.log(format!(
            "sync: player {} ({}): {:.1} poses/s every {} ms, {} gaps lost poses (longest {} ms) | {}, drawn {}-{} ms behind (its interval taken as {} ms), {}% of frames past its newest pose | events {}, {} came after their moment (avg {:.0}, max {} ms), {} dropped | motion {}, came {:.0} ms before their moment",
            rm.id,
            rm.name,
            poses_per_sec,
            rm.interval_ms,
            s.gaps,
            s.gap_max,
            late,
            behind_min,
            s.behind_max,
            interval_used,
            starved_pct,
            s.events,
            s.events_late,
            avg_late,
            s.event_late_max,
            s.events_dropped,
            s.motions,
            avg_early
        ));
        rm.net = NetStats::default();
    }
    for rm in remotes {
        host.store_diag(rm);
    }
    if people_n != 0 {
        let each = people_poses as f64 / secs / people_n as f64;
        let interval = people_interval / people_n;
        let starved_pct = if people_frames != 0 {
            people_starved * 100 / people_frames
        } else {
            0
        };
        host.log(format!(
            "sync: {} shared people: {:.1} poses/s each, every {} ms on average, {} gaps lost poses (longest {} ms), {}% of frames past their newest pose",
            people_n, each, interval, people_gaps, people_gap_max, starved_pct
        ));
    }
}

pub fn diag_frame<H: Host>(host: &mut H, state: &mut DiagState, me: u64, now: u64) {
    let mut remotes = host.diag_remotes();
    for rm in remotes.iter_mut() {
        if rm.id == K_MIRROR_ID || !rm.spawned || rm.sample_times.is_empty() {
            continue;
        }
        rm.diag_frames += 1;
        rm.diag_err_sum += f64::from(rm.last_err);
        if f64::from(rm.last_err) > rm.diag_err_max {
            rm.diag_err_max = f64::from(rm.last_err);
        }
        let render_t = host.render_time(rm.id, now);
        let newest = *rm.sample_times.last().unwrap_or(&0);
        let past = tdiff(render_t, newest) > 0;
        if past {
            rm.starved += 1;
        }
        if !rm.local_clock {
            rm.net.frames += 1;
            if past {
                rm.net.starved += 1;
            }
            let behind = tdiff(host.shared_now(now), render_t);
            if behind < rm.net.behind_min {
                rm.net.behind_min = behind;
            }
            if behind > rm.net.behind_max {
                rm.net.behind_max = behind;
            }
        }
    }
    for rm in remotes {
        host.store_diag(rm);
    }
    sync_line(host, state, now);
    if now.wrapping_sub(state.last) < 1000 {
        return;
    }
    let dt = if state.last != 0 {
        now.wrapping_sub(state.last) as f32 / 1000.0
    } else {
        1.0
    };
    state.last = now;
    let tenth = now.wrapping_sub(state.me_last) >= 10000;
    if host.me_valid(me) {
        let at = host.entity_coords(me);
        let prev = [
            f32::from_bits(state.me_prev[0]),
            f32::from_bits(state.me_prev[1]),
            f32::from_bits(state.me_prev[2]),
        ];
        let vx = (at[0] - prev[0]) / dt;
        let vy = (at[1] - prev[1]) / dt;
        let sp = (vx * vx + vy * vy).sqrt();
        let in_car = host.in_any_vehicle(me);
        if sp > 0.3 || in_car || tenth {
            let flags = host.last_local_flags();
            let announce = host.announce_line(me);
            let shown_sp = if sp > 200.0 { 0.0 } else { sp };
            host.log(format!(
                "me: at {:.1} {:.1} {:.1}, {:.1} m/s, {} | {}",
                at[0],
                at[1],
                at[2],
                shown_sp,
                flag_text(flags),
                announce
            ));
        }
        state.me_prev = [at[0].to_bits(), at[1].to_bits(), at[2].to_bits()];
    }
    let mut remotes = host.diag_remotes();
    for rm in remotes.iter_mut() {
        if rm.id == K_MIRROR_ID || rm.kind == wire::ENTITY_VEHICLE || rm.kind == wire::ENTITY_PED {
            continue;
        }
        let render_t = host.render_time(rm.id, now);
        let have = host.pose_at(rm.id, render_t);
        let mut shown = -1.0f32;
        let mut agl = -1.0f32;
        if rm.spawned && host.entity_exists(rm.ped) {
            let c = host.entity_coords(rm.ped);
            if rm.diag_last != 0 {
                shown = ((c[0] - rm.diag_prev[0]) * (c[0] - rm.diag_prev[0])
                    + (c[1] - rm.diag_prev[1]) * (c[1] - rm.diag_prev[1]))
                    .sqrt()
                    / dt;
            }
            rm.diag_prev = c;
            rm.diag_last = now;
            agl = host.height_above_ground(rm.ped, false);
        }
        let sent = match &have {
            Some((_, vel, _)) => (vel[0] * vel[0] + vel[1] * vel[1]).sqrt(),
            None => 0.0,
        };
        let busy = sent > 0.3 || rm.diag_err_max > 0.5 || rm.starved != 0 || !rm.spawned || rm.veh_net != 0;
        if busy || tenth {
            let state_str = rm.state.clone();
            let name = rm.name.clone();
            let err_avg = if rm.diag_frames != 0 {
                rm.diag_err_sum / f64::from(rm.diag_frames)
            } else {
                0.0
            };
            let sent_flags = match &have {
                Some((_, _, flags)) => flag_text(*flags),
                None => "-".to_string(),
            };
            let shown_speed = if shown > 200.0 { 0.0 } else { shown };
            let age: i64 = if rm.last_data != 0 {
                now.wrapping_sub(rm.last_data) as i64
            } else {
                -1
            };
            let behind = if rm.local_clock {
                host.mirror_delay_ms() 
            } else {
                tdiff(host.shared_now(now), host.render_time(rm.id, now))
            };
            let car = if rm.veh_net != 0 {
                format!(", in car #{} seat {}", rm.veh_net, rm.seat)
            } else {
                String::new()
            };
            let moving = move_text(rm);
            host.log(format!(
                "ent {} ({}): {} | off {:.2} m (max {:.2}), {:.2} m above our ground | sent {:.1} m/s {}, shown {:.1} m/s | {} of {} frames past its newest pose | newest data {} ms old, drawn {} ms behind{}{}",
                rm.id,
                name,
                state_str,
                err_avg,
                rm.diag_err_max,
                agl,
                sent,
                sent_flags,
                shown_speed,
                rm.starved,
                rm.diag_frames,
                age,
                behind,
                car,
                moving
            ));
        }
        rm.diag_move = MoveDiag::default();
        rm.diag_frames = 0;
        rm.starved = 0;
        rm.diag_err_sum = 0.0;
        rm.diag_err_max = 0.0;
    }
    for rm in remotes {
        host.store_diag(rm);
    }
    if host.my_id() >= 0 {
        let net = host.net_diag();
        let resent = net.resent.wrapping_sub(state.resent_seen);
        state.resent_seen = net.resent;
        if net.got != 0 || net.sent != 0 {
            let held_now = if net.held_since != 0 {
                ", one waiting now"
            } else {
                ""
            };
            let stall_avg = if net.recv_stalls != 0 {
                net.recv_stall_sum / u64::from(net.recv_stalls)
            } else {
                0
            };
            host.log(format!(
                "net: sent {} ({} B), got {} ({} B) | reliable: {} waiting, {} sent again, resend after {} ms; in: held back {} times (avg {}, max {} ms){} | ping {} ms | clock {} {} ms",
                net.sent,
                net.sent_bytes,
                net.got,
                net.got_bytes,
                net.pending,
                resent,
                net.resend_after,
                net.recv_stalls,
                stall_avg,
                net.recv_stall_max,
                held_now,
                net.rtt_ms,
                if net.clock_have { "offset" } else { "not synced" },
                net.clock_offset
            ));
        }
        host.reset_net_diag();
    }
    if tenth {
        state.me_last = now;
    }
}

pub fn mark_command(line: &str) -> Option<String> {
    if !line.starts_with("mark") && !line.starts_with("/mark") {
        return None;
    }
    let at = if line.starts_with('/') { 5 } else { 4 };
    let bytes = line.as_bytes();
    if bytes.len() > at && bytes[at] != b' ' {
        return None;
    }
    Some(if line.len() > at + 1 {
        line[at + 1..].to_string()
    } else {
        "(no text)".to_string()
    })
}

pub fn mark_step<H: Host>(
    host: &mut H,
    ask: &mut String,
    me: u64,
    log_name: &str,
    remotes: usize,
) {
    if ask.is_empty() {
        return;
    }
    let at = if host.me_valid(me) {
        host.entity_coords(me)
    } else {
        [0.0, 0.0, 0.0]
    };
    host.log(format!(
        "MARK: {} | at {:.1} {:.1} {:.1} | {} remotes",
        ask, at[0], at[1], at[2], remotes
    ));
    host.chat_note("mark", &format!("noted in {}: {}", log_name, ask));
    ask.clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    struct Mock {
        logs: Vec<String>,
        notes: Vec<(String, String)>,
        my_id: i32,
        sync_log_on: bool,
        adaptive: bool,
        mirror_ms: i32,
        pose_ms_value: i32,
        jitter_interval: i32,
        lateness: BTreeMap<(u16, u8), i32>,
        remotes: BTreeMap<u16, DiagRemote>,
        me_valid: bool,
        coords: BTreeMap<u64, [f32; 3]>,
        in_veh: bool,
        flags: u8,
        announce: String,
        exists: BTreeMap<u64, bool>,
        heights: BTreeMap<u64, f32>,
        shared_shift: u32,
        render_shift: u32,
        poses: BTreeMap<u16, Option<([f32; 3], [f32; 3], u8)>>,
        net: NetDiag,
        net_resets: i32,
        shared_calls: u32,
        render_calls: Vec<u16>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                logs: Vec::new(),
                notes: Vec::new(),
                my_id: 7,
                sync_log_on: true,
                adaptive: true,
                mirror_ms: 1500,
                pose_ms_value: 50,
                jitter_interval: 50,
                lateness: BTreeMap::new(),
                remotes: BTreeMap::new(),
                me_valid: true,
                coords: BTreeMap::new(),
                in_veh: false,
                flags: 1,
                announce: "me #7: on foot".to_string(),
                exists: BTreeMap::new(),
                heights: BTreeMap::new(),
                shared_shift: 0,
                render_shift: 0,
                poses: BTreeMap::new(),
                net: NetDiag::default(),
                net_resets: 0,
                shared_calls: 0,
                render_calls: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn chat_note(&mut self, tag: &str, text: &str) {
            self.notes.push((tag.to_string(), text.to_string()));
        }
        fn my_id(&mut self) -> i32 {
            self.my_id
        }
        fn sync_log(&mut self) -> bool {
            self.sync_log_on
        }
        fn adaptive_delay(&mut self) -> bool {
            self.adaptive
        }
        fn mirror_delay_ms(&mut self) -> i32 {
            self.mirror_ms
        }
        fn pose_ms(&mut self) -> i32 {
            self.pose_ms_value
        }
        fn jitter_interval_ms(&mut self) -> i32 {
            self.jitter_interval
        }
        fn lateness_pct(&mut self, owner: u16, q: f32) -> Option<i32> {
            let key = if q >= 0.9 { 9 } else { 5 };
            self.lateness.get(&(owner, key)).copied()
        }
        fn diag_remotes(&mut self) -> Vec<DiagRemote> {
            self.remotes.values().cloned().collect()
        }
        fn store_diag(&mut self, rm: DiagRemote) {
            self.remotes.insert(rm.id, rm);
        }
        fn me_valid(&mut self, _me: u64) -> bool {
            self.me_valid
        }
        fn entity_coords(&mut self, e: u64) -> [f32; 3] {
            self.coords.get(&e).copied().unwrap_or([0.0; 3])
        }
        fn in_any_vehicle(&mut self, _ped: u64) -> bool {
            self.in_veh
        }
        fn last_local_flags(&mut self) -> u8 {
            self.flags
        }
        fn announce_line(&mut self, _me: u64) -> String {
            self.announce.clone()
        }
        fn entity_exists(&mut self, e: u64) -> bool {
            self.exists.get(&e).copied().unwrap_or(false)
        }
        fn height_above_ground(&mut self, e: u64, _flag: bool) -> f32 {
            self.heights.get(&e).copied().unwrap_or(0.0)
        }
        fn render_time(&mut self, id: u16, now: u64) -> u32 {
            self.render_calls.push(id);
            now.wrapping_sub(u64::from(self.render_shift)) as u32
        }
        fn pose_at(&mut self, id: u16, _t: u32) -> Option<([f32; 3], [f32; 3], u8)> {
            self.poses.get(&id).copied().flatten()
        }
        fn shared_now(&mut self, now: u64) -> u32 {
            self.shared_calls += 1;
            now.wrapping_add(u64::from(self.shared_shift)) as u32
        }
        fn net_diag(&mut self) -> NetDiag {
            self.net.clone()
        }
        fn reset_net_diag(&mut self) {
            self.net_resets += 1;
            self.net.sent = 0;
            self.net.got = 0;
            self.net.sent_bytes = 0;
            self.net.got_bytes = 0;
            self.net.recv_stalls = 0;
            self.net.recv_stall_sum = 0;
            self.net.recv_stall_max = 0;
        }
    }

    fn vehicle(id: u16) -> DiagRemote {
        let mut rm = DiagRemote::new(id, wire::ENTITY_VEHICLE);
        rm.name = format!("p{}", id);
        rm.owner = 3;
        rm.interval_ms = 33;
        rm.sample_times.push(100);
        rm
    }

    #[test]
    fn move_text_is_empty_at_zero_samples_and_formats_all_averages() {
        let mut rm = DiagRemote::new(1, wire::ENTITY_PLAYER);
        assert_eq!(move_text(&rm), "");
        rm.diag_move = MoveDiag {
            n: 4,
            places: 2,
            rate_n: 2,
            caught: 3,
            trimmed: 1,
            orders: 5,
            held: 1,
            slow_orders: 2,
            behind_sum: 4.8,
            beside_sum: 1.2,
            rate_sum: 2.7,
            blend_n: 0,
            blend_sum: 9.0,
            held_base: -1,
            slow_base: -1,
        };
        rm.ps_given = 5;
        rm.ps_kept = 4;
        rm.ps_dead = 1;
        rm.ps_why = [1, 2, 3, 4, 5, 6, 7];
        rm.ps_reset = [8, 9, 10];
        rm.follow_snaps = 11;
        assert_eq!(
            move_text(&rm),
            " | moving: 1.20 m behind, 0.30 m beside, placed 2, caught up 3 frames, trimmed 1, rate 1.35, orders 5 (1 held back, 2 as it went slow), pace 0.00 | straight 5 given 4 kept 1 dead, snaps 11 | renew first/3s/turn/near/off/dead/gait 1/2/3/4/5/6/7, forgot stop/place/stand 8/9/10"
        );
        rm.diag_move.blend_n = 1;
        assert!(move_text(&rm).contains("pace 9.00 |"));
    }

    #[test]
    fn mark_command_parses_prefix_space_and_text() {
        assert_eq!(mark_command("marks"), None);
        assert_eq!(mark_command("markx hi"), None);
        assert_eq!(mark_command("/markx hi"), None);
        assert_eq!(mark_command("mark"), Some("(no text)".to_string()));
        assert_eq!(mark_command("/mark"), Some("(no text)".to_string()));
        assert_eq!(mark_command("mark "), Some("(no text)".to_string()));
        assert_eq!(mark_command("/mark hi there"), Some("hi there".to_string()));
        assert_eq!(mark_command("markhi"), None);
    }

    #[test]
    fn mark_step_logs_at_position_and_clears_ask() {
        let mut h = Mock::new();
        let mut ask = String::new();
        mark_step(&mut h, &mut ask, 50, "log.txt", 3);
        assert!(h.logs.is_empty());
        ask = "car floats".to_string();
        h.coords.insert(50, [1.25, -2.5, 3.0]);
        mark_step(&mut h, &mut ask, 50, "log.txt", 4);
        assert_eq!(
            h.logs,
            vec!["MARK: car floats | at 1.2 -2.5 3.0 | 4 remotes"]
        );
        assert_eq!(
            h.notes,
            vec![(
                "mark".to_string(),
                "noted in log.txt: car floats".to_string()
            )]
        );
        assert!(ask.is_empty());
        h.logs.clear();
        mark_step(&mut h, &mut ask, 50, "log.txt", 4);
        assert!(h.logs.is_empty());

        let mut h = Mock::new();
        h.me_valid = false;
        let mut ask = "x".to_string();
        mark_step(&mut h, &mut ask, 50, "l", 0);
        assert_eq!(h.logs, vec!["MARK: x | at 0.0 0.0 0.0 | 0 remotes"]);
    }

    #[test]
    fn sync_line_waits_ten_seconds_then_logs_people_and_player() {
        let mut h = Mock::new();
        let mut s = DiagState::new();
        sync_line(&mut h, &mut s, 500);
        assert_eq!(s.sync_last, 500);
        assert!(h.logs.is_empty());
        sync_line(&mut h, &mut s, 10499);
        assert!(h.logs.is_empty());
        sync_line(&mut h, &mut s, 10500);
        assert!(h.logs.is_empty());
        assert_eq!(s.sync_last, 10500);

        let mut ped = DiagRemote::new(2, wire::ENTITY_PED);
        ped.interval_ms = 40;
        ped.net.poses = 20;
        ped.net.gaps = 1;
        ped.net.gap_max = 80;
        ped.net.frames = 4;
        ped.net.starved = 1;
        h.remotes.insert(2, ped);
        let mut veh = vehicle(3);
        veh.kind = wire::ENTITY_PLAYER;
        veh.sample_times = vec![100, 133, 166, 200, 233, 266, 300];
        veh.net.poses = 30;
        veh.net.gaps = 2;
        veh.net.gap_max = 120;
        veh.net.frames = 10;
        veh.net.starved = 2;
        veh.net.behind_min = 90;
        veh.net.behind_max = 210;
        veh.net.events = 4;
        veh.net.events_late = 2;
        veh.net.event_late_sum = 300.0;
        veh.net.event_late_max = 200;
        veh.net.events_dropped = 1;
        veh.net.motions = 2;
        veh.net.motion_early_sum = 100.0;
        h.remotes.insert(3, veh);
        h.lateness.insert((3, 5), 42);
        h.lateness.insert((3, 9), 99);
        sync_line(&mut h, &mut s, 20500);
        assert_eq!(s.sync_last, 20500);
        assert_eq!(h.logs.len(), 2);
        assert_eq!(
            h.logs[0],
            "sync: player 3 (p3): 3.0 poses/s every 33 ms, 2 gaps lost poses (longest 120 ms) | late p50 42 p90 99 ms, drawn 90-210 ms behind (its interval taken as 33 ms), 20% of frames past its newest pose | events 4, 2 came after their moment (avg 150, max 200 ms), 1 dropped | motion 2, came 50 ms before their moment"
        );
        assert_eq!(
            h.logs[1],
            "sync: 1 shared people: 2.0 poses/s each, every 40 ms on average, 1 gaps lost poses (longest 80 ms), 25% of frames past their newest pose"
        );
        assert_eq!(h.remotes[&3].net, NetStats::default());
        assert_eq!(h.remotes[&2].net, NetStats::default());

        h.logs.clear();
        h.remotes.clear();
        let mut veh = vehicle(4);
        veh.kind = wire::ENTITY_PLAYER;
        veh.interval_ms = 70;
        veh.net.frames = 0;
        veh.net.poses = 5;
        h.remotes.insert(4, veh);
        h.adaptive = false;
        h.jitter_interval = 50;
        h.sync_log_on = false;
        sync_line(&mut h, &mut s, 30500);
        assert!(h.logs.is_empty());
        assert_eq!(s.sync_last, 20500);
        h.sync_log_on = true;
        sync_line(&mut h, &mut s, 30500);
        assert_eq!(
            h.logs[0],
            "sync: player 4 (p4): 0.5 poses/s every 70 ms, 0 gaps lost poses (longest 0 ms) | late p50 42 p90 99 ms, drawn 0-0 ms behind (its interval taken as 70 ms), 0% of frames past its newest pose | events 0, 0 came after their moment (avg 0, max 0 ms), 0 dropped | motion 0, came 0 ms before their moment"
        );
    }

    #[test]
    fn diag_frame_skips_unspawned_and_accumulates_past_starved_and_net_stats() {
        let mut h = Mock::new();
        let mut s = DiagState::new();
        let mut rm = DiagRemote::new(5, wire::ENTITY_PLAYER);
        h.remotes.insert(5, rm.clone());
        diag_frame(&mut h, &mut s, 50, 1000);
        assert_eq!(h.logs.len(), 1);
        assert_eq!(s.last, 1000);
        h.logs.clear();
        assert_eq!(h.remotes[&5].diag_frames, 0);

        rm.spawned = true;
        rm.sample_times = vec![900, 950];
        rm.last_err = 0.25;
        h.render_shift = 20;
        h.remotes.insert(5, rm);
        diag_frame(&mut h, &mut s, 50, 1000);
        let got = &h.remotes[&5];
        assert_eq!(got.diag_frames, 1);
        assert!(got.diag_err_sum == 0.25);
        assert_eq!(got.starved, 1);
        assert_eq!(got.net.frames, 1);
        assert_eq!(got.net.starved, 1);
        assert_eq!(got.net.behind_min, 20);
        assert_eq!(got.net.behind_max, 20);
        assert_eq!(h.shared_calls, 2);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn diag_frame_logs_me_ent_and_net_once_per_second_with_resets() {
        let mut h = Mock::new();
        let mut s = DiagState::new();
        h.coords.insert(50, [1.0, 2.0, 3.0]);
        let mut rm = DiagRemote::new(20, wire::ENTITY_PLAYER);
        rm.name = "bob".to_string();
        rm.owner = 3;
        rm.spawned = true;
        rm.ped = 200;
        rm.state = "made".to_string();
        rm.last_err = 1.5;
        rm.last_data = 500;
        rm.sample_times = vec![400, 450, 500];
        rm.interval_ms = 50;
        rm.diag_frames = 2;
        rm.diag_err_sum = 1.0;
        rm.diag_prev = [1.0, 2.0, 0.0];
        rm.diag_last = 500;
        rm.starved = 1;
        rm.follow_snaps = 3;
        rm.ps_why = [1, 0, 0, 0, 0, 0, 0];
        rm.diag_move.n = 2;
        rm.diag_move.behind_sum = 2.0;
        rm.diag_move.beside_sum = 0.5;
        h.remotes.insert(20, rm);
        let mut car = vehicle(21);
        car.spawned = true;
        car.ped = 300;
        h.remotes.insert(21, car);
        h.exists.insert(200, true);
        h.exists.insert(300, false);
        h.coords.insert(200, [4.0, 6.0, 3.0]);
        h.heights.insert(200, 0.75);
        h.render_shift = 100;
        h.poses.insert(20, Some(([0.0; 3], [3.0, 4.0, 0.0], 2)));
        h.net = NetDiag {
            sent: 10,
            got: 20,
            sent_bytes: 1000,
            got_bytes: 2000,
            resent: 5,
            resend_after: 120,
            pending: 2,
            recv_stalls: 2,
            recv_stall_sum: 30,
            recv_stall_max: 25,
            held_since: 99,
            rtt_ms: 44,
            clock_have: true,
            clock_offset: -123,
        };
        h.lateness.insert((3, 5), 42);
        h.lateness.insert((3, 9), 99);
        s.last = 1000;
        s.me_last = 0;
        s.sync_last = 1000;
        diag_frame(&mut h, &mut s, 50, 2000);
        assert_eq!(h.remotes[&20].net.frames, 1);
        assert_eq!(h.remotes[&20].net.starved, 1);
        assert_eq!(h.remotes[&20].net.behind_min, 100);
        assert_eq!(h.remotes[&20].net.behind_max, 100);
        assert_eq!(h.shared_calls, 3);
        assert_eq!(s.last, 2000);
        assert_eq!(s.me_last, 0);
        assert_eq!(h.logs.len(), 3);
        assert_eq!(
            h.logs[1],
            "ent 20 (bob): made | off 0.83 m (max 1.50), 0.75 m above our ground | sent 5.0 m/s run, shown 5.0 m/s | 2 of 3 frames past its newest pose | newest data 1500 ms old, drawn 100 ms behind | moving: 1.00 m behind, 0.25 m beside, placed 0, caught up 0 frames, trimmed 0, rate 0.00, orders 0 (0 held back, 0 as it went slow), pace 0.00 | straight 0 given 0 kept 0 dead, snaps 3 | renew first/3s/turn/near/off/dead/gait 1/0/0/0/0/0/0, forgot stop/place/stand 0/0/0"
        );
        assert_eq!(
            h.logs[2],
            "net: sent 10 (1000 B), got 20 (2000 B) | reliable: 2 waiting, 5 sent again, resend after 120 ms; in: held back 2 times (avg 15, max 25 ms), one waiting now | ping 44 ms | clock offset -123 ms"
        );
        h.logs.clear();

        h.remotes.get_mut(&20).unwrap().sample_times = vec![2900, 2950];
        h.coords.insert(50, [2.0, 4.0, 3.0]);
        h.remotes.get_mut(&20).unwrap().diag_move.n = 2;
        h.remotes.get_mut(&20).unwrap().diag_move.behind_sum = 2.0;
        h.remotes.get_mut(&20).unwrap().diag_move.beside_sum = 0.5;
        h.remotes.get_mut(&20).unwrap().diag_frames = 2;
        h.remotes.get_mut(&20).unwrap().diag_err_sum = 1.0;
        h.remotes.get_mut(&20).unwrap().diag_last = 1000;
        h.remotes.get_mut(&20).unwrap().diag_prev = [2.0, 4.0, 0.0];
        h.remotes.get_mut(&20).unwrap().starved = 0;
        h.remotes.get_mut(&20).unwrap().last_data = 1500;
        h.poses.insert(20, Some(([0.0; 3], [1.0, 0.0, 0.0], 0)));
        diag_frame(&mut h, &mut s, 50, 3000);
        assert_eq!(s.me_last, 0);
        assert_eq!(h.logs.len(), 2);
        assert_eq!(
            h.logs[0],
            "me: at 2.0 4.0 3.0, 2.2 m/s, walk | me #7: on foot"
        );
        assert_eq!(
            h.logs[1],
            "ent 20 (bob): made | off 0.83 m (max 1.50), 0.75 m above our ground | sent 1.0 m/s still, shown 2.8 m/s | 0 of 3 frames past its newest pose | newest data 1500 ms old, drawn 100 ms behind | moving: 1.00 m behind, 0.25 m beside, placed 0, caught up 0 frames, trimmed 0, rate 0.00, orders 0 (0 held back, 0 as it went slow), pace 0.00 | straight 0 given 0 kept 0 dead, snaps 3 | renew first/3s/turn/near/off/dead/gait 1/0/0/0/0/0/0, forgot stop/place/stand 0/0/0"
        );
        assert_eq!(h.remotes[&20].diag_frames, 0);
        assert_eq!(h.remotes[&20].diag_move, MoveDiag::default());
        assert_eq!(h.net_resets, 2);
        assert_eq!(h.net.sent, 0);

        h.logs.clear();
        h.net = NetDiag::default();
        h.shared_shift = 50;
        diag_frame(&mut h, &mut s, 50, 3000);
        assert!(h.logs.is_empty());
        assert_eq!(h.net_resets, 2);
        assert_eq!(s.last, 3000);
    }
}
