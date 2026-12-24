use crate::filecache::Hash;

pub const KIND_HELLO_INTEGRITY: u8 = 53;
pub const KIND_INTEGRITY: u8 = 54;
pub const K_PLACE_MODS: u8 = 1;
pub const K_PLACE_GAME: u8 = 2;
pub const K_PLACE_OTHER: u8 = 3;
pub const K_SIGNED: u8 = 1 << 0;
pub const K_UNREAD: u8 = 1 << 1;
pub const K_LOADED: u8 = 1 << 2;
pub const K_CAP_LAYER: u8 = 1 << 0;
pub const K_MAX_FILES: usize = 512;
pub const K_MAX_NAME: usize = 64;
pub const K_EVERY_MS: u64 = 30000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub place: u8,
    pub flags: u8,
    pub sha: Hash,
    pub name: String,
}

impl Default for File {
    fn default() -> Self {
        File {
            place: 0,
            flags: 0,
            sha: [0u8; 32],
            name: String::new(),
        }
    }
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn block(h: &mut [u32; 8], b: &[u8]) {
    let mut w = [0u32; 64];
    for i in 0..16 {
        w[i] = u32::from_be_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }
    let [mut a, mut bb, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ (!e & g);
        let t1 = hh
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & bb) ^ (a & c) ^ (bb & c);
        let t2 = s0.wrapping_add(maj);
        hh = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = bb;
        bb = a;
        a = t1.wrapping_add(t2);
    }
    for (x, y) in h.iter_mut().zip([a, bb, c, d, e, f, g, hh]) {
        *x = x.wrapping_add(y);
    }
}

pub struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    have: usize,
    total: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Sha256 {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0u8; 64],
            have: 0,
            total: 0,
        }
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Sha256::default()
    }

    pub fn update(&mut self, mut p: &[u8]) {
        self.total = self.total.wrapping_add(p.len() as u64);
        while !p.is_empty() {
            let take = (64 - self.have).min(p.len());
            self.buf[self.have..self.have + take].copy_from_slice(&p[..take]);
            self.have += take;
            p = &p[take..];
            if self.have == 64 {
                block(&mut self.h, &self.buf);
                self.have = 0;
            }
        }
    }

    pub fn finish(&mut self) -> Hash {
        let mut tail = [0u8; 128];
        tail[..self.have].copy_from_slice(&self.buf[..self.have]);
        tail[self.have] = 0x80;
        let len = if self.have < 56 { 64 } else { 128 };
        let bits = self.total.wrapping_mul(8);
        tail[len - 8..len].copy_from_slice(&bits.to_be_bytes());
        for chunk in tail[..len].chunks_exact(64) {
            block(&mut self.h, chunk);
        }
        let mut out = [0u8; 32];
        for (i, x) in self.h.iter().enumerate() {
            out[4 * i..4 * i + 4].copy_from_slice(&x.to_be_bytes());
        }
        out
    }
}

pub fn norm_path(s: &str) -> String {
    s.bytes()
        .map(|c| {
            if c == b'/' {
                '\\'
            } else if c.is_ascii_uppercase() {
                (c - b'A' + b'a') as char
            } else {
                c as char
            }
        })
        .collect()
}

pub fn norm_dir(s: &str) -> String {
    let mut s = norm_path(s);
    while s.ends_with('\\') {
        s.pop();
    }
    if !s.is_empty() {
        s.push('\\');
    }
    s
}

pub fn under(path: &str, dir: &str) -> bool {
    !dir.is_empty() && path.len() > dir.len() && path.starts_with(dir)
}

pub fn base_name(path: &str) -> String {
    match path.rfind(|c| c == '\\' || c == '/') {
        Some(at) => path[at + 1..].to_string(),
        None => path.to_string(),
    }
}

fn up(dir: &str) -> String {
    if dir.len() < 2 {
        return String::new();
    }
    match dir[..dir.len() - 1].rfind('\\') {
        Some(at) => dir[..at + 1].to_string(),
        None => String::new(),
    }
}

fn last(dir: &str) -> String {
    let parent = up(dir);
    if dir.len() > parent.len() {
        dir[parent.len()..dir.len() - 1].to_string()
    } else {
        String::new()
    }
}

pub fn layer_root(exe_dir: &str) -> String {
    let mut root = exe_dir.to_string();
    let name = last(exe_dir);
    let parent = up(exe_dir);
    if name == "bin" {
        root = parent.clone();
    } else if (name == "release" || name == "amd") && last(&parent) == "target" {
        root = up(&parent);
    }
    if up(&root).is_empty() {
        exe_dir.to_string()
    } else {
        root
    }
}

pub fn layer_dirs<F: Fn(&str) -> String>(exe_dir: &str, env: F) -> Vec<String> {
    let mut dirs: Vec<String> = Vec::new();
    let mut add = |d: String| {
        let d = norm_dir(&d);
        if d.len() > 3
            && d.find('\\') != Some(d.len() - 1)
            && !dirs.iter().any(|x| x == &d)
        {
            dirs.push(d);
        }
    };
    add(layer_root(&norm_dir(exe_dir)));
    for var in [
        "LARP_CACHE_DIR",
        "VICTORY_CACHE_DIR",
        "BOGDY_CACHE_DIR",
        "DARNER_CACHE_DIR",
    ] {
        add(env(var));
    }
    let local = norm_dir(&env("LOCALAPPDATA"));
    if !local.is_empty() {
        for sub in [
            "larp\\cache",
            "victory\\cache",
            "darner\\cache",
            "bogdy\\cache",
            "victorybogdy\\bogdy-cache",
        ] {
            add(format!("{}{}", local, sub));
        }
    }
    dirs
}

pub fn place_of(path: &str, mods_dir: &str, layer: &[String], win_dir: &str) -> u8 {
    if under(path, mods_dir) {
        return K_PLACE_MODS;
    }
    if under(path, win_dir) {
        return 0;
    }
    for dir in layer {
        if under(path, dir) {
            return K_PLACE_GAME;
        }
    }
    K_PLACE_OTHER
}

pub fn program(norm_name: &str) -> bool {
    [".asi", ".dll", ".exe"]
        .iter()
        .any(|e| norm_name.len() > e.len() && norm_name.ends_with(e))
}

pub fn tidy(files: &mut Vec<File>) {
    files.sort_by(|a, b| {
        (a.place, &a.name, a.sha).cmp(&(b.place, &b.name, b.sha))
    });
    files.dedup_by(|a, b| a.place == b.place && a.name == b.name && a.sha == b.sha);
    if files.len() > K_MAX_FILES {
        files.truncate(K_MAX_FILES);
    }
}

pub fn encode(files: &[File]) -> Vec<u8> {
    let count = files.len().min(K_MAX_FILES);
    let mut v = Vec::with_capacity(3 + count * 48);
    v.push(1);
    v.push((count & 0xFF) as u8);
    v.push((count >> 8) as u8);
    for f in &files[..count] {
        let bytes = f.name.as_bytes();
        let mut n = bytes.len().min(K_MAX_NAME);
        while n > 0 && n < bytes.len() && (bytes[n] & 0xC0) == 0x80 {
            n -= 1;
        }
        v.push(f.place);
        v.push(f.flags);
        v.extend_from_slice(&f.sha);
        v.push(n as u8);
        v.extend_from_slice(&bytes[..n]);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filecache::{hex, sha256};
    use std::collections::HashMap;

    #[test]
    fn sha256_streaming_matches_whole() {
        let mut data = Vec::new();
        for i in 0..1000 {
            data.push((i * 7) as u8);
        }
        let mut same = true;
        for len in [0usize, 1, 55, 56, 63, 64, 65, 119, 120, 1000] {
            for piece in [1usize, 7, 64, 300] {
                let mut s = Sha256::new();
                let mut at = 0usize;
                while at < len {
                    let take = piece.min(len - at);
                    s.update(&data[at..at + take]);
                    at += take;
                }
                same = same && s.finish() == sha256(&data[..len]);
            }
        }
        assert!(same);
        let mut abc = Sha256::new();
        abc.update(b"abc");
        assert_eq!(
            hex(&abc.finish()),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn paths_places_and_layer_roots() {
        let mods = norm_dir("C:\\Vodka\\vodka-win64\\Mods");
        let game = norm_dir("C:/Vodka/vodka-win64/");
        let win = norm_dir("C:\\WINDOWS");
        assert_eq!(mods, "c:\\vodka\\vodka-win64\\mods\\");
        assert_eq!(game, "c:\\vodka\\vodka-win64\\");
        let layer = vec![game.clone()];
        let place = |p: &str| place_of(&norm_path(p), &mods, &layer, &win);
        assert_eq!(place("C:\\Vodka\\vodka-win64\\mods\\vimp.asi"), K_PLACE_MODS);
        assert_eq!(place("C:\\Vodka\\vodka-win64\\mods\\more\\x.dll"), K_PLACE_MODS);
        assert_eq!(place("C:\\Vodka\\vodka-win64\\xinput1_4.dll"), K_PLACE_GAME);
        assert_eq!(place("C:\\Windows\\System32\\xinput1_4.dll"), 0);
        assert_eq!(place("C:\\Windows\\WinSxS\\x\\comctl32.dll"), 0);
        assert_eq!(place("C:\\WindowsApps\\x.dll"), K_PLACE_OTHER);
        assert_eq!(place("C:\\Vodka\\vodka-win64\\fsr\\x.dll"), K_PLACE_GAME);
        assert_eq!(place("C:\\Vodka\\vodka-win64-other\\x.dll"), K_PLACE_OTHER);
        assert_eq!(place("D:\\cheats\\inject.dll"), K_PLACE_OTHER);
        assert_eq!(place_of("d:\\x.dll", "", &[], ""), K_PLACE_OTHER);
        assert!(program("trainer.asi") && program("a.dll") && program("x.exe"));
        assert!(!program("vimp.ini") && !program("vimp.log") && !program(".dll"));
        assert_eq!(base_name("c:\\a\\b.dll"), "b.dll");
        assert_eq!(base_name("b.dll"), "b.dll");

        assert_eq!(layer_root(&norm_dir("C:\\Larp\\bin")), "c:\\larp\\");
        assert_eq!(layer_root(&norm_dir("C:\\Vodka\\vodka-win64")), "c:\\vodka\\vodka-win64\\");
        assert_eq!(layer_root(&norm_dir("D:\\src\\larp\\target\\release")), "d:\\src\\larp\\");
        assert_eq!(layer_root(&norm_dir("D:\\src\\bogdy\\target\\amd")), "d:\\src\\bogdy\\");
        assert_eq!(layer_root(&norm_dir("D:\\games\\release")), "d:\\games\\release\\");
        assert_eq!(layer_root(&norm_dir("C:\\bin")), "c:\\bin\\");
        assert_eq!(layer_root(""), "");

        struct Var(&'static str, &'static str);
        struct At(&'static str, u8);
        struct Build {
            name: &'static str,
            exe_dir: &'static str,
            mods: &'static str,
            env: Vec<Var>,
            files: Vec<At>,
        }
        let local = "C:\\Users\\ana\\AppData\\Local";
        let builds = vec![
            Build {
                name: "larp",
                exe_dir: "C:\\Larp\\bin",
                mods: "C:\\Larp\\mods",
                env: vec![Var("LARP_CACHE_DIR", "C:\\Larp\\cache"), Var("LOCALAPPDATA", local)],
                files: vec![
                    At("C:\\Larp\\bin\\larp.exe", K_PLACE_GAME),
                    At("C:\\Larp\\bin\\msvcp140.dll", K_PLACE_GAME),
                    At("C:\\Larp\\bin\\D3D12\\D3D12Core.dll", K_PLACE_GAME),
                    At("C:\\Larp\\bin\\fsr\\amd_fidelityfx_upscaler_dx12.dll", K_PLACE_GAME),
                    At("C:\\Larp\\bin\\dlss\\nvngx_dlss.dll", K_PLACE_GAME),
                    At("C:\\Larp\\cache\\images\\larp-image-b99f876b74d4a77f.dll", K_PLACE_GAME),
                    At("C:\\Larp\\mods\\ViceHook.dll", K_PLACE_MODS),
                    At("C:\\Larp\\mods\\vimp.asi", K_PLACE_MODS),
                    At("C:\\Larp\\mods\\americasm.asi", K_PLACE_MODS),
                    At("C:\\Windows\\System32\\xinput1_4.dll", 0),
                    At("C:\\Program Files\\Overlay\\overlay64.dll", K_PLACE_OTHER),
                    At("D:\\cheats\\inject.dll", K_PLACE_OTHER),
                ],
            },
            Build {
                name: "larp-default-cache",
                exe_dir: "D:\\Games\\larp\\bin",
                mods: "D:\\Games\\larp\\mods",
                env: vec![Var("LOCALAPPDATA", local)],
                files: vec![
                    At("D:\\Games\\larp\\bin\\larp.exe", K_PLACE_GAME),
                    At("C:\\Users\\ana\\AppData\\Local\\larp\\cache\\images\\larp-image-b99f876b74d4a77f.dll", K_PLACE_GAME),
                    At("C:\\Users\\ana\\AppData\\Local\\larp\\mods\\x.dll", K_PLACE_OTHER),
                    At("C:\\Users\\ana\\AppData\\Local\\Temp\\inject.dll", K_PLACE_OTHER),
                    At("D:\\Games\\larp\\mods\\vimp.asi", K_PLACE_MODS),
                ],
            },
            Build {
                name: "vodka",
                exe_dir: "C:\\Vodka\\vodka-win64",
                mods: "C:\\Vodka\\vodka-win64\\mods",
                env: vec![
                    Var("LARP_CACHE_DIR", "C:\\Users\\ana\\AppData\\Roaming\\app.skuza.vodka\\cache"),
                    Var("LOCALAPPDATA", local),
                ],
                files: vec![
                    At("C:\\Vodka\\vodka-win64\\vodka.exe", K_PLACE_GAME),
                    At("C:\\Vodka\\vodka-win64\\SDL3.dll", K_PLACE_GAME),
                    At("C:\\Vodka\\vodka-win64\\mfg\\x.dll", K_PLACE_GAME),
                    At("C:\\Vodka\\vodka-win64\\streamline\\sl.interposer.dll", K_PLACE_GAME),
                    At("C:\\Users\\ana\\AppData\\Roaming\\app.skuza.vodka\\cache\\images\\larp-image-b99f876b74d4a77f.dll", K_PLACE_GAME),
                    At("C:\\Users\\ana\\AppData\\Roaming\\app.skuza.vodka\\x.dll", K_PLACE_OTHER),
                    At("C:\\Vodka\\vodka-win64\\mods\\vimp.asi", K_PLACE_MODS),
                    At("C:\\Vodka\\vodka-win64\\mods\\ViceHook.dll", K_PLACE_MODS),
                ],
            },
            Build {
                name: "victory",
                exe_dir: "C:\\VIctory",
                mods: "C:\\VIctory\\mods",
                env: vec![
                    Var("VICTORY_CACHE_DIR", "C:\\Users\\ana\\AppData\\Local\\victory\\cache"),
                    Var("LOCALAPPDATA", local),
                ],
                files: vec![
                    At("C:\\VIctory\\victory.exe", K_PLACE_GAME),
                    At("C:\\VIctory\\xinput1_4.dll", K_PLACE_GAME),
                    At("C:\\Users\\ana\\AppData\\Local\\victory\\cache\\images\\victory-image-b99f876b74d4a77f.dll", K_PLACE_GAME),
                    At("C:\\VIctory\\mods\\vimp.asi", K_PLACE_MODS),
                ],
            },
        ];
        for b in &builds {
            let env_map: HashMap<&str, &str> = b.env.iter().map(|v| (v.0, v.1)).collect();
            let layer = layer_dirs(b.exe_dir, |var| {
                env_map.get(var).map(|s| s.to_string()).unwrap_or_default()
            });
            for f in &b.files {
                let got = place_of(&norm_path(f.0), &norm_dir(b.mods), &layer, &win);
                assert_eq!(got, f.1, "{}: {}", b.name, f.0);
            }
        }
        let drive = |var: &str| -> String {
            if var == "LARP_CACHE_DIR" {
                "D:\\".to_string()
            } else {
                String::new()
            }
        };
        assert_eq!(layer_dirs("C:\\Larp\\bin", drive), vec!["c:\\larp\\".to_string()]);
    }

    #[test]
    fn tidy_and_encode_report() {
        let mut a = File::default();
        a.place = K_PLACE_MODS;
        a.flags = K_LOADED;
        a.sha.fill(7);
        a.name = "vimp.asi".into();
        let mut b = File::default();
        b.place = K_PLACE_OTHER;
        b.flags = K_LOADED | K_SIGNED;
        b.sha.fill(9);
        b.name = "overlay64.dll".into();
        let mut files = vec![b.clone(), a.clone(), a.clone()];
        tidy(&mut files);
        assert!(files.len() == 2 && files[0].name == "vimp.asi");
        let v = encode(&files);
        assert_eq!(v.len(), 3 + (35 + 8) + (35 + 13));
        assert!(v[0] == 1 && v[1] == 2 && v[2] == 0);
        assert!(v[3] == K_PLACE_MODS && v[4] == K_LOADED && v[5] == 7 && v[36] == 7 && v[37] == 8 && v[38] == b'v');
        assert!(v[46] == K_PLACE_OTHER && v[47] == (K_LOADED | K_SIGNED));
        let mut long_name = a.clone();
        long_name.name = format!("{}\u{e9}\u{e9}", "a".repeat(62));
        let l = encode(&[long_name.clone()]);
        assert!(l[37] == 64 && l.len() == 3 + 35 + 64);
        long_name.name = format!("{}\u{e9}", "a".repeat(63));
        let l = encode(&[long_name]);
        assert_eq!(l[37], 63);
        let mut many: Vec<File> = (0..600)
            .map(|i| {
                let mut f = a.clone();
                f.name = format!("f{}.dll", i);
                f
            })
            .collect();
        tidy(&mut many);
        let m = encode(&many);
        assert!(many.len() == K_MAX_FILES && m[1] == 0 && m[2] == 2);
    }
}
