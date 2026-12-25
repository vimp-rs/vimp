use std::fmt::Write as _;

pub trait Host {
    fn dev(&self) -> bool;
    fn outfit_sync_on(&mut self) -> bool;
    fn metaped_ready(&mut self) -> bool;
    fn vehicle_sync_on(&mut self) -> bool;
    fn vehicle_preset_look(&mut self) -> bool;
    fn vehicle_lights(&mut self) -> bool;
    fn log(&mut self, line: String);
}

pub fn log_check<H: Host + ?Sized>(host: &mut H, name: &str, ok: bool) {
    let mut line = String::new();
    let _ = write!(
        line,
        "outfitdiag: {} {}",
        if ok { "ok" } else { "MISSING" },
        name
    );
    host.log(line);
}

pub fn run<H: Host + ?Sized>(host: &mut H) {
    if !host.dev() {
        return;
    }
    host.log("outfitdiag: dev=1 outfit / veh native checklist".to_string());
    let outfit_sync = host.outfit_sync_on();
    log_check(host, "outfit pool path (outfitsync)", outfit_sync);
    let metaped = host.metaped_ready();
    log_check(host, "outfit metaped path", metaped);
    let vehicle_sync = host.vehicle_sync_on();
    log_check(host, "vehicle state (vehsync)", vehicle_sync);
    if vehicle_sync {
        let preset = host.vehicle_preset_look();
        log_check(host, "vehicle preset look", preset);
        let lights = host.vehicle_lights();
        log_check(host, "vehicle lights reader", lights);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        dev: bool,
        outfit_sync: bool,
        metaped: bool,
        vehicle_sync: bool,
        preset: bool,
        lights: bool,
        checks: Vec<&'static str>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                dev: true,
                outfit_sync: true,
                metaped: false,
                vehicle_sync: false,
                preset: false,
                lights: false,
                checks: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn dev(&self) -> bool {
            self.dev
        }
        fn outfit_sync_on(&mut self) -> bool {
            self.checks.push("outfit_sync");
            self.outfit_sync
        }
        fn metaped_ready(&mut self) -> bool {
            self.checks.push("metaped");
            self.metaped
        }
        fn vehicle_sync_on(&mut self) -> bool {
            self.checks.push("vehicle_sync");
            self.vehicle_sync
        }
        fn vehicle_preset_look(&mut self) -> bool {
            self.checks.push("preset");
            self.preset
        }
        fn vehicle_lights(&mut self) -> bool {
            self.checks.push("lights");
            self.lights
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    #[test]
    fn dev_off_logs_nothing_and_reads_nothing() {
        let mut host = Mock::new();
        host.dev = false;
        run(&mut host);
        assert!(host.logs.is_empty());
        assert!(host.checks.is_empty());
    }

    #[test]
    fn dev_on_reports_three_checks_without_vehicle_reads_when_vehicle_off() {
        let mut host = Mock::new();
        host.outfit_sync = true;
        host.metaped = false;
        host.vehicle_sync = false;
        run(&mut host);
        assert_eq!(
            host.logs,
            vec![
                "outfitdiag: dev=1 outfit / veh native checklist",
                "outfitdiag: ok outfit pool path (outfitsync)",
                "outfitdiag: MISSING outfit metaped path",
                "outfitdiag: MISSING vehicle state (vehsync)",
            ]
        );
        assert_eq!(host.checks, vec!["outfit_sync", "metaped", "vehicle_sync"]);
    }

    #[test]
    fn dev_on_reports_vehicle_preset_and_lights_when_vehicle_on() {
        let mut host = Mock::new();
        host.outfit_sync = false;
        host.metaped = true;
        host.vehicle_sync = true;
        host.preset = false;
        host.lights = true;
        run(&mut host);
        assert_eq!(
            host.logs,
            vec![
                "outfitdiag: dev=1 outfit / veh native checklist",
                "outfitdiag: MISSING outfit pool path (outfitsync)",
                "outfitdiag: ok outfit metaped path",
                "outfitdiag: ok vehicle state (vehsync)",
                "outfitdiag: MISSING vehicle preset look",
                "outfitdiag: ok vehicle lights reader",
            ]
        );
        assert_eq!(
            host.checks,
            vec!["outfit_sync", "metaped", "vehicle_sync", "preset", "lights"]
        );
    }

    #[test]
    fn log_check_formats_ok_and_missing() {
        let mut host = Mock::new();
        log_check(&mut host, "thing", true);
        log_check(&mut host, "other", false);
        assert_eq!(
            host.logs,
            vec!["outfitdiag: ok thing", "outfitdiag: MISSING other"]
        );
    }
}
