#[derive(Debug, Default, Clone, Copy)]
pub struct MissingSurface {
    since: u64,
    waiting: bool,
}

impl MissingSurface {
    pub const GRACE_MS: u64 = 750;

    pub fn retry(&mut self, name_missing: bool, now: u64) -> bool {
        if !name_missing {
            return false;
        }
        if !self.waiting {
            self.since = now;
            self.waiting = true;
        }
        now.saturating_sub(self.since) < Self::GRACE_MS
    }

    pub fn mapped(&mut self) {
        self.waiting = false;
    }
}

pub fn current_surface(announced: u32, mapped: u32) -> bool {
    announced != 0 && announced == mapped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_surface_waits_for_grace_and_resets_after_mapping() {
        let mut m = MissingSurface::default();
        assert!(!m.retry(false, 100));
        assert!(m.retry(true, 100));
        assert!(m.retry(true, 849));
        assert!(!m.retry(true, 850));
        assert!(!m.retry(true, 1600));

        let mut m2 = MissingSurface::default();
        assert!(m2.retry(true, 100));
        m2.mapped();
        assert!(!m2.retry(false, 200));
        assert!(m2.retry(true, 900));
        assert!(!m2.retry(true, 1651));
    }

    #[test]
    fn current_surface_requires_nonzero_announced_and_equal_mapped() {
        assert!(!current_surface(0, 0));
        assert!(!current_surface(0, 5));
        assert!(!current_surface(5, 0));
        assert!(!current_surface(5, 6));
        assert!(current_surface(5, 5));
    }
}
