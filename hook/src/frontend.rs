use std::sync::Mutex;

use vimp_client::frontend::{self, Frontend, Host};
use vimp_client::mapreveal::SITES;

use crate::natives::guard_call;

fn bad_site_with<F: FnMut(u32, &[u8]) -> bool>(has_base: bool, mut same: F) -> Option<&'static str> {
    if !has_base {
        return Some(SITES[0].name);
    }
    for site in SITES.iter() {
        if !same(site.rva, &site.bytes[..site.n as usize]) {
            return Some(site.name);
        }
    }
    None
}

fn read_bytes(base: u64, rva: u32, out: &mut [u8]) -> bool {
    if base == 0 || out.is_empty() {
        return false;
    }
    let addr = base.wrapping_add(u64::from(rva));
    guard_call(|| unsafe {
        std::ptr::copy_nonoverlapping(addr as *const u8, out.as_mut_ptr(), out.len());
    })
    .is_ok()
}

fn same_site(base: u64, rva: u32, want: &[u8]) -> bool {
    if want.len() > 24 {
        return false;
    }
    let mut got = [0u8; 24];
    if !read_bytes(base, rva, &mut got[..want.len()]) {
        return false;
    }
    &got[..want.len()] == want
}

struct GameFrontendHost {
    base: u64,
    build: u32,
}

impl Host for GameFrontendHost {
    fn game_version(&mut self) -> u32 {
        self.build
    }

    fn log(&mut self, line: String) {
        crate::logf!("{line}");
    }

    fn bad_site(&mut self) -> Option<String> {
        bad_site_with(self.base != 0, |rva, want| same_site(self.base, rva, want))
            .map(str::to_string)
    }

    fn base(&mut self) -> u64 {
        self.base
    }

    fn ui_app_init(&mut self, addr: u64) -> bool {
        if addr == 0 {
            return false;
        }
        let mut ok = false;
        if guard_call(|| unsafe {
            let f: unsafe extern "system" fn() = std::mem::transmute(addr as usize);
            f();
            ok = true;
        })
        .is_ok()
        {
            return ok;
        }
        false
    }

    fn read_bytes(&mut self, addr: u64, out: &mut [u8]) -> bool {
        if addr == 0 || out.is_empty() {
            return false;
        }
        guard_call(|| unsafe {
            std::ptr::copy_nonoverlapping(addr as *const u8, out.as_mut_ptr(), out.len());
        })
        .is_ok()
    }

    fn params_init(&mut self, addr: u64, params: &mut [u8; 32], value: u32) -> bool {
        if addr == 0 {
            return false;
        }
        guard_call(|| unsafe {
            let f: unsafe extern "system" fn(*mut u8, u32) = std::mem::transmute(addr as usize);
            f(params.as_mut_ptr(), value);
        })
        .is_ok()
    }

    fn launch_ui_app(
        &mut self,
        addr: u64,
        mgr: u64,
        app: u32,
        sub: u32,
        params: &[u8; 32],
        close_existing: bool,
        direct: bool,
    ) -> Option<i32> {
        if addr == 0 {
            return None;
        }
        let mut result = None;
        if guard_call(|| unsafe {
            let f: unsafe extern "system" fn(u64, u32, u32, *const u8, bool, bool) -> i32 =
                std::mem::transmute(addr as usize);
            result = Some(f(mgr, app, sub, params.as_ptr(), close_existing, direct));
        })
        .is_ok()
        {
            return result;
        }
        None
    }
}

pub fn step(frontend: &Mutex<Frontend>, base: u64, build: u32) {
    let Ok(mut guard) = frontend.lock() else {
        return;
    };
    let mut host = GameFrontendHost { base, build };
    guard.step(&mut host);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_site_without_base_reports_first_site_and_checks_every_site_in_order() {
        assert_eq!(bad_site_with(false, |_, _| true), Some(SITES[0].name));
        assert_eq!(bad_site_with(true, |_, _| true), None);
        let mismatch = SITES[2];
        assert_eq!(
            bad_site_with(true, |rva, _| rva != mismatch.rva),
            Some(mismatch.name)
        );
        let second = SITES[1];
        assert_eq!(
            bad_site_with(true, |rva, _| rva != second.rva && rva != SITES[4].rva),
            Some(second.name)
        );
        let seen = std::cell::RefCell::new(Vec::new());
        let _ = bad_site_with(true, |rva, want| {
            seen.borrow_mut().push((rva, want.len()));
            true
        });
        let seen = seen.into_inner();
        assert_eq!(seen.len(), SITES.len());
        for (site, (rva, len)) in SITES.iter().zip(seen) {
            assert_eq!(rva, site.rva);
            assert_eq!(len, site.n as usize);
        }
    }

    #[test]
    fn same_site_reads_base_plus_rva_and_rejects_bad_inputs() {
        let bytes = [0x11u8, 0x22, 0x33, 0x44, 0x55];
        let base = bytes.as_ptr() as u64;
        assert!(same_site(base, 1, &[0x22, 0x33, 0x44]));
        assert!(!same_site(base, 1, &[0x22, 0x00, 0x44]));
        assert!(!same_site(0, 0, &[0x11]));
        assert!(!same_site(base, 0, &[]));
        assert!(!same_site(base, 0, &[0u8; 25]));
        let mut out = [0u8; 3];
        assert!(!read_bytes(0, 0, &mut out));
        assert!(!read_bytes(base, 0, &mut []));
        assert!(read_bytes(base, 2, &mut out[..2]));
        assert_eq!(&out[..2], &[0x33, 0x44]);
        assert_eq!(out[2], 0);
    }
}
