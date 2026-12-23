use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Server {
    pub group: String,
    pub label: String,
    pub addr: String,
    pub name: String,
    pub online: bool,
    pub same: bool,
    pub locked: bool,
    pub official: bool,
    pub players: i32,
    pub max: i32,
    pub ping: i32,
}

fn split(line: &str, sep: char) -> Vec<&str> {
    line.split(sep).collect()
}

fn num(s: &str) -> i32 {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
        i += 1;
    }
    let mut negative = false;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        negative = bytes[i] == b'-';
        i += 1;
    }
    let mut value: i64 = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        value = value.saturating_mul(10).saturating_add(i64::from(bytes[i] - b'0'));
        if value > i64::from(i32::MAX) {
            value = i64::from(i32::MAX);
        }
        i += 1;
    }
    if negative || value <= 0 {
        0
    } else {
        value as i32
    }
}

pub fn parse(text: &str) -> Vec<Server> {
    let mut out = Vec::new();
    for raw in split(text, '\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        let fields = split(line, '\t');
        if fields.len() < 3 || (fields[0] != "saved" && fields[0] != "public") || fields[2].is_empty() {
            continue;
        }
        let f = |i: usize| fields.get(i).copied().unwrap_or("");
        out.push(Server {
            group: f(0).to_string(),
            label: f(1).to_string(),
            addr: f(2).to_string(),
            online: f(3) == "1",
            name: f(4).to_string(),
            players: num(f(5)),
            max: num(f(6)),
            ping: num(f(7)),
            same: f(8) == "1",
            locked: f(9) == "1",
            official: f(10) == "1",
        });
    }
    out
}

pub fn title(s: &Server) -> &str {
    if s.online && !s.name.is_empty() {
        &s.name
    } else if s.label.is_empty() {
        &s.addr
    } else {
        &s.label
    }
}

pub fn value(s: &Server) -> String {
    if !s.online {
        return "offline".to_string();
    }
    let mut v = format!("{}/{} \u{00b7} {} ms", s.players, s.max, s.ping);
    if s.locked {
        v.push_str(" \u{00b7} password");
    }
    if !s.same {
        v.push_str(" \u{00b7} other version");
    }
    v
}

fn group_rank(group: &str) -> u8 {
    if group == "saved" {
        0
    } else if group == "public" {
        1
    } else {
        2
    }
}

pub fn order(v: &mut [Server]) {
    v.sort_by(|a, b| {
        let rank = group_rank(&a.group).cmp(&group_rank(&b.group));
        if rank != Ordering::Equal {
            return rank;
        }
        if a.group == "saved" {
            return Ordering::Equal;
        }
        if a.official != b.official {
            return if a.official { Ordering::Less } else { Ordering::Greater };
        }
        if a.online != b.online {
            return if a.online { Ordering::Less } else { Ordering::Greater };
        }
        b.players.cmp(&a.players)
    });
}

pub fn quote_arg(a: &str) -> String {
    let mut out = String::from("\"");
    let mut slashes = 0usize;
    for c in a.chars() {
        if c == '\\' {
            slashes += 1;
            continue;
        }
        if c == '"' {
            for _ in 0..slashes * 2 + 1 {
                out.push('\\');
            }
            out.push('"');
        } else {
            for _ in 0..slashes {
                out.push('\\');
            }
            out.push(c);
        }
        slashes = 0;
    }
    for _ in 0..slashes * 2 {
        out.push('\\');
    }
    out.push('"');
    out
}

pub fn play_command(vimp_exe: &str, addr: &str, layer_exe: &str, pid: u32) -> String {
    let mut c = format!("{} play {}", quote_arg(vimp_exe), quote_arg(addr));
    if !layer_exe.is_empty() {
        c.push_str(" --larp ");
        c.push_str(&quote_arg(layer_exe));
    }
    c.push_str(&format!(" --after-pid {pid}"));
    c
}

pub fn list_command(vimp_exe: &str) -> String {
    format!("{} servers --public --tsv", quote_arg(vimp_exe))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "saved\tHome\t127.0.0.1:7788\t1\tMy box\t2\t32\t3\t1\t0\t0\r\n\
public\tBig RP\t1.2.3.4:7788\t1\tBig RP\t40\t64\t80\t1\t1\t0\n\
public\tOfficial\t5.6.7.8:7788\t0\t\t0\t0\t0\t0\t0\t1\n\
public\tSmall\t9.9.9.9:7788\t1\tSmall\t1\t8\t20\t0\t0\t0\n\
garbage line\n\
public\tNo address\t\t1\n\
public\tOld vimp.exe\t4.4.4.4:7788\n";

    #[test]
    fn parse_skips_garbage_and_missing_fields_and_defaults_old_rows() {
        let v = parse(TEXT);
        assert_eq!(v.len(), 5);
        assert_eq!(v[0].group, "saved");
        assert_eq!(v[0].label, "Home");
        assert_eq!(v[0].addr, "127.0.0.1:7788");
        assert!(v[0].online && v[0].same && !v[0].locked && !v[0].official);
        assert_eq!(v[0].name, "My box");
        assert_eq!((v[0].players, v[0].max, v[0].ping), (2, 32, 3));
        assert!(v[1].locked && !v[1].official && v[1].same);
        assert_eq!((v[1].players, v[1].max, v[1].ping), (40, 64, 80));
        assert!(!v[4].online && v[4].players == 0 && v[4].max == 0 && v[4].ping == 0);
        assert_eq!(v[4].addr, "4.4.4.4:7788");
        assert!(!v[4].same && !v[4].locked && !v[4].official);
        assert!(parse("").is_empty());
        assert!(parse("saved\tOnly two\npublic\tNo address\t\n").is_empty());
        let sparse = parse("public\t\taddr:1\n");
        assert_eq!(sparse.len(), 1);
        assert_eq!(sparse[0].label, "");
        assert_eq!(sparse[0].addr, "addr:1");
        assert_eq!(title(&sparse[0]), "addr:1");
        assert_eq!(num(" 12x"), 12);
        assert_eq!(num("-5"), 0);
        assert_eq!(num("+7"), 7);
        assert_eq!(num("99999999999999999999"), i32::MAX);
        assert_eq!(num(""), 0);
        let quirky = parse("public\tP\ta:1\t1\t\t 8\t4x\t0\t1\t0\t0\n");
        assert_eq!((quirky[0].players, quirky[0].max), (8, 4));
    }

    #[test]
    fn titles_and_values_report_name_online_password_and_version() {
        let v = parse(TEXT);
        assert_eq!(title(&v[0]), "My box");
        assert_eq!(title(&v[2]), "Official");
        assert_eq!(value(&v[0]), "2/32 \u{00b7} 3 ms");
        assert_eq!(value(&v[1]), "40/64 \u{00b7} 80 ms \u{00b7} password");
        assert_eq!(value(&v[3]), "1/8 \u{00b7} 20 ms \u{00b7} other version");
        assert_eq!(value(&v[2]), "offline");
        let mut anonymous = Server {
            online: true,
            label: String::new(),
            addr: "a:1".to_string(),
            locked: true,
            same: false,
            ..Server::default()
        };
        assert_eq!(title(&anonymous), "a:1");
        assert_eq!(value(&anonymous), "0/0 \u{00b7} 0 ms \u{00b7} password \u{00b7} other version");
        anonymous.online = false;
        anonymous.label = "Lobby".to_string();
        assert_eq!(title(&anonymous), "Lobby");
    }

    #[test]
    fn order_puts_saved_then_official_then_online_then_fullest_first() {
        let mut v = parse(TEXT);
        order(&mut v);
        assert_eq!(v[0].label, "Home");
        assert_eq!(v[1].label, "Official");
        assert_eq!(v[2].label, "Big RP");
        assert_eq!(v[3].label, "Small");
        assert_eq!(v[4].label, "Old vimp.exe");

        let mut saved = parse(
            "saved\tB\tb:1\t0\t\t0\t0\t0\t0\t0\t0\nsaved\tA\ta:1\t0\t\t0\t0\t0\t0\t0\t0\n",
        );
        order(&mut saved);
        assert_eq!(saved[0].label, "B");
        assert_eq!(saved[1].label, "A");

        let mut public = parse(
            "public\tFirst\t1:1\t1\t\t5\t10\t1\t1\t0\t0\n\
public\tSecond\t2:1\t1\t\t5\t10\t1\t1\t0\t0\n\
public\tThird\t3:1\t1\t\t9\t10\t1\t1\t0\t0\n\
public\tFourth\t4:1\t1\t\t50\t60\t1\t1\t0\t0\n",
        );
        order(&mut public);
        assert_eq!(public[0].label, "Fourth");
        assert_eq!(public[1].label, "Third");
        assert_eq!(public[2].label, "First");
        assert_eq!(public[3].label, "Second");
    }

    #[test]
    fn quoting_and_commands_follow_windows_argument_rules() {
        assert_eq!(quote_arg("C:\\Program Files\\VI-MP\\vimp.exe"), "\"C:\\Program Files\\VI-MP\\vimp.exe\"");
        assert_eq!(quote_arg("a\"b"), "\"a\\\"b\"");
        assert_eq!(quote_arg("C:\\dir\\"), "\"C:\\dir\\\\\"");
        assert_eq!(quote_arg(""), "\"\"");
        assert_eq!(quote_arg(r#"a\\"b"#), r##""a\\\\\"b""##);
        assert_eq!(
            play_command("C:\\v\\vimp.exe", "1.2.3.4:7788", "C:\\Vodka\\vodka.exe", 42),
            "\"C:\\v\\vimp.exe\" play \"1.2.3.4:7788\" --larp \"C:\\Vodka\\vodka.exe\" --after-pid 42"
        );
        assert_eq!(
            play_command("C:\\v\\vimp.exe", "1.2.3.4:7788", "", 7),
            "\"C:\\v\\vimp.exe\" play \"1.2.3.4:7788\" --after-pid 7"
        );
        assert_eq!(list_command("C:\\v\\vimp.exe"), "\"C:\\v\\vimp.exe\" servers --public --tsv");
    }
}
