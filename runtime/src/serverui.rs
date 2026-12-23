#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Tags,
    Players,
    Notices,
    Chat,
    Badge,
    Drops,
    Blips,
}

pub const PARTS: [Part; 7] =
    [Part::Tags, Part::Players, Part::Notices, Part::Chat, Part::Badge, Part::Drops, Part::Blips];

pub const PART_COUNT: usize = 7;

impl Part {
    pub const fn index(self) -> usize {
        match self {
            Part::Tags => 0,
            Part::Players => 1,
            Part::Notices => 2,
            Part::Chat => 3,
            Part::Badge => 4,
            Part::Drops => 5,
            Part::Blips => 6,
        }
    }
}

const CONVARS: [&str; 7] =
    ["vimp_ui_tags", "vimp_ui_players", "vimp_ui_notices", "vimp_ui_chat", "vimp_ui_badge", "vimp_ui_drops", "vimp_ui_blips"];

const LABELS: [&str; 7] =
    ["name tags", "player list", "notices", "chat", "badge", "weapon tags", "player blips"];

pub const ALL_CONVAR: &str = "vimp_builtin_ui";
pub const FEATURES_CONVAR: &str = "vimp_features";

pub fn convar_of(part: Part) -> &'static str {
    CONVARS[part.index()]
}

pub fn label_of(part: Part) -> &'static str {
    LABELS[part.index()]
}

pub fn feature_of(part: Part) -> Option<&'static str> {
    match part {
        Part::Tags => Some("playernames"),
        Part::Players => Some("playerlist"),
        Part::Chat => Some("chat"),
        Part::Blips => Some("playerblips"),
        _ => None,
    }
}

fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

pub fn has_feature(text: &str, feature: &str) -> bool {
    let mut any = false;
    let mut word: Vec<u8> = Vec::new();
    let target = feature.as_bytes();
    for &c in text.as_bytes() {
        if c == b',' || is_space(c) {
            if word == target {
                return true;
            }
            word.clear();
            continue;
        }
        any = true;
        word.push(c.to_ascii_lowercase());
    }
    !any || word == target
}

pub fn says(text: &str) -> i32 {
    let mut v: Vec<u8> = Vec::new();
    for &c in text.as_bytes() {
        if !is_space(c) {
            v.push(c.to_ascii_lowercase());
        }
    }
    match v.as_slice() {
        b"off" | b"0" | b"false" | b"no" => 0,
        b"on" | b"1" | b"true" | b"yes" => 1,
        _ => -1,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Off {
    pub part: [bool; PART_COUNT],
}

impl Off {
    pub fn any(&self) -> bool {
        self.part.iter().any(|&p| p)
    }

    pub fn is_off(&self, part: Part) -> bool {
        self.part[part.index()]
    }

    pub fn list(&self) -> String {
        let mut s = String::new();
        for part in PARTS {
            if self.part[part.index()] {
                if !s.is_empty() {
                    s.push_str(", ");
                }
                s.push_str(label_of(part));
            }
        }
        s
    }
}

pub fn read(convar: impl Fn(&str) -> String) -> Off {
    let mut o = Off::default();
    let all = says(&convar(ALL_CONVAR));
    let features = convar(FEATURES_CONVAR);
    for part in PARTS {
        let own = says(&convar(convar_of(part)));
        let mut off = if own >= 0 { own == 0 } else { all == 0 };
        if let Some(feature) = feature_of(part) {
            if !has_feature(&features, feature) {
                off = true;
            }
        }
        o.part[part.index()] = off;
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn with(convars: &[(&str, &str)]) -> Off {
        let map: BTreeMap<&str, &str> = convars.iter().copied().collect();
        read(|name| map.get(name).map(|v| v.to_string()).unwrap_or_default())
    }

    #[test]
    fn says_recognizes_on_off_words_and_ignores_unknown_values() {
        for word in ["off", "0", "false", "no", " OFF "] {
            assert_eq!(says(word), 0, "{word}");
        }
        for word in ["on", "1", "true", "Yes"] {
            assert_eq!(says(word), 1, "{word}");
        }
        assert_eq!(says(""), -1);
        assert_eq!(says("maybe"), -1);
    }

    #[test]
    fn read_handles_global_and_per_part_convars() {
        assert!(!with(&[]).any());
        let all = with(&[(ALL_CONVAR, "off")]);
        assert!(all.part.iter().all(|&p| p));
        assert_eq!(all.list(), "name tags, player list, notices, chat, badge, weapon tags, player blips");
        let chat = with(&[("vimp_ui_chat", "off")]);
        assert!(chat.is_off(Part::Chat));
        assert!(!chat.is_off(Part::Tags));
        assert!(!chat.is_off(Part::Players));
        assert!(!chat.is_off(Part::Notices));
        assert!(!chat.is_off(Part::Badge));
        assert!(!chat.is_off(Part::Drops));
        let badge = with(&[(ALL_CONVAR, "off"), ("vimp_ui_badge", "on")]);
        assert!(!badge.is_off(Part::Badge));
        assert!(badge.is_off(Part::Tags));
        assert!(badge.is_off(Part::Chat));
        let tags = with(&[(ALL_CONVAR, "on"), ("vimp_ui_tags", "0")]);
        assert!(tags.is_off(Part::Tags));
        assert!(!tags.is_off(Part::Chat));
        assert!(!with(&[(ALL_CONVAR, "sometimes"), ("vimp_ui_chat", "?")]).any());
        assert!(with(&[("vimp_ui_tags", "off")]) != with(&[]));
        assert!(with(&[]) == with(&[(ALL_CONVAR, "on")]));
    }

    #[test]
    fn features_convar_gates_parts_by_running_resources() {
        let o = with(&[(FEATURES_CONVAR, "chat,playerblips")]);
        assert!(!o.is_off(Part::Chat));
        assert!(!o.is_off(Part::Blips));
        assert!(o.is_off(Part::Tags));
        assert!(o.is_off(Part::Players));
        assert!(!o.is_off(Part::Notices));
        assert!(!o.is_off(Part::Badge));
        assert!(!o.is_off(Part::Drops));
        assert_eq!(o.list(), "name tags, player list");
        let none = with(&[(FEATURES_CONVAR, "none")]);
        assert!(none.is_off(Part::Chat));
        assert!(none.is_off(Part::Blips));
        assert!(none.is_off(Part::Tags));
        assert!(none.is_off(Part::Players));
        assert!(!none.is_off(Part::Badge));
        assert!(!with(&[(FEATURES_CONVAR, "")]).any());
        let spaced = with(&[(FEATURES_CONVAR, " Chat , PlayerNames ")]);
        assert!(spaced.is_off(Part::Players));
        assert!(!spaced.is_off(Part::Tags));
        assert!(with(&[(FEATURES_CONVAR, "none"), ("vimp_ui_chat", "on")]).is_off(Part::Chat));
        assert!(with(&[(FEATURES_CONVAR, "chat"), ("vimp_ui_chat", "off")]).is_off(Part::Chat));
        assert!(with(&[(FEATURES_CONVAR, "chatty,playerlist2")]).is_off(Part::Chat));
        assert!(with(&[(FEATURES_CONVAR, "chat")]).is_off(Part::Players));
    }
}
