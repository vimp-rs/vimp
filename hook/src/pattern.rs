use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatternError {
    Empty,
    InvalidToken(String),
    InvalidNibble(char),
}

impl fmt::Display for PatternError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PatternError::Empty => f.write_str("empty pattern"),
            PatternError::InvalidToken(token) => write!(f, "invalid pattern token '{token}'"),
            PatternError::InvalidNibble(c) => write!(f, "invalid pattern nibble '{c}'"),
        }
    }
}

impl std::error::Error for PatternError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    bytes: Vec<u8>,
    masks: Vec<u8>,
    anchor: Option<usize>,
}

impl Pattern {
    pub fn parse(text: &str) -> Result<Self, PatternError> {
        let tokens: Vec<&str> = text.split_whitespace().collect();
        if tokens.is_empty() {
            return Err(PatternError::Empty);
        }
        let mut bytes = Vec::with_capacity(tokens.len());
        let mut masks = Vec::with_capacity(tokens.len());
        for token in tokens {
            let mut chars = token.chars();
            let first = chars.next().ok_or_else(|| PatternError::InvalidToken(token.to_string()))?;
            let second = chars.next().ok_or_else(|| PatternError::InvalidToken(token.to_string()))?;
            if chars.next().is_some() {
                return Err(PatternError::InvalidToken(token.to_string()));
            }
            let (hi_value, hi_mask) = parse_nibble(first)?;
            let (lo_value, lo_mask) = parse_nibble(second)?;
            bytes.push((hi_value << 4) | lo_value);
            masks.push((hi_mask << 4) | lo_mask);
        }
        let anchor = masks.iter().position(|&mask| mask != 0);
        Ok(Pattern { bytes, masks, anchor })
    }

    pub fn exact(bytes: &[u8]) -> Self {
        Pattern {
            bytes: bytes.to_vec(),
            masks: vec![0xFF; bytes.len()],
            anchor: if bytes.is_empty() { None } else { Some(0) },
        }
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    pub fn matches_at(&self, haystack: &[u8], offset: usize) -> bool {
        let Some(candidate) = haystack.get(offset..offset.saturating_add(self.bytes.len())) else {
            return false;
        };
        candidate
            .iter()
            .zip(self.bytes.iter())
            .zip(self.masks.iter())
            .all(|((&byte, &value), &mask)| (byte & mask) == value)
    }

    pub fn find(&self, haystack: &[u8]) -> Option<usize> {
        self.find_from(haystack, 0)
    }

    pub fn find_from(&self, haystack: &[u8], start: usize) -> Option<usize> {
        let pattern_len = self.bytes.len();
        if pattern_len == 0 {
            return (start <= haystack.len()).then_some(start);
        }
        if haystack.len() < pattern_len || start > haystack.len() - pattern_len {
            return None;
        }
        let Some(anchor) = self.anchor else {
            return Some(start);
        };
        let anchor_mask = self.masks[anchor];
        let anchor_value = self.bytes[anchor];
        let last_start = haystack.len() - pattern_len;
        let mut search = start + anchor;
        let end = last_start + anchor + 1;
        while search < end {
            let offset = haystack[search..end]
                .iter()
                .position(|&byte| (byte & anchor_mask) == anchor_value)?;
            let candidate = search + offset - anchor;
            if self.matches_at(haystack, candidate) {
                return Some(candidate);
            }
            search = search + offset + 1;
        }
        None
    }

    pub fn find_all<'a>(&'a self, haystack: &'a [u8]) -> PatternMatches<'a> {
        PatternMatches { pattern: self, haystack, next: 0, finished: false }
    }
}

pub struct PatternMatches<'a> {
    pattern: &'a Pattern,
    haystack: &'a [u8],
    next: usize,
    finished: bool,
}

impl Iterator for PatternMatches<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }
        let found = self.pattern.find_from(self.haystack, self.next)?;
        self.next = found + 1;
        if self.next > self.haystack.len() {
            self.finished = true;
        }
        Some(found)
    }
}

fn parse_nibble(c: char) -> Result<(u8, u8), PatternError> {
    match c {
        '?' => Ok((0, 0)),
        '0'..='9' => Ok((c as u8 - b'0', 0xF)),
        'a'..='f' => Ok((c as u8 - b'a' + 10, 0xF)),
        'A'..='F' => Ok((c as u8 - b'A' + 10, 0xF)),
        _ => Err(PatternError::InvalidNibble(c)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_exact_bytes() {
        let pattern = Pattern::parse("48 8b 05 ?f 4? ?? 90").unwrap();
        assert_eq!(pattern.len(), 7);
        assert_eq!(pattern.bytes, vec![0x48, 0x8B, 0x05, 0x0F, 0x40, 0x00, 0x90]);
        assert_eq!(pattern.masks, vec![0xFF, 0xFF, 0xFF, 0x0F, 0xF0, 0x00, 0xFF]);
    }

    #[test]
    fn rejects_bad_tokens() {
        assert_eq!(Pattern::parse(""), Err(PatternError::Empty));
        assert_eq!(Pattern::parse("   "), Err(PatternError::Empty));
        assert!(matches!(Pattern::parse("4"), Err(PatternError::InvalidToken(_))));
        assert!(matches!(Pattern::parse("123"), Err(PatternError::InvalidToken(_))));
        assert_eq!(Pattern::parse("4G"), Err(PatternError::InvalidNibble('G')));
    }

    #[test]
    fn finds_exact_and_wildcard_matches() {
        let haystack = [0x90, 0x48, 0x8B, 0x05, 0x10, 0x20, 0x00, 0x00, 0xC3];
        let exact = Pattern::parse("48 8B 05 10 20").unwrap();
        assert_eq!(exact.find(&haystack), Some(1));
        let wild = Pattern::parse("48 8B 05 ?? 20 ?? 00").unwrap();
        assert_eq!(wild.find(&haystack), Some(1));
        let nibble = Pattern::parse("4? 8B ?5 1? 20").unwrap();
        assert_eq!(nibble.find(&haystack), Some(1));
    }

    #[test]
    fn anchored_search_skips_false_anchors() {
        let haystack = [0x48, 0x00, 0x48, 0x00, 0x48, 0x8B, 0x05, 0x11, 0x22];
        let pattern = Pattern::parse("48 8B 05").unwrap();
        assert_eq!(pattern.find(&haystack), Some(4));
        assert_eq!(pattern.find_from(&haystack, 5), None);
    }

    #[test]
    fn overlapping_matches_are_reported() {
        let haystack = [0xAA, 0xAA, 0xAA, 0xAA, 0xAA];
        let pattern = Pattern::parse("AA AA AA").unwrap();
        let all: Vec<usize> = pattern.find_all(&haystack).collect();
        assert_eq!(all, vec![0, 1, 2]);
    }

    #[test]
    fn boundary_conditions() {
        let pattern = Pattern::parse("48 8B").unwrap();
        assert_eq!(pattern.find(&[]), None);
        assert_eq!(pattern.find(&[0x48]), None);
        assert_eq!(pattern.find(&[0x48, 0x8B]), Some(0));
        assert_eq!(pattern.find_from(&[0x48, 0x8B], 1), None);
        let wildcard = Pattern::parse("?? ??").unwrap();
        assert_eq!(wildcard.find(&[1, 2, 3]), Some(0));
        assert_eq!(wildcard.find(&[1]), None);
    }
}
