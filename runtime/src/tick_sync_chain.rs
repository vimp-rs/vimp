use crate::pass_tick::{set_step, PassState};

pub trait Host {
    fn blips_step(&mut self, now: u64);
    fn newcars_step(&mut self, now: u64);
    fn tuningsync_step(&mut self, now: u64);
    fn deformationsync_step(&mut self, now: u64);
    fn vsync_step(&mut self, me: u64, now: u64);
    fn platesync_step(&mut self, now: u64);
    fn boom_step(&mut self, me: u64, now: u64);
    fn wsync_step(&mut self, now: u64);
    fn objsync_step(&mut self, me: u64, now: u64);
    fn movedsync_step(&mut self, me: u64, now: u64);
    fn propsync_step(&mut self, me: u64, now: u64);
    fn pedactivity_step(&mut self, me: u64, now: u64);
    fn speechlog_step(&mut self, me: u64, now: u64);
    fn trafficsync_step(&mut self, me: u64, now: u64);
    fn crimesync_step(&mut self, me: u64, now: u64);
    fn polishsync_step(&mut self, me: u64, now: u64);
}

pub fn tick_sync_chain<H: Host>(host: &mut H, state: &mut PassState, me: u64, now: u64) {
    set_step(state, "blips");
    host.blips_step(now);
    set_step(state, "newcars");
    host.newcars_step(now);
    set_step(state, "tuningsync");
    host.tuningsync_step(now);
    set_step(state, "deformationsync");
    host.deformationsync_step(now);
    set_step(state, "vsync");
    host.vsync_step(me, now);
    set_step(state, "platesync");
    host.platesync_step(now);
    set_step(state, "boom");
    host.boom_step(me, now);
    set_step(state, "wsync");
    host.wsync_step(now);
    set_step(state, "objsync");
    host.objsync_step(me, now);
    set_step(state, "moved");
    host.movedsync_step(me, now);
    set_step(state, "props");
    host.propsync_step(me, now);
    set_step(state, "pedactivity");
    host.pedactivity_step(me, now);
    set_step(state, "speechlog");
    host.speechlog_step(me, now);
    set_step(state, "trafficsync");
    host.trafficsync_step(me, now);
    set_step(state, "crimesync");
    host.crimesync_step(me, now);
    set_step(state, "polishsync");
    host.polishsync_step(me, now);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        events: Vec<String>,
    }

    impl Host for Mock {
        fn blips_step(&mut self, now: u64) {
            self.events.push(format!("blips {}", now));
        }
        fn newcars_step(&mut self, now: u64) {
            self.events.push(format!("newcars {}", now));
        }
        fn tuningsync_step(&mut self, now: u64) {
            self.events.push(format!("tuningsync {}", now));
        }
        fn deformationsync_step(&mut self, now: u64) {
            self.events.push(format!("deformationsync {}", now));
        }
        fn vsync_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("vsync {} {}", me, now));
        }
        fn platesync_step(&mut self, now: u64) {
            self.events.push(format!("platesync {}", now));
        }
        fn boom_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("boom {} {}", me, now));
        }
        fn wsync_step(&mut self, now: u64) {
            self.events.push(format!("wsync {}", now));
        }
        fn objsync_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("objsync {} {}", me, now));
        }
        fn movedsync_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("moved {} {}", me, now));
        }
        fn propsync_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("props {} {}", me, now));
        }
        fn pedactivity_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("pedactivity {} {}", me, now));
        }
        fn speechlog_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("speechlog {} {}", me, now));
        }
        fn trafficsync_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("trafficsync {} {}", me, now));
        }
        fn crimesync_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("crimesync {} {}", me, now));
        }
        fn polishsync_step(&mut self, me: u64, now: u64) {
            self.events.push(format!("polishsync {} {}", me, now));
        }
    }

    #[test]
    fn all_sixteen_sync_steps_run_in_order_with_me_and_now_routing() {
        let mut h = Mock::default();
        let mut s = PassState::default();
        tick_sync_chain(&mut h, &mut s, 55, 1000);
        assert_eq!(s.step, "polishsync");
        assert_eq!(
            h.events,
            vec![
                "blips 1000".to_string(),
                "newcars 1000".to_string(),
                "tuningsync 1000".to_string(),
                "deformationsync 1000".to_string(),
                "vsync 55 1000".to_string(),
                "platesync 1000".to_string(),
                "boom 55 1000".to_string(),
                "wsync 1000".to_string(),
                "objsync 55 1000".to_string(),
                "moved 55 1000".to_string(),
                "props 55 1000".to_string(),
                "pedactivity 55 1000".to_string(),
                "speechlog 55 1000".to_string(),
                "trafficsync 55 1000".to_string(),
                "crimesync 55 1000".to_string(),
                "polishsync 55 1000".to_string(),
            ]
        );
    }

    #[test]
    fn zero_ped_and_later_time_propagate_to_each_step() {
        let mut h = Mock::default();
        let mut s = PassState {
            step: "stale".into(),
            ..Default::default()
        };
        tick_sync_chain(&mut h, &mut s, 0, 77);
        assert_eq!(s.step, "polishsync");
        assert_eq!(h.events.len(), 16);
        assert_eq!(h.events[0], "blips 77");
        assert_eq!(h.events[4], "vsync 0 77");
        assert_eq!(h.events[15], "polishsync 0 77");
    }
}
