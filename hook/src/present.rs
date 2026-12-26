use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use vimp_present::{
    Console, ConsoleCommand, ConsoleEvent, ConsoleKey, ConsoleKind, Mods, Presenter, RawHwnd,
    Scene,
};
use vimp_client::{resmon, Part};
use vimp_ui::metrics::Metrics;
use vimp_ui::{
    player_list_rows, tag_order, tag_view, BadgeView, DrawList, ListInput, LostView, ResmonTable, ResmonView, TagInput,
    Theme, Viewport,
};

use crate::client::ClientShell;
use crate::input::KeyEdge;
use crate::log::Level;
use crate::overlay::OverlayItem;
use crate::session::App;

const VK_F8: u32 = 0x77;
const VK_ESCAPE: u32 = 0x1B;
const VK_RETURN: u32 = 0x0D;
const VK_BACK: u32 = 0x08;
const VK_TAB: u32 = 0x09;
const VK_PRIOR: u32 = 0x21;
const VK_NEXT: u32 = 0x22;
const VK_END: u32 = 0x23;
const VK_HOME: u32 = 0x24;
const VK_LEFT: u32 = 0x25;
const VK_UP: u32 = 0x26;
const VK_RIGHT: u32 = 0x27;
const VK_DOWN: u32 = 0x28;
const VK_DELETE: u32 = 0x2E;

#[derive(Debug)]
pub struct ConsoleTick {
    pub pass: Vec<KeyEdge>,
    pub block: bool,
    pub commands: Vec<ConsoleCommand>,
}

pub fn console_key(vk: u32) -> Option<ConsoleKey> {
    Some(match vk {
        VK_F8 => ConsoleKey::Toggle,
        VK_ESCAPE => ConsoleKey::Escape,
        VK_RETURN => ConsoleKey::Enter,
        VK_BACK => ConsoleKey::Backspace,
        VK_DELETE => ConsoleKey::Delete,
        VK_LEFT => ConsoleKey::Left,
        VK_RIGHT => ConsoleKey::Right,
        VK_UP => ConsoleKey::Up,
        VK_DOWN => ConsoleKey::Down,
        VK_HOME => ConsoleKey::Home,
        VK_END => ConsoleKey::End,
        VK_PRIOR => ConsoleKey::PageUp,
        VK_NEXT => ConsoleKey::PageDown,
        VK_TAB => ConsoleKey::Tab,
        _ => return None,
    })
}

fn handle_event(console: &mut Console, event: Option<ConsoleEvent>, submits: &mut Vec<String>) {
    match event {
        Some(ConsoleEvent::Submit(line)) => submits.push(line),
        Some(ConsoleEvent::Copy(text)) => {
            let _ = vimp_present::set_clipboard_text(&text);
        }
        Some(ConsoleEvent::Paste) => {
            let text = vimp_present::clipboard_text();
            console.paste(&text);
        }
        Some(ConsoleEvent::Opened | ConsoleEvent::Closed) | None => {}
    }
}

pub fn process_console_keys(
    console: &mut Console,
    edges: &[KeyEdge],
    texts: &[String],
    mods: Mods,
) -> ConsoleTick {
    let (mut tick, submits) = scan_console_keys(console, edges, texts, mods, VK_F8);
    for line in submits {
        if let Some(command) = console.run_line(&line) {
            tick.commands.push(command);
        }
    }
    tick
}

pub fn process_console_keys_host(
    console: &mut Console,
    edges: &[KeyEdge],
    texts: &[String],
    mods: Mods,
) -> (ConsoleTick, Vec<String>) {
    scan_console_keys(console, edges, texts, mods, VK_F8)
}

pub fn process_console_keys_host_key(
    console: &mut Console,
    edges: &[KeyEdge],
    texts: &[String],
    mods: Mods,
    toggle_vk: u32,
) -> (ConsoleTick, Vec<String>) {
    scan_console_keys(console, edges, texts, mods, toggle_vk)
}

fn scan_console_keys(
    console: &mut Console,
    edges: &[KeyEdge],
    texts: &[String],
    mods: Mods,
    toggle_vk: u32,
) -> (ConsoleTick, Vec<String>) {
    let mut pass = Vec::new();
    let mut block = false;
    let mut submits = Vec::new();
    for (index, edge) in edges.iter().enumerate() {
        if edge.vk == toggle_vk {
            block = true;
            if edge.down {
                let event = console.handle_key(ConsoleKey::Toggle, mods);
                handle_event(console, event, &mut submits);
            }
            continue;
        }
        if console.is_open() {
            block = true;
            if edge.down {
                let edge_mods = Mods {
                    ctrl: mods.ctrl,
                    shift: mods.shift,
                    alt: edge.alt,
                };
                let key = console_key(edge.vk)
                    .filter(|key| !matches!(key, ConsoleKey::Toggle))
                    .or_else(|| {
                        (mods.ctrl && !edge.alt && (edge.vk as u8).is_ascii_uppercase())
                            .then_some(ConsoleKey::Char(edge.vk as u8 as char))
                    });
                if let Some(key) = key {
                    let event = console.handle_key(key, edge_mods);
                    handle_event(console, event, &mut submits);
                } else if !mods.ctrl && !edge.alt {
                    if let Some(text) = texts.get(index) {
                        for ch in text.chars() {
                            if ch >= '\u{20}' && ch != '\u{7f}' {
                                let event = console.handle_key(ConsoleKey::Char(ch), edge_mods);
                                handle_event(console, event, &mut submits);
                            }
                        }
                    }
                }
            }
            continue;
        }
        pass.push(*edge);
    }
    (ConsoleTick { pass, block, commands: Vec::new() }, submits)
}

pub fn compose_scene(
    viewport: Viewport,
    items: &[OverlayItem],
    textures: &[PathBuf],
    console: &mut Console,
    theme: &Theme,
    metrics: &dyn Metrics,
    now: u64,
) -> Scene {
    let mut scene = Scene::new(viewport);
    scene.set_textures(textures.to_vec());
    for item in items {
        match item {
            OverlayItem::Rect { x, y, w, h, rgba } => {
                scene.push_overlay_rect(*x, *y, *w, *h, *rgba);
            }
            OverlayItem::Text {
                text,
                x,
                y,
                size,
                rgba,
                align,
            } => {
                scene.push_overlay_text(text, *x, *y, *size, *rgba, *align);
            }
            OverlayItem::Image {
                texture,
                x,
                y,
                w,
                h,
                opacity,
            } => {
                scene.push_overlay_image(*texture, *x, *y, *w, *h, *opacity);
            }
        }
    }
    if console.is_open() {
        let list = console.render(viewport, theme, metrics, now);
        scene.extend_draw_list(&list);
    }
    scene
}

pub fn compose_client_scene(
    viewport: Viewport,
    items: &[OverlayItem],
    textures: &[PathBuf],
    client: &mut ClientShell,
    fps: i32,
    local_running: bool,
    now: u64,
) -> Scene {
    let mut scene = Scene::new(viewport);
    scene.set_textures(textures.to_vec());
    for item in items {
        match item {
            OverlayItem::Rect { x, y, w, h, rgba } => {
                scene.push_overlay_rect(*x, *y, *w, *h, *rgba);
            }
            OverlayItem::Text {
                text,
                x,
                y,
                size,
                rgba,
                align,
            } => {
                scene.push_overlay_text(text, *x, *y, *size, *rgba, *align);
            }
            OverlayItem::Image {
                texture,
                x,
                y,
                w,
                h,
                opacity,
            } => {
                scene.push_overlay_image(*texture, *x, *y, *w, *h, *opacity);
            }
        }
    }
    client.ui.begin(viewport.width, viewport.height, now);
    if client.lobby.on {
        let mut hud = DrawList::new(client.ui.view);
        client.ui.draw_notices(&mut hud);
        let reason = client.menu.value("menu_key");
        let reason = if reason.is_empty() { "F2" } else { reason };
        let badge = BadgeView {
            link: 5,
            server: String::new(),
            name: client.link.runtime().config.client.name.clone(),
            reason: reason.to_string(),
            ping: 0,
            ver: format!("v{}", crate::client::VERSION),
            ver_warn: false,
        };
        client.ui.draw_badge(&mut hud, &badge);
        if client.menu.open {
            let view = client.menu.view(now, &client.lobby, &client.resources);
            client.ui.draw_menu(&mut hud, &view);
        }
        scene.extend_draw_list(&hud);
        if client.console.is_open() {
            let list = client
                .console
                .render(viewport, &client.ui.theme, client.ui.metrics(), now);
            scene.extend_draw_list(&list);
        }
        return scene;
    }
    let mut hud = DrawList::new(client.ui.view);
    let runtime = client.link.runtime();
    let server_ui = *runtime.server_ui();
    let lost_view = runtime
        .lost_box(now)
        .map(|b| LostView::new(client.server.clone(), b.left, b.frac, b.dropped));
    let join_view = if client.join_open() {
        Some(client.join_screen_view(now))
    } else {
        None
    };
    let badge_view = if client.ui.link != 5 && !server_ui.is_off(Part::Badge) {
        let ping = runtime.ping_ms().unwrap_or(0).min(i32::MAX as u64) as i32;
        Some(BadgeView {
            link: client.ui.link,
            server: client.server.clone(),
            name: runtime.config.client.name.clone(),
            reason: client.link_reason.clone(),
            ping,
            ver: String::new(),
            ver_warn: false,
        })
    } else {
        None
    };
    let chat_view = if !server_ui.is_off(Part::Chat) {
        Some(client.chat.view(
            &client.ui.settings,
            runtime.server_chat(),
            client.ui.chat.len(),
        ))
    } else {
        None
    };
    let resmon_on = runtime.resmon().on;
    let in_server = runtime.player_id().is_some();
    let list_output = if in_server
        && !client.ui.pause_hud
        && client.ui.list_shown
        && !server_ui.is_off(Part::Players)
    {
        let input = ListInput {
            rows: &client.hud.rows,
            remotes: &client.hud.remotes,
            now,
            me_valid: client.hud.me_valid,
            my_id: runtime.player_id().map(i32::from).unwrap_or(-1),
            me_name: &runtime.config.client.name,
            me_talking: client.hud.me_talking,
            sent_health: runtime.sent_health(),
            max_health: client.ui.max_health,
            roster_on: runtime.roster_on(),
            roster_len: runtime.roster().len(),
            list_key_vk: client.ui.settings.list_key_vk,
            theme: &client.ui.theme,
        };
        Some(player_list_rows(&input))
    } else {
        None
    };
    let resmon_view = if resmon_on {
        let resmon_state = runtime.resmon();
        let local_empty = resmon::local_empty(local_running);
        let server_empty = resmon::server_empty(in_server, resmon_state.srv_status, resmon_state.first_ask_at(), now);
        Some(ResmonView {
            local: ResmonTable {
                title: "THIS GAME",
                unit: "ms/frame",
                rows: &resmon_state.mine,
                empty: local_empty,
            },
            server: ResmonTable {
                title: "SERVER",
                unit: "ms/s",
                rows: &resmon_state.srv,
                empty: server_empty,
            },
            console_open: client.console.is_open(),
        })
    } else {
        None
    };
    let ui = &mut client.ui;
    let frame = &client.hud;
    if frame.me_valid && !ui.pause_hud {
        for extra in &frame.extra_tags {
            ui.draw_tag(&mut hud, extra);
        }
        if !server_ui.is_off(Part::Tags) {
            let order = tag_order(&frame.remotes, frame.me_pos);
            for id in order {
                let Some(remote) = frame.remotes.iter().find(|r| r.id == id) else {
                    continue;
                };
                let input = TagInput {
                    now,
                    me_pos: frame.me_pos,
                    cam: frame.cam,
                    projection: frame.projection,
                    tag_range: ui.settings.tag_range,
                    tag_height: ui.settings.tag_height,
                    max_health: ui.max_health,
                    theme: &ui.theme,
                };
                if let Some(view) = tag_view(remote, &input) {
                    ui.draw_tag(&mut hud, &view);
                }
            }
        }
    }
    if !ui.pause_hud {
        if let Some(out) = &list_output {
            ui.draw_player_list(&mut hud, &out.rows, out.more, "PLAYERS", &out.summary);
        }
        ui.draw_notices(&mut hud);
    }
    if let Some(chat_view) = &chat_view {
        if !ui.pause_hud {
            ui.draw_chat(&mut hud, chat_view);
        }
    }
    if client.host.settings.fps {
        ui.draw_fps(&mut hud, fps);
    }
    if let Some(resmon_view) = &resmon_view {
        ui.draw_resmon(&mut hud, resmon_view);
    }
    if let Some(lost) = &lost_view {
        ui.draw_lost_box(&mut hud, lost);
    }
    if let Some(join) = &join_view {
        if !ui.loadscreen {
            ui.draw_join_screen(&mut hud, join);
        }
    } else if !ui.loadscreen && (!ui.pause_hud || ui.link != 1) {
        if let Some(badge) = &badge_view {
            ui.draw_badge(&mut hud, badge);
        }
    }
    if client.menu.open {
        let view = client.menu.view(now, &client.lobby, &client.resources);
        ui.draw_menu(&mut hud, &view);
    }
    scene.extend_draw_list(&hud);
    if client.console.is_open() {
        let list = client
            .console
            .render(viewport, &ui.theme, ui.metrics(), now);
        scene.extend_draw_list(&list);
    }
    scene
}

fn logged_kind(level: Level, text: &str) -> ConsoleKind {
    match level {
        Level::Warn => ConsoleKind::Warning,
        Level::Error => ConsoleKind::Error,
        Level::Info => match vimp_present::level_of(text) {
            ConsoleKind::Warning => ConsoleKind::Warning,
            ConsoleKind::Error => ConsoleKind::Error,
            _ => ConsoleKind::Log,
        },
    }
}

pub fn feed_logs(console: &mut Console, cursor: &AtomicU64) {
    let start = cursor.load(Ordering::Relaxed);
    let (entries, next) = crate::log::since(start);
    if entries.is_empty() && next == start {
        return;
    }
    for (level, text) in entries {
        let kind = logged_kind(level, &text);
        console.push_line(kind, &text);
    }
    cursor.store(next, Ordering::Relaxed);
}

pub struct PresentHost {
    presenter: Option<Presenter>,
    unavailable: bool,
    last_error: Option<String>,
}

impl Default for PresentHost {
    fn default() -> Self {
        PresentHost::new()
    }
}

impl PresentHost {
    pub fn new() -> Self {
        PresentHost {
            presenter: None,
            unavailable: false,
            last_error: None,
        }
    }

    pub fn hide(&mut self) {
        if let Some(presenter) = self.presenter.as_mut() {
            presenter.hide();
        }
    }

    pub fn render(&mut self, game: RawHwnd, scene: &Scene) {
        if self.unavailable {
            return;
        }
        if self.presenter.is_none() {
            match Presenter::new() {
                Ok(presenter) => {
                    crate::logf!("overlay presenter ready: Direct2D, DirectWrite and WIC");
                    self.presenter = Some(presenter);
                }
                Err(err) => {
                    self.unavailable = true;
                    crate::logerror!("overlay presenter unavailable: {err}");
                    return;
                }
            }
        }
        let Some(presenter) = self.presenter.as_mut() else {
            return;
        };
        match presenter.render(game, scene) {
            Ok(()) => {
                if self.last_error.take().is_some() {
                    crate::logf!("overlay rendering recovered");
                }
            }
            Err(err) => {
                let message = err.to_string();
                if self.last_error.as_deref() != Some(message.as_str()) {
                    crate::logerror!("overlay render failed: {message}");
                    self.last_error = Some(message);
                }
            }
        }
    }
}

pub fn render_overlay(app: &App, items: &[OverlayItem], textures: &[PathBuf], local_running: bool, now: u64) {
    let Ok(mut client) = app.client.lock() else {
        return;
    };
    if items.is_empty() && !hud_visible(&client, now) {
        if let Ok(mut host) = app.present.lock() {
            host.hide();
        }
        return;
    }
    let Some(game) = vimp_present::find_game_window() else {
        if let Ok(mut host) = app.present.lock() {
            host.hide();
        }
        return;
    };
    let Some((_, _, width, height)) = vimp_present::game_client_area(game) else {
        if let Ok(mut host) = app.present.lock() {
            host.hide();
        }
        return;
    };
    let viewport = Viewport::new(width, height, 1.0);
    let scene = compose_client_scene(
        viewport,
        items,
        textures,
        &mut client,
        app.fps.load(Ordering::Relaxed) as i32,
        local_running,
        now,
    );
    if let Some(text) = client.console.take_copied() {
        if !vimp_present::set_clipboard_text(&text) {
            client.console.flash("NOT COPIED", now);
        }
    }
    app.ui_unit
        .store(client.ui.view.unit().to_bits(), Ordering::Relaxed);
    drop(client);
    let Ok(mut host) = app.present.lock() else {
        return;
    };
    host.render(game, &scene);
}

fn hud_visible(client: &ClientShell, now: u64) -> bool {
    let runtime = client.link.runtime();
    let server_ui = runtime.server_ui();
    let badge_visible = client.ui.link != 5 && !server_ui.is_off(Part::Badge);
    let list_visible = runtime.player_id().is_some()
        && !client.ui.pause_hud
        && client.ui.list_shown
        && !server_ui.is_off(Part::Players);
    let tags_visible = client.hud.me_valid
        && !client.ui.pause_hud
        && (!client.hud.extra_tags.is_empty()
            || (!server_ui.is_off(Part::Tags)
                && !client.hud.remotes.is_empty()
                && !tag_order(&client.hud.remotes, client.hud.me_pos).is_empty()));
    client.console.is_open()
        || client.menu.active()
        || client.lobby.on
        || client.chat.typing
        || client.host.settings.fps
        || runtime.resmon().on
        || !client.ui.chat.is_empty()
        || !client.ui.notices.is_empty()
        || list_visible
        || tags_visible
        || client.join_open()
        || runtime.lost_box(now).is_some()
        || badge_visible
}

#[cfg(test)]
mod tests {
    use super::*;
    use vimp_client::{MemoryClipboard, Row, RuntimeConfig};
    use vimp_ui::ApproxMetrics;

    fn edge(vk: u32, down: bool) -> KeyEdge {
        KeyEdge {
            vk,
            scan: 0,
            alt: false,
            down,
        }
    }

    fn ctrl_mods() -> Mods {
        Mods {
            ctrl: true,
            shift: false,
            alt: false,
        }
    }

    #[test]
    fn compose_scene_scales_overlay_and_puts_the_console_on_top() {
        let viewport = Viewport::new(1600, 900, 1.0);
        let items = vec![
            OverlayItem::Rect {
                x: 0.1,
                y: 0.1,
                w: 0.2,
                h: 0.2,
                rgba: 0xFF0000FF,
            },
            OverlayItem::Text {
                text: "hud".into(),
                x: 0.0,
                y: 0.5,
                size: 0.04,
                rgba: 0x00FF00FF,
                align: 0,
            },
        ];
        let textures = vec![PathBuf::from("a.png")];
        let mut console = Console::new();
        let theme = Theme::default();
        let closed = compose_scene(
            viewport,
            &items,
            &textures,
            &mut console,
            &theme,
            &ApproxMetrics,
            0,
        );
        assert_eq!(closed.viewport(), viewport);
        assert_eq!(closed.textures(), &textures[..]);
        assert_eq!(closed.len(), 2);
        assert!(matches!(
            &closed.items()[0],
            vimp_present::Item::Rect { x, y, w, h, .. }
                if *x == 160.0 && *y == 90.0 && *w == 320.0 && *h == 180.0
        ));
        console.open();
        console.log("first line");
        let open = compose_scene(
            viewport,
            &items,
            &textures,
            &mut console,
            &theme,
            &ApproxMetrics,
            0,
        );
        assert!(open.len() > closed.len());
        let mut quiet = Console::new();
        let overlay_only = compose_scene(
            viewport,
            &items,
            &[],
            &mut quiet,
            &theme,
            &ApproxMetrics,
            0,
        );
        assert_eq!(&open.items()[..overlay_only.len()], overlay_only.items());
        assert!(open.items()[overlay_only.len()..]
            .iter()
            .any(|item| matches!(item, vimp_present::Item::Text(run) if run.text == "CONSOLE")));
        assert!(open.items()[overlay_only.len()..]
            .iter()
            .any(|item| matches!(item, vimp_present::Item::Text(run) if run.text == "first line")));
    }

    #[test]
    fn client_scene_draws_hud_chat_notices_badge_fps_and_console() {
        let viewport = Viewport::new(1600, 900, 1.0);
        let mut client = ClientShell::offline(
            RuntimeConfig::new("Ana"),
            Box::new(ApproxMetrics),
            Box::new(MemoryClipboard::default()),
        );
        client.server = "play.example".into();
        client.ui.now = 10;
        client.ui.chat_line("Ana", "hello there", client.ui.theme.aqua);
        client.ui.notice("", "Connected to play.example", client.ui.theme.ok);
        client.ui.set_link(1);
        client.host.settings.fps = true;
        client.console.open();
        client.console.log("console line");
        let scene = compose_client_scene(viewport, &[], &[], &mut client, 60, false, 20);
        let texts: Vec<&str> = scene
            .items()
            .iter()
            .filter_map(|item| match item {
                vimp_present::Item::Text(run) => Some(run.text.as_str()),
                _ => None,
            })
            .collect();
        assert!(texts.iter().any(|t| t.contains("hello there")), "{texts:?}");
        assert!(texts.iter().any(|t| t.contains("Connected to play.example")), "{texts:?}");
        assert!(texts.iter().any(|t| t.contains("play.example")), "{texts:?}");
        assert!(texts.iter().any(|t| t.contains("60")), "{texts:?}");
        assert!(texts.contains(&"CONSOLE"), "{texts:?}");
        assert!(texts.contains(&"console line"), "{texts:?}");

        client.console.close();
        client.ui.chat.clear();
        client.ui.notices.clear();
        client.ui.set_link(5);
        client.host.settings.fps = false;
        let empty = compose_client_scene(viewport, &[], &[], &mut client, 60, false, 30);
        assert!(empty.is_empty());
    }

    #[test]
    fn client_scene_draws_resmon_panel_from_runtime_state() {
        let viewport = Viewport::new(1920, 1080, 1.0);
        let mut client = ClientShell::offline(
            RuntimeConfig::new("Ana"),
            Box::new(ApproxMetrics),
            Box::new(MemoryClipboard::default()),
        );
        client.ui.set_link(5);
        let scene = compose_client_scene(viewport, &[], &[], &mut client, 60, false, 20);
        assert!(scene.is_empty());

        client.link.runtime_mut().resmon_mut().on = true;
        let scene = compose_client_scene(viewport, &[], &[], &mut client, 60, false, 30);
        let texts: Vec<&str> = scene
            .items()
            .iter()
            .filter_map(|item| match item {
                vimp_present::Item::Text(run) => Some(run.text.as_str()),
                _ => None,
            })
            .collect();
        for expected in ["RESMON", "THIS GAME", "SERVER", "no resources running", "not in a server"] {
            assert!(texts.contains(&expected), "missing {expected:?} in {texts:?}");
        }

        let resmon = client.link.runtime_mut().resmon_mut();
        resmon.set_local(vec![Row { name: "local-a".into(), ms: 0.4, peak_ms: 0.5, kb: 2048 }]);
        resmon.srv_status = Some(0);
        resmon.srv = vec![Row { name: "srv-b".into(), ms: 2.0, peak_ms: 1.0, kb: 1000 }];
        let scene = compose_client_scene(viewport, &[], &[], &mut client, 60, true, 40);
        let texts: Vec<&str> = scene
            .items()
            .iter()
            .filter_map(|item| match item {
                vimp_present::Item::Text(run) => Some(run.text.as_str()),
                _ => None,
            })
            .collect();
        for expected in ["local-a", "0.40 ms", "0.50 ms", "2.0 MiB", "srv-b", "2.00 ms", "1000 KiB"] {
            assert!(texts.contains(&expected), "missing {expected:?} in {texts:?}");
        }
        assert!(!texts.contains(&"no resources running"), "{texts:?}");
        assert!(!texts.contains(&"not in a server"), "{texts:?}");
    }

    #[test]
    fn host_console_keys_return_submits_without_running_them() {
        let mut console = Console::new();
        console.open();
        let edges = [edge(0x48, true), edge(0x49, true), edge(VK_RETURN, true)];
        let texts = ["h".to_string(), "i".to_string(), "\r".into()];
        let (tick, submits) =
            process_console_keys_host(&mut console, &edges, &texts, Mods::default());
        assert!(tick.block);
        assert!(tick.commands.is_empty());
        assert_eq!(submits, vec!["hi".to_string()]);
        assert_eq!(console.input(), "");
        let lines: Vec<&str> = console.lines().map(|line| line.text.as_str()).collect();
        assert!(lines.contains(&"hi"), "{lines:?}");
        assert!(
            !lines.iter().any(|line| line.contains("no command hi here")),
            "{lines:?}"
        );
    }

    #[test]
    fn closed_console_passes_keys_and_f8_opens_and_blocks() {
        let mut console = Console::new();
        let edges = [edge(0x41, true), edge(0x41, false)];
        let texts = ["a".to_string(), String::new()];
        let tick = process_console_keys(&mut console, &edges, &texts, Mods::default());
        assert!(!tick.block);
        assert_eq!(tick.pass.len(), 2);
        assert!(tick.commands.is_empty());
        assert!(!console.is_open());

        let f8 = [edge(VK_F8, true)];
        let tick = process_console_keys(&mut console, &f8, &[String::new()], Mods::default());
        assert!(tick.block);
        assert!(tick.pass.is_empty());
        assert!(console.is_open());

        let f8_up = [edge(VK_F8, false)];
        let tick = process_console_keys(&mut console, &f8_up, &[String::new()], Mods::default());
        assert!(tick.block);
        assert!(tick.pass.is_empty());
        assert!(console.is_open());

        let tick = process_console_keys(&mut console, &f8, &[String::new()], Mods::default());
        assert!(tick.block);
        assert!(!console.is_open());
    }

    #[test]
    fn open_console_captures_typing_and_submits_commands() {
        let mut console = Console::new();
        console.open();
        let edges = [edge(0x48, true), edge(0x49, true), edge(VK_RETURN, true)];
        let texts = ["h".to_string(), "i".to_string(), "\r".into()];
        let tick = process_console_keys(&mut console, &edges, &texts, Mods::default());
        assert!(tick.block);
        assert!(tick.pass.is_empty());
        assert!(tick.commands.is_empty());
        assert!(console.is_open());
        assert_eq!(console.input(), "");
        let lines: Vec<&str> = console.lines().map(|line| line.text.as_str()).collect();
        assert!(lines.contains(&"hi"));
        assert!(
            lines.contains(&"no command hi here: help lists them"),
            "{lines:?}"
        );
        let tick = process_console_keys(
            &mut console,
            &[edge(VK_ESCAPE, true)],
            &[String::new()],
            Mods::default(),
        );
        assert!(tick.block);
        assert!(tick.pass.is_empty());
        assert!(!console.is_open());
    }

    #[test]
    fn open_console_handles_editing_ctrl_l_history_and_page_keys() {
        let mut console = Console::new();
        console.open();
        for i in 0..40 {
            console.log(&format!("log {i}"));
        }
        let tick = process_console_keys(
            &mut console,
            &[edge(VK_PRIOR, true)],
            &[String::new()],
            Mods::default(),
        );
        assert!(tick.block);
        assert_eq!(console.scroll(), 10);
        process_console_keys(
            &mut console,
            &[edge(VK_NEXT, true)],
            &[String::new()],
            Mods::default(),
        );
        assert_eq!(console.scroll(), 0);

        let keys = [
            edge(0x41, true),
            edge(VK_LEFT, true),
            edge(VK_BACK, true),
            edge(VK_DELETE, true),
        ];
        let texts = ["a".to_string(), String::new(), String::new(), String::new()];
        process_console_keys(&mut console, &keys, &texts, Mods::default());
        assert_eq!(console.input(), "");

        process_console_keys(
            &mut console,
            &[edge(0x41, true)],
            &["a".to_string()],
            Mods::default(),
        );
        process_console_keys(
            &mut console,
            &[edge(VK_RETURN, true)],
            &[String::new()],
            Mods::default(),
        );
        process_console_keys(
            &mut console,
            &[edge(VK_UP, true)],
            &[String::new()],
            Mods::default(),
        );
        assert_eq!(console.input(), "a");

        let ctrl_edges = [edge(0x4C, true), edge(0x41, true), edge(VK_ESCAPE, true)];
        let ctrl_texts = ["\u{c}".to_string(), "\u{1}".to_string(), String::new()];
        let tick = process_console_keys(&mut console, &ctrl_edges, &ctrl_texts, ctrl_mods());
        assert!(tick.block);
        assert!(!console.is_open());
        assert!(console.lines().next().is_none());
    }

    #[test]
    fn open_console_swallows_pad_and_function_keys_without_inserting() {
        let mut console = Console::new();
        console.open();
        console.insert_str("ab");
        let edges = [
            edge(0xC3, true),
            edge(0x25, true),
            edge(VK_DELETE, true),
            edge(VK_HOME, true),
            edge(0x2D, true),
            edge(VK_TAB, true),
        ];
        let texts = [
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            "\t".into(),
            "\t".into(),
        ];
        let tick = process_console_keys(&mut console, &edges, &texts, Mods::default());
        assert!(tick.block);
        assert!(tick.pass.is_empty());
        assert_eq!(console.input(), "a");
        assert_eq!(console.cursor(), 0);
        let tick = process_console_keys(
            &mut console,
            &[edge(0x41, true)],
            &["A".to_string()],
            Mods::default(),
        );
        assert!(tick.block);
        assert!(tick.pass.is_empty());
        assert_eq!(console.input(), "Aa");
        assert_eq!(console.cursor(), 1);
    }

    #[test]
    fn alt_and_ctrl_text_never_reaches_the_console_input() {
        let mut console = Console::new();
        console.open();
        let mut alt_edge = edge(0x41, true);
        alt_edge.alt = true;
        process_console_keys(&mut console, &[alt_edge], &["a".to_string()], Mods::default());
        process_console_keys(
            &mut console,
            &[edge(0x41, true)],
            &["\u{1}".to_string()],
            ctrl_mods(),
        );
        assert_eq!(console.input(), "");
    }

    #[test]
    fn commands_help_clear_filter_say_and_unknown() {
        let mut console = Console::new();
        console.open();
        console.log("existing");
        assert_eq!(console.run_line("   "), None);
        assert_eq!(console.line_count(), 1);
        console.run_line("help");
        let lines: Vec<vimp_present::ConsoleLine> = console.lines().cloned().collect();
        assert_eq!(
            lines[1].text,
            "Console: help clear filter cmdlist say quit"
        );
        assert_eq!(lines[1].kind, ConsoleKind::Output);
        console.run_line("HELP plugin");
        let last = console.lines().next_back().unwrap();
        assert_eq!(last.text, "no command plugin here: help lists them");
        assert_eq!(last.kind, ConsoleKind::Warning);
        console.run_line("warp 9");
        let last = console.lines().next_back().unwrap();
        assert_eq!(last.text, "no command warp here: help lists them");
        console.run_line("say hello world");
        assert_eq!(
            console.run_line("say hi"),
            Some(ConsoleCommand::Say("hi".into()))
        );
        console.run_line("say");
        assert_eq!(console.lines().next_back().unwrap().text, "say <text>");
        assert_eq!(console.run_line("/quit"), Some(ConsoleCommand::Quit));
        console.run_line("clear");
        assert!(console.lines().next().is_none());
    }

    #[test]
    fn feed_logs_drains_new_lines_once_with_levels() {
        let mut console = Console::new();
        let cursor = AtomicU64::new(crate::log::since(0).1);
        crate::log::write(Level::Warn, format_args!("warn {}", 7));
        crate::log::write(Level::Error, format_args!("bad {}", 9));
        crate::log::write(Level::Info, format_args!("script error: boom {}", 3));
        crate::log::write(Level::Info, format_args!("phone: cannot keep the key"));
        crate::log::write(Level::Info, format_args!("plain info {}", 5));
        feed_logs(&mut console, &cursor);
        let lines: Vec<&vimp_present::ConsoleLine> = console.lines().collect();
        let find = |needle: &str| {
            lines
                .iter()
                .find(|line| line.text.contains(needle))
                .unwrap_or_else(|| panic!("missing {needle}"))
        };
        assert_eq!(find("warn 7").kind, ConsoleKind::Warning);
        assert_eq!(find("bad 9").kind, ConsoleKind::Error);
        assert_eq!(find("script error: boom 3").kind, ConsoleKind::Error);
        assert_eq!(find("cannot keep the key").kind, ConsoleKind::Warning);
        assert_eq!(find("plain info 5").kind, ConsoleKind::Log);
        assert!(find("plain info 5").stamp.is_some());
        assert_eq!(find("plain info 5").text, "plain info 5");
        let count = lines.len();
        feed_logs(&mut console, &cursor);
        assert_eq!(console.line_count(), count);
    }

    fn scene_texts(scene: &vimp_present::Scene) -> Vec<&str> {
        scene
            .items()
            .iter()
            .filter_map(|item| match item {
                vimp_present::Item::Text(run) => Some(run.text.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn client_scene_draws_join_screen_and_suppresses_badge_until_it_closes() {
        let viewport = Viewport::new(1600, 900, 1.0);
        let mut client = ClientShell::offline(
            RuntimeConfig::new("Ana"),
            Box::new(ApproxMetrics),
            Box::new(MemoryClipboard::default()),
        );
        client.server = "Vice Beach".into();
        let welcome = vimp_proto::Msg::welcome_with_session(5, 20, 5000, client.link.runtime().session());
        assert!(client.link.runtime_mut().on_datagram(&welcome, 100));
        assert!(client.update_join(100));
        client.ui.set_link(1);
        let scene = compose_client_scene(viewport, &[], &[], &mut client, 60, false, 100);
        let texts = scene_texts(&scene);
        for expected in ["ENTERING WORLD", "Almost there...", "Handshake complete", "Vice Beach", "Ana"] {
            assert!(texts.contains(&expected), "missing {expected:?} in {texts:?}");
        }
        assert!(!texts.contains(&"0 ms"), "{texts:?}");
        assert!(hud_visible(&client, 100));

        assert!(!client.update_join(900));
        let scene = compose_client_scene(viewport, &[], &[], &mut client, 60, false, 900);
        let texts = scene_texts(&scene);
        for expected in ["Vice Beach", "Ana", "0 ms"] {
            assert!(texts.contains(&expected), "missing {expected:?} in {texts:?}");
        }
        assert!(!texts.contains(&"ENTERING WORLD"), "{texts:?}");
        assert!(!texts.contains(&"Almost there..."), "{texts:?}");
    }

    #[test]
    fn client_scene_draws_lost_box_and_refused_join_screen() {
        let viewport = Viewport::new(1600, 900, 1.0);
        let mut client = ClientShell::offline(
            RuntimeConfig::new("Ana"),
            Box::new(ApproxMetrics),
            Box::new(MemoryClipboard::default()),
        );
        client.server = "Vice Beach".into();
        let welcome = vimp_proto::Msg::welcome_with_session(5, 20, 5000, client.link.runtime().session());
        assert!(client.link.runtime_mut().on_datagram(&welcome, 100));
        let _ = client.link.runtime_mut().tick(3100, None);
        client.ui.set_link(1);
        let scene = compose_client_scene(viewport, &[], &[], &mut client, 60, false, 3100);
        let texts = scene_texts(&scene);
        for expected in ["CONNECTION LOST", "No answer from Vice Beach. Disconnecting in 15 s unless it comes back."] {
            assert!(texts.contains(&expected), "missing {expected:?} in {texts:?}");
        }
        assert!(hud_visible(&client, 3100));

        let _ = client.link.runtime_mut().tick(18100, None);
        let scene = compose_client_scene(viewport, &[], &[], &mut client, 60, false, 18100);
        let texts = scene_texts(&scene);
        for expected in ["DISCONNECTED", "Vice Beach stopped answering. Join again from the launcher."] {
            assert!(texts.contains(&expected), "missing {expected:?} in {texts:?}");
        }

        let mut refused = ClientShell::offline(
            RuntimeConfig::new("Ana"),
            Box::new(ApproxMetrics),
            Box::new(MemoryClipboard::default()),
        );
        refused.server = "Vice Beach".into();
        let refuse = vimp_proto::Msg::refuse_with_text("Update VI:MP", "This server runs a newer VI:MP.");
        assert!(refused.link.runtime_mut().on_datagram(&refuse, 100));
        assert!(refused.update_join(100));
        refused.ui.set_link(3);
        let scene = compose_client_scene(viewport, &[], &[], &mut refused, 60, false, 100);
        let texts = scene_texts(&scene);
        for expected in ["CONNECTION REFUSED", "This server runs a newer VI:MP."] {
            assert!(texts.contains(&expected), "missing {expected:?} in {texts:?}");
        }
        assert!(!texts.iter().any(|t| t.starts_with("Refused:")), "{texts:?}");
    }

    #[test]
    fn client_scene_draws_list_tags_and_gates_on_server_ui_and_pause() {
        use crate::client::HudFrame;
        use vimp_ui::{Cam, HudRemote, ListRow, Projection, TagView};

        let viewport = Viewport::new(1920, 1080, 1.0);
        let mut client = ClientShell::offline(
            RuntimeConfig::new("Ana"),
            Box::new(ApproxMetrics),
            Box::new(MemoryClipboard::default()),
        );
        client.server = "Vice Beach".into();
        let session = client.link.runtime().session();
        let welcome = vimp_proto::Msg::welcome_with_session(5, 20, 5000, session);
        assert!(client.link.runtime_mut().on_datagram(&welcome, 100));
        client.link.runtime_mut().set_sent_health(Some(0x0000_0032));
        client.ui.set_link(1);
        client.ui.now = 1000;
        let remote = HudRemote {
            id: 9,
            name: "Ben".into(),
            kind: vimp_proto::ENTITY_PLAYER,
            spawned: true,
            pos: [0.0, 10.0, 0.0],
            have_health: true,
            health: 80,
            weapon: 0x99,
            ..HudRemote::default()
        };
        client.hud = HudFrame {
            me_valid: true,
            me_pos: [0.0; 3],
            cam: Cam::default(),
            projection: Projection::default(),
            me_talking: false,
            remotes: vec![remote],
            rows: vec![ListRow { id: 9, name: "Ben".into(), dist: 10.0, near: true }],
            extra_tags: vec![TagView { name: "AK".into(), ..TagView::default() }],
        };
        let can_see = |scene: &vimp_present::Scene, needle: &str| scene_texts(scene).iter().any(|t| t.contains(needle));

        let scene = compose_client_scene(viewport, &[], &[], &mut client, 60, false, 1000);
        let texts = scene_texts(&scene);
        for expected in ["PLAYERS", "Ben", "1 NEAR", "F3", "ARMED", "AK", "Vice Beach"] {
            assert!(texts.iter().any(|t| t == &expected || t.contains(expected)), "missing {expected:?} in {texts:?}");
        }
        assert!(texts.iter().any(|t| t.contains("10 m")), "{texts:?}");
        assert!(texts.contains(&"Ana"), "{texts:?}");
        assert!(hud_visible(&client, 1000));

        let players_off = vimp_proto::Msg::Rel {
            seq: 1,
            item: vimp_proto::Item::Blob {
                kind: vimp_proto::blob::KIND_CONVAR,
                more: false,
                data: vimp_proto::blob::convar("vimp_ui_players", "off"),
            },
        }
        .encode();
        assert!(client.link.runtime_mut().on_datagram(&players_off, 101));
        let scene = compose_client_scene(viewport, &[], &[], &mut client, 60, false, 1001);
        assert!(!can_see(&scene, "PLAYERS"), "{:?}", scene_texts(&scene));
        assert!(can_see(&scene, "ARMED"));
        assert!(can_see(&scene, "AK"));

        let tags_off = vimp_proto::Msg::Rel {
            seq: 2,
            item: vimp_proto::Item::Blob {
                kind: vimp_proto::blob::KIND_CONVAR,
                more: false,
                data: vimp_proto::blob::convar("vimp_ui_tags", "off"),
            },
        }
        .encode();
        assert!(client.link.runtime_mut().on_datagram(&tags_off, 102));
        let scene = compose_client_scene(viewport, &[], &[], &mut client, 60, false, 1002);
        assert!(!can_see(&scene, "ARMED"), "{:?}", scene_texts(&scene));
        assert!(!scene_texts(&scene).contains(&"Ben"), "{:?}", scene_texts(&scene));
        assert!(can_see(&scene, "AK"));

        let ui_on = vimp_proto::Msg::Rel {
            seq: 3,
            item: vimp_proto::Item::Blob {
                kind: vimp_proto::blob::KIND_CONVAR,
                more: false,
                data: vimp_proto::blob::convar("vimp_ui_players", "on"),
            },
        }
        .encode();
        assert!(client.link.runtime_mut().on_datagram(&ui_on, 103));
        let ui_tags_on = vimp_proto::Msg::Rel {
            seq: 4,
            item: vimp_proto::Item::Blob {
                kind: vimp_proto::blob::KIND_CONVAR,
                more: false,
                data: vimp_proto::blob::convar("vimp_ui_tags", "on"),
            },
        }
        .encode();
        assert!(client.link.runtime_mut().on_datagram(&ui_tags_on, 104));
        client.ui.list_shown = false;
        let scene = compose_client_scene(viewport, &[], &[], &mut client, 60, false, 1004);
        let texts = scene_texts(&scene);
        assert!(!texts.iter().any(|t| t.contains("PLAYERS")), "{texts:?}");
        assert!(texts.iter().any(|t| t.contains("ARMED")), "{texts:?}");
        assert!(texts.iter().any(|t| t.contains("AK")), "{texts:?}");

        client.ui.list_shown = true;
        client.ui.pause_hud = true;
        let scene = compose_client_scene(viewport, &[], &[], &mut client, 60, false, 1005);
        assert!(scene.is_empty(), "{:?}", scene_texts(&scene));
        client.ui.pause_hud = false;
        client.ui.loadscreen = true;
        let scene = compose_client_scene(viewport, &[], &[], &mut client, 60, false, 1006);
        assert!(!can_see(&scene, "Vice Beach"), "{:?}", scene_texts(&scene));
        assert!(can_see(&scene, "ARMED"));
    }

    #[test]
    fn hud_stays_hidden_offline_and_shows_for_join_lost_and_badge() {
        let mut client = ClientShell::offline(
            RuntimeConfig::new("Ana"),
            Box::new(ApproxMetrics),
            Box::new(MemoryClipboard::default()),
        );
        client.ui.set_link(5);
        assert!(!hud_visible(&client, 0));
        client.ui.set_link(1);
        assert!(hud_visible(&client, 0));
        client.ui.set_link(5);
        assert!(!hud_visible(&client, 0));
        client.server = "Vice Beach".into();
        let welcome = vimp_proto::Msg::welcome_with_session(5, 20, 5000, client.link.runtime().session());
        assert!(client.link.runtime_mut().on_datagram(&welcome, 100));
        let _ = client.link.runtime_mut().tick(3100, None);
        assert!(client.link.runtime().lost_box(3100).is_some());
        assert!(hud_visible(&client, 3100));

        let mut joining = ClientShell::offline(
            RuntimeConfig::new("Ana"),
            Box::new(ApproxMetrics),
            Box::new(MemoryClipboard::default()),
        );
        joining.ui.set_link(5);
        assert!(!hud_visible(&joining, 0));
        let welcome = vimp_proto::Msg::welcome_with_session(5, 20, 5000, joining.link.runtime().session());
        assert!(joining.link.runtime_mut().on_datagram(&welcome, 100));
        assert!(joining.update_join(100));
        assert!(hud_visible(&joining, 100));
    }

    #[test]
    fn host_console_keys_use_the_configured_toggle_key() {
        let mut console = Console::new();
        let (tick, submits) = process_console_keys_host_key(
            &mut console,
            &[edge(0x70, true)],
            &[String::new()],
            Mods::default(),
            0x70,
        );
        assert!(console.is_open());
        assert!(tick.block);
        assert!(tick.pass.is_empty());
        assert!(submits.is_empty());
        let (tick, _) = process_console_keys_host_key(
            &mut console,
            &[edge(VK_F8, true)],
            &[String::new()],
            Mods::default(),
            0x70,
        );
        assert!(console.is_open());
        assert!(tick.block);
        let (tick, _) = process_console_keys_host_key(
            &mut console,
            &[edge(0x70, true)],
            &[String::new()],
            Mods::default(),
            0x70,
        );
        assert!(!console.is_open());
        assert!(tick.block);
    }

    #[test]
    fn offline_scene_draws_the_offline_badge_notices_menu_and_console() {
        let viewport = Viewport::new(1600, 900, 1.0);
        let mut client = ClientShell::offline(
            RuntimeConfig::new("Ana"),
            Box::new(ApproxMetrics),
            Box::new(MemoryClipboard::default()),
        );
        client.ui.set_link(5);
        assert!(!hud_visible(&client, 0));
        client.lobby.on = true;
        client.lobby.read_at = 100;
        client.ui.now = 0;
        client.ui.notice("Servers", "vimp.exe did not start", client.ui.theme.danger);
        client.ui.now = 100;
        client.menu.open(2, 100, &mut client.lobby);
        client.console.open();
        assert!(hud_visible(&client, 100));
        let scene = compose_client_scene(viewport, &[], &[], &mut client, 60, false, 100);
        let texts = scene_texts(&scene);
        assert!(
            texts
                .iter()
                .any(|t| t.contains("Offline") && t.contains("F2") && t.contains("servers")),
            "{texts:?}"
        );
        assert!(texts.contains(&"Ana"), "{texts:?}");
        assert!(texts.iter().any(|t| t.contains("0.3.8-beta.2")), "{texts:?}");
        assert!(texts.contains(&"vimp.exe did not start"), "{texts:?}");
        assert!(texts.contains(&"SERVERS"), "{texts:?}");
        assert!(texts.contains(&"REFRESH"), "{texts:?}");
        assert!(texts.contains(&"CONSOLE"), "{texts:?}");
    }
}
