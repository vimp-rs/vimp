use std::cell::RefCell;

pub const K_MAX_ITEMS_PER_MAP: usize = 16384;
pub const K_MAX_ITEMS_TOTAL: usize = 65536;
pub const K_MAX_FILE_BYTES: usize = 8 << 20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Item {
    pub model: u64,
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    pub frozen: bool,
    pub collision: bool,
    pub visible: bool,
    pub invincible: bool,
    pub lod: i32,
}

impl Item {
    pub fn default_item() -> Self {
        Item {
            model: 0,
            pos: [0.0; 3],
            rot: [0.0; 3],
            frozen: true,
            collision: true,
            visible: true,
            invincible: true,
            lod: 0,
        }
    }
}

impl Default for Item {
    fn default() -> Self {
        Self::default_item()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hide {
    pub model: u64,
    pub pos: [f32; 3],
    pub radius: f32,
}

impl Default for Hide {
    fn default() -> Self {
        Hide {
            model: 0,
            pos: [0.0; 3],
            radius: 0.5,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Map {
    pub items: Vec<Item>,
    pub hides: Vec<Hide>,
    pub vehicles: usize,
    pub error: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RmpIssue {
    pub line: usize,
    pub code: &'static str,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RmpDiagnostics {
    pub version: i32,
    pub issue_count: usize,
    pub issues: Vec<RmpIssue>,
}

impl RmpDiagnostics {
    pub const K_MAX_REPORTED: usize = 48;

    pub fn add(&mut self, line: usize, code: &'static str) {
        self.issue_count += 1;
        if self.issues.len() < Self::K_MAX_REPORTED {
            self.issues.push(RmpIssue { line, code });
        }
    }
}

pub fn name64(name: &str) -> u64 {
    fn rotl(x: u64, r: u32) -> u64 {
        (x << r) | (x >> (64 - r))
    }
    fn fmix(mut k: u64) -> u64 {
        k ^= k >> 33;
        k = k.wrapping_mul(0xff51_afd7_ed55_8ccd);
        k ^= k >> 33;
        k = k.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        k ^= k >> 33;
        k
    }
    let bytes: Vec<u8> = name
        .bytes()
        .map(|b| if b.is_ascii_uppercase() { b + 32 } else { b })
        .collect();
    let len = bytes.len();
    let nblocks = len / 16;
    let c1: u64 = 0x87c3_7b91_1142_53d5;
    let c2: u64 = 0x4cf5_ad43_2745_937f;
    let load = |at: usize, n: usize| -> u64 {
        let mut v = 0u64;
        for i in 0..n {
            v |= (bytes[at + i] as u64) << (8 * i);
        }
        v
    };
    let mut h1 = 0u64;
    let mut h2 = 0u64;
    for i in 0..nblocks {
        let mut k1 = load(i * 16, 8);
        let mut k2 = load(i * 16 + 8, 8);
        k1 = k1.wrapping_mul(c1);
        k1 = rotl(k1, 31);
        k1 = k1.wrapping_mul(c2);
        h1 ^= k1;
        h1 = rotl(h1, 27);
        h1 = h1.wrapping_add(h2);
        h1 = h1.wrapping_mul(5).wrapping_add(0x52dc_e729);
        k2 = k2.wrapping_mul(c2);
        k2 = rotl(k2, 33);
        k2 = k2.wrapping_mul(c1);
        h2 ^= k2;
        h2 = rotl(h2, 31);
        h2 = h2.wrapping_add(h1);
        h2 = h2.wrapping_mul(5).wrapping_add(0x3849_5ab5);
    }
    let tail = nblocks * 16;
    let rest = len & 15;
    if rest > 8 {
        let mut k2 = load(tail + 8, rest - 8);
        k2 = k2.wrapping_mul(c2);
        k2 = rotl(k2, 33);
        k2 = k2.wrapping_mul(c1);
        h2 ^= k2;
    }
    if rest > 0 {
        let mut k1 = load(tail, if rest < 8 { rest } else { 8 });
        k1 = k1.wrapping_mul(c1);
        k1 = rotl(k1, 31);
        k1 = k1.wrapping_mul(c2);
        h1 ^= k1;
    }
    h1 ^= len as u64;
    h2 ^= len as u64;
    h1 = h1.wrapping_add(h2);
    h2 = h2.wrapping_add(h1);
    h1 = fmix(h1);
    h2 = fmix(h2);
    h1.wrapping_add(h2)
}

pub mod detail {
    pub fn finite3(p: &[f32; 3]) -> bool {
        p.iter().all(|v| v.is_finite() && v.abs() <= 20000.0)
    }

    pub fn num(s: &str, out: &mut f32) -> bool {
        if s.is_empty() {
            return false;
        }
        match s.parse::<f32>() {
            Ok(v) if v.is_finite() => {
                *out = v;
                true
            }
            _ => false,
        }
    }

    pub fn key(s: &str, out: &mut u64) -> bool {
        if s.is_empty() {
            return false;
        }
        let hex = s.len() > 2 && s.starts_with("0x") || s.len() > 2 && s.starts_with("0X");
        let body = if hex { &s[2..] } else { s };
        let parsed = if hex {
            u64::from_str_radix(body, 16)
        } else {
            body.parse::<u64>()
        };
        match parsed {
            Ok(v) => {
                *out = v;
                true
            }
            Err(_) => false,
        }
    }

    pub fn integer(s: &str, out: &mut i32) -> bool {
        match s.parse::<i64>() {
            Ok(v) if v >= i32::MIN as i64 && v <= i32::MAX as i64 => {
                *out = v as i32;
                true
            }
            _ => false,
        }
    }

    pub fn token(s: &str) -> bool {
        !s.is_empty()
            && s.len() <= 96
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    }

    pub fn words(line: &str) -> Vec<&str> {
        let bytes = line.as_bytes();
        let mut w = Vec::new();
        let mut i = 0usize;
        while i < bytes.len() {
            while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\r') {
                i += 1;
            }
            let mut j = i;
            while j < bytes.len() && !matches!(bytes[j], b' ' | b'\t' | b'\r') {
                j += 1;
            }
            if j > i {
                w.push(&line[i..j]);
            }
            i = j;
        }
        w
    }
}

fn spawn_at(
    w: &[&str],
    i: usize,
    it: &mut Item,
    allow_zero: bool,
) -> Option<i32> {
    if w.len() < i + 7 {
        return None;
    }
    let mut model = 0u64;
    if !detail::key(w[i], &mut model) || (model == 0 && !allow_zero) {
        return None;
    }
    it.model = model;
    if !detail::num(w[i + 1], &mut it.pos[0])
        || !detail::num(w[i + 2], &mut it.pos[1])
        || !detail::num(w[i + 3], &mut it.pos[2])
    {
        return None;
    }
    let mut h = 0f32;
    if !detail::num(w[i + 4], &mut h) || h.abs() > 360000.0 {
        return None;
    }
    let mut ty = 0i32;
    if !detail::integer(w[i + 5], &mut ty)
        || (ty != 0 && ty != 1)
        || !detail::token(w[i + 6])
        || !detail::finite3(&it.pos)
    {
        return None;
    }
    it.rot[2] = h;
    Some(ty)
}

pub fn parse_rmp(text: &str) -> Map {
    parse_rmp_diag(text, None)
}

pub fn parse_rmp_diag(text: &str, diag: Option<&mut RmpDiagnostics>) -> Map {
    let mut diag = diag;
    if let Some(d) = diag.as_deref_mut() {
        *d = RmpDiagnostics::default();
    }
    let mut m = Map::default();
    if text.len() > K_MAX_FILE_BYTES {
        m.error = "file over 8 MB".to_string();
        if let Some(d) = diag.as_deref_mut() {
            d.add(0, "size_limit");
        }
        return m;
    }
    let mut at = 0usize;
    let mut line_no = 0usize;
    let mut bad = 0usize;
    let mut version = 0i32;
    let size = text.len();
    while at <= size {
        let nl = text[at..].find('\n').map(|p| at + p);
        let line = &text[at..nl.unwrap_or(size)];
        at = match nl {
            Some(n) => n + 1,
            None => size + 1,
        };
        line_no += 1;
        let w = detail::words(line);
        if w.is_empty() || w[0].starts_with('#') {
            continue;
        }
        if version == 0 {
            if w.len() == 2
                && w[0] == "MAPLOADER_WORLD"
                && matches!(w[1], "1" | "2" | "3")
            {
                version = (w[1].as_bytes()[0] - b'0') as i32;
                if let Some(d) = diag.as_deref_mut() {
                    d.version = version;
                }
                continue;
            }
            m.error = "not a GTA6 Mapper file (no MAPLOADER_WORLD line)".to_string();
            if let Some(d) = diag.as_deref_mut() {
                d.add(line_no, "header");
            }
            return m;
        }
        if m.items.len() + m.hides.len() >= K_MAX_ITEMS_PER_MAP {
            m.error = "too many entries: the rest are left out".to_string();
            if let Some(d) = diag.as_deref_mut() {
                d.add(line_no, "entry_limit");
            }
            break;
        }
        let kind = w[0];
        let mut ok = false;
        if kind == "A" || (kind == "P" && version >= 2) {
            let mut it = Item::default();
            let mut ty = 0i32;
            ok = w.len() >= 2;
            if ok {
                match spawn_at(&w, 2, &mut it, false) {
                    Some(t) => ty = t,
                    None => ok = false,
                }
            }
            if ok && kind == "P" {
                ok = w.len() == 12 && ty == 0;
                if ok {
                    let mut col = 0i32;
                    let mut dmg = 0i32;
                    let mut lod = 0i32;
                    ok = detail::integer(w[9], &mut col)
                        && detail::integer(w[10], &mut dmg)
                        && detail::integer(w[11], &mut lod)
                        && (col == 0 || col == 1)
                        && (dmg == 0 || dmg == 1)
                        && (30..=155).contains(&lod);
                    it.collision = col == 1;
                    it.invincible = dmg == 0;
                    it.lod = lod;
                }
            } else if ok {
                ok = w.len() == 9;
            }
            if ok {
                if ty == 1 {
                    m.vehicles += 1;
                } else {
                    m.items.push(it);
                }
            }
        } else if kind == "H" || kind == "R" {
            let mut h = Hide::default();
            ok = w.len() >= 7
                && detail::token(w[2])
                && detail::num(w[3], &mut h.pos[0])
                && detail::num(w[4], &mut h.pos[1])
                && detail::num(w[5], &mut h.pos[2])
                && detail::num(w[6], &mut h.radius)
                && (0.2..=0.9).contains(&h.radius)
                && detail::finite3(&h.pos);
            if ok {
                h.model = name64(w[2]);
            }
            if ok && kind == "H" {
                ok = w.len() == 7;
            }
            if ok && kind == "R" {
                let mut it = Item::default();
                let mut ty = 0i32;
                ok = w.len() == 14;
                if ok {
                    match spawn_at(&w, 7, &mut it, true) {
                        Some(t) => ty = t,
                        None => ok = false,
                    }
                }
                if ok && ty != 0 {
                    ok = false;
                }
                if ok && it.model == 0 {
                    it.model = h.model;
                }
                if ok && m.items.len() + m.hides.len() + 2 > K_MAX_ITEMS_PER_MAP {
                    m.error = "too many entries: the rest are left out".to_string();
                    if let Some(d) = diag.as_deref_mut() {
                        d.add(line_no, "entry_limit");
                    }
                    break;
                }
                if ok {
                    m.items.push(it);
                }
            }
            if ok {
                m.hides.push(h);
            }
        }
        if !ok {
            bad += 1;
            if let Some(d) = diag.as_deref_mut() {
                let code = match kind {
                    "A" => "invalid_add",
                    "P" => {
                        if version < 2 {
                            "prop_requires_v2_or_v3"
                        } else {
                            "invalid_prop"
                        }
                    }
                    "H" => "invalid_hide",
                    "R" => "invalid_replace",
                    _ => "unknown_row",
                };
                d.add(line_no, code);
            }
        }
    }
    if version == 0 && m.error.is_empty() {
        m.error = "empty file".to_string();
        if let Some(d) = diag.as_deref_mut() {
            d.add(0, "empty");
        }
    }
    if bad != 0 && m.error.is_empty() {
        m.error = format!("{} line(s) not read", bad);
    }
    m
}

pub mod xml {
    pub fn attr(tag: &str, name: &str) -> Option<String> {
        let pat = format!(" {}=\"", name);
        let p = tag.find(&pat)? + pat.len();
        let e = tag[p..].find('"')? + p;
        Some(tag[p..e].to_string())
    }

    pub fn bool_attr(tag: &str, name: &str, def: bool) -> bool {
        match attr(tag, name) {
            Some(v) => v == "1" || v == "true",
            None => def,
        }
    }
}

pub fn parse_imz(text: &str) -> Map {
    let mut m = Map::default();
    if text.len() > K_MAX_FILE_BYTES {
        m.error = "file over 8 MB".to_string();
        return m;
    }
    if !text.contains("<IMZMap") {
        m.error = "not an IMZ Map Editor file (no <IMZMap>)".to_string();
        return m;
    }
    let mut at = 0usize;
    let mut bad = 0usize;
    while let Some(rel) = text[at..].find('<') {
        let start = at + rel;
        let Some(end_rel) = text[start..].find('>') else {
            break;
        };
        let end = start + end_rel;
        let tag = &text[start..=end];
        at = end + 1;
        let is_item = tag.starts_with("<Item ");
        let is_hide = tag.starts_with("<Hide ");
        if !is_item && !is_hide {
            continue;
        }
        if m.items.len() + m.hides.len() >= K_MAX_ITEMS_PER_MAP {
            m.error = "too many entries: the rest are left out".to_string();
            break;
        }
        let k = xml::attr(tag, "key");
        let x = xml::attr(tag, "x");
        let y = xml::attr(tag, "y");
        let z = xml::attr(tag, "z");
        let mut p = [0.0f32; 3];
        let mut model = 0u64;
        let ok = k.is_some()
            && detail::key(k.as_deref().unwrap_or(""), &mut model)
            && model != 0
            && x.is_some()
            && y.is_some()
            && z.is_some()
            && detail::num(x.as_deref().unwrap_or(""), &mut p[0])
            && detail::num(y.as_deref().unwrap_or(""), &mut p[1])
            && detail::num(z.as_deref().unwrap_or(""), &mut p[2])
            && detail::finite3(&p);
        if !ok {
            bad += 1;
            continue;
        }
        if is_hide {
            let mut h = Hide::default();
            h.model = model;
            h.pos = p;
            if let Some(r) = xml::attr(tag, "radius") {
                let mut v = 0.0f32;
                if detail::num(&r, &mut v) {
                    h.radius = v;
                }
            }
            h.radius = h.radius.clamp(0.2, 5.0);
            m.hides.push(h);
            continue;
        }
        let kind = xml::attr(tag, "kind").unwrap_or_default();
        if kind != "prop" {
            m.vehicles += 1;
            continue;
        }
        let mut it = Item::default();
        it.model = model;
        it.pos = p;
        let names = ["pitch", "roll", "yaw"];
        for (i, name) in names.iter().enumerate() {
            let mut v = 0.0f32;
            if let Some(raw) = xml::attr(tag, name) {
                if detail::num(&raw, &mut v) {
                    it.rot[i] = v;
                }
            }
        }
        it.frozen = xml::bool_attr(tag, "frozen", true);
        it.collision = xml::bool_attr(tag, "collision", true);
        it.visible = xml::bool_attr(tag, "visible", true);
        it.invincible = xml::bool_attr(tag, "invincible", true);
        m.items.push(it);
    }
    if bad != 0 && m.error.is_empty() {
        m.error = format!("{} entries not read", bad);
    }
    m
}

pub fn parse(path: &str, text: &str) -> Map {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".xml") || text.contains("<IMZMap") {
        return parse_imz(text);
    }
    if lower.ends_with(".rmp") || text.contains("MAPLOADER_WORLD") {
        return parse_rmp(text);
    }
    let mut m = Map::default();
    m.error = "unknown map format (.rmp or IMZ .xml)".to_string();
    m
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Handle {
    pub a: u64,
    pub b: u64,
}

impl Handle {
    pub fn valid(&self) -> bool {
        self.a != 0 || self.b != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub enter: f32,
    pub leave: f32,
    pub hide_enter: f32,
    pub hide_leave: f32,
    pub max_live: usize,
    pub max_hides: usize,
    pub ops_per_tick: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            enter: 150.0,
            leave: 200.0,
            hide_enter: 80.0,
            hide_leave: 130.0,
            max_live: 400,
            max_hides: 64,
            ops_per_tick: 4,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counters {
    pub made: u64,
    pub removed: u64,
    pub failed: u64,
    pub loading: u64,
    pub hidden: u64,
    pub restored: u64,
    pub displaced: u64,
}

pub trait Game {
    fn create(&mut self, item: &Item, h: &mut Handle) -> i32;
    fn remove(&mut self, h: &mut Handle);
    fn exists(&mut self, h: &Handle) -> bool;
    fn hide(&mut self, x: &Hide);
    fn restore(&mut self, x: &Hide);
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Live {
    item: Item,
    made: Handle,
    retry_at: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct HideState {
    hide: Hide,
    on: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Set {
    res: String,
    file: String,
    items: Vec<Live>,
    hides: Vec<HideState>,
}

#[derive(Debug, Clone, Default)]
struct Later {
    load: bool,
    res: String,
    file: String,
    map: Map,
}

pub struct Runtime {
    pub set: Settings,
    count: std::cell::Cell<Counters>,
    sets: RefCell<Vec<Set>>,
    later: RefCell<Vec<Later>>,
    in_tick: std::cell::Cell<bool>,
    gone: RefCell<Vec<Handle>>,
    unhide: RefCell<Vec<Hide>>,
    cycle: std::cell::Cell<u64>,
}

impl Default for Runtime {
    fn default() -> Self {
        Runtime {
            set: Settings::default(),
            count: std::cell::Cell::new(Counters::default()),
            sets: RefCell::new(Vec::new()),
            later: RefCell::new(Vec::new()),
            in_tick: std::cell::Cell::new(false),
            gone: RefCell::new(Vec::new()),
            unhide: RefCell::new(Vec::new()),
            cycle: std::cell::Cell::new(0),
        }
    }
}

impl Runtime {
    pub fn new() -> Self {
        Runtime::default()
    }

    pub fn count(&self) -> Counters {
        self.count.get()
    }

    pub fn maps(&self) -> usize {
        self.sets.borrow().len()
    }

    pub fn items(&self) -> usize {
        self.sets.borrow().iter().map(|s| s.items.len()).sum()
    }

    pub fn live(&self) -> usize {
        let mut n = self.gone.borrow().len();
        for s in self.sets.borrow().iter() {
            for l in &s.items {
                if l.made.valid() {
                    n += 1;
                }
            }
        }
        n
    }

    pub fn waiting(&self) -> usize {
        self.later.borrow().len()
    }

    pub fn load(&self, res: &str, file: &str, map: Map) -> Result<(), String> {
        if self.in_tick.get() {
            if map.items.is_empty() && map.hides.is_empty() {
                return Err(if map.error.is_empty() {
                    "nothing to place".to_string()
                } else {
                    map.error
                });
            }
            self.later.borrow_mut().push(Later {
                load: true,
                res: res.to_string(),
                file: file.to_string(),
                map,
            });
            return Ok(());
        }
        self.unload(res, file);
        if map.items.is_empty() && map.hides.is_empty() {
            return Err(if map.error.is_empty() {
                "nothing to place".to_string()
            } else {
                map.error
            });
        }
        let total: usize = self.sets.borrow().iter().map(|s| s.items.len()).sum();
        if total + map.items.len() > K_MAX_ITEMS_TOTAL {
            return Err(format!("over {} props in all the maps", K_MAX_ITEMS_TOTAL));
        }
        let mut s = Set {
            res: res.to_string(),
            file: file.to_string(),
            items: Vec::new(),
            hides: Vec::new(),
        };
        for it in &map.items {
            s.items.push(Live {
                item: *it,
                made: Handle::default(),
                retry_at: 0,
            });
        }
        for h in &map.hides {
            s.hides.push(HideState {
                hide: *h,
                on: false,
            });
        }
        self.sets.borrow_mut().push(s);
        Ok(())
    }

    pub fn unload(&self, res: &str, file: &str) {
        if self.in_tick.get() {
            self.later.borrow_mut().push(Later {
                load: false,
                res: res.to_string(),
                file: file.to_string(),
                map: Map::default(),
            });
            return;
        }
        let mut sets = self.sets.borrow_mut();
        let mut i = 0;
        while i < sets.len() {
            let matches = sets[i].res == res && (file.is_empty() || sets[i].file == file);
            if matches {
                let s = sets.remove(i);
                for l in s.items {
                    if l.made.valid() {
                        self.gone.borrow_mut().push(l.made);
                    }
                }
                for h in s.hides {
                    if h.on {
                        self.unhide.borrow_mut().push(h.hide);
                    }
                }
            } else {
                i += 1;
            }
        }
    }

    pub fn tick<G: Game>(&self, g: &mut G, me: &[f32; 3], on: bool) {
        if self.in_tick.get() {
            return;
        }
        let later = std::mem::take(&mut *self.later.borrow_mut());
        for op in later {
            if op.load {
                let _ = self.load(&op.res, &op.file, op.map);
            } else {
                self.unload(&op.res, &op.file);
            }
        }
        self.in_tick.set(true);
        self.step(g, me, on);
        self.in_tick.set(false);
    }

    fn step<G: Game>(&self, g: &mut G, me: &[f32; 3], on: bool) {
        let ops_per_tick = self.set.ops_per_tick.max(1);
        let mut count = self.count.get();
        self.cycle.set(self.cycle.get() + 1);
        let cycle = self.cycle.get();
        let mut ops = 0u32;
        let mut body = || {
            loop {
                if ops >= ops_per_tick {
                    break;
                }
                let next = self.unhide.borrow_mut().pop();
                match next {
                    Some(hide) => {
                        g.restore(&hide);
                        count.restored += 1;
                        ops += 1;
                    }
                    None => break,
                }
            }
            loop {
                if ops >= ops_per_tick {
                    break;
                }
                let next = self.gone.borrow_mut().pop();
                match next {
                    Some(h) => {
                        let mut hh = h;
                        g.remove(&mut hh);
                        count.removed += 1;
                        ops += 1;
                    }
                    None => break,
                }
            }
            if ops >= ops_per_tick {
                return;
            }
            let mut hidden = 0usize;
            {
                let sets = self.sets.borrow();
                for s in sets.iter() {
                    for h in &s.hides {
                        if h.on {
                            hidden += 1;
                        }
                    }
                }
            }
            let mut sets = self.sets.borrow_mut();
            'hides: for s in sets.iter_mut() {
                for h in &mut s.hides {
                    if ops >= ops_per_tick {
                        break 'hides;
                    }
                    let d = dist2(me, &h.hide.pos);
                    if h.on && (!on || d > self.set.hide_leave * self.set.hide_leave) {
                        g.restore(&h.hide);
                        h.on = false;
                        hidden -= 1;
                        count.restored += 1;
                        ops += 1;
                    } else if !h.on
                        && on
                        && d < self.set.hide_enter * self.set.hide_enter
                        && hidden < self.set.max_hides
                    {
                        g.hide(&h.hide);
                        h.on = true;
                        hidden += 1;
                        count.hidden += 1;
                        ops += 1;
                    }
                }
            }
            let mut want: Vec<(f32, usize, usize)> = Vec::new();
            let mut have: Vec<(f32, usize, usize)> = Vec::new();
            let mut live = 0usize;
            for (si, s) in sets.iter_mut().enumerate() {
                for (ii, l) in s.items.iter_mut().enumerate() {
                    let d = dist2(me, &l.item.pos);
                    if l.made.valid() && !g.exists(&l.made) {
                        l.made = Handle::default();
                    }
                    if l.made.valid() {
                        if !on || d > self.set.leave * self.set.leave {
                            if ops < ops_per_tick {
                                let mut h = l.made;
                                g.remove(&mut h);
                                l.made = Handle::default();
                                count.removed += 1;
                                ops += 1;
                            } else {
                                live += 1;
                            }
                        } else {
                            live += 1;
                            have.push((d, si, ii));
                        }
                    } else if on && d < self.set.enter * self.set.enter && l.retry_at <= cycle {
                        want.push((d, si, ii));
                    }
                }
            }
            if want.is_empty() || ops >= ops_per_tick {
                return;
            }
            want.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            have.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            let mut farthest = 0usize;
            for c in want {
                if ops >= ops_per_tick {
                    break;
                }
                if live >= self.set.max_live {
                    if farthest >= have.len() || have[farthest].0.sqrt() < c.0.sqrt() + 10.0 {
                        break;
                    }
                    let (_, hsi, hii) = have[farthest];
                    let mut h = sets[hsi].items[hii].made;
                    g.remove(&mut h);
                    sets[hsi].items[hii].made = Handle::default();
                    farthest += 1;
                    live -= 1;
                    count.removed += 1;
                    count.displaced += 1;
                    ops += 1;
                    if ops >= ops_per_tick {
                        break;
                    }
                }
                let (_, si, ii) = c;
                let mut h = Handle::default();
                ops += 1;
                let r = g.create(&sets[si].items[ii].item, &mut h);
                if r > 0 && h.valid() {
                    let l = &mut sets[si].items[ii];
                    l.made = h;
                    live += 1;
                    count.made += 1;
                } else if r == 0 {
                    sets[si].items[ii].retry_at = cycle + 10;
                    count.loading += 1;
                } else {
                    sets[si].items[ii].retry_at = cycle + 600;
                    count.failed += 1;
                }
            }
        };
        body();
        self.count.set(count);
    }
}

fn dist2(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    let x = a[0] - b[0];
    let y = a[1] - b[1];
    let z = a[2] - b[2];
    x * x + y * y + z * z
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    struct FakeGame {
        next: u64,
        alive: BTreeSet<u64>,
        refuse: BTreeSet<u64>,
        hidden: BTreeMap<u64, usize>,
        creates: i32,
        loading: BTreeSet<u64>,
        during: Option<Box<dyn FnMut()>>,
    }

    impl Default for FakeGame {
        fn default() -> Self {
            FakeGame {
                next: 1,
                alive: BTreeSet::new(),
                refuse: BTreeSet::new(),
                hidden: BTreeMap::new(),
                creates: 0,
                loading: BTreeSet::new(),
                during: None,
            }
        }
    }

    impl Game for FakeGame {
        fn create(&mut self, it: &Item, h: &mut Handle) -> i32 {
            self.creates += 1;
            if let Some(mut f) = self.during.take() {
                f();
            }
            if self.refuse.contains(&it.model) {
                return -1;
            }
            if self.loading.remove(&it.model) {
                return 0;
            }
            h.a = self.next;
            self.next += 1;
            h.b = it.model;
            self.alive.insert(h.a);
            1
        }
        fn remove(&mut self, h: &mut Handle) {
            self.alive.remove(&h.a);
            *h = Handle::default();
        }
        fn exists(&mut self, h: &Handle) -> bool {
            self.alive.contains(&h.a)
        }
        fn hide(&mut self, x: &Hide) {
            *self.hidden.entry(x.model).or_insert(0) += 1;
        }
        fn restore(&mut self, x: &Hide) {
            if let Some(n) = self.hidden.get_mut(&x.model) {
                if *n > 0 {
                    *n -= 1;
                }
            }
            self.hidden.retain(|_, v| *v > 0);
        }
    }

    fn run(rt: &Runtime, g: &mut FakeGame, me: &[f32; 3], ticks: usize, on: bool) {
        for _ in 0..ticks {
            rt.tick(g, me, on);
        }
    }

    #[test]
    fn name64_reference_values() {
        assert_eq!(name64("prop_barrier_windsock_01a"), 7093332492623251408);
        assert_eq!(
            name64("PROP_Barrier_Windsock_01A"),
            name64("prop_barrier_windsock_01a")
        );
        assert_ne!(name64(""), name64("a"));
        assert_eq!(name64("app_icon_police_scanner"), 0x9F9F_2856_EB95_939E);
    }

    #[test]
    fn rmp_and_imz_parse() {
        let rmp = "MAPLOADER_WORLD 3\n\
A 1 7093332492623251408 10 20 30 90 0 prop_barrier_windsock_01a\n\
A 2 123 1 2 3 0 1 some_car\n\
P 3 456 100 0 0 45 0 prop_a 0 1 80\n\
H 4 prop_bin_01a 5 5 5 0.5\n\
R 5 prop_bench_01a 7 7 7 0.4 0 7 7 7 180 0 prop_bench_01a\n\
X nonsense\n\
A 6 nan 1 1 1 0 0 bad\n";
        let m = parse_rmp(rmp);
        assert_eq!(m.items.len(), 3);
        assert_eq!(m.vehicles, 1);
        assert_eq!(m.hides.len(), 2);
        assert!(!m.error.is_empty());
        assert_eq!(m.items[0].model, 7093332492623251408);
        assert_eq!(m.items[0].pos[0], 10.0);
        assert_eq!(m.items[0].rot[2], 90.0);
        assert_eq!(m.items[1].model, 456);
        assert!(!m.items[1].collision);
        assert_eq!(m.items[1].lod, 80);
        assert_eq!(m.items[2].model, name64("prop_bench_01a"));
        assert_eq!(m.items[2].rot[2], 180.0);
        assert_eq!(m.hides[0].model, name64("prop_bin_01a"));
        assert_eq!(m.hides[0].radius, 0.5);
        assert!(parse_rmp("hello\nA 1 1 0 0 0 0 0 x\n").items.is_empty());

        let imz = "<IMZMap version=\"1\">\n\
  <Item kind=\"prop\" model=\"prop_a\" key=\"0x1F\" x=\"1\" y=\"2\" z=\"3\" pitch=\"10\" roll=\"0\" yaw=\"270\" frozen=\"false\" collision=\"true\" visible=\"true\" invincible=\"false\"/>\n\
  <Item kind=\"vehicle\" key=\"0x20\" x=\"0\" y=\"0\" z=\"0\"/>\n\
  <Hide model=\"x\" key=\"0x30\" x=\"4\" y=\"5\" z=\"6\" radius=\"0.7\"/>\n\
</IMZMap>\n";
        let x = parse("maps/a.xml", imz);
        assert_eq!(x.items.len(), 1);
        assert_eq!(x.vehicles, 1);
        assert_eq!(x.hides.len(), 1);
        assert_eq!(x.items[0].model, 0x1F);
        assert_eq!(x.items[0].rot[0], 10.0);
        assert_eq!(x.items[0].rot[2], 270.0);
        assert!(!x.items[0].frozen && !x.items[0].invincible && x.items[0].collision);
        assert!(!parse("maps/a.json", "{}").error.is_empty());
        assert_eq!(parse("maps/a.txt", rmp).items.len(), 3);
    }

    #[test]
    fn runtime_places_retains_and_caps() {
        let mut line = Map::default();
        for i in 0..100 {
            let mut it = Item::default();
            it.model = 1000 + i as u64;
            it.pos[0] = (i * 10) as f32;
            line.items.push(it);
        }
        let mut hd = Hide::default();
        hd.model = 77;
        hd.pos[0] = 0.0;
        line.hides.push(hd);

        let rt = Runtime::new();
        let mut g = FakeGame::default();
        rt.load("res", "maps/line.rmp", line.clone()).unwrap();
        assert_eq!((rt.maps(), rt.items()), (1, 100));
        let mut me = [0.0f32; 3];
        run(&rt, &mut g, &me, 1, true);
        assert!(g.alive.len() + g.hidden.len() <= rt.set.ops_per_tick as usize);
        run(&rt, &mut g, &me, 50, true);
        assert_eq!(g.alive.len(), 15);
        assert_eq!(g.hidden.values().sum::<usize>(), 1);

        me[0] = 500.0;
        run(&rt, &mut g, &me, 100, true);
        assert_eq!(g.alive.len(), 29);
        assert!(g.hidden.is_empty());

        let r2 = Runtime::new();
        let mut g2 = FakeGame::default();
        let mut one = Map::default();
        let mut it = Item::default();
        it.model = 5;
        one.items.push(it);
        r2.load("r", "f", one).unwrap();
        let mut p = [100.0f32, 0.0, 0.0];
        run(&r2, &mut g2, &p, 3, true);
        assert_eq!(g2.alive.len(), 1);
        p[0] = 170.0;
        run(&r2, &mut g2, &p, 3, true);
        assert_eq!(g2.alive.len(), 1);
        p[0] = 210.0;
        run(&r2, &mut g2, &p, 3, true);
        assert!(g2.alive.is_empty());
        p[0] = 170.0;
        run(&r2, &mut g2, &p, 3, true);
        assert!(g2.alive.is_empty());
        p[0] = 0.0;
        run(&r2, &mut g2, &p, 3, true);
        assert_eq!(g2.alive.len(), 1);
        g2.alive.clear();
        run(&r2, &mut g2, &p, 3, true);
        assert_eq!(g2.alive.len(), 1);

        let mut r3 = Runtime::new();
        r3.set.max_live = 5;
        let mut g3 = FakeGame::default();
        r3.load("r", "f", line.clone()).unwrap();
        let mut p = [0.0f32, 0.0, 0.0];
        run(&r3, &mut g3, &p, 20, true);
        assert_eq!(g3.alive.len(), 5);
        assert_eq!(r3.count().displaced, 0);
        p[0] = 60.0;
        run(&r3, &mut g3, &p, 40, true);
        assert_eq!(g3.alive.len(), 5);
        assert!(r3.count().displaced > 0);

        let r4 = Runtime::new();
        let mut g4 = FakeGame::default();
        let mut one = Map::default();
        let mut it = Item::default();
        it.model = 9;
        one.items.push(it);
        g4.refuse.insert(9);
        r4.load("r", "f", one).unwrap();
        let p = [0.0f32; 3];
        run(&r4, &mut g4, &p, 30, true);
        assert_eq!(g4.creates, 1);
        run(&r4, &mut g4, &p, 600, true);
        assert_eq!(g4.creates, 2);

        let r5 = Runtime::new();
        let mut g5 = FakeGame::default();
        let mut two = Map::default();
        let mut it = Item::default();
        it.model = 11;
        two.items.push(it);
        g5.loading.insert(11);
        r5.load("r", "f", two).unwrap();
        run(&r5, &mut g5, &p, 15, true);
        assert_eq!(g5.alive.len(), 1);
        assert_eq!(r5.count().failed, 0);
        assert_eq!(r5.count().loading, 1);

        let r6 = std::rc::Rc::new(Runtime::new());
        let mut g6 = FakeGame::default();
        r6.load("r", "f", line).unwrap();
        let r6_ref = std::rc::Rc::clone(&r6);
        g6.during = Some(Box::new(move || r6_ref.unload("r", "")));
        run(&r6, &mut g6, &p, 1, true);
        assert_eq!(r6.maps(), 1);
        assert_eq!(r6.waiting(), 1);
        run(&r6, &mut g6, &p, 20, true);
        assert_eq!(r6.maps(), 0);
        assert!(g6.alive.is_empty());

        me = [0.0f32; 3];
        run(&rt, &mut g, &me, 100, true);
        assert!(!g.alive.is_empty());
        assert_eq!(g.hidden.values().sum::<usize>(), 1);
        run(&rt, &mut g, &me, 50, false);
        assert!(g.alive.is_empty() && g.hidden.is_empty());
        run(&rt, &mut g, &me, 50, true);
        rt.unload("res", "");
        assert_eq!(rt.maps(), 0);
        run(&rt, &mut g, &me, 50, true);
        assert!(g.alive.is_empty() && g.hidden.is_empty());
        assert_eq!(rt.live(), 0);

        let empty = Map::default();
        assert!(rt.load("r", "f", empty).is_err());
    }
}
