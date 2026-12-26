use std::collections::VecDeque;
use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

pub const LOG_RING_CAP: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warn,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    pub seq: u64,
    pub level: Level,
    pub text: String,
}

#[derive(Debug)]
pub struct Ring {
    entries: VecDeque<LogEntry>,
    next_seq: u64,
}

impl Default for Ring {
    fn default() -> Self {
        Ring::new()
    }
}

impl Ring {
    pub fn new() -> Self {
        Ring {
            entries: VecDeque::new(),
            next_seq: 0,
        }
    }

    pub fn push(&mut self, level: Level, text: String) -> u64 {
        let seq = self.next_seq;
        self.next_seq += 1;
        self.entries.push_back(LogEntry { seq, level, text });
        while self.entries.len() > LOG_RING_CAP {
            self.entries.pop_front();
        }
        seq
    }

    pub fn since(&self, cursor: u64) -> (Vec<(Level, String)>, u64) {
        let entries = self
            .entries
            .iter()
            .filter(|entry| entry.seq >= cursor)
            .map(|entry| (entry.level, entry.text.clone()))
            .collect();
        (entries, self.next_seq)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

struct Sink {
    file: Option<File>,
    ring: Ring,
}

static SINK: OnceLock<Mutex<Sink>> = OnceLock::new();

fn sink() -> &'static Mutex<Sink> {
    SINK.get_or_init(|| {
        Mutex::new(Sink {
            file: None,
            ring: Ring::new(),
        })
    })
}

pub fn open(path: &Path) -> bool {
    let file = OpenOptions::new().create(true).write(true).truncate(true).open(path).ok();
    let opened = file.is_some();
    if let Ok(mut guard) = sink().lock() {
        guard.file = file;
    }
    opened
}

pub fn cut_line(line: &str, max: usize) -> &str {
    if line.len() <= max {
        return line;
    }
    let mut end = max;
    while end > 0 && !line.is_char_boundary(end) {
        end -= 1;
    }
    &line[..end]
}

pub fn write_file(line: &str) {
    let stamped = format!("[{}] {}", stamp(), line);
    let Ok(mut guard) = sink().lock() else {
        return;
    };
    if let Some(file) = guard.file.as_mut() {
        let _ = writeln!(file, "{stamped}");
        let _ = file.flush();
    }
}

pub fn write(level: Level, args: fmt::Arguments<'_>) {
    let mut message = String::new();
    if fmt::write(&mut message, args).is_err() {
        return;
    }
    let line = format!("[{}] {}", stamp(), message);
    let Ok(mut guard) = sink().lock() else {
        return;
    };
    if let Some(file) = guard.file.as_mut() {
        let _ = writeln!(file, "{line}");
        let _ = file.flush();
    }
    guard.ring.push(level, line);
}

pub fn since(cursor: u64) -> (Vec<(Level, String)>, u64) {
    let Ok(guard) = sink().lock() else {
        return (Vec::new(), cursor);
    };
    guard.ring.since(cursor)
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
        $crate::log::write($crate::log::Level::Info, format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! logwarn {
    ($($arg:tt)*) => {
        $crate::log::write($crate::log::Level::Warn, format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! logerror {
    ($($arg:tt)*) => {
        $crate::log::write($crate::log::Level::Error, format_args!($($arg)*))
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_keeps_the_newest_lines_and_tracks_sequence() {
        let mut ring = Ring::new();
        assert!(ring.is_empty());
        let first = ring.push(Level::Info, "first".into());
        assert_eq!(first, 0);
        let (lines, next) = ring.since(0);
        assert_eq!(lines, vec![(Level::Info, "first".to_string())]);
        assert_eq!(next, 1);
        let (lines, next) = ring.since(1);
        assert!(lines.is_empty());
        assert_eq!(next, 1);
        for i in 1..(LOG_RING_CAP + 25) {
            let level = match i % 3 {
                0 => Level::Error,
                1 => Level::Warn,
                _ => Level::Info,
            };
            ring.push(level, format!("line {i}"));
        }
        assert_eq!(ring.len(), LOG_RING_CAP);
        let (lines, next) = ring.since(0);
        assert_eq!(lines.len(), LOG_RING_CAP);
        assert_eq!(next as usize, LOG_RING_CAP + 25);
        assert_eq!(lines[0].1, "line 25");
        assert_eq!(lines[0].0, Level::Warn);
        assert_eq!(lines[1].1, "line 26");
        assert_eq!(lines[1].0, Level::Info);
        assert_eq!(lines[2].1, "line 27");
        assert_eq!(lines[2].0, Level::Error);
        let (newer, next2) = ring.since(next - 3);
        assert_eq!(newer.len(), 3);
        assert_eq!(newer[2].1, format!("line {}", LOG_RING_CAP + 24));
        assert_eq!(next2, next);
    }

    #[test]
    fn since_with_future_cursor_keeps_next_seq() {
        let mut ring = Ring::new();
        ring.push(Level::Info, "a".into());
        let (lines, next) = ring.since(99);
        assert!(lines.is_empty());
        assert_eq!(next, 1);
        let (lines, next) = ring.since(0);
        assert_eq!(lines.len(), 1);
        assert_eq!(next, 1);
    }

    #[test]
    fn write_goes_through_the_sink_ring() {
        let before = since(0).1;
        write(Level::Warn, format_args!("hello {}", "console"));
        let (lines, next) = since(before);
        assert!(next > before);
        let found = lines
            .iter()
            .find(|(level, text)| *level == Level::Warn && text.ends_with("] hello console"))
            .unwrap_or_else(|| panic!("missing line in {lines:?}"));
        assert!(found.1.starts_with('['));
    }

    #[test]
    fn cut_line_keeps_max_bytes_on_a_char_boundary() {
        assert_eq!(cut_line("abc", 3), "abc");
        assert_eq!(cut_line("abcd", 3), "abc");
        assert_eq!(cut_line("aé", 2), "a");
        assert_eq!(cut_line("aéz", 3), "aé");
        assert_eq!(cut_line("é", 1), "");
        assert_eq!(cut_line("", 0), "");
    }
}
