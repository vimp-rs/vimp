use crate::natives;
use crate::own_state::F_CLIMB;

pub const K_COVER_WAIT_MS: u64 = 600;
pub const K_COVER_LINES_MAX: i32 = 20;

#[derive(Clone, Debug)]
pub struct InputFrame {
    pub broken: bool,
    pub probed_duck: bool,
    pub probed_climb: bool,
    pub probed_cover: bool,
    pub cover_press_at: u64,
    pub cover_lines: i32,
    pub sprint_held: bool,
    pub my_speed: f32,
    pub duck_taps: i32,
}

impl Default for InputFrame {
    fn default() -> Self {
        InputFrame {
            broken: false,
            probed_duck: false,
            probed_climb: false,
            probed_cover: false,
            cover_press_at: 0,
            cover_lines: 0,
            sprint_held: false,
            my_speed: 0.0,
            duck_taps: 0,
        }
    }
}

pub trait Host {
    fn log(&mut self, line: String);
    fn entity_exists(&mut self, entity: u64) -> bool;
    fn just_pressed(&mut self, action: u32) -> Option<bool>;
    fn control_pressed(&mut self, action: u32) -> Option<bool>;
    fn entity_speed(&mut self, entity: u64) -> f32;
    fn in_cover(&mut self, entity: u64) -> Option<bool>;
    fn task_probe(&mut self) -> bool;
    fn actionprobe_until(&mut self) -> u64;
    fn actionprobe_start(&mut self, seconds: i32, why: &str, chat: bool);
    fn our_cover(&mut self) -> bool;
    fn last_local_flags(&mut self) -> u8;
}

pub fn input_frame<H: Host>(host: &mut H, st: &mut InputFrame, me: u64, now: u64) {
    let k_duck = natives::joaat_str("INPUT_DUCK");
    let k_sprint = natives::joaat_str("INPUT_SPRINT");
    let k_cover = natives::joaat_str("INPUT_COVER");
    if st.broken || !host.entity_exists(me) {
        return;
    }
    let duck = host.just_pressed(k_duck);
    let sprint = host.control_pressed(k_sprint);
    let (tap, sprint) = match (duck, sprint) {
        (Some(t), Some(s)) => (t, s),
        _ => {
            st.broken = true;
            host.log(
                "input: the buttons could not be read every frame (guarded): the crouch button is not used"
                    .to_string(),
            );
            return;
        }
    };
    st.sprint_held = sprint;
    st.my_speed = host.entity_speed(me);
    if tap {
        st.duck_taps = st.duck_taps.wrapping_add(1);
    }
    let cover_tap = host.just_pressed(k_cover).unwrap_or(false);
    if cover_tap && st.cover_lines < K_COVER_LINES_MAX {
        st.cover_press_at = now;
    }
    if st.cover_press_at != 0 && now.wrapping_sub(st.cover_press_at) >= K_COVER_WAIT_MS {
        st.cover_press_at = 0;
        let ok = host.in_cover(me);
        st.cover_lines += 1;
        let what = match ok {
            None => "could not be read",
            Some(true) => "runs",
            Some(false) => "does not run",
        };
        let tail = if st.cover_lines == K_COVER_LINES_MAX {
            " (last such line)"
        } else {
            ""
        };
        host.log(format!(
            "cover: the cover button (INPUT_COVER) was pressed; 600 ms on, our cover task (413) {}{}",
            what, tail
        ));
    }
    if !host.task_probe() || host.actionprobe_until() != 0 {
        return;
    }
    if (cover_tap || host.our_cover()) && !st.probed_cover {
        st.probed_cover = true;
        host.actionprobe_start(
            20,
            if cover_tap {
                "the first cover press"
            } else {
                "the cover task starting"
            },
            false,
        );
        return;
    }
    if tap && !st.probed_duck {
        st.probed_duck = true;
        host.actionprobe_start(20, "the first crouch tap", false);
    } else if (host.last_local_flags() & F_CLIMB) != 0 && !st.probed_climb {
        st.probed_climb = true;
        host.actionprobe_start(20, "the first climb", false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        logs: Vec<String>,
        calls: Vec<String>,
        exists: bool,
        duck: Option<bool>,
        sprint: Option<bool>,
        cover: Option<bool>,
        speed: f32,
        in_cover: Option<bool>,
        task_probe: bool,
        until: u64,
        starts: Vec<(i32, String, bool)>,
        our_cover: bool,
        flags: u8,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                logs: Vec::new(),
                calls: Vec::new(),
                exists: true,
                duck: Some(false),
                sprint: Some(false),
                cover: Some(false),
                speed: 1.5,
                in_cover: Some(false),
                task_probe: true,
                until: 0,
                starts: Vec::new(),
                our_cover: false,
                flags: 0,
            }
        }
    }

    impl Host for Mock {
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn entity_exists(&mut self, _entity: u64) -> bool {
            self.exists
        }
        fn just_pressed(&mut self, action: u32) -> Option<bool> {
            let duck = natives::joaat_str("INPUT_DUCK");
            let cover = natives::joaat_str("INPUT_COVER");
            if action == duck {
                self.calls.push("duck".into());
                self.duck
            } else if action == cover {
                self.calls.push("cover".into());
                self.cover
            } else {
                self.calls.push(format!("other {:08X}", action));
                None
            }
        }
        fn control_pressed(&mut self, action: u32) -> Option<bool> {
            assert_eq!(action, natives::joaat_str("INPUT_SPRINT"));
            self.calls.push("sprint".into());
            self.sprint
        }
        fn entity_speed(&mut self, _entity: u64) -> f32 {
            self.calls.push("speed".into());
            self.speed
        }
        fn in_cover(&mut self, _entity: u64) -> Option<bool> {
            self.calls.push("in_cover".into());
            self.in_cover
        }
        fn task_probe(&mut self) -> bool {
            self.task_probe
        }
        fn actionprobe_until(&mut self) -> u64 {
            self.until
        }
        fn actionprobe_start(&mut self, seconds: i32, why: &str, chat: bool) {
            self.starts.push((seconds, why.to_string(), chat));
        }
        fn our_cover(&mut self) -> bool {
            self.our_cover
        }
        fn last_local_flags(&mut self) -> u8 {
            self.flags
        }
    }

    #[test]
    fn missing_entity_and_failed_reads_skip_or_latch_broken() {
        let mut h = Mock::new();
        h.exists = false;
        let mut st = InputFrame::default();
        input_frame(&mut h, &mut st, 7, 1000);
        assert!(h.calls.is_empty());
        assert!(!st.broken);

        h.exists = true;
        h.duck = None;
        input_frame(&mut h, &mut st, 7, 1000);
        assert!(st.broken);
        assert_eq!(
            h.logs,
            vec![
                "input: the buttons could not be read every frame (guarded): the crouch button is not used"
            ]
        );
        assert_eq!(h.calls, vec!["duck", "sprint"]);

        h.calls.clear();
        h.duck = Some(true);
        input_frame(&mut h, &mut st, 7, 2000);
        assert!(h.calls.is_empty());
        assert_eq!(st.duck_taps, 0);

        let mut h = Mock::new();
        h.sprint = None;
        let mut st = InputFrame::default();
        input_frame(&mut h, &mut st, 7, 1000);
        assert!(st.broken);
        assert_eq!(h.logs.len(), 1);
    }

    #[test]
    fn frame_reads_sprint_speed_and_tallies_duck_taps() {
        let mut h = Mock::new();
        h.sprint = Some(true);
        h.duck = Some(true);
        h.speed = 4.25;
        let mut st = InputFrame::default();
        input_frame(&mut h, &mut st, 9, 1000);
        assert!(st.sprint_held);
        assert_eq!(st.my_speed, 4.25);
        assert_eq!(st.duck_taps, 1);
        assert_eq!(h.calls, vec!["duck", "sprint", "speed", "cover"]);
        assert!(st.probed_duck);
        assert_eq!(h.starts.len(), 1);
        assert_eq!(
            h.starts[0],
            (20, "the first crouch tap".to_string(), false)
        );

        h.duck = Some(false);
        h.sprint = Some(false);
        input_frame(&mut h, &mut st, 9, 1050);
        assert!(!st.sprint_held);
        assert_eq!(st.duck_taps, 1);
        assert_eq!(h.starts.len(), 1);
    }

    #[test]
    fn cover_press_logs_once_after_600_ms_with_all_three_outcomes() {
        let mut h = Mock::new();
        h.cover = Some(true);
        let mut st = InputFrame::default();
        input_frame(&mut h, &mut st, 7, 1000);
        assert_eq!(st.cover_press_at, 1000);
        assert!(h.logs.is_empty());
        assert!(st.probed_cover);
        assert_eq!(
            h.starts,
            vec![(20, "the first cover press".to_string(), false)]
        );

        h.cover = Some(false);
        h.in_cover = Some(true);
        input_frame(&mut h, &mut st, 7, 1599);
        assert_eq!(st.cover_press_at, 1000);
        assert!(h.logs.is_empty());
        input_frame(&mut h, &mut st, 7, 1600);
        assert_eq!(st.cover_press_at, 0);
        assert_eq!(st.cover_lines, 1);
        assert_eq!(
            h.logs,
            vec![
                "cover: the cover button (INPUT_COVER) was pressed; 600 ms on, our cover task (413) runs"
            ]
        );

        h.cover = Some(true);
        input_frame(&mut h, &mut st, 7, 2000);
        h.cover = Some(false);
        h.in_cover = Some(false);
        input_frame(&mut h, &mut st, 7, 2600);
        assert_eq!(
            h.logs[1],
            "cover: the cover button (INPUT_COVER) was pressed; 600 ms on, our cover task (413) does not run"
        );

        h.cover = Some(true);
        input_frame(&mut h, &mut st, 7, 3000);
        h.cover = Some(false);
        h.in_cover = None;
        input_frame(&mut h, &mut st, 7, 3600);
        assert_eq!(
            h.logs[2],
            "cover: the cover button (INPUT_COVER) was pressed; 600 ms on, our cover task (413) could not be read"
        );
    }

    #[test]
    fn cover_lines_stop_arming_after_twenty_and_the_last_gets_a_tail() {
        let mut h = Mock::new();
        let mut st = InputFrame::default();
        h.in_cover = Some(false);
        for i in 0..20u64 {
            h.cover = Some(true);
            input_frame(&mut h, &mut st, 7, 1000 + i * 1000);
            h.cover = Some(false);
            input_frame(&mut h, &mut st, 7, 1600 + i * 1000);
        }
        assert_eq!(st.cover_lines, 20);
        assert_eq!(h.logs.len(), 20);
        assert!(h.logs[18].ends_with("does not run"));
        assert!(h.logs[19].ends_with("does not run (last such line)"));

        h.logs.clear();
        h.cover = Some(true);
        input_frame(&mut h, &mut st, 7, 50000);
        assert_eq!(st.cover_press_at, 0);
        h.cover = Some(false);
        input_frame(&mut h, &mut st, 7, 51000);
        assert_eq!(st.cover_lines, 20);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn cover_timer_uses_wrapping_time_difference() {
        let mut h = Mock::new();
        h.in_cover = Some(false);
        let mut st = InputFrame::default();
        h.cover = Some(true);
        input_frame(&mut h, &mut st, 7, u64::MAX - 100);
        h.cover = Some(false);
        input_frame(&mut h, &mut st, 7, 499);
        assert_eq!(st.cover_lines, 1);
    }

    #[test]
    fn probe_requires_enabled_and_idle_and_cover_short_circuits() {
        let mut h = Mock::new();
        let mut st = InputFrame::default();
        h.cover = Some(true);
        h.duck = Some(true);
        h.task_probe = false;
        input_frame(&mut h, &mut st, 7, 1000);
        assert!(h.starts.is_empty());
        assert!(!st.probed_cover && !st.probed_duck);

        h.task_probe = true;
        h.until = 5000;
        input_frame(&mut h, &mut st, 7, 1001);
        assert!(h.starts.is_empty());

        h.until = 0;
        input_frame(&mut h, &mut st, 7, 1002);
        assert_eq!(
            h.starts,
            vec![(20, "the first cover press".to_string(), false)]
        );
        assert!(st.probed_cover && !st.probed_duck);

        h.cover = Some(false);
        input_frame(&mut h, &mut st, 7, 1003);
        assert_eq!(
            h.starts[1],
            (20, "the first crouch tap".to_string(), false)
        );
        assert!(st.probed_duck);
    }

    #[test]
    fn our_cover_flag_starts_probe_as_cover_task_starting() {
        let mut h = Mock::new();
        h.our_cover = true;
        let mut st = InputFrame::default();
        input_frame(&mut h, &mut st, 7, 1000);
        assert!(st.probed_cover);
        assert_eq!(
            h.starts,
            vec![(20, "the cover task starting".to_string(), false)]
        );
    }

    #[test]
    fn climb_flag_starts_probe_once_when_no_tap_or_earlier_probe() {
        let mut h = Mock::new();
        h.flags = F_CLIMB;
        let mut st = InputFrame::default();
        input_frame(&mut h, &mut st, 7, 1000);
        assert!(st.probed_climb);
        assert_eq!(h.starts, vec![(20, "the first climb".to_string(), false)]);

        h.starts.clear();
        input_frame(&mut h, &mut st, 7, 1100);
        assert!(h.starts.is_empty());

        let mut h = Mock::new();
        h.flags = F_CLIMB;
        h.duck = Some(true);
        let mut st = InputFrame::default();
        input_frame(&mut h, &mut st, 7, 1000);
        assert!(st.probed_duck);
        assert!(!st.probed_climb);
        assert_eq!(
            h.starts,
            vec![(20, "the first crouch tap".to_string(), false)]
        );
        h.duck = Some(false);
        input_frame(&mut h, &mut st, 7, 1100);
        assert!(st.probed_climb);
        assert_eq!(
            h.starts[1],
            (20, "the first climb".to_string(), false)
        );
    }

    #[test]
    fn cover_exception_stays_false_in_cover_tap_read() {
        let mut h = Mock::new();
        h.cover = None;
        let mut st = InputFrame::default();
        input_frame(&mut h, &mut st, 7, 1000);
        assert_eq!(st.cover_press_at, 0);
        assert!(!st.probed_cover);
        assert!(h.starts.is_empty());
    }
}
