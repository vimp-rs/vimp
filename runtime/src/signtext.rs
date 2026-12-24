pub const K_SLOT: u32 = 0x0DE0_15EA;
pub const K_LONGEST: usize = 3;
pub const K_ITEMS: u32 = 0x0AB8_3EB8;
pub const K_ITEM_BASE: u32 = 0x0AB8_3EC0;
pub const K_TEXT_TRAIT: u32 = 0x48;
pub const K_STICKER_TRAIT: u32 = 0x64;
pub const K_ITEM_IN_SLOT: u64 = 0x5F92_5840_40AF_FA8B;
pub const K_FIT: u64 = 0xF8D9_720A_B963_3C40;
pub const K_TAKE_OFF: u64 = 0xBAF4_5734_DD93_7C4E;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Short {
    pub raw: [u8; 16],
}

impl Default for Short {
    fn default() -> Self {
        Short { raw: [0u8; 16] }
    }
}

impl Short {
    pub fn inlined(&self) -> bool {
        (self.raw[15] & 0xF0) == 0x80 && (self.raw[15] & 0x0F) != 0
    }

    pub fn text(&self) -> Vec<u8> {
        if self.inlined() {
            self.raw[..(self.raw[15] & 0x0F) as usize].to_vec()
        } else {
            Vec::new()
        }
    }

    pub fn of(s: &[u8]) -> Short {
        let mut v = Short::default();
        let n = s.len().min(15);
        v.raw[..n].copy_from_slice(&s[..n]);
        v.raw[15] = 0x80 | s.len() as u8;
        v
    }
}

pub fn normalize(text: &mut Vec<u8>) -> bool {
    if text.is_empty() || text.len() > K_LONGEST {
        return false;
    }
    for c in text.iter_mut() {
        if (b'a'..=b'z').contains(c) {
            *c = *c - b'a' + b'A';
        }
        if !(b'A'..=b'Z').contains(c) && !(b'0'..=b'9').contains(c) && *c != b'-' {
            return false;
        }
    }
    true
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Item {
    pub hash: u32,
    pub own: Short,
    pub text: Vec<u8>,
    pub strings: Vec<usize>,
    pub used: u64,
}

impl Item {
    pub fn set_text(&mut self, value: Short) -> bool {
        let expected = value.text();
        let n = self.strings.len();
        if n == 0 {
            return false;
        }
        self.text = expected;
        true
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    pub looked: bool,
    pub items: Vec<Item>,
    pub worn: Vec<(i32, u32)>,
}

impl State {
    pub fn new() -> Self {
        State::default()
    }

    pub fn borrow(&mut self, text: &[u8], now: u64, exists: impl Fn(i32) -> bool) -> Option<usize> {
        let mut best: Option<usize> = None;
        let mut best_used: u64 = 0;
        for (i, item) in self.items.iter_mut().enumerate() {
            if item.text == text {
                item.used = now;
                return Some(i);
            }
            let worn = self.worn.iter().any(|&(_, h)| h == item.hash);
            if !worn && best.map(|_| item.used < best_used).unwrap_or(true) {
                best = Some(i);
                best_used = item.used;
            }
        }
        let idx = best?;
        let value = Short::of(text);
        if !self.items[idx].set_text(value) {
            return None;
        }
        self.items[idx].used = now;
        let _ = exists;
        Some(idx)
    }

    pub fn drop_worn(&mut self, gone: impl Fn(i32) -> bool) {
        self.worn.retain(|&(v, _)| !gone(v));
    }

    pub fn wear(&mut self, vehicle: i32, hash: u32) {
        self.drop_worn(|v| v == vehicle);
        self.worn.push((vehicle, hash));
    }

    pub fn restore_all(&mut self) -> usize {
        let mut back = 0usize;
        for item in self.items.iter_mut() {
            let own_text = item.own.text();
            if item.text != own_text {
                if item.set_text(item.own) {
                    item.used = 0;
                    back += 1;
                }
            }
        }
        self.worn.clear();
        back
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(hash: u32, own: &[u8]) -> Item {
        Item { hash, own: Short::of(own), text: own.to_vec(), strings: vec![1], used: 0 }
    }

    #[test]
    fn short_and_normalize() {
        let s = Short::of(b"558");
        assert!(s.inlined() && s.text() == b"558" && s.raw[15] == 0x83);
        assert!(!Short::default().inlined());
        assert_eq!(Short::default().text(), b"");
        let mut t = b"a41".to_vec();
        assert!(normalize(&mut t) && t == b"A41");
        assert!(!normalize(&mut b"1234".to_vec()));
        assert!(!normalize(&mut b" 1".to_vec()));
        assert!(!normalize(&mut b"1_2".to_vec()));
        assert!(!normalize(&mut Vec::new()));
        let mut dash = b"-9".to_vec();
        assert!(normalize(&mut dash) && dash == b"-9");
    }

    #[test]
    fn borrow_shares_rewrites_wears_and_restores() {
        let mut s = State::default();
        s.items.push(item(1, b"558"));
        s.items.push(item(2, b"774"));
        s.looked = true;
        let a = s.borrow(b"A41", 100, |_| true).unwrap();
        assert_eq!(s.items[a].text, b"A41");
        assert_eq!(a, 0);
        let b = s.borrow(b"A41", 200, |_| true).unwrap();
        assert!(a == b && s.items[b].used == 200);
        s.wear(2, s.items[a].hash);
        let c = s.borrow(b"007", 300, |_| true).unwrap();
        assert!(c != a && s.items[c].text == b"007");
        s.wear(1, s.items[a].hash);
        s.wear(2, s.items[c].hash);
        assert!(s.borrow(b"008", 400, |_| true).is_none());
        s.drop_worn(|v| v == 2);
        let d = s.borrow(b"008", 500, |_| true).unwrap();
        assert_eq!(s.items[d].text, b"008");
        let e = s.borrow(b"A41", 600, |_| true).unwrap();
        assert_eq!(e, a);
        s.wear(4, s.items[e].hash);
        s.wear(4, s.items[d].hash);
        assert_eq!(s.worn.len(), 2);
        assert_eq!(s.worn[1], (4, s.items[d].hash));
        let back = s.restore_all();
        assert_eq!(back, 2);
        assert!(s.items[0].text == b"558" && s.items[1].text == b"774");
        assert!(s.worn.is_empty());
    }
}
