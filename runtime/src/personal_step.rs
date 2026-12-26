use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::client_settings::Settings;
use crate::personal;
use crate::serverui;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PersonalPages {
    pub shown: bool,
    pub said: bool,
    pub names: Vec<String>,
    pub joined_at: u64,
    pub next_feed: u64,
}

pub trait Host {
    fn log(&mut self, line: String);
    fn set_colour(&mut self, name: &str, rgb: u32);
    fn nui_usable(&mut self) -> bool;
    fn server_convar(&mut self, name: &str) -> String;
    fn join_busy(&mut self) -> bool;
    fn nui_personal_drop(&mut self, name: &str);
    fn nui_personal_page(&mut self, name: &str, page: &str, files: &BTreeMap<String, Vec<u8>>);
    fn nui_personal_message(&mut self, name: &str, json: &str);
    fn entity_dead(&mut self, entity: u64) -> bool;
    fn entity_health(&mut self, entity: u64) -> i32;
    fn entity_max_health(&mut self, entity: u64) -> i32;
    fn entity_coords(&mut self, entity: u64) -> [f32; 3];
    fn entity_heading(&mut self, entity: u64) -> f32;
    fn cam_yaw_rad(&mut self) -> f32;
    fn vehicle_ped_is_using(&mut self, ped: u64) -> u64;
    fn ped_in_any_vehicle(&mut self, ped: u64) -> bool;
    fn ped_in_seat(&mut self, vehicle: u64, seat: i32) -> u64;
    fn entity_speed(&mut self, entity: u64) -> f32;
    fn vehicle_engine_health(&mut self, vehicle: u64) -> f32;
    fn vehicle_body_health(&mut self, vehicle: u64) -> f32;
    fn clock_hours(&mut self) -> i32;
    fn clock_minutes(&mut self) -> i32;
    fn prev_weather_type(&mut self) -> u32;
    fn voice_on(&mut self) -> bool;
    fn voice_talking(&mut self, id: i32) -> bool;
    fn voice_proximity(&mut self) -> f32;
    fn pause_menu_up(&mut self) -> bool;
}

pub fn personal_path(dir: &str) -> Option<PathBuf> {
    if dir.is_empty() {
        return None;
    }
    Some(PathBuf::from(dir))
}

pub fn load_theme<H: Host>(host: &mut H, personal_dir: &str, theme: &str) {
    let Some(path) = personal_path(personal_dir) else {
        return;
    };
    let f = personal::scan(&path, false);
    let k = personal::pick_theme(&f.themes, theme);
    if k < 0 {
        if !theme.is_empty() && theme != "none" && theme != "off" && theme != "0" {
            host.log(format!(
                "theme: {} is not installed in {}: VI:MP's own colours",
                theme, personal_dir
            ));
        }
        return;
    }
    let t = &f.themes[k as usize];
    let mut problems = Vec::new();
    let colours = personal::theme_colours(&t.json, &mut problems);
    for (name, rgb) in &colours {
        host.set_colour(name, *rgb);
    }
    let suffix = if theme.is_empty() {
        " (the one installed last; theme= in vimp.ini picks another, or none)"
    } else {
        ""
    };
    host.log(format!(
        "theme: {} {}, {} colour(s){}",
        t.meta.name,
        t.meta.version,
        colours.len(),
        suffix
    ));
    for p in &problems {
        host.log(format!("theme: {}: {} (left as it was)", t.meta.name, p));
    }
}

pub fn personal_step<H: Host>(
    host: &mut H,
    pages: &mut PersonalPages,
    cfg: &Settings,
    me: u64,
    my_id: i32,
    now: u64,
) {
    if cfg.personal_dir.is_empty() || !cfg.personal_pages || !host.nui_usable() {
        return;
    }
    if my_id < 0 {
        pages.joined_at = 0;
    } else if pages.joined_at == 0 {
        pages.joined_at = now;
    }
    let srv = host.server_convar("vimp_personal");
    let server_says_no = serverui::says(&srv) == 0;
    let want = my_id >= 0
        && now.wrapping_sub(pages.joined_at) > 3000
        && !host.join_busy()
        && !server_says_no;
    if !want && pages.shown {
        for n in &pages.names {
            host.nui_personal_drop(n);
        }
        host.log(format!(
            "personal: {} page(s) put away ({})",
            pages.names.len(),
            if my_id < 0 {
                "left the server"
            } else {
                "this server says vimp_personal 0"
            }
        ));
        pages.names.clear();
        pages.shown = false;
    }
    if server_says_no && my_id >= 0 && !pages.said {
        pages.said = true;
        host.log("personal: this server turns personal pages off (vimp_personal 0)".to_string());
    }
    if my_id < 0 {
        pages.said = false;
    }
    if want && !pages.shown {
        pages.shown = true;
        if let Some(path) = personal_path(&cfg.personal_dir) {
            let f = personal::scan(&path, true);
            for why in &f.skipped {
                host.log(format!("personal: left out {}", why));
            }
            for p in &f.pages {
                host.nui_personal_page(&p.meta.name, &p.meta.page, &p.files);
                pages.names.push(p.meta.name.clone());
                host.log(format!(
                    "personal: page {} {} ({} files, {} KB)",
                    p.meta.name,
                    p.meta.version,
                    p.files.len(),
                    p.bytes / 1024
                ));
            }
        }
    }
    if !pages.shown || pages.names.is_empty() || now < pages.next_feed {
        return;
    }
    pages.next_feed = now + 100;
    let mut st = personal::State::default();
    if me != 0 {
        st.alive = !host.entity_dead(me);
        st.health = host.entity_health(me);
        st.max_health = host.entity_max_health(me);
        let at = host.entity_coords(me);
        st.x = at[0];
        st.y = at[1];
        st.z = at[2];
        st.heading = personal::heading_degrees(host.entity_heading(me));
        st.cam_heading = personal::heading_degrees(host.cam_yaw_rad());
        let v = host.vehicle_ped_is_using(me);
        st.in_vehicle = v != 0 && host.ped_in_any_vehicle(me);
        if st.in_vehicle {
            let d = host.ped_in_seat(v, -1);
            st.driver = d == me;
            st.speed = host.entity_speed(v);
            st.engine = host.vehicle_engine_health(v);
            st.body = host.vehicle_body_health(v);
        } else {
            st.speed = host.entity_speed(me);
        }
    }
    st.hour = host.clock_hours();
    st.minute = host.clock_minutes();
    st.weather_hash = host.prev_weather_type();
    st.voice_on = host.voice_on();
    st.talking = st.voice_on && host.voice_talking(my_id);
    st.voice_mode = cfg.voice_mode.name().to_string();
    st.voice_range = host.voice_proximity();
    st.paused = host.pause_menu_up();
    let json = personal::state_json(&st);
    for n in &pages.names {
        host.nui_personal_message(n, &json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;
    use crate::voice;

    struct Mock {
        logs: Vec<String>,
        colours: Vec<(String, u32)>,
        usable: bool,
        convar: String,
        join_busy: bool,
        drops: Vec<String>,
        pages: Vec<(String, String, BTreeMap<String, Vec<u8>>)>,
        messages: Vec<(String, String)>,
        dead: bool,
        health: i32,
        max_health: i32,
        coords: [f32; 3],
        heading: f32,
        cam_yaw: f32,
        vehicle: u64,
        in_vehicle: bool,
        driver: u64,
        speed: f32,
        engine: f32,
        body: f32,
        hour: i32,
        minute: i32,
        weather: u32,
        voice_on: bool,
        talking: bool,
        proximity: f32,
        paused: bool,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                logs: Vec::new(),
                colours: Vec::new(),
                usable: true,
                convar: String::new(),
                join_busy: false,
                drops: Vec::new(),
                pages: Vec::new(),
                messages: Vec::new(),
                dead: false,
                health: 200,
                max_health: 200,
                coords: [1.0, 2.0, 3.0],
                heading: 0.0,
                cam_yaw: 0.0,
                vehicle: 0,
                in_vehicle: false,
                driver: 0,
                speed: 0.0,
                engine: -1.0,
                body: -1.0,
                hour: 12,
                minute: 30,
                weather: 0,
                voice_on: false,
                talking: false,
                proximity: 0.0,
                paused: false,
            }
        }
    }

    impl Host for Mock {
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
        fn set_colour(&mut self, name: &str, rgb: u32) {
            self.colours.push((name.to_string(), rgb));
        }
        fn nui_usable(&mut self) -> bool {
            self.usable
        }
        fn server_convar(&mut self, name: &str) -> String {
            assert_eq!(name, "vimp_personal");
            self.convar.clone()
        }
        fn join_busy(&mut self) -> bool {
            self.join_busy
        }
        fn nui_personal_drop(&mut self, name: &str) {
            self.drops.push(name.to_string());
        }
        fn nui_personal_page(&mut self, name: &str, page: &str, files: &BTreeMap<String, Vec<u8>>) {
            self.pages
                .push((name.to_string(), page.to_string(), files.clone()));
        }
        fn nui_personal_message(&mut self, name: &str, json: &str) {
            self.messages.push((name.to_string(), json.to_string()));
        }
        fn entity_dead(&mut self, _entity: u64) -> bool {
            self.dead
        }
        fn entity_health(&mut self, _entity: u64) -> i32 {
            self.health
        }
        fn entity_max_health(&mut self, _entity: u64) -> i32 {
            self.max_health
        }
        fn entity_coords(&mut self, _entity: u64) -> [f32; 3] {
            self.coords
        }
        fn entity_heading(&mut self, _entity: u64) -> f32 {
            self.heading
        }
        fn cam_yaw_rad(&mut self) -> f32 {
            self.cam_yaw
        }
        fn vehicle_ped_is_using(&mut self, _ped: u64) -> u64 {
            self.vehicle
        }
        fn ped_in_any_vehicle(&mut self, _ped: u64) -> bool {
            self.in_vehicle
        }
        fn ped_in_seat(&mut self, _vehicle: u64, seat: i32) -> u64 {
            assert_eq!(seat, -1);
            self.driver
        }
        fn entity_speed(&mut self, _entity: u64) -> f32 {
            self.speed
        }
        fn vehicle_engine_health(&mut self, _vehicle: u64) -> f32 {
            self.engine
        }
        fn vehicle_body_health(&mut self, _vehicle: u64) -> f32 {
            self.body
        }
        fn clock_hours(&mut self) -> i32 {
            self.hour
        }
        fn clock_minutes(&mut self) -> i32 {
            self.minute
        }
        fn prev_weather_type(&mut self) -> u32 {
            self.weather
        }
        fn voice_on(&mut self) -> bool {
            self.voice_on
        }
        fn voice_talking(&mut self, _id: i32) -> bool {
            self.talking
        }
        fn voice_proximity(&mut self) -> f32 {
            self.proximity
        }
        fn pause_menu_up(&mut self) -> bool {
            self.paused
        }
    }

    fn put(p: &Path, text: &str) {
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(p, text).unwrap();
    }

    fn theme_dir() -> PathBuf {
        let dir = std::env::temp_dir().join("vimp-personal-step-theme-test");
        let _ = fs::remove_dir_all(&dir);
        put(
            &dir.join("night/vimp-resource.json"),
            "{\"name\":\"night\",\"kind\":\"theme\",\"version\":\"1.2.3\"}",
        );
        put(
            &dir.join("night/theme.json"),
            "{\"colors\":{\"flamingo\":\"#112233\",\"sand\":\"#fff\",\"nope\":\"#000000\",\"aqua\":5}}",
        );
        dir
    }

    fn pages_dir() -> PathBuf {
        let dir = std::env::temp_dir().join("vimp-personal-step-pages-test");
        let _ = fs::remove_dir_all(&dir);
        put(
            &dir.join("my-hud/vimp-resource.json"),
            "{\"name\":\"my-hud\",\"kind\":\"page\",\"page\":\"html/index.html\",\"version\":\"1.0.0\"}",
        );
        put(&dir.join("my-hud/html/index.html"), "<html></html>");
        put(&dir.join("broke/readme.txt"), "x");
        dir
    }

    #[test]
    fn load_theme_sets_colours_logs_pick_and_problems() {
        let dir = theme_dir();
        let dir_s = dir.to_string_lossy().into_owned();
        let mut h = Mock::new();
        load_theme(&mut h, &dir_s, "");
        assert_eq!(
            h.colours,
            vec![
                ("flamingo".to_string(), 0x112233),
                ("sand".to_string(), 0xFFFFFF),
            ]
        );
        assert_eq!(
            h.logs,
            vec![
                "theme: night 1.2.3, 2 colour(s) (the one installed last; theme= in vimp.ini picks another, or none)",
                "theme: night: unknown colour nope (left as it was)",
                "theme: night: aqua: not a #RRGGBB colour (left as it was)",
            ]
        );

        h = Mock::new();
        load_theme(&mut h, &dir_s, "night");
        assert_eq!(h.colours.len(), 2);
        assert_eq!(h.logs[0], "theme: night 1.2.3, 2 colour(s)");

        let mut h = Mock::new();
        load_theme(&mut h, &dir_s, "gone");
        assert!(h.colours.is_empty());
        assert_eq!(
            h.logs,
            vec![format!(
                "theme: gone is not installed in {}: VI:MP's own colours",
                dir_s
            )]
        );

        h = Mock::new();
        load_theme(&mut h, &dir_s, "none");
        load_theme(&mut h, &dir_s, "off");
        load_theme(&mut h, &dir_s, "0");
        assert!(h.logs.is_empty());
        assert!(h.colours.is_empty());

        h = Mock::new();
        load_theme(&mut h, "", "");
        assert!(h.logs.is_empty());
        load_theme(&mut h, "", "gone");
        assert!(h.logs.is_empty());
        assert_eq!(personal_path(""), None);
        assert_eq!(personal_path("caf\u{e9}"), Some(PathBuf::from("caf\u{e9}")));
    }

    #[test]
    fn personal_step_guards_timing_and_server_off_latch() {
        let mut h = Mock::new();
        let mut pg = PersonalPages::default();
        let mut cfg = Settings::default();
        assert_eq!(cfg.personal_pages, true);
        cfg.personal_dir = String::new();
        personal_step(&mut h, &mut pg, &cfg, 100, 5, 1000);
        assert_eq!(pg.joined_at, 0);

        cfg.personal_dir = "somewhere".to_string();
        h.usable = false;
        personal_step(&mut h, &mut pg, &cfg, 100, 5, 1000);
        assert_eq!(pg.joined_at, 0);

        h.usable = true;
        cfg.personal_pages = false;
        personal_step(&mut h, &mut pg, &cfg, 100, 5, 1000);
        assert_eq!(pg.joined_at, 0);

        cfg.personal_pages = true;
        personal_step(&mut h, &mut pg, &cfg, 100, -1, 1000);
        assert_eq!(pg.joined_at, 0);
        assert!(!pg.shown && !pg.said);

        h.convar = "0".to_string();
        personal_step(&mut h, &mut pg, &cfg, 100, 5, 1000);
        assert_eq!(
            h.logs,
            vec!["personal: this server turns personal pages off (vimp_personal 0)"]
        );
        assert!(pg.said);
        assert_eq!(pg.joined_at, 1000);

        h.logs.clear();
        personal_step(&mut h, &mut pg, &cfg, 100, 5, 5000);
        assert!(h.logs.is_empty());
        assert!(pg.said);

        personal_step(&mut h, &mut pg, &cfg, 100, -1, 5001);
        assert!(!pg.said);
        assert_eq!(pg.joined_at, 0);
        h.logs.clear();
        personal_step(&mut h, &mut pg, &cfg, 100, 5, 5002);
        assert_eq!(pg.joined_at, 5002);
        assert_eq!(
            h.logs,
            vec!["personal: this server turns personal pages off (vimp_personal 0)"]
        );

        h = Mock::new();
        let mut pg = PersonalPages::default();
        cfg.personal_dir = "vimp-does-not-exist-dir".to_string();
        personal_step(&mut h, &mut pg, &cfg, 100, 3, 1000);
        assert_eq!(pg.joined_at, 1000);
        personal_step(&mut h, &mut pg, &cfg, 100, 3, 4000);
        assert!(!pg.shown);
        personal_step(&mut h, &mut pg, &cfg, 100, 3, 4001);
        assert!(pg.shown);
        assert!(pg.names.is_empty());
        assert_eq!(pg.next_feed, 0);
        assert!(h.messages.is_empty());

        let mut h = Mock::new();
        let mut pg = PersonalPages::default();
        h.join_busy = true;
        personal_step(&mut h, &mut pg, &cfg, 100, 3, 1000);
        personal_step(&mut h, &mut pg, &cfg, 100, 3, 9000);
        assert!(!pg.shown);
    }

    #[test]
    fn personal_step_shows_pages_feeds_state_each_100ms_and_puts_away() {
        let dir = pages_dir();
        let mut cfg = Settings::default();
        cfg.personal_dir = dir.to_string_lossy().into_owned();
        cfg.voice_mode = voice::Mode::Open;
        let mut h = Mock::new();
        h.convar = "1".to_string();
        h.health = 150;
        h.max_health = 200;
        h.coords = [10.0, -20.0, 2.5];
        h.heading = 1.5707963;
        h.cam_yaw = 3.1415926;
        h.vehicle = 500;
        h.in_vehicle = true;
        h.driver = 100;
        h.speed = 12.5;
        h.engine = 900.0;
        h.body = 850.0;
        h.hour = 7;
        h.minute = 5;
        h.weather = personal::joaat("am_sunny");
        h.voice_on = true;
        h.talking = true;
        h.proximity = 15.0;
        h.paused = true;
        let mut pg = PersonalPages::default();
        personal_step(&mut h, &mut pg, &cfg, 100, 1, 1000);
        assert_eq!(pg.joined_at, 1000);
        assert!(!pg.shown);
        personal_step(&mut h, &mut pg, &cfg, 100, 1, 4001);
        assert!(pg.shown);
        assert_eq!(pg.names, vec!["my-hud".to_string()]);
        assert_eq!(pg.next_feed, 4101);
        assert_eq!(h.pages.len(), 1);
        assert_eq!(h.pages[0].0, "my-hud");
        assert_eq!(h.pages[0].1, "html/index.html");
        assert!(h.pages[0].2.contains_key("vimp-resource.json"));
        assert!(h.pages[0].2.contains_key("html/index.html"));
        assert!(!h.pages[0].2.contains_key("readme.txt"));
        let page_log = "personal: page my-hud 1.0.0 (2 files, 0 KB)".to_string();
        assert_eq!(
            h.logs,
            vec![
                "personal: left out broke: no vimp-resource.json".to_string(),
                page_log,
            ]
        );
        let mut want = personal::State::default();
        want.alive = true;
        want.health = 150;
        want.max_health = 200;
        want.x = 10.0;
        want.y = -20.0;
        want.z = 2.5;
        want.heading = 90.0;
        want.cam_heading = 180.0;
        want.in_vehicle = true;
        want.driver = true;
        want.speed = 12.5;
        want.engine = 900.0;
        want.body = 850.0;
        want.hour = 7;
        want.minute = 5;
        want.weather_hash = personal::joaat("am_sunny");
        want.voice_on = true;
        want.talking = true;
        want.voice_mode = "open".to_string();
        want.voice_range = 15.0;
        want.paused = true;
        let json = personal::state_json(&want);
        assert_eq!(h.messages, vec![("my-hud".to_string(), json.clone())]);

        h.messages.clear();
        personal_step(&mut h, &mut pg, &cfg, 100, 1, 4100);
        assert!(h.messages.is_empty());
        assert_eq!(pg.next_feed, 4101);
        personal_step(&mut h, &mut pg, &cfg, 100, 1, 4101);
        assert_eq!(h.messages.len(), 1);
        assert_eq!(pg.next_feed, 4201);

        h.messages.clear();
        h.drops.clear();
        h.logs.clear();
        personal_step(&mut h, &mut pg, &cfg, 100, -1, 4202);
        assert!(!pg.shown);
        assert!(pg.names.is_empty());
        assert_eq!(h.drops, vec!["my-hud".to_string()]);
        assert_eq!(
            h.logs,
            vec!["personal: 1 page(s) put away (left the server)"]
        );

        h.drops.clear();
        h.logs.clear();
        personal_step(&mut h, &mut pg, &cfg, 100, 2, 4203);
        assert_eq!(pg.joined_at, 4203);
        personal_step(&mut h, &mut pg, &cfg, 100, 2, 7204);
        assert!(pg.shown);
        h.drops.clear();
        h.logs.clear();
        h.convar = "0".to_string();
        personal_step(&mut h, &mut pg, &cfg, 100, 2, 7205);
        assert!(!pg.shown);
        assert_eq!(h.drops, vec!["my-hud".to_string()]);
        assert_eq!(
            h.logs,
            vec![
                "personal: 1 page(s) put away (this server says vimp_personal 0)",
                "personal: this server turns personal pages off (vimp_personal 0)",
            ]
        );
        assert!(pg.said);
        let _ = fs::remove_dir_all(&dir);
    }
}
