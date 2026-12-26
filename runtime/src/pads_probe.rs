pub const K_PADS_PROBE_MS: u64 = 60000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PadsProbe {
    pub since: u64,
    pub said: bool,
}

pub trait Host {
    fn get_slot_ready(&mut self) -> bool;
    fn calls(&mut self) -> u32;
    fn log(&mut self, line: String);
}

pub fn pads_probe<H: Host>(host: &mut H, st: &mut PadsProbe, now: u64) {
    if host.get_slot_ready() && !st.said {
        if st.since == 0 {
            st.since = now;
        } else if now.wrapping_sub(st.since) >= K_PADS_PROBE_MS {
            st.said = true;
            let calls = host.calls();
            let calls_again = host.calls();
            host.log(format!(
                "pads: the game made {} XInput calls through the filter in the last minute{}",
                calls,
                if calls_again != 0 {
                    ""
                } else {
                    ": it is not reading controllers this way"
                }
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        calls_log: Vec<String>,
        slot: bool,
        xinput_calls: u32,
    }

    impl Host for Mock {
        fn get_slot_ready(&mut self) -> bool {
            self.slot
        }
        fn calls(&mut self) -> u32 {
            self.calls_log.push("calls".into());
            self.xinput_calls
        }
        fn log(&mut self, line: String) {
            self.calls_log.push(format!("log {}", line));
        }
    }

    #[test]
    fn untapped_slot_never_starts_or_logs() {
        let mut h = Mock::default();
        let mut st = PadsProbe::default();
        pads_probe(&mut h, &mut st, 1000);
        pads_probe(&mut h, &mut st, 70000);
        assert_eq!(st, PadsProbe::default());
        assert!(h.calls_log.is_empty());
    }

    #[test]
    fn first_ready_stamp_then_logs_once_after_sixty_seconds_with_calls() {
        let mut h = Mock {
            slot: true,
            xinput_calls: 17,
            ..Default::default()
        };
        let mut st = PadsProbe::default();
        pads_probe(&mut h, &mut st, 1000);
        assert_eq!(st.since, 1000);
        assert!(!st.said);
        assert!(h.calls_log.is_empty());

        pads_probe(&mut h, &mut st, 60999);
        assert!(!st.said);
        assert!(h.calls_log.is_empty());

        pads_probe(&mut h, &mut st, 61000);
        assert!(st.said);
        assert_eq!(
            h.calls_log,
            vec![
                "calls",
                "calls",
                "log pads: the game made 17 XInput calls through the filter in the last minute"
            ]
        );

        h.calls_log.clear();
        pads_probe(&mut h, &mut st, 200000);
        assert!(h.calls_log.is_empty());
        assert_eq!(st.since, 1000);
    }

    #[test]
    fn zero_calls_appends_the_not_reading_suffix() {
        let mut h = Mock {
            slot: true,
            xinput_calls: 0,
            ..Default::default()
        };
        let mut st = PadsProbe {
            since: 500,
            said: false,
        };
        pads_probe(&mut h, &mut st, 60500);
        assert!(st.said);
        assert_eq!(
            h.calls_log,
            vec![
                "calls",
                "calls",
                "log pads: the game made 0 XInput calls through the filter in the last minute: it is not reading controllers this way"
            ]
        );
    }

    #[test]
    fn stamp_at_zero_is_restarted_on_a_later_frame() {
        let mut h = Mock {
            slot: true,
            xinput_calls: 3,
            ..Default::default()
        };
        let mut st = PadsProbe {
            since: 0,
            said: false,
        };
        pads_probe(&mut h, &mut st, 0);
        assert_eq!(st.since, 0);
        pads_probe(&mut h, &mut st, 70000);
        assert_eq!(st.since, 70000);
        assert!(!st.said);
        pads_probe(&mut h, &mut st, 129999);
        assert!(!st.said);
        pads_probe(&mut h, &mut st, 130000);
        assert!(st.said);
        assert_eq!(h.calls_log.len(), 3);
    }
}
