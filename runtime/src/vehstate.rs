pub const NODE_VEHSTATE: u8 = 8;
pub const K_SIZE: usize = 11;
pub const K_SIZE_PAINT: usize = 19;

pub const K_DOORS_OPEN: usize = 0;
pub const K_DOORS_BROKEN: usize = 1;
pub const K_TYRES: usize = 2;
pub const K_WINDOWS: usize = 3;
pub const K_BODY: usize = 4;
pub const K_ENGINE: usize = 5;
pub const K_PARTS: usize = 6;

pub const K_BURNOUT: u8 = 1;
pub const K_LIGHTS: u8 = 2;
pub const K_HIGH_BEAMS: u8 = 4;
pub const K_SIREN: u8 = 8;
pub const K_INDICATOR_LEFT: u8 = 16;
pub const K_INDICATOR_RIGHT: u8 = 32;
pub const K_LIGHTS_KNOWN: u8 = 64;
pub const K_PAINT_KNOWN: u8 = 128;

pub const K_WRECKED: u8 = 1;
pub const K_HORN: u8 = 2;
pub const K_ENGINE_ON: u8 = 4;
pub const K_SIREN_AUDIO: u8 = 8;
pub const K_DOORS_LOCKED: u8 = 16;
pub const K_RADIO_KNOWN: u8 = 32;
pub const K_BODY_KNOWN: u8 = 64;

pub const K_ROOF_DOWN: u8 = 1;
pub const K_ON_FIRE: u8 = 2;

pub const K_DIRT_STEPS: u8 = 15;
pub const K_HIT_MASK: u8 = 0x3F;
pub const K_SMASH_AFTER_MS: u64 = 5000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub parts: [u8; K_PARTS],
    pub flags: u8,
    pub preset: u32,
    pub paint_pri: u32,
    pub paint_sec: u32,
    pub flags2: u8,
    pub radio_station: u32,
    pub dirt: u8,
    pub flags3: u8,
}

impl Default for State {
    fn default() -> Self {
        Self {
            parts: [0, 0, 0, 0, 250, 250],
            flags: 0,
            preset: 0,
            paint_pri: 0,
            paint_sec: 0,
            flags2: 0,
            radio_station: 0,
            dirt: 0,
            flags3: 0,
        }
    }
}

pub fn data(s: &State) -> Vec<u8> {
    let mut d = Vec::with_capacity(K_SIZE_PAINT + 7);
    d.extend_from_slice(&s.parts);
    let mut flags = s.flags;
    if s.paint_pri != 0 || s.paint_sec != 0 {
        flags |= K_PAINT_KNOWN;
    }
    d.push(flags);
    d.extend_from_slice(&s.preset.to_le_bytes());
    if flags & K_PAINT_KNOWN != 0 {
        d.extend_from_slice(&s.paint_pri.to_le_bytes());
        d.extend_from_slice(&s.paint_sec.to_le_bytes());
    }
    let mut f2 = s.flags2;
    if s.radio_station != 0 {
        f2 |= K_RADIO_KNOWN;
    }
    if f2 != 0 {
        d.push(f2);
        if f2 & K_RADIO_KNOWN != 0 {
            d.extend_from_slice(&s.radio_station.to_le_bytes());
        }
        if f2 & K_BODY_KNOWN != 0 {
            d.push(s.dirt.min(K_DIRT_STEPS));
            d.push(s.flags3);
        }
    }
    d
}

pub fn read(d: &[u8]) -> Option<State> {
    if d.len() < K_SIZE {
        return None;
    }
    let mut s = State {
        parts: [0; K_PARTS],
        ..State::default()
    };
    s.parts.copy_from_slice(&d[..K_PARTS]);
    s.flags = d[K_PARTS];
    s.preset = u32::from_le_bytes([
        d[K_PARTS + 1],
        d[K_PARTS + 2],
        d[K_PARTS + 3],
        d[K_PARTS + 4],
    ]);
    if s.flags & K_PAINT_KNOWN != 0 && d.len() >= K_SIZE_PAINT {
        s.paint_pri = u32::from_le_bytes([
            d[K_PARTS + 5],
            d[K_PARTS + 6],
            d[K_PARTS + 7],
            d[K_PARTS + 8],
        ]);
        s.paint_sec = u32::from_le_bytes([
            d[K_PARTS + 9],
            d[K_PARTS + 10],
            d[K_PARTS + 11],
            d[K_PARTS + 12],
        ]);
    }
    let at2 = if s.flags & K_PAINT_KNOWN != 0 {
        K_SIZE_PAINT
    } else {
        K_SIZE
    };
    s.flags2 = if d.len() > at2 { d[at2] } else { 0 };
    let mut at3 = at2 + 1;
    if s.flags2 & K_RADIO_KNOWN != 0 && d.len() >= at2 + 5 {
        s.radio_station = u32::from_le_bytes([
            d[at2 + 1],
            d[at2 + 2],
            d[at2 + 3],
            d[at2 + 4],
        ]);
        at3 += 4;
    }
    if s.flags2 & K_BODY_KNOWN != 0 {
        if d.len() >= at3 + 2 {
            s.dirt = d[at3].min(K_DIRT_STEPS);
            s.flags3 = d[at3 + 1];
        } else {
            s.flags2 &= !K_BODY_KNOWN;
        }
    }
    Some(s)
}

pub fn intact(s: &State) -> bool {
    s.parts == State::default().parts && s.flags & K_BURNOUT == 0 && s.flags2 & K_WRECKED == 0
}

fn far8(x: u8, y: u8) -> bool {
    if x > y {
        x - y >= 8
    } else {
        y - x >= 8
    }
}

pub fn differs(a: &State, b: &State) -> bool {
    a.parts[..K_BODY] != b.parts[..K_BODY]
        || far8(a.parts[K_BODY], b.parts[K_BODY])
        || far8(a.parts[K_ENGINE], b.parts[K_ENGINE])
        || a.flags != b.flags
        || a.preset != b.preset
        || a.paint_pri != b.paint_pri
        || a.paint_sec != b.paint_sec
        || a.flags2 != b.flags2
        || a.radio_station != b.radio_station
        || a.dirt != b.dirt
        || a.flags3 != b.flags3
}

pub fn needs_repair(have: &[u8; K_PARTS], want: &[u8; K_PARTS]) -> bool {
    for i in [K_DOORS_BROKEN, K_TYRES, K_WINDOWS] {
        if have[i] & !want[i] != 0 {
            return true;
        }
    }
    want[K_BODY] == 250
        && want[K_ENGINE] == 250
        && (have[K_BODY] <= 242 || have[K_ENGINE] <= 242)
}

pub fn broken_here(real: u8, have: u8, want: u8, told: u8) -> u8 {
    real & !have & !want & !told & K_HIT_MASK
}

pub fn smash_live(copy_age_ms: u64) -> bool {
    copy_age_ms >= K_SMASH_AFTER_MS
}

pub fn paint_item(answer: u32, slot: u32) -> u32 {
    if answer == slot || answer == 0xFFFF_FFFF {
        0
    } else {
        answer
    }
}

pub fn paint_differs(have_pri: u32, have_sec: u32, want_pri: u32, want_sec: u32) -> bool {
    (want_pri != 0 && have_pri != want_pri) || (want_sec != 0 && have_sec != want_sec)
}

pub fn health(v: f32) -> u8 {
    if !(v >= 0.0) {
        return if v < 0.0 { 0 } else { 250 };
    }
    if v >= 1.0 {
        250
    } else {
        (v * 250.0 + 0.5) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_round_trip_eleven_bytes() {
        let mut a = State::default();
        a.parts[K_WINDOWS] = 0xC0;
        a.flags = K_BURNOUT;
        a.preset = 0x0102_0304;
        let d = data(&a);
        assert_eq!(d.len(), K_SIZE);
        assert_eq!(d[7], 4);
        assert_eq!(d[10], 1);
        assert_eq!(read(&d), Some(a));
        assert_eq!(read(&[0u8; 10]), None);
        let whole = State::default();
        assert!(intact(&whole));
        assert!(!intact(&a));
    }

    #[test]
    fn lights_bits_survive_and_leave_a_car_intact() {
        let whole = State::default();
        let mut lit = State::default();
        lit.flags = K_LIGHTS_KNOWN | K_LIGHTS | K_HIGH_BEAMS;
        let d = data(&lit);
        assert_eq!(d[6], 0x46);
        assert_eq!(read(&d), Some(lit));
        assert!(differs(&whole, &lit));
        assert!(intact(&lit));
    }

    #[test]
    fn body_and_engine_health_wobble_threshold() {
        let whole = State::default();
        let mut hurt = State::default();
        hurt.parts[K_BODY] = 243;
        assert!(!differs(&whole, &hurt));
        hurt.parts[K_BODY] = 242;
        assert!(differs(&whole, &hurt));
        hurt.parts[K_BODY] = 250;
        hurt.parts[K_ENGINE] = 242;
        assert!(differs(&whole, &hurt));
        hurt.parts[K_ENGINE] = 243;
        assert!(!differs(&whole, &hurt));
        hurt.parts[K_DOORS_OPEN] = 1;
        assert!(differs(&whole, &hurt));
    }

    #[test]
    fn needs_repair_only_when_a_part_comes_back() {
        let whole = State::default();
        let mut hurt = State::default();
        hurt.parts[K_BODY] = 242;
        assert!(needs_repair(&hurt.parts, &whole.parts));
        assert!(!needs_repair(&whole.parts, &hurt.parts));
        hurt.parts[K_BODY] = 250;
        hurt.parts[K_DOORS_BROKEN] = 0b1000;
        assert!(needs_repair(&hurt.parts, &whole.parts));
        let mut same = hurt;
        same.parts[K_DOORS_BROKEN] = 0b1000;
        assert!(!needs_repair(&hurt.parts, &same.parts));
        hurt.parts[K_DOORS_BROKEN] = 0;
        hurt.parts[K_WINDOWS] = 0b1000;
        assert!(needs_repair(&hurt.parts, &whole.parts));
        hurt.parts[K_WINDOWS] = 0;
        hurt.parts[K_ENGINE] = 242;
        assert!(needs_repair(&hurt.parts, &whole.parts));
        hurt.parts[K_ENGINE] = 243;
        assert!(!needs_repair(&hurt.parts, &whole.parts));
    }

    #[test]
    fn broken_here_filters_bit_by_bit() {
        assert_eq!(broken_here(0b0111, 0b0001, 0b0010, 0), 0b0100);
        assert_eq!(broken_here(0b0100, 0, 0, 0b0100), 0);
        assert_eq!(broken_here(0b0001, 0b0001, 0, 0), 0);
        assert_eq!(broken_here(0xC0, 0, 0, 0), 0);
        assert_eq!(broken_here(0x3F, 0, 0, 0), 0x3F);
        assert!(!smash_live(1500));
        assert!(smash_live(K_SMASH_AFTER_MS));
        assert!(!smash_live(K_SMASH_AFTER_MS - 1));
    }

    #[test]
    fn health_maps_unit_range_and_handles_bad_floats() {
        assert_eq!(health(1.0), 250);
        assert_eq!(health(0.0), 0);
        assert_eq!(health(0.5), 125);
        assert_eq!(health(1000.0), 250);
        assert_eq!(health(0.002), 1);
        assert_eq!(health(0.001), 0);
        assert_eq!(health(-1.0), 0);
        assert_eq!(health(f32::NAN), 250);
        assert_eq!(health(f32::INFINITY), 250);
        assert_eq!(health(f32::NEG_INFINITY), 0);
    }

    #[test]
    fn flags2_radio_round_trip_and_backwards_tail() {
        let mut vs = State::default();
        vs.flags2 = K_HORN | K_ENGINE_ON | K_DOORS_LOCKED | K_RADIO_KNOWN;
        vs.radio_station = 42;
        let vb = data(&vs);
        assert_eq!(vb.len(), K_SIZE + 5);
        let back = read(&vb).unwrap();
        assert_eq!(back, vs);
        assert!(back.flags2 & K_RADIO_KNOWN != 0);
        assert_eq!(back.radio_station, 42);

        let mut body = State::default();
        body.flags2 = K_HORN | K_RADIO_KNOWN | K_BODY_KNOWN;
        body.radio_station = 7;
        body.dirt = 9;
        body.flags3 = K_ROOF_DOWN;
        let bb = data(&body);
        assert_eq!(bb.len(), K_SIZE + 7);
        assert_eq!(bb[K_SIZE + 5], 9);
        assert_eq!(bb[K_SIZE + 6], K_ROOF_DOWN);
        assert_eq!(read(&bb), Some(body));

        let mut no_radio = State::default();
        no_radio.flags2 = K_BODY_KNOWN;
        no_radio.dirt = 15;
        let nb = data(&no_radio);
        assert_eq!(nb.len(), K_SIZE + 3);
        assert_eq!(read(&nb), Some(no_radio));
        let cut = &bb[..bb.len() - 2];
        let cut_back = read(cut).unwrap();
        assert_eq!(cut_back.flags2 & K_BODY_KNOWN, 0);
        assert_eq!(cut_back.radio_station, 7);
        assert_eq!(cut_back.dirt, 0);
        assert_eq!(cut_back.flags3, 0);

        let mut dirtier = body;
        dirtier.dirt = 10;
        assert!(differs(&body, &dirtier));
        let mut fire = body;
        fire.flags3 = K_ROOF_DOWN | K_ON_FIRE;
        assert!(differs(&body, &fire));
        let fire_back = read(&data(&fire)).unwrap();
        assert_eq!(fire_back, fire);
        assert!(fire_back.flags3 & K_ON_FIRE != 0);

        let mut over = State::default();
        over.flags2 = K_BODY_KNOWN;
        over.dirt = 200;
        let ob = data(&over);
        assert_eq!(ob[K_SIZE + 1], K_DIRT_STEPS);
        assert_eq!(read(&ob).unwrap().dirt, K_DIRT_STEPS);
    }

    #[test]
    fn wrecked_and_paint_layouts() {
        let whole = State::default();
        let mut wreck = State::default();
        wreck.flags2 = K_WRECKED;
        let wd = data(&wreck);
        assert_eq!(wd.len(), K_SIZE + 1);
        assert_eq!(*wd.last().unwrap(), K_WRECKED);
        assert_eq!(read(&wd), Some(wreck));
        assert!(differs(&whole, &wreck));
        assert!(!intact(&wreck));

        wreck.paint_pri = 0x1122_3344;
        wreck.flags = K_PAINT_KNOWN;
        let wd = data(&wreck);
        assert_eq!(wd.len(), K_SIZE_PAINT + 1);
        assert_eq!(read(&wd), Some(wreck));

        let plain = State::default();
        let pd = data(&plain);
        assert_eq!(pd.len(), K_SIZE);
        assert_eq!(read(&pd).unwrap().flags2, 0);

        let mut only_sec = State::default();
        only_sec.paint_sec = 0x99AA_BBCC;
        let sd = data(&only_sec);
        assert_eq!(sd.len(), K_SIZE_PAINT);
        let sb = read(&sd).unwrap();
        assert_eq!(sb.flags & K_PAINT_KNOWN, K_PAINT_KNOWN);
        assert_eq!(sb.paint_pri, 0);
        assert_eq!(sb.paint_sec, 0x99AA_BBCC);
        assert!(differs(&whole, &only_sec));
    }

    #[test]
    fn paint_flag_with_short_data_is_read_as_unknown() {
        let mut s = State::default();
        s.flags = K_PAINT_KNOWN;
        let mut d = data(&s);
        d.truncate(K_SIZE);
        let b = read(&d).unwrap();
        assert_eq!(b.flags, K_PAINT_KNOWN);
        assert_eq!(b.paint_pri, 0);
        assert_eq!(b.paint_sec, 0);
        assert_eq!(b.flags2, 0);
        assert_eq!(b.preset, 0);

        let mut d = data(&s);
        d.truncate(K_SIZE_PAINT - 1);
        assert_eq!(read(&d).unwrap().paint_pri, 0);
    }

    #[test]
    fn radio_truncated_before_four_bytes_reads_as_zero_and_tail_stays() {
        let mut s = State::default();
        s.flags2 = K_RADIO_KNOWN;
        s.radio_station = 0xAABB_CCDD;
        let mut d = data(&s);
        d.truncate(K_SIZE + 4);
        let b = read(&d).unwrap();
        assert_eq!(b.flags2, K_RADIO_KNOWN);
        assert_eq!(b.radio_station, 0);
    }

    #[test]
    fn paint_item_and_differs_rules() {
        let slot = 0xFDB5_08CB;
        assert_eq!(paint_item(0x1122_3344, slot), 0x1122_3344);
        assert_eq!(paint_item(0, slot), 0);
        assert_eq!(paint_item(0xFFFF_FFFF, slot), 0);
        assert_eq!(paint_item(slot, slot), 0);
        assert!(paint_differs(0, 0, 1, 0));
        assert!(paint_differs(1, 3, 1, 2));
        assert!(!paint_differs(1, 2, 1, 2));
        assert!(!paint_differs(1, 2, 1, 0));
        assert!(!paint_differs(1, 2, 0, 0));
    }
}
