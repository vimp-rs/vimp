use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

struct Sink {
    file: Option<File>,
}

static SINK: OnceLock<Mutex<Sink>> = OnceLock::new();

pub fn open(path: &Path) -> bool {
    let file = OpenOptions::new().create(true).write(true).truncate(true).open(path).ok();
    let opened = file.is_some();
    let _ = SINK.set(Mutex::new(Sink { file }));
    opened
}

pub fn write(args: fmt::Arguments<'_>) {
    let Some(sink) = SINK.get() else {
        return;
    };
    let mut line = String::new();
    if fmt::write(&mut line, args).is_err() {
        return;
    }
    let Ok(mut guard) = sink.lock() else {
        return;
    };
    let Some(file) = guard.file.as_mut() else {
        return;
    };
    let _ = writeln!(file, "[{}] {}", stamp(), line);
    let _ = file.flush();
}

#[cfg(windows)]
fn stamp() -> String {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut st = unsafe { std::mem::zeroed::<windows_sys::Win32::Foundation::SYSTEMTIME>() };
    unsafe { GetLocalTime(&mut st) };
    format!("{:02}:{:02}:{:02}.{:03}", st.wHour, st.wMinute, st.wSecond, st.wMilliseconds)
}

#[cfg(not(windows))]
fn stamp() -> String {
    "00:00:00.000".to_string()
}

#[macro_export]
macro_rules! logf {
    ($($arg:tt)*) => {
        $crate::log::write(format_args!($($arg)*))
    };
}
