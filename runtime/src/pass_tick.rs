#[derive(Default)]
pub struct PassState {
    pub last_start: u64,
    pub gap: u64,
    pub step: String,
}

pub trait Host {
    fn stream_tick(&mut self);
    fn now_ms(&mut self) -> u64;
    fn beat(&mut self, t0: u64);
    fn tick_body(&mut self, state: &mut PassState);
    fn log(&mut self, line: String);
}

pub fn set_step(state: &mut PassState, step: &str) {
    state.step.clear();
    state.step.push_str(step);
}

pub fn tick_pass<H: Host>(host: &mut H, state: &mut PassState) {
    host.stream_tick();
    let t0 = host.now_ms();
    state.gap = if state.last_start != 0 {
        t0.wrapping_sub(state.last_start)
    } else {
        0
    };
    state.last_start = t0;
    state.step.clear();
    host.beat(t0);
    host.tick_body(state);
    let took = host.now_ms().wrapping_sub(t0);
    if took > 500 {
        let step = if !state.step.is_empty() {
            state.step.as_str()
        } else {
            "-"
        };
        host.log(format!("pause: our pass took {} ms ({})", took, step));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct Mock {
        calls: Vec<String>,
        times: VecDeque<u64>,
        body_step: Option<&'static str>,
        step_at_body: Option<String>,
    }

    impl Mock {
        fn new(times: &[u64]) -> Mock {
            Mock {
                calls: Vec::new(),
                times: times.iter().copied().collect(),
                body_step: None,
                step_at_body: None,
            }
        }
    }

    impl Host for Mock {
        fn stream_tick(&mut self) {
            self.calls.push("stream_tick".into());
        }

        fn now_ms(&mut self) -> u64 {
            let t = self.times.pop_front().unwrap_or(0);
            self.calls.push(format!("now_ms {}", t));
            t
        }

        fn beat(&mut self, t0: u64) {
            self.calls.push(format!("beat {}", t0));
        }

        fn tick_body(&mut self, state: &mut PassState) {
            self.step_at_body = Some(state.step.clone());
            self.calls.push(format!("tick_body gap={} start={}", state.gap, state.last_start));
            if let Some(s) = self.body_step {
                set_step(state, s);
            }
        }

        fn log(&mut self, line: String) {
            self.calls.push(format!("log {}", line));
        }
    }

    #[test]
    fn first_pass_has_zero_gap_and_calls_in_order() {
        let mut h = Mock::new(&[1000, 1000]);
        let mut s = PassState::default();
        tick_pass(&mut h, &mut s);
        assert_eq!(
            h.calls,
            vec![
                "stream_tick".to_string(),
                "now_ms 1000".to_string(),
                "beat 1000".to_string(),
                "tick_body gap=0 start=1000".to_string(),
                "now_ms 1000".to_string(),
            ]
        );
        assert_eq!(s.last_start, 1000);
        assert_eq!(s.gap, 0);
    }

    #[test]
    fn later_pass_gap_is_from_previous_start() {
        let mut h = Mock::new(&[1000, 1000, 1016, 1016]);
        let mut s = PassState::default();
        tick_pass(&mut h, &mut s);
        tick_pass(&mut h, &mut s);
        assert_eq!(s.gap, 16);
        assert_eq!(s.last_start, 1016);
        assert!(h.calls.contains(&"tick_body gap=16 start=1016".to_string()));
    }

    #[test]
    fn slow_pass_logs_step_name_and_step_is_cleared_before_body() {
        let mut h = Mock::new(&[5000, 5701]);
        h.body_step = Some("receive");
        let mut s = PassState::default();
        set_step(&mut s, "old");
        tick_pass(&mut h, &mut s);
        assert_eq!(h.step_at_body.as_deref(), Some(""));
        assert_eq!(s.step, "receive");
        assert_eq!(h.calls.last().unwrap(), "log pause: our pass took 701 ms (receive)");
    }

    #[test]
    fn slow_pass_without_step_logs_dash() {
        let mut h = Mock::new(&[100, 601]);
        let mut s = PassState::default();
        tick_pass(&mut h, &mut s);
        assert_eq!(h.calls.last().unwrap(), "log pause: our pass took 501 ms (-)");
        assert!(s.step.is_empty());
    }

    #[test]
    fn pass_of_500_ms_does_not_log() {
        let mut h = Mock::new(&[100, 600]);
        let mut s = PassState::default();
        tick_pass(&mut h, &mut s);
        assert!(!h.calls.iter().any(|c| c.starts_with("log ")));
        assert_eq!(h.calls.last().unwrap(), "now_ms 600");
    }

    #[test]
    fn gap_uses_wrapping_subtraction() {
        let mut h = Mock::new(&[1000, 1000, 4, 4]);
        let mut s = PassState::default();
        tick_pass(&mut h, &mut s);
        tick_pass(&mut h, &mut s);
        assert_eq!(s.gap, 4u64.wrapping_sub(1000));
        assert!(h.calls.contains(&format!("tick_body gap={} start=4", 4u64.wrapping_sub(1000))));
    }

    #[test]
    fn step_setter_replaces_existing_text() {
        let mut s = PassState::default();
        set_step(&mut s, "chat");
        set_step(&mut s, "entities");
        assert_eq!(s.step, "entities");
    }
}
