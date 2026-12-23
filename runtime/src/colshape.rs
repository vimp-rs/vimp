pub const TYPES: i32 = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Circle = 1,
    Cuboid = 2,
    Cylinder = 3,
    Polygon = 4,
    Rectangle = 5,
    Sphere = 6,
}

impl Kind {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Kind::Circle),
            2 => Some(Kind::Cuboid),
            3 => Some(Kind::Cylinder),
            4 => Some(Kind::Polygon),
            5 => Some(Kind::Rectangle),
            6 => Some(Kind::Sphere),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Place {
    pub entity: i32,
    pub kind: i32,
    pub pos: [f64; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crossing {
    pub enter: bool,
    pub entity: i32,
    pub shape: i32,
}

#[derive(Debug, Clone, Default)]
pub struct Shape {
    pub id: i32,
    pub resource: String,
    pub kind: u8,
    pub data: Vec<f64>,
    pub low: [f64; 3],
    pub high: [f64; 3],
    pub sin: f64,
    pub cos: f64,
    pub unseen: u16,
}

impl Shape {
    pub fn contains(&self, p: &[f64; 3]) -> bool {
        for i in 0..3 {
            if !(self.low[i] <= p[i] && p[i] <= self.high[i]) {
                return false;
            }
        }
        let square = |i: usize| (p[i] - self.data[i]) * (p[i] - self.data[i]);
        match self.kind {
            x if x == Kind::Circle as u8 => square(0) + square(1) <= self.data[2] * self.data[2],
            x if x == Kind::Cylinder as u8 => square(0) + square(1) <= self.data[3] * self.data[3],
            x if x == Kind::Sphere as u8 => square(0) + square(1) + square(2) <= self.data[3] * self.data[3],
            x if x == Kind::Rectangle as u8 => {
                let dx = p[0] - self.data[0];
                let dy = p[1] - self.data[1];
                (dx * self.cos + dy * self.sin).abs() <= self.data[3] / 2.0
                    && (dy * self.cos - dx * self.sin).abs() <= self.data[4] / 2.0
            }
            x if x == Kind::Polygon as u8 => {
                let mut inside = false;
                let mut j = self.data.len() - 2;
                let mut i = 2usize;
                while i < self.data.len() {
                    let (ax, ay) = (self.data[i], self.data[i + 1]);
                    let (bx, by) = (self.data[j], self.data[j + 1]);
                    if (ay > p[1]) != (by > p[1]) && p[0] < (bx - ax) * (p[1] - ay) / (by - ay) + ax {
                        inside = !inside;
                    }
                    j = i;
                    i += 2;
                }
                inside
            }
            _ => true,
        }
    }
}

pub fn measure(s: &mut Shape) -> bool {
    let endless = f64::INFINITY;
    if s.data.iter().any(|&v| !(v.abs() <= f32::MAX as f64)) {
        return false;
    }
    let d = &s.data;
    let middle: [f64; 3];
    let half: [f64; 3];
    let kind = s.kind;
    if kind == Kind::Circle as u8 && d.len() == 3 {
        middle = [d[0], d[1], 0.0];
        half = [d[2], d[2], endless];
    } else if kind == Kind::Cuboid as u8 && d.len() == 6 {
        middle = [d[0], d[1], d[2]];
        half = [d[3] / 2.0, d[4] / 2.0, d[5] / 2.0];
    } else if kind == Kind::Cylinder as u8 && d.len() == 5 {
        middle = [d[0], d[1], d[2]];
        half = [d[3], d[3], d[4] / 2.0];
    } else if kind == Kind::Sphere as u8 && d.len() == 4 {
        middle = [d[0], d[1], d[2]];
        half = [d[3], d[3], d[3]];
    } else if kind == Kind::Rectangle as u8 && d.len() == 6 && d[3] > 0.0 && d[4] > 0.0 {
        s.sin = d[5].sin();
        s.cos = d[5].cos();
        let sn = s.sin.abs() / 2.0;
        let cs = s.cos.abs() / 2.0;
        middle = [d[0], d[1], 0.0];
        half = [d[3] * cs + d[4] * sn, d[3] * sn + d[4] * cs, endless];
    } else if kind == Kind::Polygon as u8 && d.len() >= 8 && d.len() % 2 == 0 && d[0] <= d[1] {
        s.low[0] = endless;
        s.low[1] = endless;
        s.high[0] = -endless;
        s.high[1] = -endless;
        s.low[2] = d[0];
        s.high[2] = d[1];
        for i in 2..d.len() {
            let axis = i % 2;
            s.low[axis] = s.low[axis].min(d[i]);
            s.high[axis] = s.high[axis].max(d[i]);
        }
        return true;
    } else {
        return false;
    }
    for i in 0..3 {
        if !(half[i] > 0.0) {
            return false;
        }
        s.low[i] = middle[i] - half[i];
        s.high[i] = middle[i] + half[i];
    }
    true
}

#[derive(Default)]
struct Seen {
    place: Place,
    inside: Vec<i32>,
}

#[derive(Default)]
pub struct Set {
    last: i32,
    shapes: Vec<Shape>,
    seen: Vec<Seen>,
    changed: bool,
}

impl Set {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn create(&mut self, resource: &str, kind: u8, data: Vec<f64>) -> i32 {
        let mut s = Shape {
            resource: resource.to_string(),
            kind,
            data,
            cos: 1.0,
            ..Shape::default()
        };
        if self.last == i32::MAX || !measure(&mut s) {
            return -1;
        }
        self.last += 1;
        s.id = self.last;
        self.shapes.push(s);
        self.changed = true;
        self.last
    }

    pub fn find(&self, id: i32) -> Option<&Shape> {
        let idx = self.shapes.binary_search_by(|s| s.id.cmp(&id)).ok()?;
        Some(&self.shapes[idx])
    }

    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty()
    }

    pub fn erase(&mut self, id: i32) {
        self.drop_where(|s| s.id == id);
    }

    pub fn resource_stopped(&mut self, resource: &str) {
        self.drop_where(|s| s.resource == resource);
    }

    pub fn detect(&mut self, id: i32, kind: i32, on: bool) {
        let Some(s) = self.shapes.iter_mut().find(|s| s.id == id) else { return };
        if !(0..TYPES).contains(&kind) {
            return;
        }
        let bit = 1u16 << kind;
        let unseen = if on { s.unseen & !bit } else { s.unseen | bit };
        self.changed |= unseen != s.unseen;
        s.unseen = unseen;
    }

    pub fn detects(&self, id: i32, kind: i32) -> bool {
        self.find(id).is_some_and(|s| (0..TYPES).contains(&kind) && (s.unseen & (1u16 << kind)) == 0)
    }

    pub fn step(&mut self, mut places: Vec<Place>) -> Vec<Crossing> {
        let mut out = Vec::new();
        if self.shapes.is_empty() {
            self.seen.clear();
            return out;
        }
        places.sort_by_key(|p| p.entity);
        let mut now: Vec<Seen> = Vec::with_capacity(places.len());
        let mut was = 0usize;
        for p in places {
            if now.last().is_some_and(|s| s.place.entity == p.entity) {
                continue;
            }
            while was < self.seen.len() && self.seen[was].place.entity < p.entity {
                Self::left(&self.seen[was], &self.shapes, &mut out);
                was += 1;
            }
            let mut s = if was < self.seen.len() && self.seen[was].place.entity == p.entity {
                let s = std::mem::take(&mut self.seen[was]);
                was += 1;
                s
            } else {
                Seen::default()
            };
            let still = !self.changed
                && s.place.entity == p.entity
                && s.place.kind == p.kind
                && p.pos == s.place.pos;
            s.place = p;
            if !still {
                let mut inside = Vec::new();
                for shape in &self.shapes {
                    if (shape.unseen & (1u16 << p.kind)) == 0 && shape.contains(&p.pos) {
                        inside.push(shape.id);
                    }
                }
                for &id in &s.inside {
                    if inside.binary_search(&id).is_err() && self.find(id).is_some() {
                        out.push(Crossing { enter: false, entity: p.entity, shape: id });
                    }
                }
                for &id in &inside {
                    if s.inside.binary_search(&id).is_err() {
                        out.push(Crossing { enter: true, entity: p.entity, shape: id });
                    }
                }
                s.inside = inside;
            }
            now.push(s);
        }
        while was < self.seen.len() {
            Self::left(&self.seen[was], &self.shapes, &mut out);
            was += 1;
        }
        self.seen = now;
        self.changed = false;
        out
    }

    fn left(s: &Seen, shapes: &[Shape], out: &mut Vec<Crossing>) {
        for &id in &s.inside {
            if shapes.iter().any(|shape| shape.id == id) {
                out.push(Crossing { enter: false, entity: s.place.entity, shape: id });
            }
        }
    }

    fn drop_where<F: Fn(&Shape) -> bool>(&mut self, gone: F) {
        let before = self.shapes.len();
        self.shapes.retain(|s| !gone(s));
        self.changed |= self.shapes.len() != before;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(set: &mut Set, places: Vec<Place>) -> String {
        let mut s = String::new();
        for c in set.step(places) {
            s.push_str(&format!("{}{}@{} ", if c.enter { "+" } else { "-" }, c.entity, c.shape));
        }
        s
    }

    fn create(kind: Kind, data: &[f64]) -> (Set, i32) {
        let mut set = Set::new();
        let id = set.create("a", kind as u8, data.to_vec());
        (set, id)
    }

    #[test]
    fn kinds_measure_bounds_and_containment() {
        let (set, id) = create(Kind::Circle, &[0.0, 0.0, 5.0]);
        assert_eq!(id, 1);
        let s = set.find(id).unwrap();
        assert!(s.contains(&[3.0, 4.0, 99.0]));
        assert!(!s.contains(&[3.0, 4.1, 0.0]));
        assert!(!s.contains(&[0.0, 0.0, f64::NAN]));

        let (set, id) = create(Kind::Cuboid, &[0.0, 0.0, 0.0, 4.0, 6.0, 8.0]);
        let s = set.find(id).unwrap();
        assert!(s.contains(&[1.9, 2.9, 3.9]));
        assert!(!s.contains(&[2.1, 0.0, 0.0]));

        let (set, id) = create(Kind::Cylinder, &[0.0, 0.0, 10.0, 2.0, 4.0]);
        let s = set.find(id).unwrap();
        assert!(s.contains(&[1.0, 1.0, 11.9]));
        assert!(!s.contains(&[1.0, 1.0, 12.1]));

        let (set, id) = create(Kind::Sphere, &[0.0, 0.0, 0.0, 5.0]);
        let s = set.find(id).unwrap();
        assert!(s.contains(&[3.0, 4.0, 0.0]));
        assert!(!s.contains(&[3.0, 4.0, 0.1]));

        let (set, id) = create(Kind::Rectangle, &[0.0, 0.0, 0.0, 4.0, 2.0, std::f64::consts::FRAC_PI_2]);
        let s = set.find(id).unwrap();
        assert!(s.contains(&[0.0, 1.9, 0.0]));
        assert!(s.contains(&[1.0, 0.0, 0.0]));
        assert!(!s.contains(&[1.1, 0.0, 0.0]));

        let (set, id) = create(Kind::Polygon, &[0.0, 10.0, 0.0, 0.0, 10.0, 0.0, 10.0, 10.0, 5.0, 5.0]);
        let s = set.find(id).unwrap();
        assert!(s.contains(&[1.0, 1.0, 5.0]));
        assert!(!s.contains(&[20.0, 20.0, 5.0]));
        assert!(!s.contains(&[20.0, 20.0, 11.0]));
    }

    #[test]
    fn invalid_shapes_return_minus_one() {
        let cases: Vec<(u8, Vec<f64>)> = vec![
            (Kind::Circle as u8, vec![0.0, 0.0]),
            (Kind::Circle as u8, vec![0.0, 0.0, 0.0]),
            (Kind::Circle as u8, vec![0.0, 0.0, f64::NAN]),
            (Kind::Circle as u8, vec![0.0, 0.0, f64::from(f32::MAX) * 2.0]),
            (Kind::Cuboid as u8, vec![0.0, 0.0, 0.0, 1.0, -1.0, 1.0]),
            (Kind::Cylinder as u8, vec![0.0, 0.0, 0.0, 1.0]),
            (Kind::Sphere as u8, vec![0.0, 0.0, 0.0, 0.0]),
            (Kind::Rectangle as u8, vec![0.0, 0.0, 0.0, 4.0, 2.0]),
            (Kind::Rectangle as u8, vec![0.0, 0.0, 0.0, 0.0, 2.0, 0.0]),
            (Kind::Polygon as u8, vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0]),
            (Kind::Polygon as u8, vec![0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0]),
            (7u8, vec![]),
        ];
        for (kind, data) in cases {
            let mut set = Set::new();
            assert_eq!(set.create("a", kind, data.clone()), -1, "{kind} {data:?}");
            assert!(set.is_empty());
        }
    }

    #[test]
    fn crossings_follow_the_legacy_sequence() {
        let mut set = Set::new();
        let me = Place { entity: 1, kind: 11, pos: [1.0, 0.0, 0.0] };
        let car = Place { entity: 2, kind: 0, pos: [900.0, 0.0, 0.0] };
        let npc = Place { entity: 3, kind: 6, pos: [30.0, 0.0, 0.0] };
        assert_eq!(told(&mut set, vec![me, car]), "");
        let small = set.create("a", Kind::Sphere as u8, vec![0.0, 0.0, 0.0, 5.0]);
        let big = set.create("b", Kind::Circle as u8, vec![0.0, 0.0, 50.0]);
        assert_eq!(small, 1);
        assert_eq!(big, 2);
        assert_eq!(told(&mut set, vec![npc, car, me, me]), "+1@1 +1@2 +3@2 ");
        assert_eq!(told(&mut set, vec![me, car, npc]), "");
        assert_eq!(
            told(
                &mut set,
                vec![
                    Place { entity: 1, kind: 11, pos: [20.0, 0.0, 0.0] },
                    Place { entity: 2, kind: 0, pos: [2.0, 0.0, 0.0] },
                ]
            ),
            "-1@1 +2@1 +2@2 -3@2 "
        );
        set.detect(big, 0, false);
        set.detect(big, 14, false);
        set.detect(99, 0, false);
        assert!(!set.detects(big, 0));
        assert!(set.detects(big, 11));
        assert!(!set.detects(big, 14));
        assert!(!set.detects(big, -1));
        assert!(!set.detects(99, 0));
        assert_eq!(
            told(&mut set, vec![Place { entity: 2, kind: 0, pos: [2.0, 0.0, 0.0] }]),
            "-1@2 -2@2 "
        );
        set.erase(small);
        assert!(set.find(small).is_none() && set.find(big).is_some());
        assert_eq!(told(&mut set, vec![Place { entity: 2, kind: 0, pos: [2.0, 0.0, 0.0] }]), "");
        assert_eq!(set.create("a", Kind::Sphere as u8, vec![0.0, 0.0, 0.0, 5.0]), 3);
        set.resource_stopped("b");
        assert!(set.find(big).is_none() && !set.is_empty());
        assert_eq!(told(&mut set, vec![me]), "+1@3 ");
        assert_eq!(told(&mut set, vec![]), "-1@3 ");
    }
}
