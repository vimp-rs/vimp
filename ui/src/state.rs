use std::collections::{BTreeMap, VecDeque};

use crate::draw::{DrawList, Painter, Viewport};
use crate::metrics::{ApproxMetrics, Metrics};
use crate::palette::Theme;
use crate::resmon::{resmon_panel, ResmonView};
use crate::widgets::{
    badge, chat_box, fps_badge, join_screen, lost_box, notices, player_list, tag, voice_corner, BadgeView,
    ChatLine, ChatView, JoinScreenView, LostView, Notice, RowView, TagView, VoiceView, CHAT_KEPT, NOTICE_MS,
};

#[derive(Clone, Debug)]
pub struct UiSettings {
    pub list_key: String,
    pub list_key_vk: i32,
    pub tag_range: f32,
    pub tag_height: f32,
    pub scale: f32,
    pub chat_lines: i32,
    pub chat_lines_typing: i32,
}

impl Default for UiSettings {
    fn default() -> Self {
        UiSettings {
            list_key: "F3".to_string(),
            list_key_vk: 0x72,
            tag_range: 150.0,
            tag_height: 1.0,
            scale: 1.0,
            chat_lines: 7,
            chat_lines_typing: 12,
        }
    }
}

impl UiSettings {
    pub fn validate(&mut self) {
        if !(0.5..=3.0).contains(&self.scale) {
            self.scale = 1.0;
        }
        if self.tag_range <= 0.0 || !self.tag_range.is_finite() {
            self.tag_range = 150.0;
        }
        if self.tag_height <= 0.0 || !self.tag_height.is_finite() {
            self.tag_height = 1.0;
        }
        if self.list_key_vk < 1 || self.list_key_vk > 255 {
            self.list_key_vk = 0x72;
        }
        if self.chat_lines < 1 {
            self.chat_lines = 1;
        }
        if self.chat_lines_typing < 1 {
            self.chat_lines_typing = 1;
        }
    }
}

pub struct UiState {
    pub settings: UiSettings,
    pub theme: Theme,
    pub view: Viewport,
    pub now: u64,
    pub list_shown: bool,
    pub max_health: i32,
    pub sent_health: Option<i32>,
    pub pause_hud: bool,
    pub loadscreen: bool,
    pub roster: BTreeMap<u16, String>,
    pub roster_on: bool,
    pub link: i32,
    pub link_since: u64,
    pub notices: VecDeque<Notice>,
    pub chat: VecDeque<ChatLine>,
    pub bottom_lift: f32,
    pub entry_from: usize,
    metrics: Box<dyn Metrics + Send + Sync>,
}

impl Default for UiState {
    fn default() -> Self {
        UiState {
            settings: UiSettings::default(),
            theme: Theme::default(),
            view: Viewport::default(),
            now: 0,
            list_shown: true,
            max_health: 100,
            sent_health: None,
            pause_hud: false,
            loadscreen: false,
            roster: BTreeMap::new(),
            roster_on: false,
            link: 0,
            link_since: 0,
            notices: VecDeque::new(),
            chat: VecDeque::new(),
            bottom_lift: 0.0,
            entry_from: 0,
            metrics: Box::new(ApproxMetrics),
        }
    }
}

impl UiState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_metrics(metrics: Box<dyn Metrics + Send + Sync>) -> Self {
        UiState { metrics, ..Default::default() }
    }

    pub fn metrics(&self) -> &dyn Metrics {
        self.metrics.as_ref()
    }

    pub fn begin(&mut self, width: i32, height: i32, now: u64) {
        let scale = self.settings.scale;
        self.begin_scaled(width, height, scale, now);
    }

    pub fn begin_scaled(&mut self, width: i32, height: i32, scale: f32, now: u64) {
        self.view = Viewport::new(width, height, scale);
        self.now = now;
    }

    pub fn set_theme_colour(&mut self, name: &str, rgb: u32) -> bool {
        self.theme.set_colour(name, rgb)
    }

    pub fn set_link(&mut self, link: i32) {
        if link != self.link {
            self.link = link;
            self.link_since = self.now;
        }
    }

    pub fn notice(&mut self, strong: impl Into<String>, rest: impl Into<String>, colour: u32) {
        if self.notices.len() >= 5 {
            self.notices.pop_front();
        }
        self.notices.push_back(Notice { strong: strong.into(), rest: rest.into(), colour, born: self.now });
    }

    pub fn prune_notices(&mut self) {
        while let Some(front) = self.notices.front() {
            if self.now.saturating_sub(front.born) > NOTICE_MS {
                self.notices.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn set_roster(&mut self, roster: BTreeMap<u16, String>) {
        self.roster = roster;
        self.roster_on = true;
    }

    pub fn roster_reset(&mut self) {
        self.roster.clear();
        self.roster_on = false;
    }

    pub fn chat_push(&mut self, mut line: ChatLine) {
        while self.chat.len() >= CHAT_KEPT {
            self.chat.pop_front();
        }
        if line.stamp.is_empty() {
            line.stamp = String::new();
        }
        self.chat.push_back(line);
    }

    pub fn chat_line(&mut self, name: impl Into<String>, body: impl Into<String>, colour: u32) -> &ChatLine {
        let line = ChatLine::player(name, body, colour, self.now);
        self.chat_push(line);
        self.chat.back().unwrap()
    }

    pub fn chat_line_stamped(
        &mut self,
        name: impl Into<String>,
        body: impl Into<String>,
        colour: u32,
        stamp: impl Into<String>,
    ) {
        let mut line = ChatLine::player(name, body, colour, self.now);
        line.stamp = stamp.into();
        self.chat_push(line);
    }

    pub fn chat_note(&mut self, tag: impl Into<String>, body: impl Into<String>, colour: u32) {
        let line = ChatLine::note(tag, body, colour, self.now);
        self.chat_push(line);
    }

    pub fn roster_summary(&self, ids: &[u16], in_range: &[u16], _more: usize) -> String {
        crate::hud::roster_summary(self.roster_on, ids.len(), in_range.len())
    }

    pub fn toggle_player_list(&mut self) {
        self.list_shown = !self.list_shown;
    }

    fn painter<'a>(&'a self, list: &'a mut DrawList) -> Painter<'a> {
        list.viewport = self.view;
        Painter::new(list, &self.theme, self.now, self.metrics.as_ref())
    }

    pub fn draw_tag(&self, list: &mut DrawList, view: &TagView) {
        let mut p = self.painter(list);
        tag(&mut p, view);
    }

    pub fn draw_player_list(
        &self,
        list: &mut DrawList,
        rows: &[RowView],
        more: usize,
        title: &str,
        summary: &str,
    ) {
        if !self.list_shown {
            return;
        }
        let key = self.settings.list_key.as_str();
        let mut p = self.painter(list);
        player_list(&mut p, rows, more, title, summary, key);
    }

    pub fn draw_join_screen(&self, list: &mut DrawList, view: &JoinScreenView) {
        let mut p = self.painter(list);
        join_screen(&mut p, view);
    }

    pub fn draw_badge(&self, list: &mut DrawList, view: &BadgeView) {
        let mut p = self.painter(list);
        badge(&mut p, view, self.bottom_lift);
    }

    pub fn draw_lost_box(&self, list: &mut DrawList, view: &LostView) {
        let mut p = self.painter(list);
        lost_box(&mut p, view);
    }

    pub fn draw_notices(&mut self, list: &mut DrawList) {
        self.prune_notices();
        let mut p = self.painter(list);
        notices(&mut p, &self.notices);
    }

    pub fn draw_chat(&mut self, list: &mut DrawList, view: &ChatView) {
        list.viewport = self.view;
        let mut p = Painter::new(list, &self.theme, self.now, self.metrics.as_ref());
        chat_box(&mut p, &self.chat, view, self.bottom_lift, &mut self.entry_from);
    }

    pub fn draw_fps(&self, list: &mut DrawList, fps: i32) {
        let mut p = self.painter(list);
        fps_badge(&mut p, fps);
    }

    pub fn draw_voice_corner(&self, list: &mut DrawList, view: &VoiceView) {
        let mut p = self.painter(list);
        voice_corner(&mut p, view);
    }

    pub fn draw_resmon(&self, list: &mut DrawList, view: &ResmonView) {
        let mut p = self.painter(list);
        resmon_panel(&mut p, view);
    }

    pub fn draw_menu(&self, list: &mut DrawList, view: &crate::menu::MenuView) {
        let mut p = self.painter(list);
        crate::menu::menu(&mut p, view);
    }
}
