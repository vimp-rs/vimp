use crate::pass_tick::{set_step, PassState};

pub trait Host {
    fn ents_step(&mut self, me: u64, now: u64);
    fn passenger_step(&mut self, me: u64, now: u64);
    fn paxtest_step(&mut self, me: u64, now: u64);
    fn jack_guard(&mut self, me: u64, now: u64) -> bool;
    fn seat_step(&mut self, me: u64, now: u64);
    fn push_step(&mut self, me: u64, now: u64);
    fn mark_step(&mut self, me: u64);
    fn chatcmds_step(&mut self, me: u64, now: u64);
    fn diag_frame(&mut self, me: u64, now: u64);
}

pub fn tick_entities<H: Host>(host: &mut H, state: &mut PassState, me: u64, now: u64) {
    set_step(state, "entities");
    host.ents_step(me, now);
    host.passenger_step(me, now);
    host.paxtest_step(me, now);
    if !host.jack_guard(me, now) {
        host.seat_step(me, now);
    }
    host.push_step(me, now);
    host.mark_step(me);
    host.chatcmds_step(me, now);
    host.diag_frame(me, now);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        events: Vec<String>,
        jack: bool,
    }

    impl Host for Mock {
        fn ents_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("ents {} {}", me, now));
        }
        fn passenger_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("passenger {} {}", me, now));
        }
        fn paxtest_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("paxtest {} {}", me, now));
        }
        fn jack_guard(&mut self, me: u64, now: u64) -> bool {
            self.events.push(format!("jack_guard {} {}", me, now));
            self.jack
        }
        fn seat_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("seat {} {}", me, now));
        }
        fn push_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("push {} {}", me, now));
        }
        fn mark_step(&mut self, me: u64) {
            self.events.push(format!("mark {}", me));
        }
        fn chatcmds_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("chatcmds {} {}", me, now));
        }
        fn diag_frame(&mut self, me: u64, now: u64) {
            self.events.push(format!("diag_frame {} {}", me, now));
        }
    }

    #[test]
    fn entities_steps_run_in_order_when_jack_guard_is_clear() {
        let mut h = Mock::default();
        let mut s = PassState::default();
        tick_entities(&mut h, &mut s, 55, 1000);
        assert_eq!(s.step, "entities");
        assert_eq!(
            h.events,
            vec![
                "ents 55 1000".to_string(),
                "passenger 55 1000".to_string(),
                "paxtest 55 1000".to_string(),
                "jack_guard 55 1000".to_string(),
                "seat 55 1000".to_string(),
                "push 55 1000".to_string(),
                "mark 55".to_string(),
                "chatcmds 55 1000".to_string(),
                "diag_frame 55 1000".to_string(),
            ]
        );
    }

    #[test]
    fn jack_guard_true_skips_only_seat_step() {
        let mut h = Mock {
            jack: true,
            ..Default::default()
        };
        let mut s = PassState::default();
        tick_entities(&mut h, &mut s, 55, 1000);
        assert_eq!(s.step, "entities");
        assert_eq!(
            h.events,
            vec![
                "ents 55 1000".to_string(),
                "passenger 55 1000".to_string(),
                "paxtest 55 1000".to_string(),
                "jack_guard 55 1000".to_string(),
                "push 55 1000".to_string(),
                "mark 55".to_string(),
                "chatcmds 55 1000".to_string(),
                "diag_frame 55 1000".to_string(),
            ]
        );
    }

    #[test]
    fn invalid_ped_id_is_forwarded_to_every_step() {
        let mut h = Mock::default();
        let mut s = PassState::default();
        tick_entities(&mut h, &mut s, 0, 7);
        assert_eq!(h.events.len(), 9);
        assert_eq!(h.events[0], "ents 0 7");
        assert_eq!(h.events[8], "diag_frame 0 7");
    }
}
