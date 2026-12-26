use crate::resource_draw::{Command, Kind};

pub trait Host {
    fn draw_commands(&mut self) -> Vec<Command>;
    fn unit(&mut self, v: f32) -> f32;
    fn plain_measure(&mut self, text: &str, size: f32) -> f32;
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, colour: u32, alpha: f32);
    fn plain(&mut self, text: &str, x: f32, y: f32, size: f32, colour: u32, alpha: f32);
}

pub fn draw_resource_commands<H: Host>(host: &mut H, pause_hud: bool) {
    if pause_hud {
        return;
    }
    let commands = host.draw_commands();
    for c in commands {
        let x = host.unit(c.x);
        let y = host.unit(c.y);
        if c.kind == Kind::Rect {
            let w = host.unit(c.width);
            let h = host.unit(c.height);
            host.rect(x, y, w, h, c.colour, c.alpha);
        } else {
            let size = host.unit(c.size);
            let width = host.plain_measure(&c.text, size);
            let left = if c.align == 1 {
                x - width / 2.0
            } else if c.align == 2 {
                x - width
            } else {
                x
            };
            host.plain(&c.text, left, y, size, c.colour, c.alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        commands: Vec<Command>,
        scale: f32,
        measures: Vec<f32>,
        calls: Vec<String>,
    }

    impl Host for Mock {
        fn draw_commands(&mut self) -> Vec<Command> {
            self.calls.push("draw_commands".into());
            self.commands.clone()
        }
        fn unit(&mut self, v: f32) -> f32 {
            self.calls.push(format!("unit {:.2}", v));
            (v * self.scale).round()
        }
        fn plain_measure(&mut self, text: &str, size: f32) -> f32 {
            self.calls.push(format!("measure {} {:.2}", text, size));
            let w = self.measures.first().copied().unwrap_or(0.0);
            if !self.measures.is_empty() {
                self.measures.remove(0);
            }
            w
        }
        fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, colour: u32, alpha: f32) {
            self.calls.push(format!(
                "rect {:.1} {:.1} {:.1} {:.1} {:06X} {:.2}",
                x, y, w, h, colour, alpha
            ));
        }
        fn plain(&mut self, text: &str, x: f32, y: f32, size: f32, colour: u32, alpha: f32) {
            self.calls.push(format!(
                "plain {} {:.1} {:.1} {:.1} {:06X} {:.2}",
                text, x, y, size, colour, alpha
            ));
        }
    }

    fn rect_cmd() -> Command {
        Command {
            kind: Kind::Rect,
            x: 10.0,
            y: 20.0,
            width: 100.0,
            height: 40.0,
            colour: 0x112233,
            alpha: 0.5,
            ..Default::default()
        }
    }

    fn text_cmd(text: &str, x: f32, align: i32) -> Command {
        Command {
            kind: Kind::Text,
            text: text.into(),
            x,
            y: 5.0,
            size: 14.0,
            colour: 0xAABBCC,
            alpha: 0.75,
            align,
            ..Default::default()
        }
    }

    #[test]
    fn pause_hud_draws_nothing_and_does_not_fetch_commands() {
        let mut h = Mock {
            commands: vec![rect_cmd()],
            scale: 1.0,
            ..Default::default()
        };
        draw_resource_commands(&mut h, true);
        assert!(h.calls.is_empty());
    }

    #[test]
    fn rect_units_and_passes_colour_and_alpha_through() {
        let mut h = Mock {
            commands: vec![rect_cmd()],
            scale: 1.25,
            ..Default::default()
        };
        draw_resource_commands(&mut h, false);
        assert_eq!(
            h.calls,
            vec![
                "draw_commands",
                "unit 10.00",
                "unit 20.00",
                "unit 100.00",
                "unit 40.00",
                "rect 13.0 25.0 125.0 50.0 112233 0.50"
            ]
        );
    }

    #[test]
    fn text_align_left_centre_and_right_use_measured_width() {
        for (align, expected_x) in [(0, "40.0"), (1, "15.0"), (2, "-10.0")] {
            let mut h = Mock {
                commands: vec![text_cmd("hola", 40.0, align)],
                scale: 1.0,
                measures: vec![50.0],
                ..Default::default()
            };
            draw_resource_commands(&mut h, false);
            assert_eq!(
                h.calls,
                vec![
                    "draw_commands".to_string(),
                    "unit 40.00".to_string(),
                    "unit 5.00".to_string(),
                    "unit 14.00".to_string(),
                    "measure hola 14.00".to_string(),
                    format!("plain hola {} 5.0 14.0 AABBCC 0.75", expected_x),
                ]
            );
        }
    }

    #[test]
    fn commands_keep_order_mixing_rects_and_text_and_unknown_align_is_left() {
        let mut h = Mock {
            commands: vec![text_cmd("a", 10.0, 7), rect_cmd(), text_cmd("b", 20.0, 2)],
            scale: 1.0,
            measures: vec![4.0, 6.0],
            ..Default::default()
        };
        draw_resource_commands(&mut h, false);
        let draws: Vec<&String> = h
            .calls
            .iter()
            .filter(|c| c.starts_with("rect") || c.starts_with("plain"))
            .collect();
        assert_eq!(
            draws,
            vec![
                &"plain a 10.0 5.0 14.0 AABBCC 0.75".to_string(),
                &"rect 10.0 20.0 100.0 40.0 112233 0.50".to_string(),
                &"plain b 14.0 5.0 14.0 AABBCC 0.75".to_string(),
            ]
        );
    }
}
