pub fn valid_text(bytes: &[u8]) -> bool {
    if bytes.is_empty() || bytes.len() > 64 {
        return false;
    }
    let s = match std::str::from_utf8(bytes) {
        Ok(s) => s,
        Err(_) => return false,
    };
    let mut visible = false;
    for c in s.chars() {
        let cp = c as u32;
        if cp < 32
            || (127..=159).contains(&cp)
            || c == '~'
            || c == '"'
            || cp == 0x2028
            || cp == 0x2029
        {
            return false;
        }
        if c != ' ' {
            visible = true;
        }
    }
    visible
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blip_text_rules() {
        assert!(valid_text(b"Hello"));
        assert!(valid_text("Cafe\u{00e9}".as_bytes()));
        assert!(valid_text(b" A "));
        assert!(valid_text("\u{1F600}".as_bytes()));
        assert!(!valid_text(b""));
        assert!(!valid_text(b"    "));
        assert!(!valid_text(b"a~b"));
        assert!(!valid_text(b"a\"b"));
        assert!(!valid_text(b"a\nb"));
        assert!(!valid_text(b"a\0b"));
        assert!(!valid_text(b"a\x1fb"));
        assert!(!valid_text("a\u{7f}b".as_bytes()));
        assert!(!valid_text("a\u{85}b".as_bytes()));
        assert!(!valid_text("a\u{2028}b".as_bytes()));
        assert!(!valid_text("a\u{2029}b".as_bytes()));
        assert!(!valid_text(&[0xFF, 0xFE]));
        let ok = [b'a'; 64];
        assert!(valid_text(&ok));
        let too_long = [b'a'; 65];
        assert!(!valid_text(&too_long));
    }
}
