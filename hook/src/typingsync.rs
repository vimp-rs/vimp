use std::cell::RefCell;
use std::sync::atomic::Ordering;
use std::sync::Mutex;

use vimp_client::typingsync as ts;

pub trait Backend {
    fn my_id(&mut self) -> Option<u16>;
    fn typing_on(&mut self) -> bool;
    fn remote_exists(&mut self, id: u16) -> bool;
    fn push_node(&mut self, to: u16, node: u8, data: &[u8]);
    fn now_ms(&mut self) -> u64;
}

pub struct ProdBackend;

impl Backend for ProdBackend {
    fn my_id(&mut self) -> Option<u16> {
        let id = crate::session::app().my_id.load(Ordering::Relaxed);
        if id < 0 {
            None
        } else {
            Some(id as u16)
        }
    }

    fn typing_on(&mut self) -> bool {
        crate::session::app().typing.load(Ordering::Relaxed)
    }

    fn remote_exists(&mut self, id: u16) -> bool {
        let state = unsafe { &*crate::script_worker::worker().get() };
        state.remotes.contains_key(&id)
    }

    fn push_node(&mut self, to: u16, node: u8, data: &[u8]) {
        crate::session::push_node(to, node, data);
    }

    fn now_ms(&mut self) -> u64 {
        unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
    }
}

static STATE: Mutex<Option<ts::TypingSync>> = Mutex::new(None);

#[cfg(test)]
static TEST_LOCK: Mutex<()> = Mutex::new(());

#[cfg(test)]
pub(crate) fn lock_tests() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
pub(crate) fn reset_for_tests() {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn with_state<R>(f: impl FnOnce(&mut ts::TypingSync, &mut ProdBackend) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(ts::TypingSync::default);
    let mut backend = ProdBackend;
    f(state, &mut backend)
}

fn step_with<B: Backend>(state: &mut ts::TypingSync, backend: &mut B, now: u64) {
    let my_id = backend.my_id();
    let on = backend.typing_on();
    let cell = RefCell::new(backend);
    state.step(
        now,
        my_id,
        on,
        |id| cell.borrow_mut().remote_exists(id),
        |id, node, data| cell.borrow_mut().push_node(id, node, &data),
    );
}

pub fn step(now: u64) {
    with_state(|state, backend| step_with(state, backend, now));
}

pub fn on_node(from: u16, node: u8, data: &[u8]) -> bool {
    with_state(|state, backend| {
        let now = backend.now_ms();
        state.on_node(from, node, data, now)
    })
}

pub fn typing_now(id: u16, now: u64) -> bool {
    with_state(|state, _| state.typing_now(id, now))
}

pub fn hello() {
    with_state(|state, _| state.hello());
}

pub fn reset() {
    with_state(|state, _| state.hello());
}

pub fn theirs_count() -> usize {
    with_state(|state, _| state.theirs.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use vimp_client::typing::{self, MIN_GAP_MS, NODE_TYPING, REPEAT_MS, SHOW_MS};

    struct Mock {
        id: Option<u16>,
        on: bool,
        remotes: BTreeSet<u16>,
        pushed: Vec<(u16, u8, Vec<u8>)>,
        now: u64,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: Some(5),
                on: false,
                remotes: BTreeSet::new(),
                pushed: Vec::new(),
                now: 0,
            }
        }
    }

    impl Backend for Mock {
        fn my_id(&mut self) -> Option<u16> {
            self.id
        }

        fn typing_on(&mut self) -> bool {
            self.on
        }

        fn remote_exists(&mut self, id: u16) -> bool {
            self.remotes.contains(&id)
        }

        fn push_node(&mut self, to: u16, node: u8, data: &[u8]) {
            self.pushed.push((to, node, data.to_vec()));
        }

        fn now_ms(&mut self) -> u64 {
            self.now
        }
    }

    #[test]
    fn step_with_prunes_remotes_and_paces_our_typing() {
        let mut sync = ts::TypingSync::default();
        sync.theirs.insert(7, ts::Theirs { on: true, at: 50 });
        sync.theirs.insert(8, ts::Theirs { on: true, at: 50 });
        let mut b = Mock::new();
        b.remotes.insert(8);
        b.on = true;
        step_with(&mut sync, &mut b, 1000);
        assert_eq!(sync.theirs.keys().copied().collect::<Vec<_>>(), vec![8]);
        assert_eq!(b.pushed, vec![(5, NODE_TYPING, vec![1])]);
        step_with(&mut sync, &mut b, 1500);
        assert_eq!(b.pushed.len(), 1);
        step_with(&mut sync, &mut b, 1000 + REPEAT_MS);
        assert_eq!(b.pushed.len(), 2);
        b.on = false;
        step_with(&mut sync, &mut b, 1000 + REPEAT_MS + 100);
        assert_eq!(b.pushed.len(), 2);
        step_with(&mut sync, &mut b, 1000 + REPEAT_MS + 100 + MIN_GAP_MS);
        assert_eq!(b.pushed.len(), 3);
        assert_eq!(b.pushed[2], (5, NODE_TYPING, vec![0]));
        b.id = None;
        step_with(&mut sync, &mut b, 20_000);
        assert_eq!(b.pushed.len(), 3);
        b.id = Some(9);
        b.on = false;
        step_with(&mut sync, &mut b, 20_000);
        assert_eq!(b.pushed.len(), 3);
        b.on = true;
        b.remotes.clear();
        step_with(&mut sync, &mut b, 20_000);
        assert!(sync.theirs.is_empty());
        assert_eq!(b.pushed.len(), 4);
        assert_eq!(b.pushed[3], (9, NODE_TYPING, vec![1]));
    }

    #[test]
    fn step_with_id_change_and_initial_false_stays_quiet() {
        let mut sync = ts::TypingSync::default();
        let mut b = Mock::new();
        b.id = Some(1);
        b.on = false;
        step_with(&mut sync, &mut b, 100);
        assert!(b.pushed.is_empty());
        assert_eq!(sync.sent, typing::Sender::default());
        b.on = true;
        step_with(&mut sync, &mut b, 200);
        assert_eq!(b.pushed, vec![(1, NODE_TYPING, vec![1])]);
        assert_eq!(sync.sent.said, true);
        assert_eq!(sync.sent.at, 200);
        b.id = Some(2);
        step_with(&mut sync, &mut b, 200 + REPEAT_MS);
        assert_eq!(b.pushed[1], (2, NODE_TYPING, vec![1]));
    }

    #[test]
    fn global_nodes_window_and_reset_keep_expected_state() {
        let _guard = lock_tests();
        reset_for_tests();
        assert!(!on_node(3, 99, &[1]));
        assert_eq!(theirs_count(), 0);
        assert!(on_node(3, NODE_TYPING, &[]));
        assert_eq!(theirs_count(), 0);
        {
            let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let state = guard.as_mut().unwrap();
            state.theirs.clear();
            state.theirs.insert(5, ts::Theirs { on: true, at: 1000 });
        }
        assert!(typing_now(5, 1000));
        assert!(typing_now(5, 1000 + SHOW_MS - 1));
        assert!(!typing_now(5, 1000 + SHOW_MS));
        assert!(!typing_now(5, 999));
        assert!(on_node(3, NODE_TYPING, &[1]));
        let after = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() };
        assert_eq!(theirs_count(), 2);
        assert!(typing_now(3, after));
        assert!(typing_now(3, after + 1000));
        assert!(!typing_now(4, after));
        assert!(on_node(3, NODE_TYPING, &[0]));
        let off = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() };
        assert!(!typing_now(3, off));
        assert!(on_node(4, NODE_TYPING, &[2]));
        assert!(!typing_now(4, off));
        assert_eq!(theirs_count(), 3);
        {
            let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let state = guard.as_mut().unwrap();
            state.sent.done(true, 500);
        }
        reset();
        assert_eq!(theirs_count(), 0);
        {
            let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let state = guard.as_mut().unwrap();
            assert_eq!(state.sent, typing::Sender::default());
            assert!(state.theirs.is_empty());
        }
        reset_for_tests();
    }
}
