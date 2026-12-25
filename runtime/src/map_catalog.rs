use crate::map_heap::{resolve_tab_picture, Kind, Row};
use std::collections::{BTreeMap, BTreeSet};

pub const K_DEFAULT_COLOR: u32 = 0xFFFF_FFFF;
pub const K_DEFAULT_TAB_ICON: u32 = 0x0968_CE4A;

pub fn stock(id: &str) -> u32 {
    match id {
        "personal" => 0x1458_B7E2,
        "story" => 0x4A49_FFAF,
        "robberies" => 0xC075_5247,
        "activities" => 0x573A_3700,
        "vehicles" => 0xA72C_ADE0,
        "weapons" => 0xC7F1_B067,
        "clothing" => 0x438A_83E9,
        "food" => 0xF9F3_6253,
        _ => 0,
    }
}

pub fn valid_id(id: &str) -> bool {
    if id.is_empty() || id.len() > 48 || stock(id) != 0 {
        return false;
    }
    id.bytes().all(|c| {
        c.is_ascii_alphanumeric() || c == b'_' || c == b'-' || c == b'.'
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Tab,
    Group,
    Heading,
    Assign,
    Visibility,
    Remove,
    Icon,
    Highlight,
    IconColor,
    HighlightColor,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub action: Action,
    pub owner: Option<u64>,
    pub id: String,
    pub parent: String,
    pub text: String,
    pub icon: u64,
    pub handle: i32,
    pub visible: bool,
    pub marked: bool,
    pub icon_color: u32,
    pub highlight_color: u32,
}

impl Request {
    pub fn new(action: Action, owner: Option<u64>, id: &str) -> Self {
        Request {
            action,
            owner,
            id: id.to_string(),
            parent: String::new(),
            text: String::new(),
            icon: 0,
            handle: 0,
            visible: true,
            marked: false,
            icon_color: K_DEFAULT_COLOR,
            highlight_color: K_DEFAULT_COLOR,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    pub row: Row,
    pub child: u32,
}

impl Item {
    pub fn row(row: Row) -> Self {
        Item { row, child: 0 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub owner: u64,
    pub id: String,
    pub parent: u32,
    pub label: u32,
    pub icon: u64,
    pub visible: bool,
    pub marked: bool,
    pub icon_color: u32,
    pub highlight_color: u32,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Default)]
pub struct Catalog {
    pub nodes: BTreeMap<u32, Category>,
    pub hidden: BTreeMap<u64, BTreeSet<u32>>,
    pub next: u32,
}

fn default_catalog() -> Catalog {
    Catalog {
        nodes: BTreeMap::new(),
        hidden: BTreeMap::new(),
        next: 1,
    }
}

impl Catalog {
    pub fn new() -> Self {
        default_catalog()
    }

    pub fn find(&self, owner: u64, id: &str) -> u32 {
        for (&key, node) in &self.nodes {
            if node.owner == owner && node.id == id {
                return key;
            }
        }
        0
    }

    pub fn forget(&mut self, owner: u64, handle: i32) {
        for node in self.nodes.values_mut() {
            if node.owner != owner {
                continue;
            }
            node.items.retain(|item| {
                !(item.row.kind == Kind::Marker && item.row.value == handle as u32)
            });
        }
    }

    pub fn release(&mut self, owner: u64) {
        self.nodes.retain(|_, node| node.owner != owner);
        self.hidden.remove(&owner);
    }

    pub fn drop_key(&mut self, key: u32) {
        let Some(node) = self.nodes.get(&key).cloned() else {
            return;
        };
        if node.parent != 0 {
            if let Some(parent) = self.nodes.get_mut(&node.parent) {
                parent.items.retain(|item| item.child != key);
            }
        }
        let mut removed: BTreeSet<u32> = BTreeSet::new();
        removed.insert(key);
        loop {
            let mut grew = false;
            for (&k, n) in &self.nodes {
                if k != key && !removed.contains(&k) && removed.contains(&n.parent) {
                    removed.insert(k);
                    grew = true;
                }
            }
            if !grew {
                break;
            }
        }
        for k in removed {
            self.nodes.remove(&k);
        }
    }

    pub fn edit<L: FnMut(&str) -> u32>(&mut self, r: &Request, mut label: L) -> Option<&'static str> {
        let Some(owner) = r.owner else {
            return Some("invalid_owner");
        };
        if r.action == Action::Tab && !r.parent.is_empty() {
            return Some("invalid_parent");
        }
        let key = self.find(owner, &r.id);
        let parent = self.find(owner, &r.parent);
        if matches!(
            r.action,
            Action::Icon | Action::Highlight | Action::IconColor | Action::HighlightColor
        ) {
            if key == 0 {
                return Some("unknown_category");
            }
            let target = self.nodes.get_mut(&key).unwrap();
            if target.parent != 0 {
                return Some("not_tab");
            }
            match r.action {
                Action::Icon => target.icon = if r.icon != 0 { r.icon } else { K_DEFAULT_TAB_ICON as u64 },
                Action::Highlight => target.marked = r.marked,
                _ => {
                    let icon = r.action == Action::IconColor;
                    let color = if icon { r.icon_color } else { r.highlight_color };
                    if color > 0xFFFFFF && color != K_DEFAULT_COLOR {
                        return Some("invalid_color");
                    }
                    if icon {
                        target.icon_color = color;
                    } else {
                        target.highlight_color = color;
                    }
                }
            }
            return None;
        }
        if r.action == Action::Visibility {
            let native = stock(&r.id);
            if native != 0 {
                if r.visible {
                    if let Some(set) = self.hidden.get_mut(&owner) {
                        set.remove(&native);
                        if set.is_empty() {
                            self.hidden.remove(&owner);
                        }
                    }
                } else {
                    self.hidden.entry(owner).or_default().insert(native);
                }
                return None;
            }
            if key == 0 {
                return Some("unknown_category");
            }
            self.nodes.get_mut(&key).unwrap().visible = r.visible;
            return None;
        }
        if r.action == Action::Remove {
            if key == 0 {
                return Some("unknown_category");
            }
            self.drop_key(key);
            return None;
        }
        if r.action == Action::Assign {
            if r.handle <= 0 {
                return Some("invalid_handle");
            }
            if !r.parent.is_empty() && parent == 0 {
                return Some("unknown_parent");
            }
            if parent != 0 {
                let items = &self.nodes.get(&parent).unwrap().items;
                for item in items {
                    if item.row.kind == Kind::Marker && item.row.value == r.handle as u32 {
                        return None;
                    }
                }
                if items.len() >= 128 {
                    return Some("row_limit");
                }
            }
            self.forget(owner, r.handle);
            if parent != 0 {
                self.nodes.get_mut(&parent).unwrap().items.push(Item::row(
                    Row::of(Kind::Marker, r.handle as u32),
                ));
            }
            return None;
        }
        if r.action != Action::Tab {
            if parent == 0 {
                return Some("unknown_parent");
            }
            if self.nodes.get(&parent).unwrap().items.len() >= 128 {
                return Some("row_limit");
            }
        }
        if r.action != Action::Heading {
            if !valid_id(&r.id) {
                return Some("invalid_id");
            }
            if key != 0 {
                return Some("duplicate_id");
            }
            if self.nodes.len() >= 128 || self.next == 0 {
                return Some("category_limit");
            }
            if r.action == Action::Group {
                if self.nodes.get(&parent).unwrap().parent != 0 {
                    return Some("group_depth");
                }
            }
            if r.action == Action::Tab {
                let roots = self.nodes.values().filter(|n| n.parent == 0).count();
                if roots >= 7 {
                    return Some("tab_limit");
                }
            }
        }
        if r.text.is_empty()
            || r.text.len() > 64
            || r.text.bytes().all(|b| b == b' ')
        {
            return Some("invalid_label");
        }
        let text = label(&r.text);
        if text == 0 {
            return Some("invalid_label");
        }
        if r.action == Action::Heading {
            self.nodes
                .get_mut(&parent)
                .unwrap()
                .items
                .push(Item::row(Row::of(Kind::Section, text)));
            return None;
        }
        let number = self.next;
        self.next = self.next.wrapping_add(1);
        let icon = if r.icon != 0 {
            r.icon
        } else {
            K_DEFAULT_TAB_ICON as u64
        };
        self.nodes.insert(
            number,
            Category {
                owner,
                id: r.id.clone(),
                parent,
                label: text,
                icon,
                visible: true,
                marked: false,
                icon_color: K_DEFAULT_COLOR,
                highlight_color: K_DEFAULT_COLOR,
                items: Vec::new(),
            },
        );
        if parent != 0 {
            self.nodes.get_mut(&parent).unwrap().items.push(Item {
                row: Row::of(Kind::Group, text),
                child: number,
            });
        }
        None
    }

    pub fn list(&self, key: u32) -> Vec<Item> {
        let mut out = Vec::new();
        let Some(node) = self.nodes.get(&key) else {
            return out;
        };
        if !node.visible {
            return out;
        }
        if node.parent != 0 {
            out.push(Item::row(Row::of(Kind::Heading, node.label)));
        }
        let mut section = 0u32;
        for item in &node.items {
            if item.row.kind == Kind::Section {
                section = item.row.value;
                continue;
            }
            if item.child != 0 && self.list(item.child).is_empty() {
                continue;
            }
            if section != 0 {
                out.push(Item::row(Row::of(Kind::Section, section)));
                section = 0;
            }
            out.push(*item);
        }
        if node.parent != 0 && out.len() == 1 {
            out.clear();
        }
        out
    }
}

pub fn selectable(kind: Kind) -> bool {
    matches!(kind, Kind::Marker | Kind::Group)
}

#[derive(Debug, Clone, Default)]
pub struct Navigation {
    pub root: u32,
    pub group: u32,
    pub focus: u32,
    pub saved: u32,
    pub inside: bool,
    pub items: Vec<Item>,
}

impl Navigation {
    pub fn current(&self) -> u32 {
        if self.group != 0 {
            self.group
        } else {
            self.root
        }
    }

    pub fn child(&self) -> u32 {
        if (self.focus as usize) < self.items.len() {
            self.items[self.focus as usize].child
        } else {
            0
        }
    }

    pub fn open(&mut self, data: &Catalog, tab: u32) {
        self.root = tab;
        self.inside = false;
        self.group = 0;
        self.saved = 0;
        self.items = data.list(tab);
        self.focus = 0;
        while (self.focus as usize) < self.items.len()
            && !selectable(self.items[self.focus as usize].row.kind)
        {
            self.focus += 1;
        }
    }

    pub fn enter(&mut self, data: &Catalog) -> bool {
        let target = self.child();
        if target == 0 || self.group != 0 {
            return false;
        }
        let rows = data.list(target);
        if rows.is_empty() {
            return false;
        }
        self.saved = self.focus;
        self.group = target;
        self.inside = true;
        self.items = rows;
        self.focus = 0;
        while (self.focus as usize) < self.items.len()
            && !selectable(self.items[self.focus as usize].row.kind)
        {
            self.focus += 1;
        }
        true
    }

    pub fn back(&mut self, data: &Catalog) -> bool {
        if self.group == 0 {
            return false;
        }
        self.items = data.list(self.root);
        self.group = 0;
        self.focus = self.saved;
        true
    }

    pub fn move_focus(&mut self, index: u32) {
        if index as usize >= self.items.len() {
            return;
        }
        if !selectable(self.items[index as usize].row.kind) {
            let direction: i32 =
                if index == 0 && self.focus + 1 == self.items.len() as u32 {
                    1
                } else if index < self.focus {
                    -1
                } else {
                    1
                };
            let mut dest = index as i32;
            let size = self.items.len() as i32;
            for _ in 0..self.items.len() {
                dest = (dest + direction + size) % size;
                if selectable(self.items[dest as usize].row.kind) {
                    self.focus = dest as u32;
                    break;
                }
            }
        } else {
            self.focus = index;
        }
    }
}

pub fn resolve_icon(icon: u64, stock: &[u64]) -> u64 {
    resolve_tab_picture(icon, stock)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapper::name64;

    const FIRST: u64 = 1;
    const SECOND: u64 = 2;
    const A: Option<u64> = Some(FIRST);
    const B: Option<u64> = Some(SECOND);

    fn label(text: &str) -> u32 {
        text.as_bytes().first().copied().unwrap_or(0) as u32
    }

    fn expect(data: &mut Catalog, r: Request, expected: Option<&'static str>) {
        let got = data.edit(&r, label);
        match (got, expected) {
            (None, None) => {}
            (Some(e), Some(x)) => assert_eq!(e, x),
            (got, ex) => panic!("edit returned {:?}, expected {:?}", got, ex),
        }
    }

    fn rows(items: &[Item], expected: &[(Kind, u32)]) -> bool {
        items.len() == expected.len()
            && items.iter().zip(expected).all(|(item, &(kind, value))| {
                item.row.kind == kind && item.row.value == value
            })
    }

    #[test]
    fn stock_masks_and_release() {
        let mut data = Catalog::new();
        assert_eq!(stock("story"), 0x4A49_FFAF);
        assert_eq!(stock("unknown"), 0);
        let mut r = Request::new(Action::Tab, A, "activities");
        r.text = "Activities".into();
        expect(&mut data, r, Some("invalid_id"));
        let mut r = Request::new(Action::Visibility, A, "unknown");
        r.visible = false;
        expect(&mut data, r, Some("unknown_category"));
        let hide = |data: &mut Catalog, owner: Option<u64>, name: &str, value: bool| {
            let mut r = Request::new(Action::Visibility, owner, name);
            r.visible = value;
            expect(data, r, None);
        };
        hide(&mut data, A, "food", false);
        hide(&mut data, A, "story", false);
        hide(&mut data, A, "personal", false);
        hide(&mut data, A, "story", false);
        hide(&mut data, B, "story", false);
        let expected: BTreeSet<u32> = [
            stock("personal"),
            stock("story"),
            stock("food"),
        ]
        .into_iter()
        .collect();
        assert_eq!(data.hidden.get(&FIRST), Some(&expected));
        hide(&mut data, A, "story", true);
        assert!(!data.hidden[&FIRST].contains(&stock("story")));
        assert!(data.hidden[&SECOND].contains(&stock("story")));
        data.release(FIRST);
        assert_eq!(data.hidden.len(), 1);
        assert!(data.hidden.contains_key(&SECOND));
        hide(&mut data, B, "story", true);
        assert!(data.hidden.is_empty());
    }

    #[test]
    fn tab_pictures_colors_and_navigation() {
        let mut data = Catalog::new();
        let mut r = Request::new(Action::Tab, A, "finance");
        r.text = "Finance".into();
        r.icon = 0xEF40_8E04;
        expect(&mut data, r, None);
        let mut r = Request::new(Action::Visibility, A, "robberies");
        r.visible = false;
        expect(&mut data, r, None);
        let tab = data.find(FIRST, "finance");
        let icon = data.nodes[&tab].icon;
        let freeroam = [
            name64("filter_personal"),
            name64("filter_story"),
            name64("filter_activities"),
            name64("filter_vehicles"),
        ];
        assert_eq!(
            resolve_icon(icon, &freeroam),
            name64("filter_opportunities")
        );
        let mut r = Request::new(Action::Icon, A, "finance");
        r.icon = 0xBA16_0184;
        expect(&mut data, r, None);
        assert_eq!(
            resolve_icon(data.nodes[&tab].icon, &freeroam),
            name64("filter_shop_food")
        );
        let mut r = Request::new(Action::Icon, A, "finance");
        r.icon = 0;
        expect(&mut data, r, None);
        assert_eq!(resolve_icon(data.nodes[&tab].icon, &[]), name64("filter_story"));
        let scanner = name64("app_icon_police_scanner");
        assert_eq!(scanner, 0x9F9F_2856_EB95_939E);
        let mut r = Request::new(Action::Tab, A, "police");
        r.text = "Police".into();
        r.icon = scanner;
        expect(&mut data, r, None);
        assert_eq!(data.nodes[&data.find(FIRST, "police")].icon, scanner);

        let mut data = Catalog::new();
        let mut r = Request::new(Action::Tab, A, "city");
        r.text = "City".into();
        expect(&mut data, r, None);
        let mut r = Request::new(Action::Group, A, "clubs");
        r.parent = "city".into();
        r.text = "Clubs".into();
        expect(&mut data, r, None);
        let tab = data.find(FIRST, "city");
        for action in [Action::IconColor, Action::HighlightColor] {
            let r = Request::new(action, A, "clubs");
            expect(&mut data, r, Some("not_tab"));
            let r = Request::new(action, A, "story");
            expect(&mut data, r, Some("unknown_category"));
            let r = Request::new(action, B, "city");
            expect(&mut data, r, Some("unknown_category"));
        }
        assert_eq!(data.nodes[&tab].icon_color, K_DEFAULT_COLOR);
        assert_eq!(data.nodes[&tab].highlight_color, K_DEFAULT_COLOR);
        let mut icon = Request::new(Action::IconColor, A, "city");
        icon.icon_color = 0;
        let mut highlight = Request::new(Action::HighlightColor, A, "city");
        highlight.highlight_color = 0xFFFFFF;
        expect(&mut data, icon.clone(), None);
        expect(&mut data, highlight, None);
        assert_eq!(data.nodes[&tab].icon_color, 0);
        assert_eq!(data.nodes[&tab].highlight_color, 0xFFFFFF);
        assert!(!data.nodes[&tab].marked);
        let snapshot = data.clone();
        icon.icon_color = 0x100_0000;
        expect(&mut data, icon, Some("invalid_color"));
        assert_eq!(data.nodes[&tab].icon_color, 0);
        let r = Request::new(Action::IconColor, A, "city");
        expect(&mut data, r, None);
        assert_eq!(data.nodes[&tab].icon_color, K_DEFAULT_COLOR);
        assert_eq!(data.nodes[&tab].highlight_color, 0xFFFFFF);
        let r = Request::new(Action::HighlightColor, A, "city");
        expect(&mut data, r, None);
        assert_eq!(data.nodes[&tab].highlight_color, K_DEFAULT_COLOR);
        assert_eq!(snapshot.nodes[&tab].icon_color, 0);
        assert_eq!(snapshot.nodes[&tab].highlight_color, 0xFFFFFF);

        let mut data = Catalog::new();
        let mut r = Request::new(Action::Tab, None, "city");
        r.text = "City".into();
        expect(&mut data, r, Some("invalid_owner"));
        let mut r = Request::new(Action::Tab, A, "city");
        r.text = "City".into();
        r.icon = 123;
        expect(&mut data, r, None);
        let mut r = Request::new(Action::Tab, A, "city");
        r.text = "City".into();
        expect(&mut data, r, Some("duplicate_id"));
        let mut r = Request::new(Action::Tab, B, "city");
        r.text = "Other".into();
        expect(&mut data, r, None);
        let tab = data.find(FIRST, "city");
        let other = data.find(SECOND, "city");
        assert!(tab != 0 && other != 0 && tab != other && data.nodes[&tab].icon == 123);
        let mut r = Request::new(Action::Heading, A, "");
        r.parent = "city".into();
        r.text = "Empty".into();
        expect(&mut data, r, None);
        let mut r = Request::new(Action::Heading, A, "");
        r.parent = "city".into();
        r.text = "Nightlife".into();
        expect(&mut data, r, None);
        let mut r = Request::new(Action::Group, A, "clubs");
        r.parent = "city".into();
        r.text = "Clubs".into();
        expect(&mut data, r, None);
        let mut r = Request::new(Action::Group, A, "vip");
        r.parent = "clubs".into();
        r.text = "VIP".into();
        expect(&mut data, r, Some("group_depth"));
        let mut r = Request::new(Action::Heading, A, "");
        r.parent = "clubs".into();
        r.text = "Open".into();
        expect(&mut data, r, None);
        let clubs = data.find(FIRST, "clubs");
        let old = data.clone();
        let mut r = Request::new(Action::Icon, A, "clubs");
        r.icon = 1;
        expect(&mut data, r, Some("not_tab"));
        let mut r = Request::new(Action::Icon, A, "story");
        r.icon = 1;
        expect(&mut data, r, Some("unknown_category"));
        let mut r = Request::new(Action::Icon, A, "city");
        r.icon = 0xEF40_8E04;
        expect(&mut data, r, None);
        let mut r = Request::new(Action::Highlight, A, "city");
        r.marked = true;
        expect(&mut data, r, None);
        assert!(data.nodes[&tab].marked);
        assert_eq!(data.nodes[&tab].icon, 0xEF40_8E04);
        assert!(!old.nodes[&tab].marked && old.nodes[&tab].icon == 123);
        assert!(!data.nodes[&other].marked && data.nodes[&other].icon == K_DEFAULT_TAB_ICON as u64);
        expect(&mut data, Request::new(Action::Icon, A, "city"), None);
        expect(&mut data, Request::new(Action::Highlight, A, "city"), None);
        assert!(!data.nodes[&tab].marked && data.nodes[&tab].icon == K_DEFAULT_TAB_ICON as u64);
        assert!(data.list(tab).is_empty());
        let mut r = Request::new(Action::Assign, B, "");
        r.parent = "clubs".into();
        r.handle = 10;
        expect(&mut data, r, Some("unknown_parent"));
        expect(
            &mut data,
            Request::new(Action::Remove, B, "clubs"),
            Some("unknown_category"),
        );
        for id in [10, 11, 10] {
            let mut r = Request::new(Action::Assign, A, "");
            r.parent = "clubs".into();
            r.handle = id;
            expect(&mut data, r, None);
        }
        let mut r = Request::new(Action::Heading, A, "");
        r.parent = "city".into();
        r.text = "Music".into();
        expect(&mut data, r, None);
        let mut r = Request::new(Action::Assign, A, "");
        r.parent = "city".into();
        r.handle = 12;
        expect(&mut data, r, None);
        let mut r = Request::new(Action::Heading, A, "");
        r.parent = "city".into();
        r.text = "Trailing".into();
        expect(&mut data, r, None);
        let mut nav = Navigation::default();
        nav.open(&data, tab);
        assert!(rows(
            &nav.items,
            &[
                (Kind::Section, 'N' as u32),
                (Kind::Group, 'C' as u32),
                (Kind::Section, 'M' as u32),
                (Kind::Marker, 12),
            ]
        ));
        assert!(nav.focus == 1 && nav.child() == clubs && !nav.inside);
        nav.move_focus(2);
        assert!(nav.focus == 3 && !nav.enter(&data));
        nav.move_focus(2);
        assert!(nav.focus == 1 && nav.enter(&data) && nav.current() == clubs);
        assert!(rows(
            &nav.items,
            &[
                (Kind::Heading, 'C' as u32),
                (Kind::Section, 'O' as u32),
                (Kind::Marker, 10),
                (Kind::Marker, 11),
            ]
        ));
        assert!(nav.focus == 2 && !nav.enter(&data));
        nav.move_focus(1);
        nav.move_focus(999);
        assert_eq!(nav.focus, 3);
        assert!(nav.back(&data) && nav.focus == 1 && nav.current() == tab);
        assert!(!nav.back(&data));

        let snapshot = data.clone();
        let mut r = Request::new(Action::Visibility, A, "clubs");
        r.visible = false;
        expect(&mut data, r, None);
        assert!(rows(
            &data.list(tab),
            &[(Kind::Section, 'M' as u32), (Kind::Marker, 12)]
        ));
        expect(
            &mut data,
            Request::new(Action::Visibility, A, "clubs"),
            None,
        );
        let mut r = Request::new(Action::Visibility, A, "city");
        r.visible = false;
        expect(&mut data, r, None);
        assert!(data.list(tab).is_empty() && snapshot.list(tab).len() == 4);
        expect(
            &mut data,
            Request::new(Action::Visibility, A, "city"),
            None,
        );
        let mut r = Request::new(Action::Assign, A, "");
        r.parent = "city".into();
        r.handle = 10;
        expect(&mut data, r, None);
        assert!(rows(
            &data.list(clubs),
            &[
                (Kind::Heading, 'C' as u32),
                (Kind::Section, 'O' as u32),
                (Kind::Marker, 11),
            ]
        ));
        let mut r = Request::new(Action::Assign, A, "");
        r.handle = 10;
        expect(&mut data, r, None);
        data.forget(SECOND, 11);
        assert!(data.list(clubs).len() == 3 && data.list(tab).len() == 4);
        data.forget(FIRST, 11);
        assert_eq!(data.list(tab).len(), 2);
        expect(
            &mut data,
            Request::new(Action::Remove, A, "clubs"),
            None,
        );
        let mut r = Request::new(Action::Group, A, "clubs");
        r.parent = "city".into();
        r.text = "Clubs".into();
        expect(&mut data, r, None);
        expect(
            &mut data,
            Request::new(Action::Remove, A, "city"),
            None,
        );
        assert!(data.find(FIRST, "clubs") == 0 && data.find(SECOND, "city") == other);
        data.release(SECOND);
        assert!(data.nodes.is_empty() && snapshot.list(clubs).len() == 4);
    }

    #[test]
    fn limits_keep_source_on_failed_move() {
        let mut data = Catalog::new();
        for id in ["a", "b", "c", "d", "e", "f", "g"] {
            let mut r = Request::new(Action::Tab, A, id);
            r.text = "Test".into();
            expect(&mut data, r, None);
        }
        let mut r = Request::new(Action::Tab, B, "another");
        r.text = "Test".into();
        expect(&mut data, r, Some("tab_limit"));
        for id in 1..=128 {
            let mut r = Request::new(Action::Assign, A, "");
            r.parent = "a".into();
            r.handle = id;
            expect(&mut data, r, None);
        }
        let mut r = Request::new(Action::Assign, A, "");
        r.parent = "a".into();
        r.handle = 1;
        expect(&mut data, r, None);
        let mut r = Request::new(Action::Assign, A, "");
        r.parent = "b".into();
        r.handle = 129;
        expect(&mut data, r, None);
        let mut r = Request::new(Action::Assign, A, "");
        r.parent = "a".into();
        r.handle = 129;
        expect(&mut data, r, Some("row_limit"));
        assert!(rows(&data.list(data.find(FIRST, "b")), &[(Kind::Marker, 129)]));
        data.release(FIRST);
        let mut r = Request::new(Action::Tab, B, "another");
        r.text = "Test".into();
        expect(&mut data, r, None);
    }
}
