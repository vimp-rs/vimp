pub const K_MIN_CONTROL: f32 = -0.5;
pub const K_MAX_CONTROL: f32 = 1.5;
pub const K_MAX_OFFSET: f32 = K_MAX_CONTROL - K_MIN_CONTROL;
pub const K_MAX_OWN: f32 = 16.0;
pub const K_MIN_SIZE: f32 = 0.942;
pub const K_MAX_SIZE: f32 = 1.15;
pub const K_MAX_CONTROLS: usize = 256;
pub const K_MAX_PEDS: usize = 128;
pub const K_FIGHTS: i32 = 45;
pub const K_FIGHT_MS: u64 = 3000;
pub const K_SETTLE_MS: u64 = 500;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Control {
    pub id: u32,
    pub value: f32,
}

pub fn never(id: u32) -> bool {
    matches!(id, 0x9C978205 | 0x5EBEBBE7 | 0x0B8484E2 | 0x976BDCAB)
}

pub fn parse_id(s: &str, id: &mut u32) -> bool {
    let mut t = s;
    if t.starts_with("0x") || t.starts_with("0X") {
        t = &t[2..];
    }
    let mut v = 0u32;
    let mut n = 0usize;
    for ch in t.chars() {
        let d = match ch {
            '0'..='9' => ch as u32 - '0' as u32,
            'a'..='f' => ch as u32 - 'a' as u32 + 10,
            'A'..='F' => ch as u32 - 'A' as u32 + 10,
            _ => return false,
        };
        if n == 8 {
            return false;
        }
        v = (v << 4) | d;
        n += 1;
    }
    if n == 0 || v == 0 {
        return false;
    }
    *id = v;
    true
}

pub fn same(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-4
}

pub fn same_by(a: f32, b: f32, by: f32) -> bool {
    (a - b).abs() <= by
}

pub fn sane(v: f32) -> bool {
    v.is_finite() && v.abs() <= K_MAX_OWN
}

pub fn control_for(own: f32, offset: f32) -> f32 {
    (own + offset).clamp(own.min(K_MIN_CONTROL), own.max(K_MAX_CONTROL))
}

pub fn size_for(own: f32, scale: f32) -> f32 {
    (own * scale).clamp(own.min(K_MIN_SIZE), own.max(K_MAX_SIZE))
}

pub fn size_pair(m: &[f32; 16], less1: &mut f32) -> bool {
    if !m[7].is_finite() || !m[11].is_finite() || m[7].abs() > 0.3 || (m[7] - m[11]).abs() > 1e-5 {
        return false;
    }
    *less1 = m[7];
    true
}

pub fn same_place(a: &[f32; 16], b: &[f32; 16]) -> bool {
    for i in 12..15 {
        if !((a[i] - b[i]).abs() <= 1.0) {
            return false;
        }
    }
    true
}

pub trait Body {
    fn ped(&self) -> u64;
    fn alive(&mut self) -> bool;
    fn store(&mut self) -> u64;
    fn read(&mut self, id: u32, value: &mut f32) -> bool;
    fn write(&mut self, id: u32, value: f32) -> bool;
    fn list(&mut self, out: &mut Vec<Control>);
    fn read_size(&mut self, size: &mut f32) -> bool;
    fn write_size(&mut self, size: f32) -> bool;
}

pub trait Engine {
    fn supported(&mut self) -> bool;
    fn open(&mut self, a: u64, b: u64) -> Option<Box<dyn Body>>;
}

#[derive(Debug, Clone, Default)]
struct Held {
    id: u32,
    offset: f32,
    own: f32,
    ours: f32,
    known: bool,
    left_to_game: bool,
    fights: i32,
    since: u64,
}

#[derive(Default)]
pub struct Shape {
    held: Vec<Held>,
    store: u64,
    settling: bool,
    settled: u64,
}

impl Shape {
    pub fn any(&self) -> bool {
        !self.held.is_empty()
    }

    pub fn set(&mut self, body: &mut dyn Body, offsets: &[Control], now: u64) -> Result<(), &'static str> {
        let s = body.store();
        if s == 0 {
            return Err("not ready");
        }
        let mut here = offsets.is_empty();
        for c in offsets {
            let mut v = 0f32;
            here = here || body.read(c.id, &mut v);
        }
        if !here {
            self.clear(body);
            return Err("none of the controls is on this ped");
        }
        let mut i = 0;
        while i < self.held.len() {
            let stays = offsets.iter().any(|c| c.id == self.held[i].id);
            if !stays {
                Self::put_back(body, &self.held[i]);
                self.held.remove(i);
            } else {
                i += 1;
            }
        }
        for c in offsets {
            if let Some(h) = self.held.iter_mut().find(|x| x.id == c.id) {
                if h.offset != c.value {
                    h.offset = c.value;
                    h.left_to_game = false;
                    h.fights = 0;
                }
            } else {
                self.held.push(Held {
                    id: c.id,
                    offset: c.value,
                    ..Default::default()
                });
            }
        }
        if self.store == 0 {
            self.store = s;
        }
        self.step(body, now);
        Ok(())
    }

    pub fn step(&mut self, body: &mut dyn Body, now: u64) {
        if self.held.is_empty() {
            return;
        }
        let s = body.store();
        if s == 0 {
            return;
        }
        if s != self.store {
            self.store = s;
            self.settling = true;
            self.settled = now + K_SETTLE_MS;
        }
        if self.settling {
            if now < self.settled {
                return;
            }
            self.settling = false;
            for h in &mut self.held {
                let mut cur = 0f32;
                h.known = h.known && body.read(h.id, &mut cur) && same(cur, h.ours);
                h.left_to_game = false;
                h.fights = 0;
            }
        }
        for h in &mut self.held {
            Self::hold(body, h, now);
        }
    }

    pub fn clear(&mut self, body: &mut dyn Body) {
        if body.store() != 0 {
            for h in &self.held {
                Self::put_back(body, h);
            }
        }
        self.held.clear();
        self.store = 0;
        self.settling = false;
    }

    pub fn offsets(&self, out: &mut Vec<Control>) {
        for h in &self.held {
            if h.known && !h.left_to_game {
                out.push(Control {
                    id: h.id,
                    value: h.offset,
                });
            }
        }
    }

    pub fn own(&self, id: u32, value: &mut f32) -> bool {
        for h in &self.held {
            if h.id == id && h.known && !h.left_to_game {
                *value = h.own;
                return true;
            }
        }
        false
    }

    fn hold(body: &mut dyn Body, h: &mut Held, now: u64) {
        let mut cur = 0f32;
        if h.left_to_game || !body.read(h.id, &mut cur) || !sane(cur) {
            return;
        }
        if !h.known {
            h.own = cur;
            h.ours = cur;
            h.known = true;
        }
        let want = control_for(h.own, h.offset);
        if same(cur, want) {
            h.ours = want;
            return;
        }
        if !same(cur, h.ours) {
            if h.fights == 0 || now.saturating_sub(h.since) > K_FIGHT_MS {
                h.fights = 0;
                h.since = now;
            }
            h.fights += 1;
            if h.fights > K_FIGHTS {
                h.left_to_game = true;
                return;
            }
        }
        if body.write(h.id, want) {
            h.ours = want;
        }
    }

    fn put_back(body: &mut dyn Body, h: &Held) {
        let mut cur = 0f32;
        if h.known
            && !h.left_to_game
            && body.read(h.id, &mut cur)
            && same(cur, h.ours)
            && !same(cur, h.own)
        {
            body.write(h.id, h.own);
        }
    }
}

pub struct Size {
    on: bool,
    own: f32,
    want: f32,
}

impl Default for Size {
    fn default() -> Self {
        Size {
            on: false,
            own: 1.0,
            want: 1.0,
        }
    }
}

impl Size {
    pub fn any(&self) -> bool {
        self.on
    }

    pub fn set(&mut self, body: &mut dyn Body, scale: f32) -> Result<(), &'static str> {
        if !self.on {
            let mut cur = 0f32;
            if !body.read_size(&mut cur) {
                return Err("not ready");
            }
            self.own = cur;
        }
        let want = size_for(self.own, scale);
        if !body.write_size(want) {
            return Err("not ready");
        }
        self.want = want;
        self.on = !same_by(want, self.own, 1e-5);
        Ok(())
    }

    pub fn step(&mut self, body: &mut dyn Body) {
        if self.on {
            body.write_size(self.want);
        }
    }

    pub fn clear(&mut self, body: &mut dyn Body) {
        if self.on {
            body.write_size(self.own);
        }
        self.on = false;
    }
}

struct Entry {
    body: Box<dyn Body>,
    shape: Shape,
    size: Size,
    shape_owner: String,
    size_owner: String,
}

pub struct Peds<E: Engine> {
    engine: E,
    held: Vec<Entry>,
}

impl<E: Engine> Peds<E> {
    pub fn new(engine: E) -> Self {
        Peds {
            engine,
            held: Vec::new(),
        }
    }

    pub fn set_shape(
        &mut self,
        a: u64,
        b: u64,
        asked: &[Control],
        owner: &str,
        now: u64,
    ) -> Result<(), &'static str> {
        if asked.len() > K_MAX_CONTROLS {
            return Err("too many controls");
        }
        let mut offsets = Vec::new();
        for c in asked {
            if !c.value.is_finite() {
                return Err("bad value");
            }
            if c.value != 0.0 && !never(c.id) {
                offsets.push(Control {
                    id: c.id,
                    value: c.value.clamp(-K_MAX_OFFSET, K_MAX_OFFSET),
                });
            }
        }
        let idx = self.entry(a, b)?;
        let mut why: Result<(), &'static str> = Ok(());
        if offsets.is_empty() && asked.iter().any(|c| never(c.id)) {
            let e = &mut self.held[idx];
            e.shape.clear(e.body.as_mut());
            why = Err("none of the controls is on this ped");
        } else if offsets.is_empty() {
            let e = &mut self.held[idx];
            e.shape.clear(e.body.as_mut());
        } else {
            let e = &mut self.held[idx];
            why = e.shape.set(e.body.as_mut(), &offsets, now);
            if why.is_ok() {
                e.shape_owner = owner.to_string();
            }
        }
        if !self.engine.supported() {
            why = Err("unsupported");
        }
        self.drop_idle();
        why
    }

    pub fn set_scale(
        &mut self,
        a: u64,
        b: u64,
        scale: f32,
        owner: &str,
    ) -> Result<(), &'static str> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err("bad value");
        }
        let idx = self.entry(a, b)?;
        let e = &mut self.held[idx];
        let why = e.size.set(e.body.as_mut(), scale);
        if why.is_ok() {
            e.size_owner = owner.to_string();
        }
        self.drop_idle();
        why
    }

    pub fn reset(&mut self, a: u64, b: u64) -> Result<(), &'static str> {
        let idx = self.entry(a, b)?;
        let e = &mut self.held[idx];
        e.shape.clear(e.body.as_mut());
        e.size.clear(e.body.as_mut());
        self.drop_idle();
        if self.engine.supported() {
            Ok(())
        } else {
            Err("unsupported")
        }
    }

    pub fn shape(&mut self, a: u64, b: u64, out: &mut Vec<Control>) -> bool {
        if let Ok(idx) = self.entry(a, b) {
            self.held[idx].shape.offsets(out);
        }
        self.drop_idle();
        !out.is_empty()
    }

    pub fn controls(&mut self, a: u64, b: u64, out: &mut Vec<Control>) -> Result<(), &'static str> {
        let idx = self.entry(a, b)?;
        let e = &mut self.held[idx];
        let mut why: Result<(), &'static str> = Ok(());
        if e.body.store() == 0 {
            why = Err("not ready");
        } else {
            e.body.list(out);
        }
        out.retain(|c| !never(c.id) && sane(c.value));
        for c in out.iter_mut() {
            let mut v = c.value;
            if e.shape.own(c.id, &mut v) {
                c.value = v;
            }
        }
        if !self.engine.supported() {
            why = Err("unsupported");
        }
        self.drop_idle();
        if why.is_ok() && out.is_empty() {
            why = Err("not ready");
        }
        why
    }

    pub fn step(&mut self, now: u64) {
        let mut i = 0;
        while i < self.held.len() {
            if !self.engine.supported() {
                self.held.clear();
                return;
            }
            if !self.held[i].body.alive() {
                self.held.remove(i);
                continue;
            }
            let e = &mut self.held[i];
            e.shape.step(e.body.as_mut(), now);
            e.size.step(e.body.as_mut());
            i += 1;
        }
    }

    pub fn resource_stopped(&mut self, name: &str) {
        for e in &mut self.held {
            if !self.engine.supported() || !e.body.alive() {
                continue;
            }
            if e.shape.any() && e.shape_owner == name {
                e.shape.clear(e.body.as_mut());
            }
            if e.size.any() && e.size_owner == name {
                e.size.clear(e.body.as_mut());
            }
        }
        self.drop_idle();
    }

    pub fn clear(&mut self) {
        for e in &mut self.held {
            if !self.engine.supported() || !e.body.alive() {
                continue;
            }
            e.shape.clear(e.body.as_mut());
            e.size.clear(e.body.as_mut());
        }
        self.held.clear();
    }

    pub fn count(&self) -> usize {
        self.held.len()
    }

    fn entry(&mut self, a: u64, b: u64) -> Result<usize, &'static str> {
        if !self.engine.supported() {
            return Err("unsupported");
        }
        let mut body = if a != 0 || b != 0 {
            self.engine.open(a, b)
        } else {
            None
        };
        let ready = match body.as_mut() {
            Some(x) => x.alive(),
            None => false,
        };
        if !ready {
            return Err(if self.engine.supported() {
                "no ped"
            } else {
                "unsupported"
            });
        }
        let body = body.take().unwrap();
        let ped = body.ped();
        let mut i = 0;
        while i < self.held.len() {
            if self.held[i].body.ped() == ped {
                if self.held[i].body.alive() {
                    return Ok(i);
                }
                self.held.remove(i);
                break;
            }
            i += 1;
        }
        if self.held.len() >= K_MAX_PEDS {
            return Err("too many peds");
        }
        self.held.push(Entry {
            body,
            shape: Shape::default(),
            size: Size::default(),
            shape_owner: String::new(),
            size_owner: String::new(),
        });
        Ok(self.held.len() - 1)
    }

    fn drop_idle(&mut self) {
        self.held
            .retain(|e| e.shape.any() || e.size.any());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::rc::Rc;

    const K_NECK: u32 = 0x334633C1;
    const K_BELLY: u32 = 0xEFC858C0;
    const K_HEAD: u32 = 0x0B8484E2;

    #[derive(Clone)]
    struct Ped {
        controls: BTreeMap<u32, f32>,
        size: f32,
        object: u64,
        store: u64,
        writes: i32,
    }

    struct World {
        peds: BTreeMap<u64, Ped>,
        ok: bool,
        now: u64,
    }

    struct FakeBody {
        w: Rc<RefCell<World>>,
        reference: u64,
        object: u64,
    }

    impl Body for FakeBody {
        fn ped(&self) -> u64 {
            self.object
        }
        fn alive(&mut self) -> bool {
            let w = self.w.borrow();
            w.peds
                .get(&self.reference)
                .map(|p| p.object == self.object)
                .unwrap_or(false)
        }
        fn store(&mut self) -> u64 {
            self.w
                .borrow()
                .peds
                .get(&self.reference)
                .map(|p| p.store)
                .unwrap_or(0)
        }
        fn read(&mut self, id: u32, value: &mut f32) -> bool {
            let w = self.w.borrow();
            match w.peds.get(&self.reference).and_then(|p| p.controls.get(&id)) {
                Some(v) => {
                    *value = *v;
                    true
                }
                None => false,
            }
        }
        fn write(&mut self, id: u32, value: f32) -> bool {
            let mut w = self.w.borrow_mut();
            let p = w.peds.get_mut(&self.reference).unwrap();
            p.controls.insert(id, value);
            p.writes += 1;
            true
        }
        fn list(&mut self, out: &mut Vec<Control>) {
            let w = self.w.borrow();
            if let Some(p) = w.peds.get(&self.reference) {
                for (&id, &v) in &p.controls {
                    out.push(Control { id, value: v });
                }
            }
        }
        fn read_size(&mut self, size: &mut f32) -> bool {
            let w = self.w.borrow();
            if let Some(p) = w.peds.get(&self.reference) {
                *size = p.size;
                return p.size != 0.0;
            }
            false
        }
        fn write_size(&mut self, size: f32) -> bool {
            let mut w = self.w.borrow_mut();
            let p = w.peds.get_mut(&self.reference).unwrap();
            if p.size == 0.0 {
                return false;
            }
            p.size = size;
            true
        }
    }

    struct FakeEngine {
        w: Rc<RefCell<World>>,
    }

    impl Engine for FakeEngine {
        fn supported(&mut self) -> bool {
            self.w.borrow().ok
        }
        fn open(&mut self, a: u64, _b: u64) -> Option<Box<dyn Body>> {
            let w = self.w.borrow();
            let p = w.peds.get(&a)?;
            let object = p.object;
            drop(w);
            Some(Box::new(FakeBody {
                w: self.w.clone(),
                reference: a,
                object,
            }))
        }
    }

    struct Game {
        w: Rc<RefCell<World>>,
        peds: Peds<FakeEngine>,
    }

    impl Game {
        fn new() -> Self {
            let mut peds = BTreeMap::new();
            peds.insert(
                1,
                Ped {
                    controls: BTreeMap::from([(K_NECK, 0.2), (K_BELLY, 1.4), (K_HEAD, 0.0)]),
                    size: 0.942,
                    object: 0x100,
                    store: 0x900,
                    writes: 0,
                },
            );
            peds.insert(
                2,
                Ped {
                    controls: BTreeMap::from([(K_NECK, 0.0)]),
                    size: 1.0,
                    object: 0x200,
                    store: 0xA00,
                    writes: 0,
                },
            );
            let w = Rc::new(RefCell::new(World {
                peds,
                ok: true,
                now: 1000,
            }));
            let engine = FakeEngine { w: w.clone() };
            Game {
                w,
                peds: Peds::new(engine),
            }
        }
        fn frame(&mut self, ms: u64) {
            let now = {
                let mut w = self.w.borrow_mut();
                w.now += ms;
                w.now
            };
            self.peds.step(now);
        }
        fn shape(&mut self, ped: u64, c: &[Control]) -> Result<(), &'static str> {
            self.shape_owner(ped, c, "r")
        }
        fn shape_owner(&mut self, ped: u64, c: &[Control], owner: &str) -> Result<(), &'static str> {
            let now = self.w.borrow().now;
            self.peds.set_shape(ped, 0, c, owner, now)
        }
        fn at(&self, ped: u64, id: u32) -> f32 {
            self.w
                .borrow()
                .peds
                .get(&ped)
                .and_then(|p| p.controls.get(&id))
                .copied()
                .unwrap_or(0.0)
        }
    }

    fn c(id: u32, value: f32) -> Control {
        Control { id, value }
    }

    #[test]
    fn ids_parse() {
        let mut id = 0u32;
        assert!(parse_id("334633c1", &mut id) && id == K_NECK);
        assert!(parse_id("0x0B8484E2", &mut id) && id == K_HEAD);
        assert!(
            !parse_id("", &mut id)
                && !parse_id("0x", &mut id)
                && !parse_id("334633c10", &mut id)
                && !parse_id("neck", &mut id)
                && !parse_id("0", &mut id)
        );
    }

    #[test]
    fn hold_and_restore() {
        let mut g = Game::new();
        assert_eq!(
            g.shape(1, &[c(K_NECK, 0.4), c(K_BELLY, 0.4), c(0x1234, 1.0)]),
            Ok(())
        );
        assert!(same(g.at(1, K_NECK), 0.6));
        assert!(same(g.at(1, K_BELLY), 1.5));
        assert!(!g.w.borrow().peds[&1].controls.contains_key(&0x1234));
        assert!(same(g.at(2, K_NECK), 0.0));
        let mut got = Vec::new();
        assert_eq!(g.peds.controls(1, 0, &mut got), Ok(()));
        assert_eq!(got.len(), 2);
        let mut own = true;
        for x in &got {
            own = own && same(x.value, if x.id == K_NECK { 0.2 } else { 1.4 });
        }
        assert!(own);
        got.clear();
        assert!(g.peds.shape(1, 0, &mut got) && got.len() == 2 && same(got[0].value, 0.4));

        let before = g.w.borrow().peds[&1].writes;
        for _ in 0..100 {
            g.frame(16);
        }
        assert_eq!(g.w.borrow().peds[&1].writes, before);
        g.w.borrow_mut().peds.get_mut(&1).unwrap().controls.insert(K_NECK, 0.2);
        g.frame(16);
        assert!(same(g.at(1, K_NECK), 0.6));

        assert_eq!(g.shape(1, &[c(K_NECK, -2.0)]), Ok(()));
        assert!(same(g.at(1, K_NECK), -0.5));
        assert!(same(g.at(1, K_BELLY), 1.4));
        g.w.borrow_mut().peds.get_mut(&1).unwrap().controls.insert(0x1234, 0.0);
        assert_eq!(g.shape(1, &[]), Ok(()));
        assert!(same(g.at(1, K_NECK), 0.2) && g.peds.count() == 0);
        got.clear();
        assert!(!g.peds.shape(1, 0, &mut got));

        g.w.borrow_mut().peds.get_mut(&1).unwrap().controls.remove(&K_BELLY);
        g.shape(1, &[c(K_NECK, 0.1), c(K_BELLY, 0.1)]).unwrap();
        g.w.borrow_mut().peds.get_mut(&1).unwrap().controls.insert(K_BELLY, 0.3);
        g.frame(16);
        assert!(same(g.at(1, K_BELLY), 0.4));
        g.w.borrow_mut().peds.get_mut(&1).unwrap().controls.insert(K_NECK, 0.9);
        g.peds.reset(1, 0).unwrap();
        assert!(same(g.at(1, K_NECK), 0.9));

        g.w.borrow_mut().peds.get_mut(&1).unwrap().controls.insert(K_NECK, 2.0);
        g.shape(1, &[c(K_NECK, 0.5)]).unwrap();
        assert!(same(g.at(1, K_NECK), 2.0));
    }

    #[test]
    fn refuses_and_bounds() {
        let mut g = Game::new();
        assert_eq!(g.shape(9, &[c(K_NECK, 0.1)]), Err("no ped"));
        let now = g.w.borrow().now;
        assert_eq!(g.peds.set_shape(0, 0, &[c(K_NECK, 0.1)], "r", now), Err("no ped"));
        assert_eq!(g.shape(1, &[c(K_NECK, f32::NAN)]), Err("bad value"));
        assert_eq!(g.shape(1, &[c(K_NECK, f32::INFINITY)]), Err("bad value"));
        let many = vec![c(K_NECK, 0.1); K_MAX_CONTROLS + 1];
        assert_eq!(g.shape(1, &many), Err("too many controls"));
        assert!(g.shape(1, &[c(0x1234, 0.1)]).is_err());
        assert!(g.shape(1, &[c(K_HEAD, 0.5)]).is_err() && same(g.at(1, K_HEAD), 0.0));
        assert!(never(0x976BDCAB));
        g.w.borrow_mut().peds.get_mut(&1).unwrap().store = 0;
        assert_eq!(g.shape(1, &[c(K_NECK, 0.1)]), Err("not ready"));
        assert_eq!(g.w.borrow().peds[&1].writes, 0);
        assert_eq!(g.peds.count(), 0);
        g.w.borrow_mut().peds.get_mut(&1).unwrap().store = 0x900;
        g.w.borrow_mut().peds.get_mut(&1).unwrap().controls.insert(K_NECK, f32::NAN);
        g.w.borrow_mut().peds.get_mut(&1).unwrap().controls.insert(K_BELLY, 1e20);
        g.shape(1, &[c(K_NECK, 0.1), c(K_BELLY, 0.1)]).unwrap();
        g.frame(16);
        assert_eq!(g.w.borrow().peds[&1].writes, 0);

        let mut off = Game::new();
        off.shape(1, &[c(K_NECK, 0.1)]).unwrap();
        off.w.borrow_mut().ok = false;
        let before = off.w.borrow().peds[&1].writes;
        let mut got = Vec::new();
        assert_eq!(off.shape(1, &[c(K_NECK, 0.3)]), Err("unsupported"));
        assert_eq!(off.peds.set_scale(1, 0, 1.1, "r"), Err("unsupported"));
        assert_eq!(off.peds.controls(1, 0, &mut got), Err("unsupported"));
        assert_eq!(off.peds.reset(1, 0), Err("unsupported"));
        assert!(!off.peds.shape(1, 0, &mut got));
        off.frame(16);
        off.peds.resource_stopped("r");
        off.peds.clear();
        assert_eq!(off.w.borrow().peds[&1].writes, before);
    }

    #[test]
    fn fights_and_settling() {
        let mut g = Game::new();
        g.shape(1, &[c(K_NECK, 0.4), c(K_BELLY, -0.4)]).unwrap();
        for i in 0..60 {
            g.w.borrow_mut()
                .peds
                .get_mut(&1)
                .unwrap()
                .controls
                .insert(K_NECK, 0.01 * (i % 7) as f32);
            g.frame(16);
        }
        assert!(g.at(1, K_NECK) < 0.1);
        assert!(same(g.at(1, K_BELLY), 1.0));
        let mut got = Vec::new();
        assert!(g.peds.shape(1, 0, &mut got) && got.len() == 1 && got[0].id == K_BELLY);
        g.shape(1, &[c(K_NECK, 0.4), c(K_BELLY, -0.4)]).unwrap();
        assert!(g.at(1, K_NECK) < 0.1);
        g.shape(1, &[c(K_NECK, 0.5), c(K_BELLY, -0.4)]).unwrap();
        assert!(same(g.at(1, K_NECK), 0.7));

        let mut slow = Game::new();
        slow.shape(1, &[c(K_NECK, 0.4)]).unwrap();
        for _ in 0..200 {
            slow.w.borrow_mut().peds.get_mut(&1).unwrap().controls.insert(K_NECK, 0.2);
            slow.frame(200);
        }
        assert!(same(slow.at(1, K_NECK), 0.6));

        let mut fresh = Game::new();
        fresh.shape(1, &[c(K_NECK, 0.4)]).unwrap();
        fresh.w.borrow_mut().peds.get_mut(&1).unwrap().store = 0x901;
        fresh.frame(16);
        fresh.frame(600);
        assert!(same(fresh.at(1, K_NECK), 0.6));
        fresh.w.borrow_mut().peds.get_mut(&1).unwrap().store = 0x902;
        fresh.w.borrow_mut().peds.get_mut(&1).unwrap().controls.insert(K_NECK, 0.0);
        fresh.frame(16);
        fresh.w.borrow_mut().peds.get_mut(&1).unwrap().controls.insert(K_NECK, 0.1);
        fresh.frame(16);
        assert!(same(fresh.at(1, K_NECK), 0.1));
        fresh.frame(600);
        assert!(same(fresh.at(1, K_NECK), 0.5));
        fresh.peds.reset(1, 0).unwrap();
        assert!(same(fresh.at(1, K_NECK), 0.1));
    }

    #[test]
    fn sizes_grow_shrink_and_restore() {
        let mut g = Game::new();
        assert_eq!(g.peds.set_scale(2, 0, 1.04, "r"), Ok(()));
        assert!(same(g.w.borrow().peds[&2].size, 1.04));
        g.w.borrow_mut().peds.get_mut(&2).unwrap().size = 1.0;
        g.frame(16);
        assert!(same(g.w.borrow().peds[&2].size, 1.04));
        for _ in 0..500 {
            g.w.borrow_mut().peds.get_mut(&2).unwrap().size = 1.0;
            g.frame(16);
        }
        assert!(same(g.w.borrow().peds[&2].size, 1.04));
        g.peds.set_scale(2, 0, 0.95, "r").unwrap();
        assert!(same(g.w.borrow().peds[&2].size, 0.95));
        g.peds.set_scale(2, 0, 0.5, "r").unwrap();
        assert!(same(g.w.borrow().peds[&2].size, K_MIN_SIZE));
        g.peds.set_scale(2, 0, 9.0, "r").unwrap();
        assert!(same(g.w.borrow().peds[&2].size, K_MAX_SIZE));
        g.peds.set_scale(2, 0, 1.0, "r").unwrap();
        assert!(same(g.w.borrow().peds[&2].size, 1.0) && g.peds.count() == 0);
        g.peds.set_scale(1, 0, 0.9, "r").unwrap();
        assert!(same(g.w.borrow().peds[&1].size, 0.942));
        assert_eq!(g.peds.set_scale(2, 0, 0.0, "r"), Err("bad value"));
        assert_eq!(g.peds.set_scale(2, 0, f32::NAN, "r"), Err("bad value"));
        g.w.borrow_mut().peds.get_mut(&2).unwrap().size = 0.0;
        assert_eq!(g.peds.set_scale(2, 0, 1.1, "r"), Err("not ready"));

        let m: [f32; 16] = [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -0.058, 0.0, 0.0, 1.0, -0.058, 5.0, 6.0, 7.0, 0.0,
        ];
        let mut n = m;
        let mut less1 = 0f32;
        assert!(size_pair(&m, &mut less1) && same(less1, -0.058) && same_place(&m, &n));
        n[11] = 0.0;
        n[12] = 7.0;
        assert!(!size_pair(&n, &mut less1) && !same_place(&m, &n));
        n[7] = 1.0;
        n[11] = 1.0;
        assert!(!size_pair(&n, &mut less1));
    }

    #[test]
    fn owners_and_replaced_peds() {
        let mut g = Game::new();
        g.shape_owner(1, &[c(K_NECK, 0.4)], "clothes").unwrap();
        g.peds.set_scale(1, 0, 1.05, "creator").unwrap();
        g.shape_owner(2, &[c(K_NECK, 0.3)], "creator").unwrap();
        g.peds.resource_stopped("creator");
        assert!(
            same(g.at(1, K_NECK), 0.6)
                && same(g.w.borrow().peds[&1].size, 0.942)
                && same(g.at(2, K_NECK), 0.0)
        );
        assert_eq!(g.peds.count(), 1);
        g.shape(2, &[c(K_NECK, 0.3)]).unwrap();
        g.peds.clear();
        assert!(same(g.at(1, K_NECK), 0.2) && same(g.at(2, K_NECK), 0.0) && g.peds.count() == 0);

        g.shape(2, &[c(K_NECK, 0.3)]).unwrap();
        {
            let mut w = g.w.borrow_mut();
            let p = w.peds.get_mut(&2).unwrap();
            p.object = 0x201;
            p.controls.insert(K_NECK, 0.05);
        }
        g.frame(16);
        assert!(same(g.at(2, K_NECK), 0.05) && g.peds.count() == 0);
        g.shape(2, &[c(K_NECK, 0.3)]).unwrap();
        g.w.borrow_mut().peds.remove(&2);
        g.frame(16);
        assert!(g.peds.count() == 0 && !g.w.borrow().peds.contains_key(&2));

        {
            let mut w = g.w.borrow_mut();
            let p = w.peds[&1].clone();
            w.peds.insert(3, p);
        }
        assert!(g.shape(1, &[c(K_NECK, 0.1)]).is_ok());
        assert!(g.shape(3, &[c(K_NECK, 0.1)]).is_ok());
        assert_eq!(g.peds.count(), 1);

        let mut many = Game::new();
        for i in 10..10 + K_MAX_PEDS as u64 {
            many.w.borrow_mut().peds.insert(
                i,
                Ped {
                    controls: BTreeMap::from([(K_NECK, 0.0)]),
                    size: 1.0,
                    object: 0x1000 + i,
                    store: 0x900,
                    writes: 0,
                },
            );
            assert_eq!(many.shape(i, &[c(K_NECK, 0.1)]), Ok(()));
        }
        assert_eq!(many.peds.count(), K_MAX_PEDS);
        assert_eq!(many.shape(1, &[c(K_NECK, 0.1)]), Err("too many peds"));
        many.w.borrow_mut().peds.remove(&10);
        many.frame(16);
        assert_eq!(many.shape(1, &[c(K_NECK, 0.1)]), Ok(()));
    }
}
