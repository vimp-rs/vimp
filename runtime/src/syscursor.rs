#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

pub trait Api {
    fn set_cursor(&mut self, cursor: u64) -> u64;
    fn get_cursor(&mut self) -> u64;
    fn show_cursor(&mut self, show: bool) -> i32;
    fn set_cursor_pos(&mut self, x: i32, y: i32) -> bool;
    fn clip_cursor(&mut self, rect: Option<Rect>) -> bool;
    fn get_clip_cursor(&mut self, out: &mut Rect) -> bool;
}

#[derive(Debug, Clone, Default)]
pub struct Hold {
    held: bool,
    thread: u32,
    arrow: u64,
    cursor: u64,
    raised: i32,
    clipped: bool,
    clip: Rect,
}

impl Hold {
    pub fn new() -> Self {
        Hold::default()
    }

    pub fn held(&self) -> bool {
        self.held
    }

    pub fn enter(
        &mut self,
        api: &mut impl Api,
        tid: u32,
        arrow: u64,
        screen: Rect,
        keep_in: Option<Rect>,
    ) -> bool {
        if self.held {
            return false;
        }
        self.thread = tid;
        self.arrow = arrow;
        let mut r = Rect::default();
        self.clipped = api.get_clip_cursor(&mut r)
            && !(r.left <= screen.left
                && r.top <= screen.top
                && r.right >= screen.right
                && r.bottom >= screen.bottom);
        self.clip = r;
        self.cursor = api.get_cursor();
        self.raised = 0;
        let mut count = api.show_cursor(true);
        self.raised += 1;
        while count < 0 && self.raised < 64 {
            count = api.show_cursor(true);
            self.raised += 1;
        }
        if count > 0 {
            api.show_cursor(false);
            self.raised -= 1;
        }
        let hidden = self.cursor == 0
            || self.raised > 0
            || (self.clipped && r.right - r.left <= 2 && r.bottom - r.top <= 2);
        self.held = true;
        api.clip_cursor(keep_in);
        api.set_cursor(arrow);
        hidden
    }

    pub fn leave(&mut self, api: &mut impl Api, tid: u32, in_front: bool) {
        if !self.held {
            return;
        }
        self.held = false;
        let clipped = self.clipped;
        let clip = self.clip;
        if tid == self.thread {
            while self.raised > 0 {
                api.show_cursor(false);
                self.raised -= 1;
            }
            while self.raised < 0 {
                api.show_cursor(true);
                self.raised += 1;
            }
            api.set_cursor(self.cursor);
        }
        if in_front {
            api.clip_cursor(if clipped { Some(clip) } else { None });
        }
    }

    pub fn refresh(&self, api: &mut impl Api, tid: u32) {
        if self.held && tid == self.thread {
            api.set_cursor(self.arrow);
        }
    }

    pub fn set_cursor(&mut self, api: &mut impl Api, tid: u32, c: u64) -> u64 {
        if !self.held || tid != self.thread {
            return api.set_cursor(c);
        }
        let before = self.cursor;
        self.cursor = c;
        api.set_cursor(self.arrow);
        before
    }

    pub fn show_cursor(&mut self, api: &mut impl Api, tid: u32, show: bool) -> i32 {
        if !self.held || tid != self.thread {
            return api.show_cursor(show);
        }
        self.raised += if show { -1 } else { 1 };
        let count = api.show_cursor(true);
        api.show_cursor(false);
        count - 1 - self.raised
    }

    pub fn set_cursor_pos(&mut self, api: &mut impl Api, x: i32, y: i32) -> bool {
        if self.held {
            true
        } else {
            api.set_cursor_pos(x, y)
        }
    }

    pub fn clip_cursor(&mut self, api: &mut impl Api, r: Option<Rect>) -> bool {
        let keep = self.held;
        if keep {
            self.clipped = r.is_some();
            if let Some(rr) = r {
                self.clip = rr;
            }
        }
        if keep {
            true
        } else {
            api.clip_cursor(r)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const K_ARROW: u64 = 1;
    const K_HAND: u64 = 2;
    const K_SCREEN: Rect = Rect {
        left: 0,
        top: 0,
        right: 2560,
        bottom: 1440,
    };
    const K_PIN: Rect = Rect {
        left: 1280,
        top: 720,
        right: 1281,
        bottom: 721,
    };

    struct User32 {
        cursor: u64,
        count: i32,
        moves: i32,
        clip: Rect,
    }

    impl Api for User32 {
        fn set_cursor(&mut self, c: u64) -> u64 {
            let before = self.cursor;
            self.cursor = c;
            before
        }
        fn get_cursor(&mut self) -> u64 {
            self.cursor
        }
        fn show_cursor(&mut self, show: bool) -> i32 {
            self.count += if show { 1 } else { -1 };
            self.count
        }
        fn set_cursor_pos(&mut self, _x: i32, _y: i32) -> bool {
            self.moves += 1;
            true
        }
        fn clip_cursor(&mut self, r: Option<Rect>) -> bool {
            self.clip = r.unwrap_or(K_SCREEN);
            true
        }
        fn get_clip_cursor(&mut self, out: &mut Rect) -> bool {
            *out = self.clip;
            true
        }
    }

    fn visible(u: &User32) -> bool {
        u.cursor != 0 && u.count >= 0
    }

    #[test]
    fn pinned_cursor_is_held_and_given_back() {
        let mut u = User32 {
            cursor: 0,
            count: 0,
            moves: 0,
            clip: K_PIN,
        };
        let mut h = Hold::new();
        assert!(h.enter(&mut u, 1, K_ARROW, K_SCREEN, None));
        assert!(h.held() && u.cursor == K_ARROW && visible(&u) && u.clip == K_SCREEN);
        assert_eq!(h.set_cursor(&mut u, 1, 0), 0);
        assert_eq!(u.cursor, K_ARROW);
        assert!(h.set_cursor_pos(&mut u, 5, 5));
        assert_eq!(u.moves, 0);
        assert!(h.clip_cursor(&mut u, Some(K_PIN)));
        assert_eq!(u.clip, K_SCREEN);
        u.cursor = 0;
        h.refresh(&mut u, 1);
        assert_eq!(u.cursor, K_ARROW);
        h.leave(&mut u, 1, true);
        assert!(!h.held() && u.cursor == 0 && u.count == 0 && u.clip == K_PIN);
        assert_eq!(h.set_cursor(&mut u, 1, K_HAND), 0);
        assert!(u.cursor == K_HAND && h.set_cursor_pos(&mut u, 1, 1) && u.moves == 1);
    }

    #[test]
    fn show_cursor_counts_menus_and_other_threads() {
        let mut u = User32 {
            cursor: K_ARROW,
            count: -2,
            moves: 0,
            clip: K_SCREEN,
        };
        let mut h = Hold::new();
        assert!(h.enter(&mut u, 1, K_ARROW, K_SCREEN, None));
        assert!(visible(&u) && u.count == 0);
        let mut n = 0;
        while h.show_cursor(&mut u, 1, true) < 0 && n < 10 {
            n += 1;
        }
        assert!(n == 1 && u.count == 0);
        while h.show_cursor(&mut u, 1, false) >= 0 && n < 20 {
            n += 1;
        }
        assert!(n < 20 && u.count == 0 && visible(&u));
        h.leave(&mut u, 1, true);
        assert_eq!(u.count, -1);

        let mut u = User32 {
            cursor: K_HAND,
            count: 0,
            moves: 0,
            clip: K_SCREEN,
        };
        let mut h = Hold::new();
        assert!(!h.enter(&mut u, 1, K_ARROW, K_SCREEN, Some(K_SCREEN)));
        assert_eq!(u.count, 0);
        assert!(h.clip_cursor(&mut u, Some(K_PIN)) && h.clip_cursor(&mut u, None));
        h.leave(&mut u, 1, true);
        assert!(u.cursor == K_HAND && u.count == 0 && u.clip == K_SCREEN);

        let mut u = User32 {
            cursor: 0,
            count: 0,
            moves: 0,
            clip: K_PIN,
        };
        let mut h = Hold::new();
        h.enter(&mut u, 1, K_ARROW, K_SCREEN, None);
        let other = Rect {
            left: 10,
            top: 10,
            right: 500,
            bottom: 500,
        };
        u.clip = other;
        h.leave(&mut u, 1, false);
        assert!(u.clip == other && u.cursor == 0);

        let mut u = User32 {
            cursor: 0,
            count: 0,
            moves: 0,
            clip: K_PIN,
        };
        let mut h = Hold::new();
        h.enter(&mut u, 1, K_ARROW, K_SCREEN, None);
        h.set_cursor(&mut u, 2, K_HAND);
        assert_eq!(u.cursor, K_HAND);
        u.cursor = K_ARROW;
        h.leave(&mut u, 2, true);
        assert!(!h.held() && u.clip == K_PIN);
    }
}
