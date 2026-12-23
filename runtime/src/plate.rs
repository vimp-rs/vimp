pub const BLANK: &str = " ";

pub fn normalize(value: &mut String) -> bool {
    if value.is_empty() || value.len() > 8 || value.starts_with(' ') || value.ends_with(' ') {
        return false;
    }
    let bytes = unsafe { value.as_bytes_mut() };
    for c in bytes.iter_mut() {
        if *c >= b'a' && *c <= b'z' {
            *c = *c - b'a' + b'A';
        }
        if *c != b' ' && !(*c >= b'A' && *c <= b'Z') && !(*c >= b'0' && *c <= b'9') {
            return false;
        }
    }
    true
}

pub fn parse(value: &mut String) -> bool {
    if !value.is_empty() {
        return normalize(value);
    }
    *value = BLANK.to_string();
    true
}

pub fn plain(value: &str) -> String {
    if value == BLANK {
        String::new()
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_accepts_one_to_eight_uppercase_letters_digits_and_inner_spaces() {
        let mut s = "ab 12".to_string();
        assert!(normalize(&mut s));
        assert_eq!(s, "AB 12");
        let mut one = "a".to_string();
        assert!(normalize(&mut one));
        assert_eq!(one, "A");
        for bad in ["", " ", "ABCDEFGHI", " AB", "AB ", "A-B", "A_B", "A\u{e9}"] {
            let mut v = bad.to_string();
            assert!(!normalize(&mut v), "{bad:?}");
        }
        let mut max = "abcdefgh".to_string();
        assert!(normalize(&mut max));
        assert_eq!(max, "ABCDEFGH");
    }

    #[test]
    fn parse_turns_empty_into_blank_and_plain_hides_it() {
        let mut s = String::new();
        assert!(parse(&mut s));
        assert_eq!(s, " ");
        assert_eq!(plain(&s), "");
        let mut t = "ab12".to_string();
        assert!(parse(&mut t));
        assert_eq!(t, "AB12");
        assert_eq!(plain(&t), "AB12");
        let mut bad = " toolongplate ".to_string();
        assert!(!parse(&mut bad));
    }
}
