pub const MOVEMENT_KEYS: [i32; 10] = [b'W' as i32, b'A' as i32, b'S' as i32, b'D' as i32, b'Q' as i32, b'E' as i32, 0x20, 0x11, 0x10, 0x12];
pub const MOVEMENT_COUNT: usize = MOVEMENT_KEYS.len();

pub fn steady(now: bool, was: &mut bool) -> bool {
    let r = now && *was;
    *was = now;
    r
}

pub fn down(held: bool, focused: bool, stale: &mut bool) -> bool {
    if !focused {
        *stale = true;
    } else if !held {
        *stale = false;
    }
    focused && held && !*stale
}

pub fn movement_index(vk: i32) -> i32 {
    for (i, &key) in MOVEMENT_KEYS.iter().enumerate() {
        if key == vk {
            return i as i32;
        }
    }
    -1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Motion {
    pub held: bool,
    pub tap_ms: u32,
}

pub type MotionFrame = [Motion; MOVEMENT_COUNT];

#[derive(Debug, Clone, Copy, Default)]
struct Key {
    start: u32,
    pressed: bool,
    ms: u32,
}

#[derive(Debug, Clone)]
pub struct Movement {
    keys: [Key; MOVEMENT_COUNT],
    bindings: u32,
    since: u32,
}

impl Default for Movement {
    fn default() -> Self {
        Self::new()
    }
}

impl Movement {
    pub fn new() -> Self {
        Movement {
            keys: [Key::default(); MOVEMENT_COUNT],
            bindings: 0,
            since: 0,
        }
    }

    pub fn clear(&mut self, now: u32) {
        self.keys = [Key::default(); MOVEMENT_COUNT];
        self.since = now;
    }

    pub fn event(&mut self, vk: i32, press: bool, repeat: bool, time: u32) {
        let i = movement_index(vk);
        if i < 0 {
            return;
        }
        let i = i as usize;
        if self.bindings & (1u32 << i) == 0 || repeat || time.wrapping_sub(self.since) >= 0x8000_0000 {
            return;
        }
        let k = &mut self.keys[i];
        if press && !k.pressed {
            k.start = time;
            k.pressed = true;
        } else if !press && k.pressed {
            let duration = time.wrapping_sub(k.start);
            k.ms += if duration == 0 {
                1
            } else if duration > 100 {
                100
            } else {
                duration
            };
            k.pressed = false;
        }
    }

    pub fn sample(&mut self, mask: u32, now: u32) -> MotionFrame {
        let mut result = [Motion::default(); MOVEMENT_COUNT];
        for (i, slot) in result.iter_mut().enumerate() {
            let k = self.keys[i];
            if mask & (1u32 << i) != 0 {
                *slot = Motion {
                    held: k.pressed,
                    tap_ms: if k.ms > 100 { 100 } else { k.ms },
                };
            }
        }
        self.clear(now);
        self.bindings = mask;
        result
    }
}

pub fn motion(message: Motion, previous: bool, mapped: bool, physical: bool) -> Motion {
    let held = mapped || message.held || (physical && previous);
    Motion {
        held,
        tap_ms: if held { 0 } else { message.tap_ms },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn down_tracks_focus_and_stale_held_keys() {
        let mut stale = false;
        assert!(!down(false, true, &mut stale) && !stale);
        assert!(down(true, true, &mut stale));
        assert!(!down(false, true, &mut stale));

        assert!(!down(true, false, &mut stale) && stale);
        assert!(!down(true, true, &mut stale));
        assert!(!down(false, true, &mut stale) && !stale);
        assert!(down(true, true, &mut stale));

        assert!(!down(true, false, &mut stale));
        assert!(!down(true, true, &mut stale));
        assert!(!down(false, false, &mut stale) && stale);
        assert!(!down(false, true, &mut stale) && down(true, true, &mut stale));

        assert!(!down(false, false, &mut stale));
        assert!(!down(true, true, &mut stale));
        assert!(!down(false, true, &mut stale) && !stale);
        assert!(down(true, true, &mut stale));
    }

    #[test]
    fn steady_requires_two_consecutive_focused_frames() {
        let mut was = false;
        assert!(!steady(true, &mut was));
        assert!(steady(true, &mut was));
        assert!(!steady(false, &mut was) && !steady(true, &mut was));
        assert!(steady(true, &mut was));
    }

    #[test]
    fn only_supported_movement_keys_have_indices() {
        let w = movement_index(b'W' as i32);
        let a = movement_index(b'A' as i32);
        assert!(w >= 0 && a >= 0);
        assert_eq!(movement_index(b'T' as i32), -1);
        assert_eq!(movement_index(-1), -1);
        assert_eq!(MOVEMENT_COUNT, 10);
    }

    #[test]
    fn samples_taps_between_polls_and_ignores_repeats_and_unbound_keys() {
        let mut input = Movement::new();
        let w = movement_index(b'W' as i32) as usize;
        let a = movement_index(b'A' as i32) as usize;
        let mask = 1u32 << w;
        input.sample(mask, 100);
        input.event(b'W' as i32, true, false, 110);
        input.event(b'W' as i32, true, true, 116);
        input.event(b'W' as i32, false, false, 134);
        input.event(b'A' as i32, true, false, 140);
        input.event(b'A' as i32, false, false, 150);
        let frame = input.sample(mask | (1u32 << a), 200);
        assert!(!frame[w].held && frame[w].tap_ms == 24);
        assert!(!frame[a].held && frame[a].tap_ms == 0);
        assert_eq!(input.sample(mask, 300)[w].tap_ms, 0);
    }

    #[test]
    fn motion_keeps_a_new_press_down_across_stale_polls() {
        let mut input = Movement::new();
        let w = movement_index(b'W' as i32) as usize;
        let mask = 1u32 << w;
        input.sample(mask, 300);
        input.event(b'W' as i32, true, false, 315);
        let mut pressed = motion(input.sample(mask, 320)[w], false, false, false);
        assert!(pressed.held && pressed.tap_ms == 0);
        input.event(b'W' as i32, true, true, 332);
        pressed = motion(input.sample(mask, 350)[w], pressed.held, false, true);
        assert!(pressed.held && pressed.tap_ms == 0);
        input.event(b'W' as i32, false, false, 370);
        pressed = motion(input.sample(mask, 400)[w], pressed.held, false, false);
        assert!(!pressed.held && pressed.tap_ms == 0);
        assert!(!motion(Motion::default(), false, false, true).held);
        assert!(motion(Motion::default(), false, true, true).held);
    }

    #[test]
    fn clear_drops_pending_presses_taps_and_unbound_events() {
        let mut input = Movement::new();
        let w = movement_index(b'W' as i32) as usize;
        let mask = 1u32 << w;
        input.event(b'W' as i32, true, false, 430);
        input.event(b'W' as i32, false, false, 440);
        input.clear(450);
        input.event(b'W' as i32, true, false, 442);
        input.event(b'W' as i32, true, true, 455);
        input.event(b'W' as i32, false, false, 460);
        let frame = input.sample(mask, 470);
        assert!(!frame[w].held && frame[w].tap_ms == 0);
        input.event(b'W' as i32, true, false, 480);
        assert!(!input.sample(0, 500)[w].held);
        input.event(b'W' as i32, true, false, 530);
        input.event(b'W' as i32, false, false, 540);
        assert_eq!(input.sample(mask, 560)[w].tap_ms, 0);
    }

    #[test]
    fn accumulators_cap_long_stalls_and_wrap_clocks() {
        let mut input = Movement::new();
        let w = movement_index(b'W' as i32) as usize;
        let mask = 1u32 << w;
        input.sample(mask, 0);
        input.event(b'W' as i32, true, false, 570);
        input.event(b'W' as i32, false, false, 570);
        input.event(b'W' as i32, true, false, 591);
        input.event(b'W' as i32, false, false, 604);
        assert_eq!(input.sample(mask, 610)[w].tap_ms, 14);
        input.event(b'W' as i32, true, false, 621);
        input.event(b'W' as i32, false, false, 800);
        assert_eq!(input.sample(mask, 831)[w].tap_ms, 100);
        input.clear(0xffff_fff0);
        input.event(b'W' as i32, true, false, 0xffff_fff8);
        input.event(b'W' as i32, false, false, 8);
        assert_eq!(input.sample(mask, 15)[w].tap_ms, 16);
    }

    #[test]
    fn sample_truncates_single_taps_and_clears_bindings_to_mask() {
        let mut input = Movement::new();
        let w = movement_index(b'W' as i32) as usize;
        let mask = 1u32 << w;
        input.sample(mask, 0);
        input.event(b'W' as i32, true, false, 10);
        input.event(b'W' as i32, false, false, 250);
        assert_eq!(input.sample(mask, 300)[w].tap_ms, 100);
        input.event(b'W' as i32, true, false, 310);
        input.event(b'W' as i32, false, false, 320);
        let frame = input.sample(0, 400);
        assert!(!frame[w].held);
        assert_eq!(frame[w].tap_ms, 0);
    }
}
