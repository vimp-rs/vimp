use crate::wire;

pub fn bye_datagram(token: u32) -> Vec<u8> {
    if token != 0 {
        let mut out = Vec::with_capacity(8);
        out.push(b'V');
        out.push(b'M');
        out.push(wire::TOKEN_WRAP);
        out.extend_from_slice(&token.to_le_bytes());
        out.push(wire::BYE);
        out
    } else {
        vec![b'V', b'M', wire::BYE]
    }
}

pub trait Host {
    fn set_keep_alive(&mut self, alive: bool);
    fn has_socket(&mut self) -> bool;
    fn session_token(&mut self) -> u32;
    fn send_to(&mut self, datagram: &[u8]);
    fn unregister_script(&mut self);
    fn close_socket(&mut self);
    fn restore_hud(&mut self);
    fn restore_cinematics(&mut self);
    fn shutdown_playerbones(&mut self);
    fn leave_pedbody(&mut self);
    fn restore_pads(&mut self);
    fn restore_keyfilter(&mut self);
    fn restore_mouseblock(&mut self);
    fn shutdown_nui(&mut self);
    fn restore_syscursor(&mut self);
    fn own_log_marker(&mut self) -> bool;
    fn delete_log_marker(&mut self);
    fn log_open(&mut self) -> bool;
    fn close_log(&mut self);
}

pub fn dll_detach<H: Host>(host: &mut H, reserved: bool) {
    host.set_keep_alive(false);
    if host.has_socket() {
        let token = host.session_token();
        let bye = bye_datagram(token);
        host.send_to(&bye);
    }
    host.unregister_script();
    if host.has_socket() {
        host.close_socket();
    }
    if !reserved {
        host.restore_hud();
        host.restore_cinematics();
        host.shutdown_playerbones();
        host.leave_pedbody();
        host.restore_pads();
        host.restore_keyfilter();
        host.restore_mouseblock();
        host.shutdown_nui();
        host.restore_syscursor();
    }
    if host.own_log_marker() {
        host.delete_log_marker();
    }
    if host.log_open() {
        host.close_log();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        events: Vec<String>,
        socket: bool,
        token: u32,
        own_marker: bool,
        log_open: bool,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                events: Vec::new(),
                socket: true,
                token: 0,
                own_marker: true,
                log_open: true,
            }
        }

        fn push(&mut self, event: &str) {
            self.events.push(event.to_string());
        }
    }

    impl Host for Mock {
        fn set_keep_alive(&mut self, alive: bool) {
            self.events.push(format!("keep_alive {}", alive));
        }
        fn has_socket(&mut self) -> bool {
            self.socket
        }
        fn session_token(&mut self) -> u32 {
            self.token
        }
        fn send_to(&mut self, datagram: &[u8]) {
            self.events.push(format!("send {:?}", datagram));
        }
        fn unregister_script(&mut self) {
            self.push("unregister");
        }
        fn close_socket(&mut self) {
            self.socket = false;
            self.push("close_socket");
        }
        fn restore_hud(&mut self) {
            self.push("restore_hud");
        }
        fn restore_cinematics(&mut self) {
            self.push("restore_cinematics");
        }
        fn shutdown_playerbones(&mut self) {
            self.push("shutdown_playerbones");
        }
        fn leave_pedbody(&mut self) {
            self.push("leave_pedbody");
        }
        fn restore_pads(&mut self) {
            self.push("restore_pads");
        }
        fn restore_keyfilter(&mut self) {
            self.push("restore_keyfilter");
        }
        fn restore_mouseblock(&mut self) {
            self.push("restore_mouseblock");
        }
        fn shutdown_nui(&mut self) {
            self.push("shutdown_nui");
        }
        fn restore_syscursor(&mut self) {
            self.push("restore_syscursor");
        }
        fn own_log_marker(&mut self) -> bool {
            self.own_marker
        }
        fn delete_log_marker(&mut self) {
            self.push("delete_log_marker");
        }
        fn log_open(&mut self) -> bool {
            self.log_open
        }
        fn close_log(&mut self) {
            self.log_open = false;
            self.push("close_log");
        }
    }

    #[test]
    fn bye_datagrams_match_fixed_legacy_layout() {
        assert_eq!(bye_datagram(0), vec![b'V', b'M', 3]);
        assert_eq!(
            bye_datagram(0x1122_3344),
            vec![b'V', b'M', 23, 0x44, 0x33, 0x22, 0x11, 3]
        );
        assert_eq!(bye_datagram(u32::MAX).len(), 8);
        assert_eq!(&bye_datagram(u32::MAX)[3..7], &[0xFF; 4]);
    }

    #[test]
    fn detach_sends_bye_closes_socket_and_restores_in_order() {
        let mut h = Mock::new();
        dll_detach(&mut h, false);
        assert_eq!(
            h.events,
            vec![
                "keep_alive false",
                "send [86, 77, 3]",
                "unregister",
                "close_socket",
                "restore_hud",
                "restore_cinematics",
                "shutdown_playerbones",
                "leave_pedbody",
                "restore_pads",
                "restore_keyfilter",
                "restore_mouseblock",
                "shutdown_nui",
                "restore_syscursor",
                "delete_log_marker",
                "close_log",
            ]
        );
        assert!(!h.socket);
    }

    #[test]
    fn token_wraps_the_bye_when_present() {
        let mut h = Mock::new();
        h.token = 0xA1B2_C3D4;
        dll_detach(&mut h, true);
        assert_eq!(
            h.events[1],
            "send [86, 77, 23, 212, 195, 178, 161, 3]"
        );
        assert_eq!(
            h.events,
            vec![
                "keep_alive false",
                "send [86, 77, 23, 212, 195, 178, 161, 3]",
                "unregister",
                "close_socket",
                "delete_log_marker",
                "close_log",
            ]
        );
    }

    #[test]
    fn no_socket_skips_send_and_close_but_still_unregisters() {
        let mut h = Mock::new();
        h.socket = false;
        h.token = 0x55;
        dll_detach(&mut h, true);
        assert_eq!(
            h.events,
            vec!["keep_alive false", "unregister", "delete_log_marker", "close_log"]
        );
    }

    #[test]
    fn reserved_skips_game_restores_but_not_log_cleanup() {
        let mut h = Mock::new();
        h.own_marker = false;
        h.log_open = false;
        dll_detach(&mut h, true);
        assert_eq!(
            h.events,
            vec!["keep_alive false", "send [86, 77, 3]", "unregister", "close_socket"]
        );

        let mut h = Mock::new();
        h.own_marker = false;
        h.log_open = true;
        dll_detach(&mut h, false);
        assert!(!h.events.iter().any(|e| e == "delete_log_marker"));
        assert_eq!(h.events.last().map(String::as_str), Some("close_log"));
        assert!(h.events.iter().any(|e| e == "restore_syscursor"));
    }
}
