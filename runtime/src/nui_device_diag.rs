use std::sync::atomic::{AtomicU64, Ordering};

pub const ERROR_DEVICE_REMOVED: u32 = 0x887a0005;
pub const ERROR_DEVICE_HUNG: u32 = 0x887a0006;
pub const ERROR_DEVICE_RESET: u32 = 0x887a0007;
pub const ERROR_DRIVER_INTERNAL_ERROR: u32 = 0x887a0020;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Stage {
    #[default]
    None = 0,
    DeviceReason = 2,
    Present = 3,
    Command = 4,
}

impl Stage {
    fn from_bits(bits: u64) -> Stage {
        match bits {
            2 => Stage::DeviceReason,
            3 => Stage::Present,
            4 => Stage::Command,
            _ => Stage::None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Loss {
    pub stage: Stage,
    pub status: u32,
}

impl Loss {
    pub fn is_some(&self) -> bool {
        self.stage != Stage::None
    }
}

pub fn is_device_loss(hr: u32) -> bool {
    matches!(
        hr,
        ERROR_DEVICE_REMOVED | ERROR_DEVICE_HUNG | ERROR_DEVICE_RESET | ERROR_DRIVER_INTERNAL_ERROR
    )
}

const ARMED: u64 = 1u64 << 32;

#[derive(Debug, Default)]
pub struct Latch {
    value: AtomicU64,
}

impl Latch {
    pub fn new() -> Self {
        Latch {
            value: AtomicU64::new(0),
        }
    }

    pub fn arm(&self) -> bool {
        self.value
            .compare_exchange(0, ARMED, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    pub fn armed(&self) -> bool {
        self.value.load(Ordering::Acquire) == ARMED
    }

    pub fn pending(&self) -> bool {
        self.value.load(Ordering::Acquire) > ARMED
    }

    pub fn cancel(&self) {
        let _ = self
            .value
            .compare_exchange(ARMED, 0, Ordering::AcqRel, Ordering::Acquire);
    }

    pub fn observe(&self, stage: Stage, hr: u32) {
        if stage == Stage::None {
            return;
        }
        let payload = ((stage as u64) << 32) | u64::from(hr);
        let _ = self
            .value
            .compare_exchange(ARMED, payload, Ordering::AcqRel, Ordering::Acquire);
    }

    pub fn take_for_status(&self, inactive: bool) -> Loss {
        if !inactive {
            return Loss::default();
        }
        let mut v = self.value.load(Ordering::Acquire);
        if v <= ARMED {
            return Loss::default();
        }
        loop {
            match self.value.compare_exchange_weak(
                v,
                0,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    return Loss {
                        stage: Stage::from_bits(v >> 32),
                        status: v as u32,
                    };
                }
                Err(actual) => {
                    if actual <= ARMED {
                        return Loss::default();
                    }
                    v = actual;
                }
            }
        }
    }
}

pub const MAX_NODES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    pub recorded: u64,
    pub completed: u64,
    pub visited: usize,
    pub incomplete: usize,
    pub unknown: usize,
    pub truncated: bool,
    pub cycle: bool,
}

pub trait Node {
    fn breadcrumb_count(&self) -> u32;
    fn last_breadcrumb_value(&self) -> Option<&u32>;
    fn next(&self) -> Option<&Self>;
}

pub fn summarize<N: Node + ?Sized>(start: Option<&N>) -> Counts {
    let mut c = Counts::default();
    let mut seen: [Option<&N>; MAX_NODES] = [None; MAX_NODES];
    let mut current = start;
    while let Some(node) = current {
        if c.visited >= MAX_NODES {
            break;
        }
        for slot in seen.iter().take(c.visited) {
            if let Some(prev) = slot {
                if std::ptr::eq(*prev, node) {
                    c.cycle = true;
                    return c;
                }
            }
        }
        seen[c.visited] = Some(node);
        c.visited += 1;
        let total = node.breadcrumb_count();
        c.recorded += u64::from(total);
        match node.last_breadcrumb_value() {
            Some(&done) if done <= total => {
                c.completed += u64::from(done);
                if done < total {
                    c.incomplete += 1;
                }
            }
            _ => c.unknown += 1,
        }
        current = node.next();
    }
    c.truncated = current.is_some();
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestNode<'a> {
        count: u32,
        last: Option<&'a u32>,
        next: Option<&'a TestNode<'a>>,
    }

    impl Node for TestNode<'_> {
        fn breadcrumb_count(&self) -> u32 {
            self.count
        }
        fn last_breadcrumb_value(&self) -> Option<&u32> {
            self.last
        }
        fn next(&self) -> Option<&Self> {
            self.next
        }
    }

    #[test]
    fn device_loss_error_codes() {
        let removed = 0x887a0005u32;
        let reset = 0x887a0007u32;
        assert!(is_device_loss(removed) && is_device_loss(reset));
        assert!(!is_device_loss(0) && !is_device_loss(0x887a0001));
    }

    #[test]
    fn latch_arms_once_and_takes_only_inactive_status() {
        let latch = Latch::new();
        latch.observe(Stage::Present, ERROR_DEVICE_REMOVED);
        assert!(!latch.take_for_status(true).is_some() && !latch.armed());
        assert!(latch.arm() && !latch.arm());
        latch.observe(Stage::Present, ERROR_DEVICE_REMOVED);
        latch.observe(Stage::Command, ERROR_DEVICE_RESET);
        latch.cancel();
        assert!(latch.pending());
        assert!(!latch.take_for_status(false).is_some() && latch.pending());
        let loss = latch.take_for_status(true);
        assert_eq!(loss.stage, Stage::Present);
        assert_eq!(loss.status, ERROR_DEVICE_REMOVED);
        assert!(!latch.take_for_status(true).is_some());
        assert!(latch.arm());
        latch.cancel();
        latch.observe(Stage::Present, ERROR_DEVICE_REMOVED);
        assert!(!latch.pending());
    }

    #[test]
    fn latch_threads_publish_one_winner() {
        let latch = Latch::new();
        assert!(latch.arm());
        std::thread::scope(|s| {
            s.spawn(|| latch.observe(Stage::Present, ERROR_DEVICE_REMOVED));
            s.spawn(|| latch.observe(Stage::Command, ERROR_DEVICE_RESET));
        });
        let loss = latch.take_for_status(true);
        assert!(
            (loss.stage == Stage::Present && loss.status == ERROR_DEVICE_REMOVED)
                || (loss.stage == Stage::Command && loss.status == ERROR_DEVICE_RESET)
        );
    }

    #[test]
    fn summarize_counts_totals_unknowns_cycles_and_cap() {
        let done = 4u32;
        let malformed = 6u32;
        let invalid = TestNode { count: 5, last: Some(&malformed), next: None };
        let partial = TestNode { count: 5, last: Some(&done), next: Some(&invalid) };
        let complete = TestNode { count: 4, last: Some(&done), next: Some(&partial) };
        let good = summarize(Some(&complete));
        assert_eq!((good.visited, good.recorded, good.completed), (3, 14, 8));
        assert_eq!((good.incomplete, good.unknown), (1, 1));
        assert!(!good.cycle && !good.truncated);
        assert_eq!(summarize::<TestNode>(None).visited, 0);

        const DONE_CONST: u32 = 4;
        let mut head: Option<&'static TestNode<'static>> = None;
        for _ in 0..=MAX_NODES {
            let node: &'static TestNode<'static> = Box::leak(Box::new(TestNode {
                count: 4,
                last: Some(&DONE_CONST),
                next: head,
            }));
            head = Some(node);
        }
        let bounded = summarize(head);
        assert_eq!(bounded.visited, MAX_NODES);
        assert!(bounded.truncated);
        assert_eq!(bounded.unknown, 0);

        struct CycleNode {
            count: u32,
            last: Option<&'static u32>,
            next: std::cell::Cell<Option<&'static CycleNode>>,
        }
        impl Node for CycleNode {
            fn breadcrumb_count(&self) -> u32 {
                self.count
            }
            fn last_breadcrumb_value(&self) -> Option<&u32> {
                self.last
            }
            fn next(&self) -> Option<&Self> {
                self.next.get()
            }
        }
        let a: &'static CycleNode = Box::leak(Box::new(CycleNode {
            count: 4,
            last: Some(&DONE_CONST),
            next: std::cell::Cell::new(None),
        }));
        let b: &'static CycleNode = Box::leak(Box::new(CycleNode {
            count: 4,
            last: Some(&DONE_CONST),
            next: std::cell::Cell::new(None),
        }));
        a.next.set(Some(b));
        b.next.set(Some(a));
        let cyclic = summarize(Some(a));
        assert_eq!(cyclic.visited, 2);
        assert!(cyclic.cycle);
        assert!(!cyclic.truncated);
        assert_eq!(cyclic.recorded, 8);
    }
}
