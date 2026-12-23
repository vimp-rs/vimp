pub const MAX_CALLS: usize = 256;
pub const MAX_TEXT_BYTES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Text,
    Rect,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Command {
    pub kind: Kind,
    pub resource: String,
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub size: f32,
    pub alpha: f32,
    pub colour: u32,
    pub align: i32,
}

pub fn command() -> Command {
    Command {
        alpha: 1.0,
        ..Command::default()
    }
}

pub fn in_range(value: f64, min: f64, max: f64) -> bool {
    value.is_finite() && value >= min && value <= max
}

#[derive(Debug, Default)]
pub struct Frame {
    commands: Vec<Command>,
    calls: usize,
}

impl Frame {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn begin(&mut self) {
        self.commands.clear();
        self.calls = 0;
    }

    pub fn clear(&mut self) {
        self.commands.clear();
    }

    pub fn reserve(&mut self) -> bool {
        if self.calls >= MAX_CALLS {
            return false;
        }
        self.calls += 1;
        true
    }

    pub fn add(&mut self, command: Command) {
        self.commands.push(command);
    }

    pub fn remove(&mut self, resource: &str) {
        self.commands.retain(|c| c.resource != resource);
    }

    pub fn commands(&self) -> &[Command] {
        &self.commands
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_check_rejects_non_finite_and_out_of_range() {
        assert!(in_range(0.0, 0.0, 1.0));
        assert!(in_range(1.0, 0.0, 1.0));
        assert!(!in_range(-0.1, 0.0, 1.0));
        assert!(!in_range(1.1, 0.0, 1.0));
        assert!(!in_range(f64::NAN, 0.0, 1.0));
        assert!(!in_range(f64::INFINITY, 0.0, 1.0));
        assert!(!in_range(f64::NEG_INFINITY, -1e9, 1e9));
    }

    #[test]
    fn reserve_caps_calls_and_begin_resets_budget() {
        let mut frame = Frame::new();
        for _ in 0..MAX_CALLS {
            assert!(frame.reserve());
        }
        assert!(!frame.reserve());
        frame.clear();
        assert!(!frame.reserve());
        frame.begin();
        assert!(frame.reserve());
    }

    #[test]
    fn remove_drops_only_matching_resource_and_keeps_order() {
        let mut frame = Frame::new();
        let mut a = command();
        a.resource = "alpha".to_string();
        a.text = "hello".to_string();
        let mut b = command();
        b.resource = "beta".to_string();
        b.kind = Kind::Rect;
        b.alpha = 0.5;
        let mut c = command();
        c.resource = "alpha".to_string();
        c.x = 4.0;
        frame.add(a);
        frame.add(b);
        frame.add(c);
        frame.remove("alpha");
        assert_eq!(frame.commands().len(), 1);
        assert_eq!(frame.commands()[0].resource, "beta");
        assert_eq!(frame.commands()[0].kind, Kind::Rect);
        assert_eq!(frame.commands()[0].alpha, 0.5);
        frame.remove("missing");
        assert_eq!(frame.commands().len(), 1);
        frame.begin();
        assert!(frame.commands().is_empty());
        assert_eq!(command().alpha, 1.0);
        assert_eq!(command().kind, Kind::Text);
    }
}
