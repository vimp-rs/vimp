use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum JsonType {
    #[default]
    Null,
    Bool,
    Num,
    Str,
    Arr,
    Obj,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Json {
    pub kind: JsonType,
    pub b: bool,
    pub n: f64,
    pub s: String,
    pub a: Vec<Json>,
    pub o: Vec<(String, Json)>,
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        if self.kind != JsonType::Obj {
            return None;
        }
        self.o.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn str_of(&self, key: &str) -> String {
        match self.get(key) {
            Some(v) if v.kind == JsonType::Str => v.s.clone(),
            _ => String::new(),
        }
    }
}

struct Reader<'a> {
    t: &'a [u8],
    i: usize,
    depth: i32,
}

impl<'a> Reader<'a> {
    fn ws(&mut self) {
        while self.i < self.t.len()
            && matches!(self.t[self.i], b' ' | b'\t' | b'\n' | b'\r')
        {
            self.i += 1;
        }
    }

    fn lit(&mut self, w: &[u8]) -> bool {
        if self.i + w.len() <= self.t.len() && &self.t[self.i..self.i + w.len()] == w {
            self.i += w.len();
            true
        } else {
            false
        }
    }

    fn utf8(out: &mut Vec<u8>, c: u32) {
        if c < 0x80 {
            out.push(c as u8);
        } else if c < 0x800 {
            out.push((0xC0 | (c >> 6)) as u8);
            out.push((0x80 | (c & 0x3F)) as u8);
        } else if c < 0x10000 {
            out.push((0xE0 | (c >> 12)) as u8);
            out.push((0x80 | ((c >> 6) & 0x3F)) as u8);
            out.push((0x80 | (c & 0x3F)) as u8);
        } else {
            out.push((0xF0 | (c >> 18)) as u8);
            out.push((0x80 | ((c >> 12) & 0x3F)) as u8);
            out.push((0x80 | ((c >> 6) & 0x3F)) as u8);
            out.push((0x80 | (c & 0x3F)) as u8);
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        if self.i + 4 > self.t.len() {
            return None;
        }
        let mut c = 0u32;
        for _ in 0..4 {
            let h = self.t[self.i];
            self.i += 1;
            c <<= 4;
            c |= match h {
                b'0'..=b'9' => (h - b'0') as u32,
                b'a'..=b'f' => (h - b'a' + 10) as u32,
                b'A'..=b'F' => (h - b'A' + 10) as u32,
                _ => return None,
            };
        }
        Some(c)
    }

    fn string(&mut self, out: &mut String) -> bool {
        if self.i >= self.t.len() || self.t[self.i] != b'"' {
            return false;
        }
        self.i += 1;
        let mut buf: Vec<u8> = Vec::new();
        while self.i < self.t.len() {
            let c = self.t[self.i];
            self.i += 1;
            if c == b'"' {
                *out = String::from_utf8_lossy(&buf).into_owned();
                return true;
            }
            if c < 0x20 {
                return false;
            }
            if c != b'\\' {
                buf.push(c);
                continue;
            }
            if self.i >= self.t.len() {
                return false;
            }
            let e = self.t[self.i];
            self.i += 1;
            match e {
                b'"' => buf.push(b'"'),
                b'\\' => buf.push(b'\\'),
                b'/' => buf.push(b'/'),
                b'b' => buf.push(8),
                b'f' => buf.push(12),
                b'n' => buf.push(b'\n'),
                b'r' => buf.push(b'\r'),
                b't' => buf.push(b'\t'),
                b'u' => {
                    let Some(mut c1) = self.hex4() else {
                        return false;
                    };
                    if (0xD800..0xDC00).contains(&c1)
                        && self.i + 2 <= self.t.len()
                        && &self.t[self.i..self.i + 2] == b"\\u"
                    {
                        self.i += 2;
                        let Some(c2) = self.hex4() else {
                            return false;
                        };
                        if !(0xDC00..=0xDFFF).contains(&c2) {
                            return false;
                        }
                        c1 = 0x10000 + ((c1 - 0xD800) << 10) + (c2 - 0xDC00);
                    }
                    Self::utf8(&mut buf, c1);
                }
                _ => return false,
            }
        }
        false
    }

    fn value(&mut self, v: &mut Json) -> bool {
        self.depth += 1;
        if self.depth > 32 {
            return false;
        }
        self.ws();
        let ok = self.value_in(v);
        self.depth -= 1;
        ok
    }

    fn value_in(&mut self, v: &mut Json) -> bool {
        if self.i >= self.t.len() {
            return false;
        }
        let c = self.t[self.i];
        if c == b'{' {
            v.kind = JsonType::Obj;
            self.i += 1;
            self.ws();
            if self.i < self.t.len() && self.t[self.i] == b'}' {
                self.i += 1;
                return true;
            }
            loop {
                self.ws();
                let mut k = String::new();
                if !self.string(&mut k) {
                    return false;
                }
                self.ws();
                if self.i >= self.t.len() || self.t[self.i] != b':' {
                    return false;
                }
                self.i += 1;
                let mut x = Json::default();
                if !self.value(&mut x) {
                    return false;
                }
                v.o.push((k, x));
                self.ws();
                if self.i < self.t.len() && self.t[self.i] == b',' {
                    self.i += 1;
                    continue;
                }
                if self.i < self.t.len() && self.t[self.i] == b'}' {
                    self.i += 1;
                    return true;
                }
                return false;
            }
        }
        if c == b'[' {
            v.kind = JsonType::Arr;
            self.i += 1;
            self.ws();
            if self.i < self.t.len() && self.t[self.i] == b']' {
                self.i += 1;
                return true;
            }
            loop {
                let mut x = Json::default();
                if !self.value(&mut x) {
                    return false;
                }
                v.a.push(x);
                self.ws();
                if self.i < self.t.len() && self.t[self.i] == b',' {
                    self.i += 1;
                    continue;
                }
                if self.i < self.t.len() && self.t[self.i] == b']' {
                    self.i += 1;
                    return true;
                }
                return false;
            }
        }
        if c == b'"' {
            v.kind = JsonType::Str;
            let mut s = String::new();
            if !self.string(&mut s) {
                return false;
            }
            v.s = s;
            return true;
        }
        if self.lit(b"true") {
            v.kind = JsonType::Bool;
            v.b = true;
            return true;
        }
        if self.lit(b"false") {
            v.kind = JsonType::Bool;
            v.b = false;
            return true;
        }
        if self.lit(b"null") {
            return true;
        }
        let s = self.i;
        if self.i < self.t.len() && self.t[self.i] == b'-' {
            self.i += 1;
        }
        while self.i < self.t.len()
            && (self.t[self.i].is_ascii_digit()
                || matches!(self.t[self.i], b'.' | b'e' | b'E' | b'+' | b'-'))
        {
            self.i += 1;
        }
        if self.i == s {
            return false;
        }
        let text = String::from_utf8_lossy(&self.t[s..self.i]);
        v.kind = JsonType::Num;
        v.n = text.parse::<f64>().unwrap_or(0.0);
        true
    }
}

pub fn parse_json(text: &str, out: &mut Json) -> bool {
    let bytes = text.as_bytes();
    let mut r = Reader {
        t: bytes,
        i: 0,
        depth: 0,
    };
    if bytes.len() >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF {
        r.i = 3;
    }
    *out = Json::default();
    if !r.value(out) {
        return false;
    }
    r.ws();
    r.i == bytes.len()
}

pub fn valid_name(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 2 || b.len() > 48 {
        return false;
    }
    for (k, &c) in b.iter().enumerate() {
        let alnum = c.is_ascii_lowercase() || c.is_ascii_digit();
        if !alnum && (k == 0 || (c != b'-' && c != b'_')) {
            return false;
        }
    }
    true
}

pub fn extension(path: &str) -> String {
    let slash = path.rfind('/');
    let dot = path.rfind('.');
    match dot {
        None => String::new(),
        Some(d) if slash.map(|s| d < s).unwrap_or(false) => String::new(),
        Some(d) => path[d + 1..]
            .bytes()
            .map(|c| if c.is_ascii_uppercase() { (c - b'A' + b'a') as char } else { c as char })
            .collect(),
    }
}

fn one_of(e: &str, list: &[&str]) -> bool {
    list.contains(&e)
}

pub fn page_file_ok(path: &str) -> bool {
    one_of(
        &extension(path),
        &[
            "html", "htm", "css", "js", "mjs", "json", "png", "jpg", "jpeg", "webp", "gif", "svg",
            "ttf", "otf", "woff", "woff2", "ogg", "mp3", "wav", "txt", "md",
        ],
    )
}

pub fn theme_file_ok(path: &str) -> bool {
    one_of(
        &extension(path),
        &[
            "json", "png", "jpg", "jpeg", "webp", "svg", "ttf", "otf", "woff", "woff2", "txt", "md",
        ],
    )
}

pub fn valid_path(p: &str) -> bool {
    if p.is_empty() || p.len() > 200 || p.starts_with('/') {
        return false;
    }
    let mut levels = 1;
    let mut start = 0usize;
    loop {
        let end = p[start..].find('/').map(|x| start + x);
        let part = &p[start..end.unwrap_or(p.len())];
        if part.is_empty() || part == "." || part == ".." {
            return false;
        }
        for &c in part.as_bytes() {
            if c < 0x20
                || c == 0x7F
                || matches!(
                    c,
                    b'\\' | b':' | b'*' | b'?' | b'"' | b'<' | b'>' | b'|' | b'%' | b'#'
                )
            {
                return false;
            }
        }
        let Some(e) = end else {
            break;
        };
        start = e + 1;
        levels += 1;
        if levels > 12 {
            return false;
        }
    }
    true
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Meta {
    pub name: String,
    pub kind: String,
    pub title: String,
    pub version: String,
    pub page: String,
}

pub fn read_meta(text: &str, folder: &str, m: &mut Meta) -> Result<(), String> {
    let mut j = Json::default();
    if !parse_json(text, &mut j) || j.kind != JsonType::Obj {
        return Err("vimp-resource.json is not a JSON object".into());
    }
    m.name = j.str_of("name");
    m.kind = j.str_of("kind");
    m.title = j.str_of("title");
    m.version = j.str_of("version");
    m.page = j.str_of("page");
    if m.name != folder {
        return Err(format!("its name ({}) is not its folder's", m.name));
    }
    if !valid_name(&m.name) {
        return Err("not a resource name".into());
    }
    if m.kind != "page" && m.kind != "theme" {
        return Err(format!(
            "kind {} is not personal",
            if m.kind.is_empty() { "(none)" } else { &m.kind }
        ));
    }
    if m.kind == "page" {
        if !valid_path(&m.page) {
            return Err(format!("its page ({}) is not a file path", m.page));
        }
        let e = extension(&m.page);
        if e != "html" && e != "htm" {
            return Err(format!("its page ({}) is not an .html file", m.page));
        }
    }
    Ok(())
}

pub const K_MAX_FILES: usize = 2000;
pub const K_MAX_FILE_BYTES: usize = 16 << 20;
pub const K_MAX_PAGE_BYTES: usize = 32 << 20;
pub const K_MAX_ALL_BYTES: usize = 64 << 20;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Page {
    pub meta: Meta,
    pub files: BTreeMap<String, Vec<u8>>,
    pub bytes: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Theme {
    pub meta: Meta,
    pub json: String,
    pub installed: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub pages: Vec<Page>,
    pub themes: Vec<Theme>,
    pub skipped: Vec<String>,
}

fn read_bytes(p: &Path, max: usize) -> Option<Vec<u8>> {
    let meta = fs::metadata(p).ok()?;
    if meta.len() > max as u64 {
        return None;
    }
    fs::read(p).ok()
}

fn read_text(p: &Path, max: usize) -> Option<String> {
    let bytes = read_bytes(p, max)?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn walk_files(
    root: &Path,
    dir: &Path,
    p: &mut Page,
    bad: &mut Option<String>,
) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        if bad.is_some() {
            return;
        }
        let path = entry.path();
        let Ok(sm) = fs::symlink_metadata(&path) else {
            continue;
        };
        if sm.file_type().is_symlink() {
            continue;
        }
        if sm.file_type().is_dir() {
            walk_files(root, &path, p, bad);
            continue;
        }
        let Ok(rel_path) = path.strip_prefix(root) else {
            continue;
        };
        let rel = rel_path
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        if !valid_path(&rel) || !page_file_ok(&rel) {
            continue;
        }
        if p.files.len() >= K_MAX_FILES {
            *bad = Some("more than 2000 files".into());
            return;
        }
        let Some(bytes) = read_bytes(&path, K_MAX_FILE_BYTES) else {
            *bad = Some(format!("{} is over 16 MB or unreadable", rel));
            return;
        };
        p.bytes += bytes.len();
        if p.bytes > K_MAX_PAGE_BYTES {
            *bad = Some("over 32 MB".into());
            return;
        }
        p.files.insert(rel, bytes);
    }
}

pub fn scan(dir: &Path, pages: bool) -> Found {
    let mut out = Found::default();
    if dir.as_os_str().is_empty() || !dir.is_dir() {
        return out;
    }
    let mut folders: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for entry in rd.flatten() {
            let path = entry.path();
            let Ok(sm) = fs::symlink_metadata(&path) else {
                continue;
            };
            if sm.file_type().is_dir() && !sm.file_type().is_symlink() {
                folders.push(path);
            }
        }
    }
    folders.sort();
    let mut all = 0usize;
    for f in folders {
        let folder = f
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !valid_name(&folder) {
            continue;
        }
        let Some(text) = read_text(&f.join("vimp-resource.json"), 64 * 1024) else {
            out.skipped.push(format!("{}: no vimp-resource.json", folder));
            continue;
        };
        let mut m = Meta::default();
        if let Err(why) = read_meta(&text, &folder, &mut m) {
            out.skipped.push(format!("{}: {}", folder, why));
            continue;
        }
        if m.kind == "theme" {
            let mut t = Theme::default();
            t.meta = m;
            let Some(json) = read_text(&f.join("theme.json"), 256 * 1024) else {
                out.skipped.push(format!("{}: no theme.json", folder));
                continue;
            };
            t.json = json;
            t.installed = fs::metadata(f.join("vimp-resource.json"))
                .and_then(|md| md.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_nanos() as i64)
                .unwrap_or(0);
            out.themes.push(t);
            continue;
        }
        if !pages {
            continue;
        }
        let mut p = Page::default();
        p.meta = m.clone();
        let mut bad: Option<String> = None;
        walk_files(&f, &f, &mut p, &mut bad);
        if bad.is_none() && !p.files.contains_key(&m.page) {
            bad = Some(format!("its page {} is not there", m.page));
        }
        if bad.is_none() && all + p.bytes > K_MAX_ALL_BYTES {
            bad = Some("the pages together are over 64 MB".into());
        }
        if let Some(why) = bad {
            out.skipped.push(format!("{}: {}", folder, why));
            continue;
        }
        all += p.bytes;
        out.pages.push(p);
    }
    out
}

pub const COLOUR_NAMES: &[(&str, &str)] = &[
    ("night0", "the darkest background"),
    ("night2", "panels"),
    ("flamingo", "the main accent"),
    ("sunset", "the second accent"),
    ("aqua", "highlights"),
    ("sun", "gold, the badge"),
    ("sand", "text"),
    ("mist", "quiet text"),
    ("mist2", "quieter text, lines"),
    ("ok", "good (health, ping)"),
    ("warn", "careful"),
    ("danger", "bad"),
];

pub fn parse_colour(s: &str, out: &mut u32) -> bool {
    let mut h: Vec<u8> = if s.starts_with('#') {
        s.as_bytes()[1..].to_vec()
    } else {
        s.as_bytes().to_vec()
    };
    if h.len() == 3 {
        h = vec![h[0], h[0], h[1], h[1], h[2], h[2]];
    }
    if h.len() != 6 {
        return false;
    }
    let mut v = 0u32;
    for c in h {
        v <<= 4;
        v |= match c {
            b'0'..=b'9' => (c - b'0') as u32,
            b'a'..=b'f' => (c - b'a' + 10) as u32,
            b'A'..=b'F' => (c - b'A' + 10) as u32,
            _ => return false,
        };
    }
    *out = v;
    true
}

pub fn theme_colours(text: &str, problems: &mut Vec<String>) -> BTreeMap<String, u32> {
    let mut out = BTreeMap::new();
    let mut j = Json::default();
    if !parse_json(text, &mut j) || j.kind != JsonType::Obj {
        problems.push("theme.json is not a JSON object".into());
        return out;
    }
    let c = j.get("colors").or_else(|| j.get("colours"));
    let Some(c) = c else {
        problems.push("theme.json has no \"colors\" object".into());
        return out;
    };
    if c.kind != JsonType::Obj {
        problems.push("theme.json has no \"colors\" object".into());
        return out;
    }
    for (k, v) in &c.o {
        let known = COLOUR_NAMES.iter().any(|(name, _)| name == k);
        let mut rgb = 0u32;
        if !known {
            problems.push(format!("unknown colour {}", k));
        } else if v.kind != JsonType::Str || !parse_colour(&v.s, &mut rgb) {
            problems.push(format!("{}: not a #RRGGBB colour", k));
        } else {
            out.insert(k.clone(), rgb);
        }
    }
    out
}

pub fn pick_theme(themes: &[Theme], wanted: &str) -> i32 {
    if matches!(wanted, "none" | "off" | "0") {
        return -1;
    }
    if !wanted.is_empty() {
        for (k, t) in themes.iter().enumerate() {
            if t.meta.name == wanted {
                return k as i32;
            }
        }
        return -1;
    }
    let mut best: i32 = -1;
    for (k, t) in themes.iter().enumerate() {
        if best < 0 || t.installed > themes[best as usize].installed {
            best = k as i32;
        }
    }
    best
}

pub fn joaat(s: &str) -> u32 {
    let mut h = 0u32;
    for &b in s.as_bytes() {
        let c = if b.is_ascii_uppercase() { b - b'A' + b'a' } else { b };
        h = h.wrapping_add(c as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h = h.wrapping_add(h << 15);
    h
}

pub const K_WEATHER_NAMES: &[&str] = &[
    "am_highpressure", "am_highpressure_cool", "am_clear", "am_clear_cool", "am_sunny",
    "am_scattered_clouds", "am_clouds", "am_mixed", "am_mixed_heavy", "am_overcast_light",
    "am_overcast_bright", "am_overcast", "am_haze", "am_haze_cool", "am_veryhaze", "am_misty",
    "am_patchymist", "am_fog", "am_veryfoggy", "am_seafog", "am_drizzle", "am_shower",
    "am_heavyshowera", "am_heavyshowerb", "am_rain", "am_heavyrain", "am_convection", "am_thunder",
    "am_thunder_lightning", "am_thunder_storm", "am_tropical_storm", "am_hurricane", "sandstorm",
    "highpressure", "sunny", "misty", "fog", "clouds", "overcastdark", "drizzle", "rain",
    "thunder", "thunderstorm", "hurricane", "shower",
];

pub fn weather_name(hash: u32) -> String {
    for n in K_WEATHER_NAMES {
        if joaat(n) == hash {
            return (*n).to_string();
        }
    }
    String::new()
}

#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub alive: bool,
    pub health: i32,
    pub max_health: i32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub heading: f32,
    pub cam_heading: f32,
    pub speed: f32,
    pub in_vehicle: bool,
    pub driver: bool,
    pub engine: f32,
    pub body: f32,
    pub hour: i32,
    pub minute: i32,
    pub weather_hash: u32,
    pub voice_on: bool,
    pub talking: bool,
    pub voice_mode: String,
    pub voice_range: f32,
    pub paused: bool,
}

impl Default for State {
    fn default() -> Self {
        State {
            alive: true,
            health: 0,
            max_health: 0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            heading: 0.0,
            cam_heading: 0.0,
            speed: 0.0,
            in_vehicle: false,
            driver: false,
            engine: -1.0,
            body: -1.0,
            hour: 0,
            minute: 0,
            weather_hash: 0,
            voice_on: false,
            talking: false,
            voice_mode: "ptt".into(),
            voice_range: 0.0,
            paused: false,
        }
    }
}

pub fn heading_degrees(radians: f32) -> f32 {
    if !radians.is_finite() {
        return 0.0;
    }
    let mut d = (radians * 57.295_779_5f32) % 360.0;
    if d < 0.0 {
        d += 360.0;
    }
    if d >= 359.95 {
        0.0
    } else {
        d
    }
}

pub fn json_number(v: f64, decimals: i32) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    format!("{:.*}", decimals.max(0) as usize, v)
}

pub fn state_json(s: &State) -> String {
    let w = weather_name(s.weather_hash);
    let mut o = String::from("{\"type\":\"vimp:state\",\"version\":1");
    o.push_str(&format!(
        ",\"alive\":{},\"health\":{},\"maxHealth\":{}",
        s.alive, s.health, s.max_health
    ));
    o.push_str(&format!(
        ",\"position\":[{},{},{}]",
        json_number(s.x as f64, 2),
        json_number(s.y as f64, 2),
        json_number(s.z as f64, 2)
    ));
    o.push_str(&format!(
        ",\"heading\":{},\"camHeading\":{}",
        json_number(s.heading as f64, 1),
        json_number(s.cam_heading as f64, 1)
    ));
    o.push_str(&format!(
        ",\"speed\":{},\"kmh\":{},\"mph\":{}",
        json_number(s.speed as f64, 2),
        json_number(s.speed as f64 * 3.6, 0),
        json_number(s.speed as f64 * 2.236936, 0)
    ));
    o.push_str(",\"vehicle\":");
    if s.in_vehicle {
        o.push_str(&format!(
            "{{\"driver\":{},\"engine\":{},\"body\":{}}}",
            s.driver,
            json_number(s.engine as f64, 0),
            json_number(s.body as f64, 0)
        ));
    } else {
        o.push_str("null");
    }
    o.push_str(&format!(
        ",\"time\":{{\"hour\":{},\"minute\":{}}}",
        s.hour, s.minute
    ));
    if w.is_empty() {
        o.push_str(",\"weather\":null");
    } else {
        o.push_str(&format!(",\"weather\":\"{}\"", w));
    }
    o.push_str(&format!(
        ",\"weatherHash\":{},\"voice\":{{\"on\":{},\"talking\":{},\"mode\":\"{}\",\"range\":{}}}",
        s.weather_hash,
        s.voice_on,
        s.talking,
        s.voice_mode,
        json_number(s.voice_range as f64, 1)
    ));
    o.push_str(&format!(",\"paused\":{}}}", s.paused));
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn put(p: &Path, text: &str) {
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(p, text).unwrap();
    }

    #[test]
    fn json_rules() {
        let mut j = Json::default();
        assert!(parse_json(
            "\u{feff}{\"a\": [1, -2.5e1, true, null], \"b\": {\"c\": \"x\\u00e9\\n\"}}",
            &mut j
        ));
        assert_eq!(j.get("a").unwrap().a.len(), 4);
        assert_eq!(j.get("a").unwrap().a[1].n, -25.0);
        assert_eq!(j.get("b").unwrap().str_of("c"), "x\u{e9}\n");
        assert!(!parse_json("{\"a\":1,}", &mut j));
        assert!(!parse_json("{\"a\":1} x", &mut j));
        assert!(!parse_json("\"a\nb\"", &mut j));
        let deep = format!("{}{}", "[".repeat(40), "]".repeat(40));
        assert!(!parse_json(&deep, &mut j));
    }

    #[test]
    fn names_paths_meta_colours_themes() {
        assert!(valid_name("my-hud") && valid_name("a1"));
        assert!(!valid_name("a") && !valid_name("-a") && !valid_name("My") && !valid_name("a.b") && !valid_name(&"a".repeat(49)));
        assert!(valid_path("html/index.html"));
        assert!(!valid_path("../x") && !valid_path("a//b") && !valid_path("/a") && !valid_path("a\\b") && !valid_path("c:x"));
        assert!(!valid_path("a%2e") && !valid_path(&"a".repeat(201)));
        assert!(page_file_ok("a/B.HTML") && page_file_ok("x.woff2"));
        assert!(!page_file_ok("client.lua") && !page_file_ok("x.exe") && !page_file_ok("noext"));
        assert!(theme_file_ok("theme.json") && theme_file_ok("bg.png") && !theme_file_ok("a.js") && !theme_file_ok("a.html"));

        let mut m = Meta::default();
        assert!(read_meta(
            "{\"name\":\"my-hud\",\"kind\":\"page\",\"page\":\"html/index.html\",\"version\":\"1.0.0\"}",
            "my-hud",
            &mut m
        )
        .is_ok());
        assert!(read_meta("{\"name\":\"other\",\"kind\":\"page\",\"page\":\"i.html\"}", "my-hud", &mut m).is_err());
        assert!(read_meta("{\"name\":\"my-hud\",\"kind\":\"server\"}", "my-hud", &mut m).is_err());
        assert!(read_meta("{\"name\":\"my-hud\",\"kind\":\"page\",\"page\":\"../x.html\"}", "my-hud", &mut m).is_err());
        assert!(read_meta("{\"name\":\"my-hud\",\"kind\":\"page\",\"page\":\"x.js\"}", "my-hud", &mut m).is_err());

        let mut c = 0u32;
        assert!(parse_colour("#FF4F8B", &mut c) && c == 0xFF4F8B);
        assert!(parse_colour("0b0914", &mut c) && c == 0x0B0914);
        assert!(parse_colour("#fa0", &mut c) && c == 0xFFAA00);
        assert!(!parse_colour("#FF4F8", &mut c) && !parse_colour("red", &mut c) && !parse_colour("#GG0000", &mut c));
        let mut problems = Vec::new();
        let map = theme_colours(
            "{\"colors\":{\"flamingo\":\"#00FF00\",\"sand\":\"#fff\",\"nope\":\"#000000\",\"aqua\":3}}",
            &mut problems,
        );
        assert!(map.len() == 2 && map["flamingo"] == 0x00FF00 && map["sand"] == 0xFFFFFF);
        assert_eq!(problems.len(), 2);

        let mut t = vec![Theme::default(), Theme::default()];
        t[0].meta.name = "old".into();
        t[0].installed = 1;
        t[1].meta.name = "new".into();
        t[1].installed = 2;
        assert_eq!(pick_theme(&t, ""), 1);
        assert_eq!(pick_theme(&t, "old"), 0);
        assert_eq!(pick_theme(&t, "none"), -1);
        assert_eq!(pick_theme(&t, "gone"), -1);

        assert!((heading_degrees(1.5707963) - 90.0).abs() < 0.01);
        assert!((heading_degrees(-1.5707963) - 270.0).abs() < 0.01);
        assert_eq!(heading_degrees(0.0), 0.0);
        assert_eq!(heading_degrees(6.2831853), 0.0);
        assert_eq!(heading_degrees(f32::NAN), 0.0);
        assert_eq!(joaat("am_clear"), joaat("AM_CLEAR"));
        assert_eq!(weather_name(joaat("am_rain")), "am_rain");
        assert!(weather_name(123).is_empty());
    }

    #[test]
    fn state_feed_and_folder_scan() {
        let mut s = State {
            health: 150,
            max_health: 200,
            speed: 10.0,
            in_vehicle: true,
            driver: true,
            engine: 1000.0,
            body: 950.4,
            heading: 90.0,
            cam_heading: 180.5,
            hour: 7,
            minute: 5,
            weather_hash: joaat("am_sunny"),
            voice_on: true,
            voice_range: 15.0,
            ..Default::default()
        };
        let j = state_json(&s);
        let mut parsed = Json::default();
        assert!(parse_json(&j, &mut parsed));
        assert_eq!(parsed.str_of("type"), "vimp:state");
        assert_eq!(parsed.get("kmh").unwrap().n, 36.0);
        assert_eq!(parsed.get("vehicle").unwrap().get("body").unwrap().n, 950.0);
        assert_eq!(parsed.str_of("weather"), "am_sunny");
        assert_eq!(parsed.get("voice").unwrap().str_of("mode"), "ptt");
        assert_eq!(parsed.get("heading").unwrap().n, 90.0);
        assert_eq!(parsed.get("camHeading").unwrap().n, 180.5);
        assert!(!j.contains("players") && !j.contains("remote"));
        s.in_vehicle = false;
        s.x = f32::NAN;
        assert!(parse_json(&state_json(&s), &mut parsed));
        assert_eq!(parsed.get("vehicle").unwrap().kind, JsonType::Null);

        let dir: PathBuf = std::env::temp_dir().join("vimp-personal-rs-test");
        let _ = fs::remove_dir_all(&dir);
        put(&dir.join("my-hud/vimp-resource.json"), "{\"name\":\"my-hud\",\"kind\":\"page\",\"page\":\"html/index.html\",\"version\":\"1.0.0\"}");
        put(&dir.join("my-hud/html/index.html"), "<html></html>");
        put(&dir.join("my-hud/html/app.js"), "1");
        put(&dir.join("my-hud/client.lua"), "print(1)");
        put(&dir.join("my-hud/README.md"), "hi");
        put(&dir.join("blue/vimp-resource.json"), "{\"name\":\"blue\",\"kind\":\"theme\",\"version\":\"1.0.0\"}");
        put(&dir.join("blue/theme.json"), "{\"colors\":{\"flamingo\":\"#3366FF\"}}");
        put(&dir.join("nopage/vimp-resource.json"), "{\"name\":\"nopage\",\"kind\":\"page\",\"page\":\"index.html\"}");
        put(&dir.join("srv/vimp-resource.json"), "{\"name\":\"srv\",\"kind\":\"server\"}");
        put(&dir.join("hub-backups/x/y.txt"), "z");
        let f = scan(&dir, true);
        assert!(f.pages.len() == 1 && f.pages[0].meta.name == "my-hud");
        assert!(f.pages[0].files.contains_key("html/app.js"));
        assert!(f.pages[0].files.contains_key("vimp-resource.json"));
        assert!(!f.pages[0].files.contains_key("client.lua"));
        assert!(f.themes.len() == 1 && f.themes[0].json.contains("3366FF"));
        assert_eq!(f.skipped.len(), 3);
        assert!(scan(&dir, false).pages.is_empty());
        assert_eq!(scan(&dir, false).themes.len(), 1);
        assert!(scan(&dir.join("none"), true).pages.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
