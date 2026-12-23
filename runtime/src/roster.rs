use std::cmp::Ordering;
use std::collections::BTreeMap;

pub use vimp_proto::blob::{KIND_HELLO_PLAYERS, KIND_PLAYERS};

pub fn parse(b: &[u8], out: &mut BTreeMap<u16, String>) -> bool {
    if b.len() < 2 {
        return false;
    }
    let n = usize::from(u16::from_le_bytes([b[0], b[1]]));
    let mut at = 2usize;
    let mut got = BTreeMap::new();
    for _ in 0..n {
        let Some(head) = b.get(at..at + 4) else { return false };
        let id = u16::from_le_bytes([head[0], head[1]]);
        let len = usize::from(u16::from_le_bytes([head[2], head[3]]));
        at += 4;
        let Some(end) = at.checked_add(len).filter(|&end| end <= b.len()) else { return false };
        got.insert(id, String::from_utf8_lossy(&b[at..end]).into_owned());
        at = end;
    }
    *out = got;
    true
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: u16,
    pub name: String,
    pub dist: f32,
    pub in_range: bool,
}

impl Default for Entry {
    fn default() -> Self {
        Entry { id: 0, name: String::new(), dist: -1.0, in_range: false }
    }
}

pub fn lower(s: &str) -> String {
    s.to_ascii_lowercase()
}

pub fn merge(seen: Vec<Entry>, all: &BTreeMap<u16, String>, me: i32) -> Vec<Entry> {
    let mut out = seen;
    for e in &mut out {
        e.in_range = true;
        if e.name.is_empty() {
            if let Some(name) = all.get(&e.id) {
                e.name = name.clone();
            }
        }
        if e.name.is_empty() {
            e.name = format!("#{}", e.id);
        }
    }
    for (id, name) in all {
        if i32::from(*id) == me {
            continue;
        }
        if out.iter().any(|e| e.id == *id) {
            continue;
        }
        out.push(Entry {
            id: *id,
            name: if name.is_empty() { format!("#{id}") } else { name.clone() },
            dist: -1.0,
            in_range: false,
        });
    }
    let rank = |e: &Entry| -> u8 {
        if e.in_range {
            if e.dist >= 0.0 {
                0
            } else {
                1
            }
        } else {
            2
        }
    };
    out.sort_by(|a, b| {
        let (ra, rb) = (rank(a), rank(b));
        if ra != rb {
            return ra.cmp(&rb);
        }
        if ra == 0 {
            return a.dist.partial_cmp(&b.dist).unwrap_or(Ordering::Equal);
        }
        if ra == 2 {
            let (la, lb) = (lower(&a.name), lower(&b.name));
            if la != lb {
                return la.cmp(&lb);
            }
        }
        a.id.cmp(&b.id)
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use vimp_proto::blob;

    fn names(list: &[(u16, &str)]) -> BTreeMap<u16, String> {
        list.iter().map(|&(id, name)| (id, name.to_string())).collect()
    }

    #[test]
    fn parse_reads_layout_and_keeps_list_on_truncated_body() {
        let mut all = BTreeMap::new();
        let body = blob::players([(1, "Ana"), (7, "LucA-a")]);
        assert_eq!(body.len(), 2 + 7 + 4 + 6);
        assert_eq!((body[0], body[2], body[4], body[6]), (2, 1, 3, b'A'));
        assert!(parse(&body, &mut all));
        assert_eq!(all.len(), 2);
        assert_eq!(all[&1], "Ana");
        assert_eq!(all[&7], "LucA-a");
        let cut = &body[..body.len() - 1];
        assert!(!parse(cut, &mut all));
        assert_eq!(all.len(), 2);
        assert!(!parse(&[1], &mut all));
        assert_eq!(all.len(), 2);
        assert!(parse(&blob::players([]), &mut all));
        assert!(all.is_empty());
    }

    #[test]
    fn merge_lists_near_players_then_far_players_sorted_by_lowercase_name() {
        let all = names(&[(1, "Me"), (2, "Beto"), (3, "Carla"), (4, "Dani"), (5, "ana")]);
        let seen = vec![
            Entry { id: 3, name: String::new(), dist: -1.0, in_range: false },
            Entry { id: 2, name: "Beto".into(), dist: 40.0, in_range: false },
        ];
        let list = merge(seen, &all, 1);
        assert_eq!(list.len(), 4);
        assert_eq!(list[0].id, 2);
        assert!(list[0].in_range);
        assert_eq!(list[0].dist, 40.0);
        assert_eq!(list[1].id, 3);
        assert!(list[1].in_range);
        assert_eq!(list[1].name, "Carla");
        assert_eq!(list[2].id, 5);
        assert!(!list[2].in_range);
        assert!(list[2].dist < 0.0);
        assert_eq!(list[3].id, 4);
        assert!(!list[3].in_range);
    }

    #[test]
    fn merge_without_roster_keeps_in_range_players_and_synthesizes_missing_names() {
        let seen = vec![
            Entry { id: 9, name: String::new(), dist: -1.0, in_range: false },
            Entry { id: 2, name: "Beto".into(), dist: 120.0, in_range: false },
            Entry { id: 6, name: "Eva".into(), dist: 15.5, in_range: false },
        ];
        let list = merge(seen, &BTreeMap::new(), 1);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].id, 6);
        assert_eq!(list[1].id, 2);
        assert_eq!(list[2].name, "#9");
    }

    #[test]
    fn merge_deduplicates_players_seen_before_the_roster_arrives() {
        let all = names(&[(1, "Me"), (2, "Beto")]);
        let seen = vec![
            Entry { id: 2, name: "Beto".into(), dist: 10.0, in_range: false },
            Entry { id: 8, name: "Fede".into(), dist: 30.0, in_range: false },
        ];
        let list = merge(seen, &all, 1);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, 2);
        assert_eq!(list[1].id, 8);
        assert!(list[1].in_range);
    }
}
