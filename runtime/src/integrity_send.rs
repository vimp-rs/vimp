pub trait Host {
    fn integrity_take(&mut self) -> Option<(Vec<u8>, usize)>;
    fn send_blob(&mut self, kind: u8, report: Vec<u8>);
    fn log(&mut self, line: String);
}

pub fn integrity_report<H: Host>(host: &mut H) -> bool {
    let Some((report, files)) = host.integrity_take() else {
        return false;
    };
    let bytes = report.len();
    host.send_blob(crate::integrity::KIND_INTEGRITY, report);
    host.log(format!(
        "integrity: reported {} file(s) to the server ({} bytes)",
        files, bytes
    ));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integrity;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        pending: Option<(Vec<u8>, usize)>,
    }

    impl Host for Mock {
        fn integrity_take(&mut self) -> Option<(Vec<u8>, usize)> {
            self.calls.push("take".into());
            self.pending.take()
        }
        fn send_blob(&mut self, kind: u8, report: Vec<u8>) {
            self.calls.push(format!("send_blob {} {}", kind, report.len()));
        }
        fn log(&mut self, line: String) {
            self.calls.push(format!("log {}", line));
        }
    }

    #[test]
    fn nothing_pending_does_nothing() {
        let mut h = Mock::default();
        assert!(!integrity_report(&mut h));
        assert_eq!(h.calls, vec!["take"]);
    }

    #[test]
    fn pending_report_is_sent_as_integrity_blob_then_logged() {
        let mut h = Mock {
            pending: Some((vec![1, 2, 3, 4, 5], 2)),
            ..Default::default()
        };
        assert!(integrity_report(&mut h));
        assert_eq!(
            h.calls,
            vec![
                "take",
                "send_blob 54 5",
                "log integrity: reported 2 file(s) to the server (5 bytes)"
            ]
        );
        assert!(h.pending.is_none());
    }

    #[test]
    fn empty_report_still_sends_and_logs_zero_bytes() {
        let mut h = Mock {
            pending: Some((Vec::new(), 0)),
            ..Default::default()
        };
        assert!(integrity_report(&mut h));
        assert_eq!(
            h.calls,
            vec![
                "take",
                "send_blob 54 0",
                "log integrity: reported 0 file(s) to the server (0 bytes)"
            ]
        );
        assert_eq!(integrity::KIND_INTEGRITY, 54);
    }
}
