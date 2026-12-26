use crate::bodyshape::Control;
use crate::pedbody::Entity;

pub trait Host {
    fn now_ms(&mut self) -> u64;
    fn set_shape(
        &mut self,
        a: u64,
        b: u64,
        asked: &[Control],
        owner: &str,
        now: u64,
    ) -> Result<(), &'static str>;
    fn shape(&mut self, a: u64, b: u64, out: &mut Vec<Control>) -> bool;
    fn controls(&mut self, a: u64, b: u64, out: &mut Vec<Control>) -> Result<(), &'static str>;
    fn set_scale(
        &mut self,
        a: u64,
        b: u64,
        scale: f32,
        owner: &str,
    ) -> Result<(), &'static str>;
    fn reset(&mut self, a: u64, b: u64) -> Result<(), &'static str>;
    fn resource_stopped(&mut self, resource: &str);
}

pub fn set_body_shape<H: Host>(
    host: &mut H,
    ped: Entity,
    offsets: &[Control],
    resource: &str,
) -> Result<(), &'static str> {
    let now = host.now_ms();
    host.set_shape(ped.a, ped.b, offsets, resource, now)
}

pub fn body_shape<H: Host>(host: &mut H, ped: Entity, offsets: &mut Vec<Control>) -> bool {
    host.shape(ped.a, ped.b, offsets)
}

pub fn body_controls<H: Host>(
    host: &mut H,
    ped: Entity,
    own: &mut Vec<Control>,
) -> Result<(), &'static str> {
    host.controls(ped.a, ped.b, own)
}

pub fn set_body_scale<H: Host>(
    host: &mut H,
    ped: Entity,
    scale: f32,
    resource: &str,
) -> Result<(), &'static str> {
    host.set_scale(ped.a, ped.b, scale, resource)
}

pub fn reset_body<H: Host>(host: &mut H, ped: Entity) -> Result<(), &'static str> {
    host.reset(ped.a, ped.b)
}

pub fn body_resource_stopped<H: Host>(host: &mut H, resource: &str) {
    host.resource_stopped(resource);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        calls: Vec<String>,
        now: u64,
        set_result: Result<(), &'static str>,
        shape_result: bool,
        controls_result: Result<(), &'static str>,
        scale_result: Result<(), &'static str>,
        reset_result: Result<(), &'static str>,
        shape_rows: Vec<Control>,
        control_rows: Vec<Control>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                calls: Vec::new(),
                now: 555,
                set_result: Ok(()),
                shape_result: true,
                controls_result: Ok(()),
                scale_result: Ok(()),
                reset_result: Ok(()),
                shape_rows: vec![Control { id: 1, value: 0.25 }],
                control_rows: vec![Control { id: 2, value: 0.5 }],
            }
        }
    }

    impl Host for Mock {
        fn now_ms(&mut self) -> u64 {
            self.calls.push("now".into());
            self.now
        }
        fn set_shape(
            &mut self,
            a: u64,
            b: u64,
            asked: &[Control],
            owner: &str,
            now: u64,
        ) -> Result<(), &'static str> {
            let rows: Vec<String> = asked
                .iter()
                .map(|c| format!("{}:{}", c.id, c.value))
                .collect();
            self.calls.push(format!(
                "set_shape {} {} [{}] {} {}",
                a,
                b,
                rows.join(","),
                owner,
                now
            ));
            self.set_result
        }
        fn shape(&mut self, a: u64, b: u64, out: &mut Vec<Control>) -> bool {
            self.calls.push(format!("shape {} {}", a, b));
            out.extend_from_slice(&self.shape_rows);
            self.shape_result
        }
        fn controls(&mut self, a: u64, b: u64, out: &mut Vec<Control>) -> Result<(), &'static str> {
            self.calls.push(format!("controls {} {}", a, b));
            out.extend_from_slice(&self.control_rows);
            self.controls_result
        }
        fn set_scale(
            &mut self,
            a: u64,
            b: u64,
            scale: f32,
            owner: &str,
        ) -> Result<(), &'static str> {
            self.calls
                .push(format!("set_scale {} {} {} {}", a, b, scale, owner));
            self.scale_result
        }
        fn reset(&mut self, a: u64, b: u64) -> Result<(), &'static str> {
            self.calls.push(format!("reset {} {}", a, b));
            self.reset_result
        }
        fn resource_stopped(&mut self, resource: &str) {
            self.calls.push(format!("stopped {}", resource));
        }
    }

    #[test]
    fn set_body_shape_samples_time_then_forwards_ped_and_controls() {
        let mut h = Mock::new();
        let rows = [
            Control { id: 7, value: 0.25 },
            Control { id: 9, value: -0.5 },
        ];
        assert_eq!(
            set_body_shape(&mut h, Entity { a: 11, b: 22 }, &rows, "res"),
            Ok(())
        );
        assert_eq!(
            h.calls,
            vec!["now".to_string(), "set_shape 11 22 [7:0.25,9:-0.5] res 555".to_string()]
        );
    }

    #[test]
    fn set_body_shape_passes_error_through() {
        let mut h = Mock::new();
        h.set_result = Err("bad value");
        assert_eq!(
            set_body_shape(&mut h, Entity { a: 1, b: 2 }, &[], "res"),
            Err("bad value")
        );
        assert_eq!(h.calls, vec!["now".to_string(), "set_shape 1 2 [] res 555".to_string()]);
    }

    #[test]
    fn body_shape_appends_into_existing_output() {
        let mut h = Mock::new();
        let mut out = vec![Control { id: 99, value: 1.0 }];
        assert!(body_shape(&mut h, Entity { a: 3, b: 4 }, &mut out));
        assert_eq!(
            out,
            vec![
                Control { id: 99, value: 1.0 },
                Control { id: 1, value: 0.25 }
            ]
        );
        assert_eq!(h.calls, vec!["shape 3 4".to_string()]);

        let mut h = Mock::new();
        h.shape_result = false;
        let mut out = Vec::new();
        assert!(!body_shape(&mut h, Entity { a: 3, b: 4 }, &mut out));
        assert_eq!(out, vec![Control { id: 1, value: 0.25 }]);
    }

    #[test]
    fn body_controls_appends_rows_and_passes_result() {
        let mut h = Mock::new();
        let mut out = vec![Control { id: 5, value: 0.1 }];
        assert_eq!(body_controls(&mut h, Entity { a: 6, b: 7 }, &mut out), Ok(()));
        assert_eq!(
            out,
            vec![Control { id: 5, value: 0.1 }, Control { id: 2, value: 0.5 }]
        );
        assert_eq!(h.calls, vec!["controls 6 7".to_string()]);

        let mut h = Mock::new();
        h.controls_result = Err("not ready");
        assert_eq!(
            body_controls(&mut h, Entity { a: 6, b: 7 }, &mut Vec::new()),
            Err("not ready")
        );
        assert_eq!(h.calls, vec!["controls 6 7".to_string()]);
    }

    #[test]
    fn set_body_scale_forwards_scale_and_owner() {
        let mut h = Mock::new();
        assert_eq!(
            set_body_scale(&mut h, Entity { a: 8, b: 9 }, 1.05, "res"),
            Ok(())
        );
        assert_eq!(h.calls, vec!["set_scale 8 9 1.05 res".to_string()]);

        let mut h = Mock::new();
        h.scale_result = Err("bad value");
        assert_eq!(
            set_body_scale(&mut h, Entity { a: 8, b: 9 }, 0.0, "res"),
            Err("bad value")
        );
        assert_eq!(h.calls, vec!["set_scale 8 9 0 res".to_string()]);
    }

    #[test]
    fn reset_body_forwards_components_and_result() {
        let mut h = Mock::new();
        assert_eq!(reset_body(&mut h, Entity { a: 10, b: 11 }), Ok(()));
        assert_eq!(h.calls, vec!["reset 10 11".to_string()]);

        let mut h = Mock::new();
        h.reset_result = Err("unsupported");
        assert_eq!(
            reset_body(&mut h, Entity { a: 10, b: 11 }),
            Err("unsupported")
        );
        assert_eq!(h.calls, vec!["reset 10 11".to_string()]);
    }

    #[test]
    fn body_resource_stopped_forwards_name() {
        let mut h = Mock::new();
        body_resource_stopped(&mut h, "my-resource");
        assert_eq!(h.calls, vec!["stopped my-resource".to_string()]);
    }
}
