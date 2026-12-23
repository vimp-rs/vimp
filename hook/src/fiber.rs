use crate::api::ScriptMain;
use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

#[cfg(windows)]
use windows_sys::Win32::System::Threading::{
    ConvertThreadToFiber, CreateFiber, DeleteFiber, IsThreadAFiber, SwitchToFiber,
};

const STACK_SIZE: usize = 1 << 20;

pub struct ScriptRecord {
    module: usize,
    main: ScriptMain,
    fiber: Cell<*mut c_void>,
    wake_at: Cell<u64>,
    dead: AtomicBool,
}

unsafe impl Send for ScriptRecord {}

#[derive(Default)]
struct ScriptInner {
    #[allow(clippy::vec_box)]
    pending: Vec<Box<ScriptRecord>>,
    #[allow(clippy::vec_box)]
    active: Vec<Box<ScriptRecord>>,
}

#[derive(Default)]
pub struct ScriptRegistry {
    inner: Mutex<ScriptInner>,
}

impl ScriptRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&self, module: usize, main: ScriptMain) {
        self.inner
            .lock()
            .unwrap()
            .pending
            .push(Box::new(ScriptRecord {
                module,
                main,
                fiber: Cell::new(std::ptr::null_mut()),
                wake_at: Cell::new(0),
                dead: AtomicBool::new(false),
            }));
    }

    pub fn unregister(&self, module: usize) -> usize {
        let mut inner = self.inner.lock().unwrap();
        let mut touched = 0;
        for record in &inner.active {
            if record.module == module && !record.dead.swap(true, Ordering::AcqRel) {
                touched += 1;
            }
        }
        let before = inner.pending.len();
        inner.pending.retain(|record| record.module != module);
        touched += before - inner.pending.len();
        touched
    }

    pub fn mark_module_dead(&self, module: usize) {
        self.unregister(module);
    }

    pub fn pending_len(&self) -> usize {
        self.inner.lock().unwrap().pending.len()
    }

    pub fn active_len(&self) -> usize {
        self.inner.lock().unwrap().active.len()
    }

    pub fn purge_dead(&self) -> usize {
        let mut inner = self.inner.lock().unwrap();
        purge_locked(&mut inner)
    }

    pub fn run_due(&self, now: u64) -> usize {
        let mut due: Vec<*mut ScriptRecord> = Vec::new();
        {
            let mut inner = self.inner.lock().unwrap();
            let mut pending = std::mem::take(&mut inner.pending);
            inner.active.append(&mut pending);
            for slot in &inner.active {
                let record = slot.as_ref() as *const ScriptRecord as *mut ScriptRecord;
                if !unsafe { (*record).dead.load(Ordering::Acquire) }
                    && now >= unsafe { (*record).wake_at.get() }
                {
                    due.push(record);
                }
            }
        }
        if due.is_empty() {
            self.purge_dead();
            return 0;
        }
        if !tick_fiber_ready() {
            return 0;
        }
        TICK_NOW.with(|clock| clock.set(now));
        let mut ran = 0;
        for record in due {
            if unsafe { (*record).dead.load(Ordering::Acquire) } {
                continue;
            }
            let mut fiber = unsafe { (*record).fiber.get() };
            if fiber.is_null() {
                fiber = unsafe { create_fiber(record) };
                if fiber.is_null() {
                    unsafe { (*record).dead.store(true, Ordering::Release) };
                    continue;
                }
                unsafe { (*record).fiber.set(fiber) };
            }
            unsafe {
                CURRENT.with(|current| current.set(record));
                switch_fiber(fiber);
                CURRENT.with(|current| current.set(std::ptr::null_mut()));
            }
            ran += 1;
        }
        self.purge_dead();
        ran
    }
}

fn purge_locked(inner: &mut ScriptInner) -> usize {
    let mut removed = 0;
    let mut dead = Vec::new();
    inner.active.retain(|slot| {
        if slot.dead.load(Ordering::Acquire) {
            dead.push(slot.fiber.get());
            removed += 1;
            false
        } else {
            true
        }
    });
    for fiber in dead {
        if !fiber.is_null() {
            unsafe { delete_fiber(fiber) };
        }
    }
    removed
}

pub fn set_wake_at(ms: u64) -> bool {
    CURRENT.with(|current| {
        let record = current.get();
        if record.is_null() {
            return false;
        }
        let now = TICK_NOW.with(|clock| clock.get());
        unsafe {
            (*record).wake_at.set(now.saturating_add(ms));
        }
        let tick = TICK_FIBER.with(|fiber| fiber.get());
        if tick.is_null() {
            return false;
        }
        unsafe { switch_fiber(tick) };
        true
    })
}

pub fn in_script() -> bool {
    CURRENT.with(|current| !current.get().is_null())
}

pub fn now_ms() -> u64 {
    #[cfg(windows)]
    {
        unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
    }
    #[cfg(not(windows))]
    {
        0
    }
}

#[cfg(windows)]
thread_local! {
    static CURRENT: Cell<*mut ScriptRecord> = const { Cell::new(std::ptr::null_mut()) };
    static TICK_FIBER: Cell<*mut c_void> = const { Cell::new(std::ptr::null_mut()) };
    static TICK_NOW: Cell<u64> = const { Cell::new(0) };
}

#[cfg(not(windows))]
thread_local! {
    static CURRENT: Cell<*mut ScriptRecord> = const { Cell::new(std::ptr::null_mut()) };
    static TICK_FIBER: Cell<*mut c_void> = const { Cell::new(std::ptr::null_mut()) };
    static TICK_NOW: Cell<u64> = const { Cell::new(0) };
}

#[cfg(windows)]
unsafe fn current_fiber_handle() -> *mut c_void {
    let value: *mut c_void;
    std::arch::asm!(
        "mov {}, gs:[0x20]",
        out(reg) value,
        options(nostack, readonly, preserves_flags)
    );
    value
}

#[cfg(windows)]
fn tick_fiber_ready() -> bool {
    TICK_FIBER.with(|slot| {
        if !slot.get().is_null() {
            return true;
        }
        let handle = unsafe {
            if IsThreadAFiber() != 0 {
                current_fiber_handle()
            } else {
                ConvertThreadToFiber(std::ptr::null())
            }
        };
        if handle.is_null() {
            return false;
        }
        slot.set(handle);
        true
    })
}

#[cfg(not(windows))]
fn tick_fiber_ready() -> bool {
    false
}

#[cfg(windows)]
unsafe fn create_fiber(record: *mut ScriptRecord) -> *mut c_void {
    CreateFiber(STACK_SIZE, Some(script_entry), record as *const c_void)
}

#[cfg(not(windows))]
unsafe fn create_fiber(_record: *mut ScriptRecord) -> *mut c_void {
    std::ptr::null_mut()
}

#[cfg(windows)]
unsafe fn switch_fiber(fiber: *const c_void) {
    SwitchToFiber(fiber);
}

#[cfg(not(windows))]
unsafe fn switch_fiber(_fiber: *const c_void) {}

#[cfg(windows)]
unsafe fn delete_fiber(fiber: *const c_void) {
    DeleteFiber(fiber);
}

#[cfg(not(windows))]
unsafe fn delete_fiber(_fiber: *const c_void) {}

#[cfg(windows)]
unsafe extern "system" fn script_entry(param: *mut c_void) {
    let record = param as *mut ScriptRecord;
    let main = (*record).main;
    let module = (*record).module;
    crate::logf!("script of module 0x{module:X} entered");
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| main()));
    crate::logf!("script of module 0x{module:X} ended");
    (*record).dead.store(true, Ordering::Release);
    loop {
        let tick = TICK_FIBER.with(|fiber| fiber.get());
        if tick.is_null() {
            return;
        }
        SwitchToFiber(tick);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    unsafe extern "C" fn dummy() {}

    #[test]
    fn registry_queues_scripts_and_unregisters_by_module() {
        let registry = ScriptRegistry::new();
        registry.register(0x1000, dummy);
        registry.register(0x2000, dummy);
        registry.register(0x1000, dummy);
        assert_eq!(registry.pending_len(), 3);
        assert_eq!(registry.active_len(), 0);
        assert_eq!(registry.unregister(0x1000), 2);
        assert_eq!(registry.pending_len(), 1);
        registry.register(0x1000, dummy);
        assert_eq!(registry.unregister(0x2000), 1);
        assert_eq!(registry.pending_len(), 1);
        assert_eq!(registry.unregister(0x1000), 1);
        assert_eq!(registry.pending_len(), 0);
        assert_eq!(registry.active_len(), 0);
    }

    #[cfg(windows)]
    static RUNS: AtomicU64 = AtomicU64::new(0);

    #[cfg(windows)]
    unsafe extern "C" fn cooperative_script() {
        RUNS.fetch_add(1, Ordering::SeqCst);
        set_wake_at(100);
        RUNS.fetch_add(1, Ordering::SeqCst);
        loop {
            set_wake_at(60_000);
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_fibers_suspend_resume_and_stop_on_unregister() {
        RUNS.store(0, Ordering::SeqCst);
        let registry = ScriptRegistry::new();
        registry.register(0x3000, cooperative_script);
        let start = now_ms();
        assert_eq!(registry.run_due(start), 1);
        assert_eq!(RUNS.load(Ordering::SeqCst), 1);
        assert_eq!(registry.run_due(start), 0);
        assert_eq!(registry.run_due(start + 100), 1);
        assert_eq!(RUNS.load(Ordering::SeqCst), 2);
        assert_eq!(registry.run_due(start + 100), 0);
        assert_eq!(registry.run_due(start + 60_100), 1);
        assert_eq!(RUNS.load(Ordering::SeqCst), 2);
        registry.unregister(0x3000);
        assert_eq!(registry.run_due(start + 200_000), 0);
        assert_eq!(registry.active_len(), 0);
        assert_eq!(registry.purge_dead(), 0);
    }

    #[cfg(windows)]
    static REGISTER_DURING_SCRIPT: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);

    #[cfg(windows)]
    unsafe extern "C" fn registering_script() {
        REGISTER_DURING_SCRIPT.store(true, Ordering::SeqCst);
        crate::session::register_script(0x4000, dummy);
        loop {
            set_wake_at(60_000);
        }
    }

    #[cfg(windows)]
    #[test]
    fn registering_from_inside_a_fiber_does_not_deadlock() {
        REGISTER_DURING_SCRIPT.store(false, Ordering::SeqCst);
        let scripts = &crate::session::app().scripts;
        scripts.register(0x5000, registering_script);
        let start = now_ms();
        assert_eq!(scripts.run_due(start), 1);
        assert!(REGISTER_DURING_SCRIPT.load(Ordering::SeqCst));
        assert_eq!(scripts.pending_len(), 1);
        assert_eq!(scripts.active_len(), 1);
        assert_eq!(scripts.run_due(start + 1), 1);
        assert_eq!(scripts.pending_len(), 0);
        assert_eq!(scripts.active_len(), 1);
        assert_eq!(scripts.run_due(start + 2), 0);
        scripts.unregister(0x4000);
        scripts.unregister(0x5000);
        assert_eq!(scripts.run_due(start + 3), 0);
        assert_eq!(scripts.active_len(), 0);
    }
}
