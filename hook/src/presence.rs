use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};

use vimp_client::discord_presence::{self, Activity, Host, K_PRESENCE_ENV};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::Environment::GetEnvironmentVariableW;
use windows_sys::Win32::System::Memory::{
    MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS,
};

const ENV_CAP: usize = 128;

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct MappingHost {
    env: Option<String>,
}

impl Default for MappingHost {
    fn default() -> Self {
        let key = wide(K_PRESENCE_ENV);
        let mut buf = [0u16; ENV_CAP];
        let len = unsafe { GetEnvironmentVariableW(key.as_ptr(), buf.as_mut_ptr(), ENV_CAP as u32) };
        let env = if len == 0 || len as usize >= ENV_CAP {
            None
        } else {
            String::from_utf16(&buf[..len as usize]).ok()
        };
        MappingHost { env }
    }
}

impl MappingHost {
    pub fn with_env(env: Option<String>) -> Self {
        MappingHost { env }
    }
}

impl Host for MappingHost {
    fn env_presence(&mut self) -> Option<String> {
        self.env.clone()
    }

    fn open_file_mapping(&mut self, name: &str) -> Option<u64> {
        let name = wide(name);
        let handle = unsafe { OpenFileMappingW(FILE_MAP_WRITE, 0, name.as_ptr()) };
        if handle.is_null() {
            None
        } else {
            Some(handle as usize as u64)
        }
    }

    fn map_view(&mut self, mapping: u64, capacity: usize) -> Option<u64> {
        let addr = unsafe {
            MapViewOfFile(
                mapping as usize as HANDLE,
                FILE_MAP_WRITE,
                0,
                0,
                capacity,
            )
        };
        if addr.Value.is_null() {
            None
        } else {
            Some(addr.Value as usize as u64)
        }
    }

    fn unmap_view(&mut self, view: u64) {
        let addr = MEMORY_MAPPED_VIEW_ADDRESS {
            Value: view as usize as *mut c_void,
        };
        unsafe {
            UnmapViewOfFile(addr);
        }
    }

    fn close_handle(&mut self, mapping: u64) {
        unsafe {
            CloseHandle(mapping as usize as HANDLE);
        }
    }

    fn view_compare_exchange(
        &mut self,
        view: u64,
        offset: usize,
        compare: u32,
        exchange: u32,
    ) -> u32 {
        let slot = unsafe { &*((view as usize + offset) as *const AtomicU32) };
        slot.compare_exchange(compare, exchange, Ordering::SeqCst, Ordering::SeqCst)
            .unwrap_or_else(|old| old)
    }

    fn view_exchange(&mut self, view: u64, offset: usize, value: u32) -> u32 {
        let slot = unsafe { &*((view as usize + offset) as *const AtomicU32) };
        slot.swap(value, Ordering::SeqCst)
    }

    fn view_zero(&mut self, view: u64, offset: usize, len: usize) {
        unsafe {
            std::ptr::write_bytes((view as usize + offset) as *mut u8, 0, len);
        }
    }

    fn view_write(&mut self, view: u64, offset: usize, data: &[u8]) {
        unsafe {
            std::ptr::copy_nonoverlapping(
                data.as_ptr(),
                (view as usize + offset) as *mut u8,
                data.len(),
            );
        }
    }
}

pub fn publish(mailbox: &mut discord_presence::Mailbox, activity: Option<&[String; 11]>) -> bool {
    let mut host = MappingHost::default();
    let activity = activity.map(|fields| Activity {
        fields: fields.clone(),
        revision: 0,
    });
    mailbox.publish(&mut host, activity.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, PAGE_READWRITE,
    };

    static NEXT: AtomicUsize = AtomicUsize::new(1);

    struct Mapped {
        handle: HANDLE,
        view: *mut u8,
    }

    impl Mapped {
        fn new(name: &str) -> Mapped {
            let wname = wide(name);
            let handle = unsafe {
                CreateFileMappingW(
                    INVALID_HANDLE_VALUE,
                    std::ptr::null(),
                    PAGE_READWRITE,
                    0,
                    discord_presence::K_CAPACITY as u32,
                    wname.as_ptr(),
                )
            };
            assert!(!handle.is_null());
            let out = unsafe {
                MapViewOfFile(handle, FILE_MAP_WRITE, 0, 0, discord_presence::K_CAPACITY)
            };
            assert!(!out.Value.is_null());
            Mapped {
                handle,
                view: out.Value as *mut u8,
            }
        }

        fn lock(&self) -> &AtomicU32 {
            unsafe { &*(self.view as *const AtomicU32) }
        }

        fn bytes(&self) -> &[u8] {
            unsafe { std::slice::from_raw_parts(self.view, discord_presence::K_CAPACITY) }
        }
    }

    impl Drop for Mapped {
        fn drop(&mut self) {
            unsafe {
                UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                    Value: self.view as *mut c_void,
                });
                CloseHandle(self.handle);
            }
        }
    }

    fn unique_name() -> String {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        format!(
            "Local\\vimp-presence-test-{}-{n}",
            std::process::id()
        )
    }

    #[test]
    fn absent_environment_publishes_without_opening() {
        let mut mailbox = discord_presence::Mailbox::new();
        let mut host = MappingHost::with_env(None);
        assert!(mailbox.publish(&mut host, None));
        assert!(mailbox.publish(&mut host, None));
        let mut name_host =
            MappingHost::with_env(Some("Local\\not-a-presence-mailbox".to_string()));
        assert!(mailbox.publish(&mut name_host, None));
    }

    #[test]
    fn publish_writes_fields_skips_busy_lock_and_clears_when_empty() {
        let name = unique_name();
        let mapped = Mapped::new(&name);
        let mut mailbox = discord_presence::Mailbox::new();
        let mut host = MappingHost::with_env(Some(name.clone()));
        let mut fields: [String; 11] = std::array::from_fn(|_| String::new());
        fields[0] = "app".to_string();
        fields[1] = "details".to_string();
        fields[5] = "big".to_string();
        fields[10] = "state".to_string();
        let mut activity = Activity {
            fields: fields.clone(),
            revision: 7,
        };
        assert!(mailbox.publish(&mut host, Some(&activity)));
        let bytes = mapped.bytes();
        assert_eq!(mapped.lock().load(Ordering::SeqCst), 0);
        let mut pos = 4usize;
        let mut read = Vec::new();
        for _ in 0..11 {
            let end = bytes[pos..].iter().position(|&b| b == 0).unwrap() + pos;
            read.push(String::from_utf8(bytes[pos..end].to_vec()).unwrap());
            pos = end + 1;
        }
        assert_eq!(read, fields);
        assert!(bytes[pos..].iter().all(|&b| b == 0));

        mapped.lock().store(1, Ordering::SeqCst);
        activity.fields[0] = "other".to_string();
        assert!(!mailbox.publish(&mut host, Some(&activity)));
        assert_eq!(&mapped.bytes()[..8], b"\x01\0\0\0app\0");
        mapped.lock().store(0, Ordering::SeqCst);

        assert!(mailbox.publish(&mut host, None));
        assert!(mapped.bytes()[4..].iter().all(|&b| b == 0));
        assert_eq!(mapped.lock().load(Ordering::SeqCst), 0);
        mailbox.close(&mut host);
    }

    #[test]
    fn field_that_does_not_fit_clears_the_whole_message() {
        let name = unique_name();
        let mapped = Mapped::new(&name);
        let mut mailbox = discord_presence::Mailbox::new();
        let mut host = MappingHost::with_env(Some(name));
        let mut fields: [String; 11] = std::array::from_fn(|_| String::new());
        fields[0] = "app".to_string();
        fields[1] = "x".repeat(discord_presence::K_CAPACITY);
        let activity = Activity { fields, revision: 1 };
        assert!(mailbox.publish(&mut host, Some(&activity)));
        assert!(mapped.bytes()[4..].iter().all(|&b| b == 0));
        assert_eq!(mapped.lock().load(Ordering::SeqCst), 0);
        mailbox.close(&mut host);
    }
}
