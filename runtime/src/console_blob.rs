use crate::resmon::ResmonState;

pub const K_DEVTOOLS_OFF_LINE: &str =
    "nui_devtools: this server turns DevTools off (vimp_nui_devtools off; vimp.nui_devtools allows them)";
pub const K_DEVTOOLS_OPEN_LINE: &str = "opening NUI DevTools window...";
pub const K_DEVTOOLS_NO_WINDOW_LINE: &str =
    "no NUI window running yet (join a server with a resource page first)";

pub trait Host {
    fn log(&mut self, line: String);
    fn reply(&mut self, line: String);
    fn warn(&mut self, line: String);
    fn open_devtools(&mut self) -> bool;
}

pub fn on_resmon_blob<H: Host>(
    host: &mut H,
    st: &mut ResmonState,
    body: &[u8],
    now: u64,
) -> bool {
    if !st.on_answer(body, now) {
        host.log(format!(
            "console: a resmon answer we could not read ({} bytes)",
            body.len()
        ));
        return false;
    }
    true
}

pub fn on_devtools_blob<H: Host>(host: &mut H, body: &[u8]) {
    if body.first().copied() != Some(1) {
        host.warn(K_DEVTOOLS_OFF_LINE.to_string());
        return;
    }
    if host.open_devtools() {
        host.reply(K_DEVTOOLS_OPEN_LINE.to_string());
    } else {
        host.warn(K_DEVTOOLS_NO_WINDOW_LINE.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resmon::Row;

    struct Mock {
        devtools: bool,
        calls: Vec<String>,
    }

    impl Default for Mock {
        fn default() -> Self {
            Mock {
                devtools: false,
                calls: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn log(&mut self, line: String) {
            self.calls.push(format!("log {}", line));
        }
        fn reply(&mut self, line: String) {
            self.calls.push(format!("reply {}", line));
        }
        fn warn(&mut self, line: String) {
            self.calls.push(format!("warn {}", line));
        }
        fn open_devtools(&mut self) -> bool {
            self.calls.push("open".to_string());
            self.devtools
        }
    }

    fn resmon_body(rows: &[(&str, f32, f32, u32)]) -> Vec<u8> {
        let usage: Vec<vimp_proto::blob::ResUsage> = rows
            .iter()
            .map(|&(name, ms_per_s, peak_ms, mem_kb)| vimp_proto::blob::ResUsage {
                name: name.to_string(),
                ms_per_s,
                peak_ms,
                mem_kb,
            })
            .collect();
        vimp_proto::blob::resmon(vimp_proto::blob::RESMON_OK, &usage)
    }

    #[test]
    fn valid_resmon_answer_updates_state_without_log() {
        let mut h = Mock::default();
        let mut st = ResmonState::default();
        let b = resmon_body(&[("slow", 9.0, 2.0, 100), ("fast", 1.0, 0.5, 50)]);
        assert!(on_resmon_blob(&mut h, &mut st, &b, 250));
        assert!(h.calls.is_empty());
        assert_eq!(st.answer_at, Some(250));
        assert_eq!(st.srv_status, Some(0));
        assert_eq!(st.srv.len(), 2);
        assert_eq!(st.srv[0].name, "slow");
        assert_eq!(st.srv[1].name, "fast");
    }

    #[test]
    fn malformed_resmon_answer_logs_byte_count_and_leaves_state() {
        let mut h = Mock::default();
        let mut st = ResmonState::default();
        st.answer_at = Some(10);
        st.srv = vec![Row {
            name: "keep".to_string(),
            ms: 2.0,
            peak_ms: 1.0,
            kb: 8,
        }];
        assert!(!on_resmon_blob(&mut h, &mut st, &[1, 2, 3], 99));
        assert_eq!(
            h.calls,
            vec!["log console: a resmon answer we could not read (3 bytes)"]
        );
        assert_eq!(st.answer_at, Some(10));
        assert_eq!(st.srv.len(), 1);
        assert_eq!(st.srv[0].name, "keep");
    }

    #[test]
    fn devtools_requires_first_byte_one() {
        for body in [b"".as_slice(), b"\x00".as_slice(), b"\x02".as_slice()] {
            let mut h = Mock::default();
            on_devtools_blob(&mut h, body);
            assert_eq!(h.calls, vec![format!("warn {}", K_DEVTOOLS_OFF_LINE)]);
        }
    }

    #[test]
    fn devtools_allowed_opens_and_replies() {
        let mut h = Mock {
            devtools: true,
            ..Default::default()
        };
        on_devtools_blob(&mut h, &[1]);
        assert_eq!(h.calls, vec!["open", "reply opening NUI DevTools window..."]);
    }

    #[test]
    fn devtools_allowed_without_window_warns() {
        let mut h = Mock::default();
        on_devtools_blob(&mut h, &[1, 9, 9]);
        assert_eq!(h.calls, vec![format!("open"), format!("warn {}", K_DEVTOOLS_NO_WINDOW_LINE)]);
    }
}
