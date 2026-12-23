use std::collections::BTreeMap;

use vimp_ui::draw::{DrawList, DrawOp, Painter, Viewport};
use vimp_ui::palette::{Align, Color, Font, TextStyle, Theme, AQUA, DANGER, FLAMINGO, OK, SAND, SUNSET, WARN};
use vimp_ui::{
    chat_box, fps_badge, join_screen, logo_width, lost_box, meter_bar, mic_meter, voice_bars, voice_corner,
    ApproxMetrics, BadgeView, ChatHint, ChatKind, ChatLine, ChatView, JoinScreenView, LostView, RowView, TagView,
    UiState, VoiceView,
};

fn state(w: i32, h: i32, now: u64) -> UiState {
    let mut s = UiState::new();
    s.begin(w, h, now);
    s
}

fn texts(list: &DrawList) -> Vec<String> {
    list.ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn find_text(list: &DrawList, s: &str) -> Option<(f32, f32, i32, Font, Color, i32, bool)> {
    list.ops().iter().find_map(|op| match op {
        DrawOp::Text { text, x, y, px, font, color, tracking, shadow, .. } if text == s => {
            Some((*x, *y, *px, *font, *color, *tracking, *shadow))
        }
        _ => None,
    })
}

fn rects(list: &DrawList) -> Vec<(f32, f32, f32, f32, Color)> {
    list.ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::Rect { x, y, w, h, color } => Some((*x, *y, *w, *h, *color)),
            _ => None,
        })
        .collect()
}

fn painter<'a>(list: &'a mut DrawList, theme: &'a Theme, now: u64, metrics: &'a dyn vimp_ui::Metrics) -> Painter<'a> {
    Painter::new(list, theme, now, metrics)
}

#[test]
fn viewport_clamps_and_scales_design_units() {
    let small = Viewport::new(100, 100, 1.0);
    assert_eq!(small.width, 320);
    assert_eq!(small.height, 200);
    assert_eq!(small.u(24.0), 4.0);
    let full = Viewport::new(1920, 1080, 1.0);
    assert_eq!(full.unit(), 1.0);
    assert_eq!(full.u(430.0), 430.0);
    let scaled = Viewport::new(1920, 1080, 1.5);
    assert_eq!(scaled.unit(), 1.5);
    assert_eq!(scaled.u(24.0), 36.0);
    let half = Viewport::new(1280, 720, 1.0);
    assert_eq!(half.u(27.0), 18.0);
}

#[test]
fn theme_palette_matches_design_and_supports_overrides() {
    let mut theme = Theme::default();
    assert_eq!(theme.night0, 0x0B0914);
    assert_eq!(theme.flamingo, FLAMINGO);
    assert_eq!(theme.aqua, AQUA);
    assert_eq!(theme.health_colour(0.9), OK);
    assert_eq!(theme.health_colour(0.5), WARN);
    assert_eq!(theme.health_colour(0.1), DANGER);
    assert_eq!(theme.ping_colour(40), OK);
    assert_eq!(theme.ping_colour(120), WARN);
    assert_eq!(theme.ping_colour(200), DANGER);
    assert_eq!(theme.name_colour(0), theme.aqua);
    assert_eq!(theme.name_colour(1), theme.sunset);
    assert_eq!(theme.name_colour(2), theme.flamingo);
    assert_eq!(theme.name_colour(3), theme.sun);
    assert_eq!(theme.name_colour(4), theme.aqua);
    assert!(theme.set_colour("aqua", 0x123456));
    assert_eq!(theme.aqua, 0x123456);
    assert!(!theme.set_colour("nope", 0xFFFFFF));
    let c = Color::rgba(0x112233, 0.5);
    assert_eq!((c.r, c.g, c.b, c.a), (0x11, 0x22, 0x33, 128));
    assert_eq!(Color::rgb(0xFF4F8B).a, 255);
    assert!(!Color::rgba(0xFFFFFF, 0.001).is_visible());
}

#[test]
fn primitives_emit_expected_geometry_and_skip_invisible() {
    let theme = Theme::default();
    let metrics = ApproxMetrics;
    let mut list = DrawList::new(Viewport::default());
    let mut p = painter(&mut list, &theme, 0, &metrics);
    p.rect(10.0, 20.0, 30.0, 40.0, 0x112233, 0.5);
    p.rect(0.0, 0.0, 10.0, 10.0, 0xFFFFFF, 0.001);
    p.rect(0.0, 0.0, 0.0, 10.0, 0xFFFFFF, 1.0);
    p.slant(10.0, 20.0, 100.0, 50.0, 0x445566, 1.0);
    p.plate(200.0, 20.0, 100.0, 50.0, 0x778899, 1.0);
    p.stripe(0.0, 100.0, 80.0, 10.0, 1.0);
    p.dot(50.0, 200.0, 10.0, 0xAABBCC, 1.0);
    let adv = p.text("Ana", 500.0, 40.0, TextStyle::new(20.0, Font::Bold, SAND).align(Align::Center));
    assert_eq!(list.ops().len(), 9, "ops {:?}", list.ops());
    match &list.ops()[0] {
        DrawOp::Rect { x, y, w, h, color } => {
            assert_eq!((*x, *y, *w, *h), (10.0, 20.0, 30.0, 40.0));
            assert_eq!((color.r, color.g, color.b, color.a), (0x11, 0x22, 0x33, 128));
        }
        other => panic!("unexpected {other:?}"),
    }
    match &list.ops()[1] {
        DrawOp::Quad { points, .. } => {
            assert_eq!(points[0], [21.0, 20.0]);
            assert_eq!(points[1], [110.0, 20.0]);
            assert_eq!(points[2], [99.0, 70.0]);
            assert_eq!(points[3], [10.0, 70.0]);
        }
        other => panic!("unexpected {other:?}"),
    }
    match &list.ops()[2] {
        DrawOp::Rect { x, y, w, h, .. } => assert_eq!((*x, *y, *w, *h), (200.0, 20.0, 89.0, 50.0)),
        other => panic!("unexpected {other:?}"),
    }
    match &list.ops()[3] {
        DrawOp::Triangle { points, .. } => {
            assert_eq!(points, &[[289.0, 20.0], [300.0, 20.0], [289.0, 70.0]]);
        }
        other => panic!("unexpected {other:?}"),
    }
    let stripe_colors: Vec<Color> = list.ops()[4..7]
        .iter()
        .map(|op| match op {
            DrawOp::Quad { color, .. } => *color,
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    assert_eq!(stripe_colors[0].r, 0xFF);
    assert_eq!(stripe_colors[1].g, 0x9A);
    assert_eq!(stripe_colors[2].g, 0xD3);
    match &list.ops()[7] {
        DrawOp::Quad { points, .. } => {
            assert_eq!(points, &[[46.0, 195.0], [56.0, 195.0], [54.0, 205.0], [44.0, 205.0]]);
        }
        other => panic!("unexpected {other:?}"),
    }
    match &list.ops()[8] {
        DrawOp::Text { text, x, y, px, advance, .. } => {
            assert_eq!(text, "Ana");
            assert_eq!((*px, *y), (20, 40.0));
            assert_eq!(*x, (500.0 - adv / 2.0).round());
            assert_eq!(*advance, adv);
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn tag_draws_plate_health_state_distance_and_flags() {
    let metrics = ApproxMetrics;
    let theme = Theme::default();
    let s = state(1920, 1080, 0);
    let mut list = DrawList::new(s.view);
    let view = TagView {
        name: "Ana".into(),
        state: "armed".into(),
        accent: SUNSET,
        health: 0.5,
        dist: 12.0,
        sx: 960.0,
        sy: 600.0,
        ..TagView::default()
    };
    s.draw_tag(&mut list, &view);
    assert_eq!(find_text(&list, "Ana").unwrap().2, 26);
    let (_, _, px, _, _, _, shadow) = find_text(&list, "ARMED").unwrap();
    assert_eq!(px, 16);
    assert!(!shadow);
    assert!(find_text(&list, " · ").is_some());
    assert!(find_text(&list, "12 m").is_some());
    let plate_rects: Vec<_> = rects(&list).into_iter().filter(|r| r.4 == Color::rgba(theme.night0, 0.78)).collect();
    assert!(!plate_rects.is_empty());
    let max_bottom = list
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::Rect { y, h, .. } => Some(y + h),
            _ => None,
        })
        .fold(0.0f32, f32::max);
    assert!(max_bottom <= 600.5, "bottom {max_bottom}");
    let health_fill = rects(&list)
        .into_iter()
        .find(|r| r.4 == Color::rgba(theme.health_colour(0.5), 1.0))
        .expect("health fill");
    let bg = rects(&list)
        .into_iter()
        .find(|r| r.4 == Color::rgba(0xFFFFFF, 0.24))
        .expect("health background");
    assert!((health_fill.2 - (bg.2 * 0.5).round()).abs() <= 1.0);

    let mut other = UiState::new();
    other.begin(1920, 1080, 0);
    let down = TagView { state: "down".into(), accent: DANGER, down: true, health: 0.0, ..view.clone() };
    let mut dl = DrawList::new(other.view);
    other.draw_tag(&mut dl, &down);
    assert_eq!(find_text(&dl, "Ana").unwrap().4, Color::rgb(theme.danger));
    assert_eq!(find_text(&dl, "DOWN").unwrap().4, Color::rgb(DANGER));

    let talking = TagView { talking: true, ..view.clone() };
    let mut dl = DrawList::new(other.view);
    other.draw_tag(&mut dl, &talking);
    assert!(dl.ops().iter().any(|op| matches!(op, DrawOp::Quad { color, .. } if *color == Color::rgb(theme.aqua))));
    assert!(rects(&dl).iter().any(|r| r.4 == Color::rgba(theme.aqua, 1.0)));

    let typing = TagView { typing: true, ..view };
    let mut dl = DrawList::new(other.view);
    other.draw_tag(&mut dl, &typing);
    assert!(dl.len() > list.len());
    assert!(rects(&dl).iter().any(|r| r.4 == Color::rgba(theme.night0, 0.78)));
    let _ = metrics;
}

#[test]
fn player_list_lays_out_panel_rows_columns_and_more_footer() {
    let s = state(1920, 1080, 0);
    let rows = vec![
        RowView {
            name: "Ana".into(),
            state: "driving".into(),
            colour: s.theme.ok,
            me: true,
            health: 0.8,
            dist: 12.0,
            ..RowView::default()
        },
        RowView { name: "Bob".into(), colour: s.theme.sun, away: true, ..RowView::default() },
    ];
    let mut list = DrawList::new(s.view);
    s.draw_player_list(&mut list, &rows, 0, "Players", "2 in server");
    match &list.ops()[0] {
        DrawOp::Rect { x, y, w, h, .. } => {
            assert_eq!((*x, *y, *w, *h), (1466.0, 40.0, 430.0, 120.0));
        }
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(find_text(&list, "Players").unwrap().3, Font::BlackIt);
    assert!(find_text(&list, "F3").is_some());
    assert!(find_text(&list, "2 IN SERVER").is_some());
    assert!(find_text(&list, "Ana").is_some());
    assert!(find_text(&list, "DRIVING").is_some());
    assert!(find_text(&list, "12 m").is_some());
    assert!(find_text(&list, "Bob").is_some());

    let mut dl = DrawList::new(s.view);
    s.draw_player_list(&mut dl, &rows, 2, "Players", "4 in server");
    match &dl.ops()[0] {
        DrawOp::Rect { h, .. } => assert_eq!(*h, 142.0),
        other => panic!("unexpected {other:?}"),
    }
    assert!(find_text(&dl, "AND 2 MORE").is_some());
    assert!(find_text(&dl, "4 IN SERVER").is_some());

    let mut empty = DrawList::new(s.view);
    s.draw_player_list(&mut empty, &[], 0, "Players", "");
    assert!(find_text(&empty, "Nobody near yet").is_some());

    let long = RowView { name: "A very very long player name that will not fit at all".into(), ..RowView::default() };
    let mut clipped = DrawList::new(s.view);
    s.draw_player_list(&mut clipped, &[long], 0, "Players", "");
    let name = texts(&clipped).into_iter().find(|t| t.ends_with('…')).expect("ellipsis name");
    assert!(name.starts_with("A very"));
    let measured = s.metrics().advance(name.trim_end_matches('…'), Font::Semi, 20, 0);
    assert!(measured > 0.0);
    assert!(name.chars().count() < 53);
}

#[test]
fn badge_renders_connected_joining_refused_offline_and_lift() {
    let mut s = state(1920, 1080, 0);
    let view = BadgeView {
        link: 1,
        server: "Vice City RP".into(),
        name: "Ana".into(),
        ping: 42,
        ver: "v0.3.8".into(),
        ..BadgeView::default()
    };
    let mut list = DrawList::new(s.view);
    s.draw_badge(&mut list, &view);
    let sand_plate = rects(&list)
        .into_iter()
        .find(|r| r.4 == Color::rgb(SAND) && r.1 == 1016.0 && r.0 == 24.0)
        .expect("logo block");
    assert_eq!(sand_plate.3, 40.0);
    let (mx, my, _, _, mcol, _, _) = find_text(&list, "Vice City RP").unwrap();
    assert_eq!(mcol, Color::rgb(SAND));
    assert!(mx > 24.0 && my > 1016.0 && my < 1056.0);
    assert_eq!(find_text(&list, "Ana").unwrap().4, Color::rgb(s.theme.mist));
    assert_eq!(find_text(&list, "42 ms").unwrap().4, Color::rgb(s.theme.ok));
    assert_eq!(find_text(&list, "v0.3.8").unwrap().4, Color::rgb(s.theme.mist));

    s.bottom_lift = 100.0;
    let mut lifted = DrawList::new(s.view);
    s.draw_badge(&mut lifted, &view);
    assert!(rects(&lifted).iter().any(|r| r.4 == Color::rgb(SAND) && r.1 == 916.0));
    s.bottom_lift = 0.0;

    let joining = BadgeView { link: 0, reason: "Queue position 2".into(), ..view.clone() };
    let mut dl = DrawList::new(s.view);
    s.draw_badge(&mut dl, &joining);
    assert!(find_text(&dl, "Connecting to Vice City RP").is_some());
    assert!(find_text(&dl, "Queue position 2").is_some());

    let refused = BadgeView { link: 3, reason: "Wrong password\nAsk an admin for it".into(), ..view.clone() };
    let mut dl = DrawList::new(s.view);
    s.draw_badge(&mut dl, &refused);
    assert!(find_text(&dl, "Refused by Vice City RP").is_some());
    assert!(find_text(&dl, "Wrong password").is_some());
    assert!(find_text(&dl, "Ask an admin for it").is_some());

    let offline = BadgeView { link: 5, reason: "official".into(), ..view.clone() };
    let mut dl = DrawList::new(s.view);
    s.draw_badge(&mut dl, &offline);
    assert!(find_text(&dl, "Offline · official servers").is_some());
    assert!(find_text(&dl, "Ana").is_some());

    let lost = BadgeView { link: 4, ..view };
    let mut dl = DrawList::new(s.view);
    s.draw_badge(&mut dl, &lost);
    assert!(find_text(&dl, "Disconnected from Vice City RP").is_some());
}

#[test]
fn notices_queue_keeps_five_fades_and_expires() {
    let mut s = state(1920, 1080, 0);
    for i in 0..6 {
        s.begin(1920, 1080, i * 100);
        s.notice(format!("P{i}"), format!("joined {i}"), AQUA);
    }
    assert_eq!(s.notices.len(), 5);
    assert_eq!(s.notices.front().unwrap().strong, "P1");
    s.begin(1920, 1080, 700);
    let mut list = DrawList::new(s.view);
    s.draw_notices(&mut list);
    let newest_y = find_text(&list, "P5").unwrap().1;
    let older_y = find_text(&list, "P4").unwrap().1;
    assert!(newest_y < older_y, "newest on top {newest_y} {older_y}");
    assert!((older_y - newest_y - 44.0).abs() < 0.1);
    let plate_newest = rects(&list).into_iter().find(|r| r.4 == Color::rgba(s.theme.night0, 0.84)).unwrap();
    assert_eq!(plate_newest.1, 40.0);
    let plate_older = rects(&list).into_iter().filter(|r| r.4.a > 0 && r.4.r == 0x0B).nth(1).unwrap();
    assert!(plate_older.4.a < plate_newest.4.a);

    s.begin(1920, 1080, 6100);
    s.prune_notices();
    assert!(s.notices.is_empty());
    let mut empty = DrawList::new(s.view);
    s.draw_notices(&mut empty);
    assert!(empty.is_empty());

    let mut fade = state(1920, 1080, 0);
    fade.notice("Ana", "is near", SAND);
    fade.begin(1920, 1080, 4800);
    let mut dl = DrawList::new(fade.view);
    fade.draw_notices(&mut dl);
    let era = rects(&dl).into_iter().find(|r| r.4.r == 0x0B).unwrap();
    assert!((i32::from(era.4.a) - 107).abs() <= 1, "alpha {}", era.4.a);
}

#[test]
fn lost_box_counts_down_or_confirms_disconnect() {
    let s = state(1920, 1080, 0);
    let view = LostView::new("Vice City RP", 5, 0.5, false);
    let mut list = DrawList::new(s.view);
    lost_box(&mut painter(&mut list, &s.theme, 0, s.metrics()), &view);
    assert!(find_text(&list, "CONNECTION LOST").is_some());
    assert!(find_text(&list, "No answer from Vice City RP. Disconnecting in 5 s unless it comes back.").is_some());
    let danger_rects: Vec<_> = rects(&list).into_iter().filter(|r| r.4 == Color::rgb(s.theme.danger)).collect();
    assert_eq!(danger_rects.len(), 1, "countdown bar");
    assert!(list.ops().iter().any(|op| matches!(op, DrawOp::Quad { color, .. } if *color == Color::rgb(s.theme.danger))));
    let bar = danger_rects.iter().find(|r| r.3 == 5.0).expect("countdown bar");
    let track = rects(&list).into_iter().find(|r| r.4 == Color::rgba(s.theme.mist2, 0.6)).unwrap();
    assert!((bar.2 - (track.2 * 0.5).round()).abs() <= 1.0);

    let dropped = LostView::new("Vice City RP", 0, 0.0, true);
    let mut list = DrawList::new(s.view);
    lost_box(&mut painter(&mut list, &s.theme, 0, s.metrics()), &dropped);
    assert!(find_text(&list, "DISCONNECTED").is_some());
    assert!(find_text(&list, "Vice City RP stopped answering. Join again from the launcher.").is_some());
    assert!(rects(&list).iter().all(|r| r.3 != 5.0));
}

#[test]
fn join_screen_shows_progress_and_refusal_states() {
    let s = state(1920, 1080, 0);
    let mut view = JoinScreenView {
        phase: 0,
        server: "Vice City RP".into(),
        player: "Ana".into(),
        headline: String::new(),
        detail: "Waiting for resources".into(),
        progress: 0.5,
        resource_count: 3,
        log: vec!["connecting".into(), "loading".into()],
    };
    let mut list = DrawList::new(s.view);
    join_screen(&mut painter(&mut list, &s.theme, 0, s.metrics()), &view);
    for want in [
        "NETWORK",
        "CONNECTING",
        "Vice City RP",
        "Ana",
        "PROGRESS",
        "50%",
        "RESOURCES",
        "3",
        "STATUS",
        "Waiting for resources",
        "SESSION LOG",
        "loading",
    ] {
        assert!(find_text(&list, want).is_some(), "missing {want}");
    }
    assert!(rects(&list).iter().all(|r| r.0 >= 0.0 && r.1 >= 0.0 && r.0 + r.2 <= 1920.0 && r.1 + r.3 <= 1080.0));
    assert_eq!(rects(&list)[0].4, Color::rgba(s.theme.night0, 0.86));
    assert_eq!(rects(&list)[1].4, Color::rgba(s.theme.night0, 0.94));

    view.phase = 5;
    view.detail.clear();
    view.log.clear();
    let mut dl = DrawList::new(s.view);
    join_screen(&mut painter(&mut dl, &s.theme, 0, s.metrics()), &view);
    assert!(find_text(&dl, "REFUSED").is_some());
    assert!(find_text(&dl, "REASON").is_some());
    assert!(find_text(&dl, "The server refused the connection.").is_some());
    assert!(find_text(&dl, "PROGRESS").is_none());
    assert!(find_text(&dl, "Waiting for the server…").is_none());

    for (phase, label) in [(1u8, "QUEUE"), (2, "RESOURCES"), (4, "SPAWN")] {
        view.phase = phase;
        let mut dl = DrawList::new(s.view);
        join_screen(&mut painter(&mut dl, &s.theme, 0, s.metrics()), &view);
        assert!(find_text(&dl, label).is_some(), "phase {phase} missing {label}");
    }
}

#[test]
fn chat_lines_classify_and_cap_history() {
    let mut s = state(1920, 1080, 1000);
    let me = ChatLine::player("Ana", "/me waves", AQUA, 1000);
    assert_eq!(me.kind, ChatKind::Me);
    let system = ChatLine::player("", "server restarting", s.theme.mist2, 1000);
    assert_eq!(system.kind, ChatKind::System);
    let player = ChatLine::player("Bob", "hello there", SUNSET, 1000);
    assert_eq!(player.kind, ChatKind::Player);
    let note = ChatLine::note("HELP", "commands", AQUA, 1000);
    assert_eq!(note.kind, ChatKind::Note);
    assert_eq!(ChatLine::player("Ana", "/me   ", AQUA, 1000).kind, ChatKind::Player);
    assert_eq!(ChatLine::player("Ana", "/meep", AQUA, 1000).kind, ChatKind::Player);

    s.chat_push(ChatLine { stamp: "12:00".into(), ..player });
    s.chat_line_stamped("Ana", "/me waves", AQUA, "12:01");
    s.chat_note("HELP", "commands", AQUA);
    s.chat_line("", "server restarting", s.theme.mist2);
    for i in 0..205 {
        s.chat_line("Bob", format!("message {i}"), SUNSET);
    }
    assert_eq!(s.chat.len(), 200);
    assert_eq!(s.chat.front().unwrap().body, "message 5");
    assert_eq!(s.chat_line("Cara", "hi", SUNSET).name, "Cara");
}

#[test]
fn chat_box_draws_lines_entry_hints_and_fades_old_lines() {
    let metrics = ApproxMetrics;
    let theme = Theme::default();
    let mut lines = std::collections::VecDeque::new();
    lines.push_back(ChatLine { stamp: "12:00".into(), ..ChatLine::player("Bob", "hello there", SUNSET, 1000) });
    lines.push_back(ChatLine::player("Ana", "/me waves", AQUA, 1000));
    lines.push_back(ChatLine::note("HELP", "commands", AQUA, 1000));
    lines.push_back(ChatLine::player("", "server restarting", theme.mist2, 1000));
    let mut list = DrawList::new(Viewport::default());
    let view = ChatView::default();
    let mut entry_from = 0usize;
    chat_box(&mut painter(&mut list, &theme, 1000, &metrics), &lines, &view, 0.0, &mut entry_from);
    for want in ["Bob", "hello there", "* Ana", "waves", "HELP", "commands", "server restarting"] {
        assert!(find_text(&list, want).is_some() || texts(&list).iter().any(|t| t == want), "missing {want}");
    }
    assert!(find_text(&list, "Bob").is_some());
    assert!(find_text(&list, "* Ana").is_some());
    assert!(find_text(&list, "HELP").is_some());
    assert!(texts(&list).iter().any(|t| t == "hello there"));
    assert!(texts(&list).iter().any(|t| t == "server restarting"));

    let mut old = DrawList::new(Viewport::default());
    chat_box(&mut painter(&mut old, &theme, 15001, &metrics), &lines, &view, 0.0, &mut entry_from);
    assert!(old.is_empty(), "expired lines should not draw: {:?}", texts(&old));

    let typing = ChatView {
        typing: true,
        entry: "hello".into(),
        cur: 5,
        last_edit: 1000,
        ..ChatView::default()
    };
    let mut dl = DrawList::new(Viewport::default());
    chat_box(&mut painter(&mut dl, &theme, 1000, &metrics), &lines, &typing, 0.0, &mut entry_from);
    assert!(find_text(&dl, "SAY").is_some());
    assert_eq!(find_text(&dl, "SAY").unwrap().4, Color::rgb(theme.night0));
    assert!(find_text(&dl, "5/150").is_some());
    let entry_ops: Vec<_> = dl
        .ops()
        .iter()
        .filter(|op| matches!(op, DrawOp::Text { text, font: Font::Plain, .. } if text == "hello"))
        .collect();
    assert_eq!(entry_ops.len(), 2, "shadow and ink");
    let cursor = rects(&dl).into_iter().find(|r| r.2 == 2.0 && r.3 == 24.0 && r.4 == Color::rgb(theme.flamingo)).expect("cursor");
    assert_eq!(cursor.0, 150.0);

    let cmd = ChatView { entry: "/tp 1 2".into(), cur: 7, ..typing.clone() };
    let mut dl = DrawList::new(Viewport::default());
    chat_box(&mut painter(&mut dl, &theme, 1000, &metrics), &lines, &cmd, 0.0, &mut entry_from);
    assert!(find_text(&dl, "CMD").is_some());
    assert!(find_text(&dl, "7/150").is_some());
    assert!(rects(&dl).iter().any(|r| r.2 == 2.0 && r.3 == 24.0 && r.4 == Color::rgb(theme.aqua)));

    let hints = ChatView {
        typing: true,
        hints: vec![
            ChatHint { name: "tp".into(), args: "x y".into(), what: "teleport".into(), server: false },
            ChatHint { name: "help".into(), args: String::new(), what: "commands".into(), server: true },
        ],
        ..typing
    };
    let mut dl = DrawList::new(Viewport::default());
    chat_box(&mut painter(&mut dl, &theme, 1000, &metrics), &lines, &hints, 0.0, &mut entry_from);
    for want in ["/tp", "x y", "teleport", "/help", "commands", "SERVER"] {
        assert!(find_text(&dl, want).is_some(), "missing hint {want}");
    }
}

#[test]
fn fps_meter_and_voice_widgets() {
    let s = state(1920, 1080, 0);
    let mut list = DrawList::new(s.view);
    fps_badge(&mut painter(&mut list, &s.theme, 0, s.metrics()), 60);
    assert!(find_text(&list, "60").is_some());
    assert!(find_text(&list, "FPS").is_some());
    assert!(rects(&list).iter().any(|r| r.4 == Color::rgb(s.theme.ok) && r.2 == 3.0));
    let mut warn = DrawList::new(s.view);
    fps_badge(&mut painter(&mut warn, &s.theme, 0, s.metrics()), 35);
    assert!(rects(&warn).iter().any(|r| r.4 == Color::rgb(s.theme.warn) && r.2 == 3.0));
    let mut bad = DrawList::new(s.view);
    fps_badge(&mut painter(&mut bad, &s.theme, 0, s.metrics()), 20);
    assert!(rects(&bad).iter().any(|r| r.4 == Color::rgb(s.theme.danger) && r.2 == 3.0));

    let mut meter = DrawList::new(s.view);
    meter_bar(&mut painter(&mut meter, &s.theme, 0, s.metrics()), 10.0, 20.0, 90.0, 12.0, 0.5, 0.5, 1.0);
    let rs = rects(&meter);
    assert_eq!(rs.iter().filter(|r| r.4 == Color::rgb(s.theme.ok)).count(), 5);
    assert_eq!(rs.iter().filter(|r| r.4 == Color::rgba(0xFFFFFF, 0.14)).count(), 5);
    let mark = rs.iter().find(|r| r.4 == Color::rgb(s.theme.sand)).unwrap();
    assert_eq!((mark.0, mark.1, mark.2, mark.3), (54.0, 16.0, 2.0, 20.0));
    assert_eq!(mic_meter(0.0), 0.0);
    assert_eq!(mic_meter(1.0), 1.0);
    assert_eq!(mic_meter(0.001), 0.0);
    assert!((mic_meter(0.01) - (14.0 / 48.0)).abs() < 1e-4);

    let mut bars = DrawList::new(s.view);
    let w = voice_bars(&mut painter(&mut bars, &s.theme, 0, s.metrics()), 10.0, 50.0, 16.0, s.theme.aqua, 1.0, 3);
    assert!(w > 0.0);
    assert_eq!(rects(&bars).len(), 3);

    let voice = VoiceView {
        mic: 1,
        talking: true,
        level: 0.2,
        status: "HEARD BY 2".into(),
        status_colour: s.theme.ok,
        talkers: vec!["Bob".into(), "Cara".into()],
        ..VoiceView::default()
    };
    let mut dl = DrawList::new(s.view);
    voice_corner(&mut painter(&mut dl, &s.theme, 0, s.metrics()), &voice);
    assert!(find_text(&dl, "Bob").is_some());
    assert!(find_text(&dl, "Cara").is_some());
    let mut no_mic = VoiceView { mic: -1, ..VoiceView::default() };
    no_mic.warn = String::new();
    let mut dl = DrawList::new(s.view);
    voice_corner(&mut painter(&mut dl, &s.theme, 0, s.metrics()), &no_mic);
    assert!(find_text(&dl, "NO MICROPHONE").is_some());
}

#[test]
fn ui_state_tracks_roster_settings_theme_and_logo_width() {
    let mut s = UiState::new();
    assert_eq!(s.settings.list_key, "F3");
    assert_eq!(s.settings.tag_range, 150.0);
    s.settings.scale = 9.0;
    s.settings.validate();
    assert_eq!(s.settings.scale, 1.0);
    s.settings.tag_range = f32::NAN;
    s.settings.validate();
    assert_eq!(s.settings.tag_range, 150.0);
    assert!(s.set_theme_colour("aqua", 0x27D3C3));
    assert!(!s.set_theme_colour("bogus", 0));
    let mut roster = BTreeMap::new();
    roster.insert(1u16, "Ana".to_string());
    s.set_roster(roster);
    assert!(s.roster_on);
    assert_eq!(s.roster.len(), 1);
    s.roster_reset();
    assert!(!s.roster_on);
    assert!(s.roster.is_empty());
    s.begin(1280, 720, 123);
    assert_eq!(s.view.width, 1280);
    assert_eq!(s.view.height, 720);
    assert_eq!(s.now, 123);
    let mut list = DrawList::new(Viewport::default());
    let lw = logo_width(&painter(&mut list, &s.theme, 0, s.metrics()), 20.0);
    assert!(lw > 40.0 && lw < 80.0, "logo width {lw}");
    let _ = TextStyle::new(10.0, Font::Semi, SAND);
}
