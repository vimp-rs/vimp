use std::collections::BTreeMap;

use crate::roster;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RosterUi {
    pub roster: BTreeMap<u16, String>,
    pub on: bool,
}

pub trait Host {
    fn update_roster(&mut self, roster: &BTreeMap<u16, String>);
    fn voice_reset_session(&mut self);
    fn log(&mut self, line: String);
}

pub fn on_roster_blob<H: Host>(host: &mut H, st: &mut RosterUi, body: &[u8]) {
    if !roster::parse(body, &mut st.roster) {
        host.log(format!(
            "ui: a player list we could not read ({} bytes)",
            body.len()
        ));
        return;
    }
    if !st.on {
        host.log(format!(
            "ui: the server lists every player ({} now)",
            st.roster.len()
        ));
    }
    host.update_roster(&st.roster);
    st.on = true;
}

pub fn roster_reset<H: Host>(host: &mut H, st: &mut RosterUi) {
    host.voice_reset_session();
    st.roster.clear();
    st.on = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        logs: Vec<String>,
        seen: Vec<BTreeMap<u16, String>>,
    }

    impl Host for Mock {
        fn update_roster(&mut self, roster: &BTreeMap<u16, String>) {
            self.calls.push("update".to_string());
            self.seen.push(roster.clone());
        }
        fn voice_reset_session(&mut self) {
            self.calls.push("reset".to_string());
        }
        fn log(&mut self, line: String) {
            self.calls.push("log".to_string());
            self.logs.push(line);
        }
    }

    fn body(entries: &[(u16, &str)]) -> Vec<u8> {
        let mut out = (entries.len() as u16).to_le_bytes().to_vec();
        for (id, name) in entries {
            out.extend_from_slice(&id.to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(name.as_bytes());
        }
        out
    }

    #[test]
    fn first_roster_parses_logs_and_pushes_to_voice() {
        let mut h = Mock::default();
        let mut st = RosterUi::default();
        let b = body(&[(1, "ann"), (2, "bob")]);
        on_roster_blob(&mut h, &mut st, &b);
        assert!(st.on);
        assert_eq!(st.roster.len(), 2);
        assert_eq!(st.roster.get(&2).map(String::as_str), Some("bob"));
        assert_eq!(h.logs, vec!["ui: the server lists every player (2 now)"]);
        assert_eq!(h.calls, vec!["log", "update"]);
        assert_eq!(h.seen.len(), 1);
        assert_eq!(h.seen[0], st.roster);
    }

    #[test]
    fn later_roster_replaces_map_without_again_log() {
        let mut h = Mock::default();
        let mut st = RosterUi::default();
        on_roster_blob(&mut h, &mut st, &body(&[(1, "ann")]));
        h.logs.clear();
        h.calls.clear();
        h.seen.clear();
        on_roster_blob(&mut h, &mut st, &body(&[(3, "cy")]));
        assert_eq!(h.logs.len(), 0);
        assert_eq!(h.calls, vec!["update"]);
        assert_eq!(st.roster.len(), 1);
        assert_eq!(st.roster.get(&3).map(String::as_str), Some("cy"));
        assert!(!st.roster.contains_key(&1));
        assert_eq!(h.seen[0].get(&3).map(String::as_str), Some("cy"));
    }

    #[test]
    fn malformed_roster_logs_size_and_keeps_existing_state() {
        let mut h = Mock::default();
        let mut st = RosterUi {
            roster: BTreeMap::from([(7, "old".to_string())]),
            on: true,
        };
        on_roster_blob(&mut h, &mut st, &[1, 0, 9]);
        assert_eq!(
            h.logs,
            vec!["ui: a player list we could not read (3 bytes)"]
        );
        assert_eq!(h.calls, vec!["log"]);
        assert!(st.on);
        assert_eq!(st.roster.len(), 1);
        assert_eq!(st.roster.get(&7).map(String::as_str), Some("old"));
        assert!(h.seen.is_empty());
    }

    #[test]
    fn reset_clears_roster_and_session_and_next_roster_logs_again() {
        let mut h = Mock::default();
        let mut st = RosterUi::default();
        on_roster_blob(&mut h, &mut st, &body(&[(1, "ann")]));
        h.logs.clear();
        h.calls.clear();
        roster_reset(&mut h, &mut st);
        assert_eq!(h.calls, vec!["reset"]);
        assert!(st.roster.is_empty());
        assert!(!st.on);
        h.calls.clear();
        on_roster_blob(&mut h, &mut st, &body(&[(2, "bob")]));
        assert_eq!(h.logs, vec!["ui: the server lists every player (1 now)"]);
        assert_eq!(h.calls, vec!["log", "update"]);
    }

    #[test]
    fn empty_roster_is_valid_and_logs_zero_on_first() {
        let mut h = Mock::default();
        let mut st = RosterUi::default();
        on_roster_blob(&mut h, &mut st, &[0, 0]);
        assert!(st.on);
        assert!(st.roster.is_empty());
        assert_eq!(h.logs, vec!["ui: the server lists every player (0 now)"]);
        assert_eq!(h.seen, vec![BTreeMap::new()]);
    }
}
