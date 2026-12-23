use vimp_proto::blob;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Where {
    Local,
    Server,
    Debug,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spec {
    pub name: &'static str,
    pub args: &'static str,
    pub what: &'static str,
    pub where_: Where,
}

const SPECS: [Spec; 23] = [
    Spec { name: "help", args: "[command]", what: "the commands and how to use them", where_: Where::Local },
    Spec { name: "clear", args: "", what: "empties your chat (only yours)", where_: Where::Local },
    Spec { name: "me", args: "<action>", what: "says what you do: * Name waves", where_: Where::Local },
    Spec { name: "players", args: "", what: "who is in the server, with ids and distances", where_: Where::Local },
    Spec { name: "id", args: "", what: "your id and name in this server", where_: Where::Local },
    Spec { name: "pos", args: "", what: "where you are (copied to the clipboard)", where_: Where::Local },
    Spec { name: "time", args: "[hh[:mm] | day | night]", what: "the clock, or set it (only in your game)", where_: Where::Local },
    Spec { name: "kill", args: "", what: "your character dies (to respawn)", where_: Where::Local },
    Spec { name: "ping", args: "", what: "your ping to the server", where_: Where::Local },
    Spec { name: "fps", args: "", what: "frames a second; again: a counter on screen, on or off", where_: Where::Local },
    Spec { name: "passive", args: "[status]", what: "passive mode: nobody can hurt you, you hurt nobody", where_: Where::Server },
    Spec { name: "pvp", args: "[status]", what: "back to PvP", where_: Where::Server },
    Spec { name: "team", args: "<1-8 | 0>", what: "join a team (0: none)", where_: Where::Server },
    Spec { name: "kick", args: "<id> [reason]", what: "admins: puts a player out", where_: Where::Server },
    Spec { name: "ban", args: "<id> [reason]", what: "admins: bans a player", where_: Where::Server },
    Spec { name: "unban", args: "<name>", what: "admins: takes a ban away", where_: Where::Server },
    Spec { name: "banlist", args: "", what: "admins: the bans", where_: Where::Server },
    Spec { name: "ents", args: "", what: "the remote players and cars, and marks over them", where_: Where::Debug },
    Spec { name: "mark", args: "<text>", what: "a line in vimp.log with the time and where you are", where_: Where::Debug },
    Spec { name: "clearworld", args: "[peds | cars]", what: "the game's own people and cars within 150 m go", where_: Where::Debug },
    Spec { name: "tasks", args: "", what: "the tasks of your character, in the log", where_: Where::Debug },
    Spec { name: "scripts", args: "[kill <name>]", what: "the game scripts that run", where_: Where::Debug },
    Spec { name: "controls", args: "", what: "15 s of control numbers, in the log", where_: Where::Debug },
];

pub fn specs() -> &'static [Spec] {
    &SPECS
}

pub fn find(name: &str) -> Option<&'static Spec> {
    specs().iter().find(|s| s.name == name)
}

pub fn lower(s: &str) -> String {
    s.to_ascii_lowercase()
}

pub fn word(line: &str) -> String {
    let bytes = line.as_bytes();
    if bytes.first() != Some(&b'/') {
        return String::new();
    }
    let rest = &line[1..];
    let end = rest.find(' ').unwrap_or(rest.len());
    lower(&rest[..end])
}

pub fn rest(line: &str) -> String {
    let Some(sp) = line.find(' ') else { return String::new() };
    let bytes = line.as_bytes();
    let mut at = sp;
    while at < bytes.len() && bytes[at] == b' ' {
        at += 1;
    }
    if at >= bytes.len() {
        String::new()
    } else {
        line[at..].to_string()
    }
}

pub fn args(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in rest(line).chars() {
        if c == ' ' || c == ',' {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub fn clock(raw: &str) -> Option<(i32, i32)> {
    let s = lower(raw);
    const NAMED: [(&str, i32); 10] = [
        ("day", 12),
        ("noon", 12),
        ("night", 0),
        ("midnight", 0),
        ("dawn", 6),
        ("dusk", 19),
        ("dia", 12),
        ("noche", 0),
        ("amanecer", 6),
        ("atardecer", 19),
    ];
    for (name, h) in NAMED {
        if s == name {
            return Some((h, 0));
        }
    }
    let colon = s.find(':');
    let hs = match colon {
        Some(at) => &s[..at],
        None => s.as_str(),
    };
    let ms = match colon {
        Some(at) => &s[at + 1..],
        None => "0",
    };
    if hs.is_empty() || hs.len() > 2 || ms.is_empty() || ms.len() > 2 {
        return None;
    }
    if !hs.bytes().chain(ms.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let h: i32 = hs.parse().ok()?;
    let m: i32 = ms.parse().ok()?;
    (h <= 23 && m <= 59).then_some((h, m))
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerChat {
    pub listed: bool,
    pub fallback: bool,
    pub commands: Vec<String>,
}

fn first_not_of(s: &str, set: &[u8], from: usize) -> Option<usize> {
    s.as_bytes().iter().skip(from).position(|b| !set.contains(b)).map(|i| i + from)
}

pub fn server_chat(json: &str) -> ServerChat {
    let mut out = ServerChat::default();
    let Some(at) = json.find("\"vimpChat\"") else { return out };
    let Some(open) = json[at..].find('{').map(|i| i + at) else { return out };
    let Some(close) = json[open..].find('}').map(|i| i + open) else { return out };
    let obj = &json[open..=close];
    out.listed = true;
    const CAP_KEY: &str = "\"commandFallback\"";
    if let Some(cap) = obj.find(CAP_KEY) {
        let from = cap + CAP_KEY.len();
        if let Some(colon) = first_not_of(obj, b" \r\n\t", from) {
            if obj.as_bytes()[colon] == b':' {
                if let Some(value) = first_not_of(obj, b" \r\n\t", colon + 1) {
                    let bytes = obj.as_bytes();
                    let after = value + 4;
                    out.fallback = bytes.get(value..after).is_some_and(|t| t == b"true")
                        && bytes.get(after).is_some_and(|c| b",} \r\n\t".contains(c));
                }
            }
        }
    }
    if let Some(c) = obj.find("\"commands\"") {
        if let Some(lb) = obj[c..].find('[').map(|i| i + c) {
            if let Some(rb) = obj[lb..].find(']').map(|i| i + lb) {
                let list = &obj[lb + 1..rb];
                let mut cur = Vec::new();
                let mut inside = false;
                for &ch in list.as_bytes() {
                    if ch == b'"' {
                        if inside && !cur.is_empty() && cur.len() <= 32 {
                            out.commands.push(lower(&String::from_utf8_lossy(&cur)));
                        }
                        cur.clear();
                        inside = !inside;
                    } else if inside && ch != b'\\' {
                        cur.push(ch);
                    }
                }
            }
        }
    }
    out
}

pub fn has(list: &[String], w: &str) -> bool {
    list.iter().any(|s| s == w)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    RunHere,
    ToServer,
    Unknown,
    ToFallback,
}

pub fn route(w: &str, srv: &ServerChat) -> Route {
    if w == "me" {
        return Route::ToServer;
    }
    if srv.listed && has(&srv.commands, w) {
        return Route::ToServer;
    }
    if let Some(s) = find(w) {
        if s.where_ == Where::Local {
            return Route::RunHere;
        }
    }
    if !srv.listed {
        return Route::ToServer;
    }
    if srv.fallback {
        Route::ToFallback
    } else {
        Route::Unknown
    }
}

pub fn fallback_request(line: &str) -> Vec<u8> {
    let event = blob::CHAT_FALLBACK_REQUEST.as_bytes();
    let mut body = Vec::with_capacity(2 + event.len() + line.len());
    body.extend_from_slice(&(event.len() as u16).to_le_bytes());
    body.extend_from_slice(event);
    body.extend_from_slice(line.as_bytes());
    body
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub name: String,
    pub args: String,
    pub what: String,
    pub server: bool,
}

pub fn matches(prefix: &str, srv: &ServerChat, debug: bool) -> Vec<Match> {
    let p = lower(prefix);
    let mut out: Vec<Match> = Vec::new();
    let mut add = |n: &str, a: &str, w: &str, server: bool| {
        if !n.starts_with(&p) {
            return;
        }
        if out.iter().any(|m| m.name == n) {
            return;
        }
        out.push(Match { name: n.to_string(), args: a.to_string(), what: w.to_string(), server });
    };
    for s in specs() {
        if s.where_ == Where::Local && !(srv.listed && has(&srv.commands, s.name)) {
            add(s.name, s.args, s.what, false);
        }
        if s.where_ == Where::Debug && debug {
            add(s.name, s.args, s.what, false);
        }
    }
    for c in &srv.commands {
        let s = find(c);
        add(
            c,
            s.map(|s| s.args).unwrap_or(""),
            s.map(|s| s.what).unwrap_or("a command of the server"),
            true,
        );
    }
    if !srv.listed {
        for s in specs() {
            if s.where_ == Where::Server {
                add(s.name, s.args, s.what, true);
            }
        }
    }
    out
}

pub fn complete(line: &str, fit: &[Match]) -> String {
    if !line.starts_with('/') || line.contains(' ') || fit.is_empty() {
        return line.to_string();
    }
    if fit.len() == 1 {
        return format!("/{} ", fit[0].name);
    }
    let mut common = fit[0].name.clone();
    for m in fit {
        let n = common.chars().zip(m.name.chars()).take_while(|(a, b)| a == b).count();
        common = common.chars().take(n).collect();
    }
    if common.len() + 1 > line.len() {
        format!("/{common}")
    } else {
        line.to_string()
    }
}

pub fn me_action(body: &str) -> String {
    let bytes = body.as_bytes();
    if bytes.len() < 5 || !bytes[..4].eq_ignore_ascii_case(b"/me ") {
        return String::new();
    }
    let mut at = 4;
    while at < bytes.len() && bytes[at] == b' ' {
        at += 1;
    }
    if at >= bytes.len() {
        String::new()
    } else {
        body[at..].to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_word_and_arguments_follow_chatcmd_parity() {
        assert_eq!(word("/Help me"), "help");
        assert_eq!(word("/help"), "help");
        assert_eq!(word("hello"), "");
        assert_eq!(word("/"), "");
        assert_eq!(rest("/me waves  hi"), "waves  hi");
        assert_eq!(rest("/help"), "");
        assert_eq!(rest("/x   "), "");
        assert_eq!(args("/me waves  hi, there"), vec!["waves", "hi", "there"]);
    }

    #[test]
    fn clock_accepts_hours_colons_and_named_times() {
        assert_eq!(clock("14"), Some((14, 0)));
        assert_eq!(clock("7:05"), Some((7, 5)));
        assert_eq!(clock("Night"), Some((0, 0)));
        assert_eq!(clock("atardecer"), Some((19, 0)));
        assert_eq!(clock("dia"), Some((12, 0)));
        assert_eq!(clock("24"), None);
        assert_eq!(clock("12:60"), None);
        assert_eq!(clock("x"), None);
        assert_eq!(clock(""), None);
        assert_eq!(clock("12:"), None);
        assert_eq!(clock(":30"), None);
        assert_eq!(clock("-1"), None);
    }

    #[test]
    fn server_chat_parser_reads_commands_and_fallback_capability() {
        let none = server_chat(r#"{"resources":[],"server":"VI:MP 0.2.8","version":0}"#);
        assert!(!none.listed);
        let s = server_chat(
            r#"{"server":"VI:MP 0.2.9","version":0,"vimpChat":{"commands":["passive","pvp","team","kick","Car"]}}"#,
        );
        assert!(s.listed);
        assert_eq!(s.commands, vec!["passive", "pvp", "team", "kick", "car"]);
        let no = server_chat(r#"{"vimpChat":{"commands":[],"tp":false}}"#);
        assert!(no.listed && no.commands.is_empty());
        let fallback = server_chat(r#"{"vimpChat":{"commandFallback": true, "commands":["test"]}}"#);
        assert!(fallback.fallback);
        assert!(!server_chat(r#"{"vimpChat":{"commandFallback":false}}"#).fallback);
        assert!(!server_chat(r#"{"vimpChat":{"commandFallback":"true"}}"#).fallback);
        assert!(!server_chat(r#"{"vimpChat":{"commandFallback":truex}}"#).fallback);
        assert!(!server_chat(r#"{"vimpChat":{"commands":["test"]"#).listed);
    }

    #[test]
    fn routing_prefers_server_commands_then_local_then_fallback() {
        let none = server_chat(r#"{"resources":[],"server":"VI:MP 0.2.8","version":0}"#);
        let s = server_chat(
            r#"{"server":"VI:MP 0.2.9","version":0,"vimpChat":{"commands":["passive","pvp","team","kick","Car"]}}"#,
        );
        assert_eq!(route("help", &none), Route::RunHere);
        assert_eq!(route("players", &none), Route::RunHere);
        assert_eq!(route("tp", &none), Route::ToServer);
        assert_eq!(route("tp", &s), Route::Unknown);
        assert_eq!(route("passive", &none), Route::ToServer);
        assert_eq!(route("whatever", &none), Route::ToServer);
        assert_eq!(route("me", &s), Route::ToServer);
        assert_eq!(route("passive", &s), Route::ToServer);
        assert_eq!(route("car", &s), Route::ToServer);
        assert_eq!(route("nope", &s), Route::Unknown);
        let fallback = server_chat(r#"{"vimpChat":{"commandFallback": true, "commands":["test"]}}"#);
        assert_eq!(route("nope", &fallback), Route::ToFallback);
        assert_eq!(route("test", &fallback), Route::ToServer);
        assert_eq!(route("me", &fallback), Route::ToServer);
        assert_eq!(route("help", &fallback), Route::RunHere);
        let mut own = s.clone();
        own.commands.push("time".into());
        assert_eq!(route("time", &own), Route::ToServer);
        let request = fallback_request("/miss");
        assert_eq!(request[0], 28);
        assert_eq!(request[1], 0);
        assert_eq!(&request[2..], b"__vimp_internal:chatFallback/miss");
    }

    #[test]
    fn matches_and_tab_completion_follow_legacy_ordering_and_shared_prefix() {
        let s = server_chat(
            r#"{"server":"VI:MP 0.2.9","version":0,"vimpChat":{"commands":["passive","pvp","team","kick","Car"]}}"#,
        );
        let none = server_chat(r#"{"server":"VI:MP 0.2.8","version":0}"#);
        let m = matches("p", &s, false);
        assert_eq!(m.len(), 5);
        assert!(m.iter().any(|x| x.name == "players" && !x.server));
        assert!(m.iter().any(|x| x.name == "passive" && x.server));
        assert!(m.iter().any(|x| x.name == "pvp"));
        let car = matches("car", &s, false);
        assert_eq!(car.len(), 1);
        assert!(car[0].server);
        assert_eq!(matches("cle", &none, false).len(), 1);
        assert_eq!(matches("cle", &none, true).len(), 2);
        let p = matches("p", &s, false);
        assert_eq!(complete("/pl", &matches("pl", &s, false)), "/players ");
        assert_eq!(complete("/p", &p), "/p");
        assert_eq!(complete("/pa", &matches("pa", &s, false)), "/passive ");
        let two = vec![
            Match { name: "banlist".into(), args: String::new(), what: String::new(), server: true },
            Match { name: "ban".into(), args: String::new(), what: String::new(), server: true },
        ];
        assert_eq!(complete("/b", &two), "/ban");
        assert_eq!(complete("/time 3", &matches("time", &s, false)), "/time 3");
        assert_eq!(complete("/x", &[]), "/x");
        assert_eq!(complete("x", &p), "x");
        let unicode = vec![
            Match { name: "\u{e9}clair".into(), args: String::new(), what: String::new(), server: true },
            Match { name: "\u{ea}tre".into(), args: String::new(), what: String::new(), server: true },
        ];
        assert_eq!(complete("/x", &unicode), "/x");
    }

    #[test]
    fn me_action_extracts_action_text() {
        assert_eq!(me_action("/me waves"), "waves");
        assert_eq!(me_action("/ME  sits"), "sits");
        assert_eq!(me_action("/me"), "");
        assert_eq!(me_action("/meet"), "");
        assert_eq!(me_action("hello"), "");
        assert_eq!(me_action("/me   "), "");
    }
}
