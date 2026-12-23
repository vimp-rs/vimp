use std::fs;
use std::path::Path;

pub const TITLES: [&str; 3] = ["SETTINGS", "DEBUG \u{00b7} TESTS", "SERVERS"];
pub const SETTINGS_PAGE: u8 = 0;
pub const DEBUG_PAGE: u8 = 1;
pub const SERVERS_PAGE: u8 = 2;

pub fn next_page(p: u8) -> u8 {
    if p == SERVERS_PAGE {
        SETTINGS_PAGE
    } else if p == SETTINGS_PAGE {
        DEBUG_PAGE
    } else {
        SERVERS_PAGE
    }
}

pub fn atof_prefix(text: &str) -> f64 {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let start = i;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let int_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
    }
    if i == int_start || (i == int_start + 1 && bytes[int_start] == b'.') {
        return 0.0;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mut j = i + 1;
        if j < bytes.len() && (bytes[j] == b'+' || bytes[j] == b'-') {
            j += 1;
        }
        let digits = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j > digits {
            i = j;
        }
    }
    text[start..i].parse::<f64>().unwrap_or(0.0)
}

pub fn index_of(choices: &[String], value: &str, level: bool) -> usize {
    if let Some(pos) = choices.iter().position(|choice| choice == value) {
        return pos;
    }
    if !level {
        return 0;
    }
    let x = atof_prefix(value);
    let mut best = 1e30f64;
    let mut at = 0usize;
    for (i, choice) in choices.iter().enumerate() {
        let d = (atof_prefix(choice) - x).abs();
        if d < best {
            best = d;
            at = i;
        }
    }
    at
}

fn trim_line(s: &str) -> &str {
    s.trim_matches(|c| c == ' ' || c == '\t')
}

pub fn set_key(text: &str, key: &str, value: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut at = 0usize;
    loop {
        let rest = &text[at..];
        let nl = rest.find('\n').map(|i| at + i);
        let slice = match nl {
            Some(end) => {
                let s = &text[at..end];
                s.strip_suffix('\r').unwrap_or(s)
            }
            None => &text[at..],
        };
        lines.push(slice.to_string());
        match nl {
            Some(end) => at = end + 1,
            None => break,
        }
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    let line = format!("{key}={value}");
    let mut start: Option<usize> = None;
    let mut end = lines.len();
    for (i, l) in lines.iter().enumerate() {
        let t = trim_line(l);
        if t.len() > 1 && t.starts_with('[') && t.ends_with(']') {
            if start.is_some() {
                end = i;
                break;
            }
            if trim_line(&t[1..t.len() - 1]).to_ascii_lowercase() == "vimp" {
                start = Some(i + 1);
            }
        }
    }
    let lower_key = key.to_ascii_lowercase();
    match start {
        None => {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.push("[vimp]".to_string());
            lines.push(line);
        }
        Some(start) => {
            let mut found: Option<usize> = None;
            for (i, l) in lines.iter().enumerate().take(end).skip(start) {
                let t = trim_line(l);
                if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
                    continue;
                }
                if let Some(eq) = t.find('=') {
                    if trim_line(&t[..eq]).to_ascii_lowercase() == lower_key {
                        found = Some(i);
                        break;
                    }
                }
            }
            if let Some(i) = found {
                lines[i] = line;
            } else {
                let mut at = end;
                while at > start && trim_line(&lines[at - 1]).is_empty() {
                    at -= 1;
                }
                lines.insert(at, line);
            }
        }
    }
    let mut out = String::new();
    for l in lines {
        out.push_str(&l);
        out.push_str("\r\n");
    }
    out
}

pub fn write_key(path: &Path, key: &str, value: &str) -> bool {
    let text = fs::read_to_string(path).unwrap_or_default();
    let updated = set_key(&text, key, value);
    fs::write(path, updated.as_bytes()).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_cycle_and_titles_match_the_menu_order() {
        assert_eq!(next_page(SERVERS_PAGE), SETTINGS_PAGE);
        assert_eq!(next_page(SETTINGS_PAGE), DEBUG_PAGE);
        assert_eq!(next_page(DEBUG_PAGE), SERVERS_PAGE);
        assert_eq!(TITLES[0], "SETTINGS");
        assert_eq!(TITLES[1], "DEBUG \u{00b7} TESTS");
        assert_eq!(TITLES[2], "SERVERS");
    }

    #[test]
    fn atof_prefix_reads_where_c_strtod_stops() {
        assert_eq!(atof_prefix("12.5x"), 12.5);
        assert_eq!(atof_prefix("  -3"), -3.0);
        assert_eq!(atof_prefix("+4e2"), 400.0);
        assert_eq!(atof_prefix("fast"), 0.0);
        assert_eq!(atof_prefix(""), 0.0);
        assert_eq!(atof_prefix(".5"), 0.5);
        assert_eq!(atof_prefix("5."), 5.0);
        assert_eq!(atof_prefix("1e"), 1.0);
        assert_eq!(atof_prefix("."), 0.0);
    }

    #[test]
    fn index_of_uses_exact_match_then_nearest_for_levels() {
        let choices: Vec<String> = ["0", "50", "100", "150", "200"].iter().map(|s| s.to_string()).collect();
        assert_eq!(index_of(&choices, "100", false), 2);
        assert_eq!(index_of(&choices, "120", false), 0);
        assert_eq!(index_of(&choices, "120", true), 2);
        assert_eq!(index_of(&choices, "124", true), 2);
        assert_eq!(index_of(&choices, "130", true), 3);
        assert_eq!(index_of(&choices, "fast", true), 0);
        assert_eq!(index_of(&choices, "999", true), 4);
        assert_eq!(index_of(&choices, "0", true), 0);
        assert_eq!(index_of(&[], "1", true), 0);
    }

    #[test]
    fn set_key_creates_the_section_when_missing() {
        assert_eq!(set_key("", "voice", "0"), "[vimp]\r\nvoice=0\r\n");
        assert_eq!(set_key("\n\n", "voice", "0"), "[vimp]\r\nvoice=0\r\n");
        assert_eq!(
            set_key("[other]\r\nx=1\r\n", "voice", "0"),
            "[other]\r\nx=1\r\n\r\n[vimp]\r\nvoice=0\r\n"
        );
    }

    #[test]
    fn set_key_replaces_in_place_case_insensitively_and_keeps_order() {
        let text = "; top note\r\n[Vimp]\r\nname=Ana\r\n  VOICE = 1\r\n\r\n; tail\r\n[other]\r\nvoice=9\r\n";
        let out = set_key(text, "voice", "0");
        assert_eq!(
            out,
            "; top note\r\n[Vimp]\r\nname=Ana\r\nvoice=0\r\n\r\n; tail\r\n[other]\r\nvoice=9\r\n"
        );
        let again = set_key(&out, "voice", "1");
        assert_eq!(
            again,
            "; top note\r\n[Vimp]\r\nname=Ana\r\nvoice=1\r\n\r\n; tail\r\n[other]\r\nvoice=9\r\n"
        );
    }

    #[test]
    fn set_key_inserts_at_the_end_of_the_section_before_blanks() {
        let text = "[vimp]\r\nname=Ana\r\n\r\n\r\n[other]\r\nx=1\r\n";
        let out = set_key(text, "voice", "1");
        assert_eq!(
            out,
            "[vimp]\r\nname=Ana\r\nvoice=1\r\n\r\n\r\n[other]\r\nx=1\r\n"
        );
        assert_eq!(out.matches("voice=1").count(), 1);
        assert!(out.ends_with("\r\n"));
        assert!(!out.contains("\n\n"));
    }

    #[test]
    fn set_key_handles_comments_and_missing_sections_without_matching_commented_keys() {
        let text = "[vimp]\r\n; voice=1\r\n# voice=2\r\nname=Ana\n";
        let out = set_key(text, "voice", "1");
        assert_eq!(out, "[vimp]\r\n; voice=1\r\n# voice=2\r\nname=Ana\r\nvoice=1\r\n");
        let no_vimp = set_key("[other]\nvoice=5\n", "voice", "1");
        assert!(no_vimp.contains("[vimp]\r\nvoice=1\r\n"));
        assert!(no_vimp.contains("[other]\nvoice=5\n") || no_vimp.contains("[other]\r\nvoice=5\r\n"));
        let empty_section = set_key("[vimp]\n[vimp2]\n", "voice", "1");
        assert_eq!(empty_section, "[vimp]\r\nvoice=1\r\n[vimp2]\r\n");
    }

    #[test]
    fn write_key_persists_utf8_and_preserves_other_lines() {
        let dir = std::env::temp_dir().join(format!("vimp-settings-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("vimp.ini");
        fs::write(&path, "[vimp]\r\nname=J\u{00f6}rg\r\n").unwrap();
        assert!(write_key(&path, "voice", "0"));
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text, "[vimp]\r\nname=J\u{00f6}rg\r\nvoice=0\r\n");
        assert!(write_key(&path, "voice", "1"));
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text, "[vimp]\r\nname=J\u{00f6}rg\r\nvoice=1\r\n");
        let missing = dir.join("new.ini");
        assert!(write_key(&missing, "pad", "none"));
        assert_eq!(fs::read_to_string(&missing).unwrap(), "[vimp]\r\npad=none\r\n");
        let _ = fs::remove_dir_all(&dir);
    }
}
