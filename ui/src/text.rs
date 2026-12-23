use crate::metrics::{plain_measure, Metrics};
use crate::palette::Font;

pub fn upper(s: &str) -> String {
    s.to_uppercase()
}

pub fn metres(m: f32) -> String {
    if m < 1000.0 {
        format!("{m:.0} m")
    } else {
        format!("{:.1} km", m / 1000.0)
    }
}

pub fn short_join_path(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    if max <= 3 {
        return s.chars().rev().take(max).collect::<String>().chars().rev().collect();
    }
    let mut start = s.len() - (max - 3);
    while start < s.len() && !s.is_char_boundary(start) {
        start += 1;
    }
    format!("...{}", &s[start..])
}

fn prev_boundary(s: &str, i: usize) -> usize {
    let mut i = i.min(s.len());
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn next_boundary(s: &str, i: usize) -> usize {
    let mut i = i.min(s.len());
    if i < s.len() {
        i += 1;
        while i < s.len() && !s.is_char_boundary(i) {
            i += 1;
        }
    }
    i
}

pub fn wrap(metrics: &dyn Metrics, s: &str, size: f32, font: Font, max: f32, most: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    let fits = |t: &str| crate::metrics::measure(metrics, t, size, font, 20) <= max;
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < s.len() && out.len() <= most {
        if bytes[i] == b'\n' {
            out.push(std::mem::take(&mut line));
            i += 1;
            continue;
        }
        let mut end = s.len();
        let mut j = i + 1;
        while j < s.len() {
            if bytes[j] == b' ' || bytes[j] == b'\n' {
                end = j;
                break;
            }
            j += 1;
        }
        let word = &s[i..end];
        let mut candidate = String::with_capacity(line.len() + word.len());
        candidate.push_str(&line);
        candidate.push_str(word);
        if fits(&candidate) {
            line = candidate;
            i = end;
        } else if !line.is_empty() {
            out.push(std::mem::take(&mut line));
            if bytes[i] == b' ' {
                i += 1;
            }
        } else {
            let mut n = 0usize;
            while n < word.len() {
                let mut next = n + 1;
                while next < word.len() && (bytes[next] & 0xC0) == 0x80 {
                    next += 1;
                }
                if n > 0 && !fits(&word[..next]) {
                    break;
                }
                n = next;
            }
            if n == 0 {
                n = next_boundary(word, 1);
            }
            out.push(word[..n].to_string());
            i += n;
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    if out.len() > most {
        out.resize(most, String::new());
        if let Some(last) = out.last_mut() {
            last.push_str("...");
        }
    }
    out
}

pub fn plain_wrap(metrics: &dyn Metrics, s: &str, size: f32, first: f32, rest: f32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if plain_measure(metrics, s, size) <= first {
        out.push(s.to_string());
        return out;
    }
    let mut line = String::new();
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let limit_for = |out: &[String]| if out.is_empty() { first } else { rest };
    while i < s.len() && out.len() < 12 {
        let mut end = s.len();
        let mut j = i + 1;
        while j < s.len() {
            if bytes[j] == b' ' {
                end = j;
                break;
            }
            j += 1;
        }
        let word = &s[i..end];
        let mut candidate = String::with_capacity(line.len() + word.len());
        candidate.push_str(&line);
        candidate.push_str(word);
        if plain_measure(metrics, &candidate, size) <= limit_for(&out) {
            line = candidate;
            i = end;
        } else if !line.is_empty() {
            out.push(std::mem::take(&mut line));
            if bytes[i] == b' ' {
                i += 1;
            }
        } else {
            let mut n = 0usize;
            while n < word.len() {
                let mut next = n + 1;
                while next < word.len() && (bytes[next] & 0xC0) == 0x80 {
                    next += 1;
                }
                if n > 0 && plain_measure(metrics, &word[..next], size) > limit_for(&out) {
                    break;
                }
                n = next;
            }
            if n == 0 {
                n = next_boundary(word, 1);
            }
            out.push(word[..n].to_string());
            i += n;
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

pub fn fit_to(metrics: &dyn Metrics, s: &str, from: usize, room: f32, size: f32) -> usize {
    let from = prev_boundary(s, from);
    let bytes = s.as_bytes();
    let mut to = from;
    while to < s.len() {
        let mut next = to + 1;
        while next < s.len() && (bytes[next] & 0xC0) == 0x80 {
            next += 1;
        }
        if plain_measure(metrics, &s[from..next], size) > room {
            break;
        }
        to = next;
    }
    to
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::ApproxMetrics;

    #[test]
    fn metres_switch_to_km_at_one_thousand() {
        assert_eq!(metres(0.0), "0 m");
        assert_eq!(metres(999.4), "999 m");
        assert_eq!(metres(1000.0), "1.0 km");
        assert_eq!(metres(1234.0), "1.2 km");
    }

    #[test]
    fn short_join_path_keeps_the_tail_and_utf8_boundaries() {
        assert_eq!(short_join_path("short", 72), "short");
        let long = "a".repeat(100);
        let cut = short_join_path(&long, 10);
        assert_eq!(cut.len(), 10);
        assert!(cut.starts_with("..."));
        let utf = "é".repeat(20);
        let cut = short_join_path(&utf, 10);
        assert!(cut.starts_with("..."));
        assert!(cut.chars().count() >= 4);
    }

    #[test]
    fn wrap_breaks_words_and_marks_truncation() {
        let m = ApproxMetrics;
        let lines = wrap(&m, "one two three four five six", 20.0, Font::Semi, 120.0, 10);
        assert!(lines.len() >= 3, "lines {lines:?}");
        for line in &lines {
            assert!(!line.starts_with(' '));
            assert!(m.advance(line, Font::Semi, 20, 20) <= 120.0 || line.chars().count() <= 2, "wide line {line:?}");
        }
        let clipped = wrap(&m, "one two three four five six seven eight nine ten", 20.0, Font::Semi, 100.0, 2);
        assert_eq!(clipped.len(), 2);
        assert!(clipped[1].ends_with("..."));
    }

    #[test]
    fn wrap_handles_newlines_and_long_words() {
        let m = ApproxMetrics;
        let lines = wrap(&m, "a\nb", 20.0, Font::Semi, 200.0, 5);
        assert_eq!(lines, vec!["a", "b"]);
        let long = "abcdefghijklmnopqrstuvwxyz";
        let lines = wrap(&m, long, 20.0, Font::Semi, 80.0, 5);
        assert!(lines.len() > 1);
        assert_eq!(lines.concat(), long);
    }

    #[test]
    fn plain_wrap_uses_first_and_rest_widths() {
        let m = ApproxMetrics;
        let lines = plain_wrap(&m, "hello world again", 20.0, 80.0, 100.0);
        assert!(!lines.is_empty());
        assert_eq!(lines.join(" "), "hello world again");
    }

    #[test]
    fn fit_to_stops_at_whole_characters() {
        let m = ApproxMetrics;
        let s = "héllo world";
        let to = fit_to(&m, s, 0, 50.0, 20.0);
        assert!(s.is_char_boundary(to));
        assert!(plain_measure(&m, &s[..to], 20.0) <= 50.0);
        assert_eq!(fit_to(&m, s, 0, 1000.0, 20.0), s.len());
    }
}
