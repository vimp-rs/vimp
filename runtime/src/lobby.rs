use crate::serverlist::{self, Server};

pub const ARM_WINDOW_MS: u64 = 5000;
pub const REFRESH_ERROR_HOST_MISSING: &str =
    "vimp.exe was not found: open VI:MP once (Connect or `vimp install`)";
pub const REFRESH_ERROR_NO_START: &str = "vimp.exe did not start";
pub const REFRESH_ERROR_EMPTY: &str = "no servers found";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PressOutcome {
    AlreadyHere,
    Password(String),
    Armed,
    Busy,
    Start { name: String, addr: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepOutcome {
    pub fail_notice: Option<String>,
    pub fetch_list: bool,
    pub opened_menu: bool,
    pub quit_due: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Lobby {
    pub on: bool,
    pub list: Vec<Server>,
    pub error: String,
    pub reading: bool,
    pub read_at: u64,
    pub want_menu: bool,
    pub auto_opened: bool,
    pub quit_at: u64,
    pub starting: bool,
    pub fail: String,
    pub armed: String,
    pub armed_at: u64,
    pub current_server: String,
}

impl Lobby {
    pub fn new(current_server: &str) -> Self {
        Lobby {
            current_server: current_server.to_string(),
            ..Lobby::default()
        }
    }

    pub fn begin_refresh(&mut self) -> bool {
        if self.reading {
            return false;
        }
        self.reading = true;
        true
    }

    pub fn finish_refresh(&mut self, list: Vec<Server>, error: String, now: u64) -> String {
        let mut sorted = list;
        serverlist::order(&mut sorted);
        let error = if sorted.is_empty() && error.is_empty() {
            REFRESH_ERROR_EMPTY.to_string()
        } else {
            error
        };
        self.list = sorted;
        self.error = error;
        self.reading = false;
        self.read_at = now;
        format!(
            "lobby: server list read: {} servers{}{}",
            self.list.len(),
            if self.error.is_empty() { "" } else { ", " },
            self.error
        )
    }

    pub fn status(&self, now: u64) -> String {
        if self.quit_at != 0 {
            return "Restarting the game on the server...".to_string();
        }
        if self.starting {
            return "Checking that the game can start on it...".to_string();
        }
        if !self.armed.is_empty() && now.wrapping_sub(self.armed_at) < ARM_WINDOW_MS {
            return format!("Enter again: the game restarts on {}", self.armed);
        }
        if self.reading {
            return "Reading the server list...".to_string();
        }
        self.error.clone()
    }

    pub fn press(&mut self, server: &Server, now: u64) -> PressOutcome {
        let name = serverlist::title(server).to_string();
        if !self.on && server.addr == self.current_server {
            self.armed.clear();
            return PressOutcome::AlreadyHere;
        }
        if server.locked {
            return PressOutcome::Password(format!(
                "{name} has a password: join it from the VI:MP window"
            ));
        }
        if self.armed != name || now.wrapping_sub(self.armed_at) >= ARM_WINDOW_MS {
            self.armed = name;
            self.armed_at = now;
            return PressOutcome::Armed;
        }
        self.armed.clear();
        if self.starting || self.quit_at != 0 {
            return PressOutcome::Busy;
        }
        PressOutcome::Start {
            name,
            addr: server.addr.clone(),
        }
    }

    pub fn fail_start(&mut self, why: String) {
        self.fail = why;
    }

    pub fn start_detached_result(&mut self, addr: &str, ok: bool) -> String {
        if ok {
            self.starting = false;
            format!("lobby: {addr} picked: launcher started; check vimp-switch.log for its next steps")
        } else {
            self.starting = false;
            format!("lobby: cannot start the game on {addr}: vimp.exe did not start")
        }
    }

    pub fn step(&mut self, world_up: bool, now: u64) -> StepOutcome {
        let fail_notice = if self.fail.is_empty() {
            None
        } else {
            Some(std::mem::take(&mut self.fail))
        };
        let mut quit_due = false;
        if self.quit_at != 0 && now >= self.quit_at {
            self.quit_at = 0;
            quit_due = true;
        }
        let mut fetch_list = false;
        let mut opened_menu = false;
        if self.on {
            if self.read_at == 0 && !self.reading {
                fetch_list = true;
            }
            if world_up && !self.auto_opened {
                self.auto_opened = true;
                self.want_menu = true;
                opened_menu = true;
            }
        }
        StepOutcome {
            fail_notice,
            fetch_list,
            opened_menu,
            quit_due,
        }
    }
}

pub fn failure_from_dry_run(code: i32, output: &str) -> String {
    if code == 0 {
        return String::new();
    }
    let mut why = String::new();
    for line in output.split('\n') {
        if let Some(rest) = line.strip_prefix("vimp: ") {
            why = rest.to_string();
        }
    }
    if why.ends_with('\r') {
        why.pop();
    }
    if why.is_empty() {
        format!("vimp.exe cannot start the game (code {code})")
    } else {
        why
    }
}

pub fn start_detached_error(error: u32) -> String {
    format!("Could not start vimp.exe (Windows error {error})")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(group: &str, label: &str, addr: &str, locked: bool) -> Server {
        Server {
            group: group.to_string(),
            label: label.to_string(),
            addr: addr.to_string(),
            online: true,
            same: true,
            locked,
            name: format!("{label} RP"),
            players: 10,
            max: 64,
            ping: 5,
            official: group == "public",
        }
    }

    #[test]
    fn status_reports_restart_check_arm_reading_and_errors_in_order() {
        let mut lobby = Lobby::new("1.1.1.1:7788");
        assert_eq!(lobby.status(100), "");
        lobby.error = "no servers found".to_string();
        assert_eq!(lobby.status(100), "no servers found");
        lobby.reading = true;
        assert_eq!(lobby.status(100), "Reading the server list...");
        lobby.armed = "Big RP".to_string();
        lobby.armed_at = 1000;
        assert_eq!(lobby.status(1500), "Enter again: the game restarts on Big RP");
        assert_eq!(lobby.status(6000), "Reading the server list...");
        lobby.reading = false;
        lobby.starting = true;
        assert_eq!(lobby.status(6000), "Checking that the game can start on it...");
        lobby.quit_at = 3000;
        assert_eq!(lobby.status(6000), "Restarting the game on the server...");
    }

    #[test]
    fn refresh_gates_concurrent_reads_and_sorts_rows() {
        let mut lobby = Lobby::new("1.1.1.1:7788");
        assert!(lobby.begin_refresh());
        assert!(!lobby.begin_refresh());
        assert_eq!(lobby.status(10), "Reading the server list...");
        let mut big = server("public", "Big", "3:1", true);
        big.players = 40;
        let list = vec![
            server("public", "Small", "2:1", false),
            server("saved", "Home", "1:1", false),
            big,
        ];
        let line = lobby.finish_refresh(list, String::new(), 500);
        assert_eq!(line, "lobby: server list read: 3 servers");
        assert_eq!(lobby.list[0].label, "Home");
        assert_eq!(lobby.list[1].label, "Big");
        assert_eq!(lobby.list[2].label, "Small");
        assert_eq!(lobby.read_at, 500);
        assert!(!lobby.reading);
        assert!(lobby.begin_refresh());
        let line = lobby.finish_refresh(Vec::new(), String::new(), 700);
        assert_eq!(line, "lobby: server list read: 0 servers, no servers found");
        assert_eq!(lobby.error, "no servers found");
        assert_eq!(lobby.list.len(), 0);
    }

    #[test]
    fn press_arm_window_and_confirmation_rules() {
        let mut lobby = Lobby::new("1.1.1.1:7788");
        lobby.on = false;
        let here = server("saved", "Here", "1.1.1.1:7788", false);
        lobby.armed = "x".to_string();
        assert_eq!(lobby.press(&here, 100), PressOutcome::AlreadyHere);
        assert!(lobby.armed.is_empty());

        let locked = server("public", "Locked", "2.2.2.2:7788", true);
        assert_eq!(
            lobby.press(&locked, 100),
            PressOutcome::Password("Locked RP has a password: join it from the VI:MP window".to_string())
        );

        let target = server("public", "Big", "3.3.3.3:7788", false);
        assert_eq!(lobby.press(&target, 1000), PressOutcome::Armed);
        assert_eq!(lobby.armed, "Big RP");
        assert_eq!(lobby.armed_at, 1000);
        assert_eq!(lobby.status(1500), "Enter again: the game restarts on Big RP");
        assert_eq!(lobby.press(&target, 6000), PressOutcome::Armed);
        assert_eq!(lobby.armed_at, 6000);
        assert_eq!(
            lobby.press(&target, 6100),
            PressOutcome::Start { name: "Big RP".to_string(), addr: "3.3.3.3:7788".to_string() }
        );
        assert!(lobby.armed.is_empty());

        assert_eq!(lobby.press(&target, 7000), PressOutcome::Armed);
        lobby.starting = true;
        assert_eq!(lobby.press(&target, 7100), PressOutcome::Busy);
        assert!(lobby.armed.is_empty());
        lobby.starting = false;
        assert_eq!(lobby.press(&target, 8000), PressOutcome::Armed);
        lobby.quit_at = 9000;
        assert_eq!(lobby.press(&target, 8100), PressOutcome::Busy);
    }

    #[test]
    fn step_reports_failures_refresh_menu_and_quit() {
        let mut lobby = Lobby::new("1.1.1.1:7788");
        lobby.fail = "vimp.exe did not start".to_string();
        let out = lobby.step(true, 100);
        assert_eq!(out.fail_notice.as_deref(), Some("vimp.exe did not start"));
        assert!(!out.fetch_list);
        assert!(!out.opened_menu);
        assert!(lobby.fail.is_empty());
        assert_eq!(lobby.step(true, 100).fail_notice, None);

        lobby.on = true;
        let out = lobby.step(true, 200);
        assert!(out.fetch_list);
        assert!(out.opened_menu);
        assert!(lobby.want_menu);
        assert!(lobby.auto_opened);
        let out = lobby.step(true, 300);
        assert!(out.fetch_list);
        assert!(!out.opened_menu);

        lobby.begin_refresh();
        assert!(!lobby.step(true, 350).fetch_list);
        lobby.finish_refresh(Vec::new(), String::new(), 360);
        assert!(!lobby.step(true, 370).fetch_list);

        lobby.quit_at = 500;
        assert!(!lobby.step(false, 499).quit_due);
        let out = lobby.step(false, 500);
        assert!(out.quit_due);
        assert_eq!(lobby.quit_at, 0);
        assert!(!lobby.step(false, 501).quit_due);
    }

    #[test]
    fn dry_run_failures_take_the_last_vimp_line() {
        assert_eq!(failure_from_dry_run(0, ""), "");
        assert_eq!(failure_from_dry_run(1, ""), "vimp.exe cannot start the game (code 1)");
        assert_eq!(
            failure_from_dry_run(2, "some noise\nvimp: first problem\r\nvimp: the server is not answering\r\n"),
            "the server is not answering"
        );
        assert_eq!(failure_from_dry_run(3, "vimp: bad"), "bad");
        assert_eq!(start_detached_error(2), "Could not start vimp.exe (Windows error 2)");
    }

    #[test]
    fn start_result_clears_starting_and_reports_path() {
        let mut lobby = Lobby::new("x");
        lobby.starting = true;
        assert_eq!(
            lobby.start_detached_result("3.3.3.3:7788", true),
            "lobby: 3.3.3.3:7788 picked: launcher started; check vimp-switch.log for its next steps"
        );
        assert!(!lobby.starting);
        lobby.starting = true;
        assert_eq!(
            lobby.start_detached_result("3.3.3.3:7788", false),
            "lobby: cannot start the game on 3.3.3.3:7788: vimp.exe did not start"
        );
        assert!(!lobby.starting);
    }
}
