use crate::map_heap::{Kind, Row, Tab, Visible};
use crate::map_hooks;
use crate::map_catalog::{selectable, Catalog, Navigation};

pub use crate::map_catalog::{Action, Request};

pub const K_DEFAULT_COLOR: u32 = 0xFFFF_FFFF;
pub const K_BUILD: u32 = 1_794_606_036;
pub const K_RULE_ALWAYS: u32 = 0x1C2B_877D;
pub const K_CUSTOM: u32 = 0x564D_464C;
pub const K_NODE_CHILDREN: u64 = 1;
pub const K_NODE_SHOW: u64 = 2;
pub const K_NODE_HIGHLIGHT: u64 = 3;

pub const K_FOCUS: u32 = 0x9847_50E7;
pub const K_CHOOSE: u32 = 0xB841_988C;
pub const K_MENU: u32 = 0x2992_CAE8;
pub const K_ROWS: u32 = 0x612E_C968;
pub const K_QUEUE: u32 = 0x7EE5_DFB9;
pub const K_RIGHT: u32 = 0x79B7_A4BC;
pub const K_LEFT: u32 = 0x3741_8674;
pub const K_BACK: u32 = 0x48DA_7A6D;

pub const K_ATTEMPT_LIMIT: u32 = 16;
pub const K_TEMPLATE_COUNT: u32 = 15;
pub const K_PIN_HANDLE_OFFSET: u64 = 0x140;
pub const K_CALL_COUNT: u64 = 0x1_0000_0003;

pub const K_TYPE_RVA: u32 = 0x44C_D140;
pub const K_REGISTER_RVA: u32 = 0x44C_CEE0;
pub const K_UNREGISTER_RVA: u32 = 0x44C_E460;
pub const K_VISIT_CALL_RVA: u32 = 0x3DE_204F;
pub const K_VISIT_TARGET_RVA: u32 = 0x3DE_2540;
pub const K_EVENT_CALL_RVA: u32 = 0x547_A705;
pub const K_EVENT_TARGET_RVA: u32 = 0xB44_9B0;
pub const K_INVOKE_CALL_RVA: u32 = 0x230_3B62;
pub const K_INVOKE_TARGET_RVA: u32 = 0xB7B_6B0;
pub const K_PIN_RVA: u32 = 0x22A_D500;
pub const K_SEARCH_CALL_RVAS: [u32; 4] =
    [0x2B1_822C, 0x2B1_8297, 0x2B1_82F5, 0x2B1_8173];
pub const K_SEARCH_TARGET_RVA: u32 = 0x22D_DED0;

pub const K_FILTER_WRITE_FAULT: &str = "map filter result write failed (0x22DDED0)";
pub const K_PIN_READ_FAULT: &str = "map pin read failed at 0x22AD500 (+0x140)";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handler {
    OnType,
    OnRegister,
    OnUnregister,
    OnVisit,
    OnEvent,
    OnInvoke,
    MatchesPin,
    Search(usize),
}

pub trait Host {
    fn blip_base(&self) -> u64;
    fn log(&mut self, line: String);
    fn heap_init(&mut self, image: u64, build: u32) -> Option<String>;
    fn text_init(&mut self, image: u64, build: u32) -> Option<String>;
    fn tint_init(&mut self, image: u64, build: u32, log: bool) -> Option<String>;
    fn tint_available(&mut self) -> bool;
    fn tint_close(&mut self);
    fn text_add(&mut self, text: &str) -> u32;
    fn detour(
        &mut self,
        image: u64,
        build: u32,
        rva: u32,
        prefix: &[u8],
        handler: Handler,
        original: &mut u64,
    ) -> Option<String>;
    fn redirect(
        &mut self,
        image: u64,
        build: u32,
        call_rva: u32,
        target_rva: u32,
        handler: Handler,
        original: &mut u64,
    ) -> Option<String>;
    fn heap_active(&mut self) -> bool;
    fn heap_owner(&mut self) -> bool;
    fn heap_observe(&mut self) -> u32;
    fn heap_install(&mut self, tabs: &[Tab], masks: &[u32], sidebar: &mut Vec<Visible>) -> bool;
    fn heap_restore(&mut self) -> bool;
    fn heap_refresh(&mut self) -> bool;
    fn heap_show(
        &mut self,
        current: u32,
        label: u32,
        rows: &[Row],
        focus: u32,
        refocus: bool,
    ) -> bool;
    fn heap_error(&mut self) -> String;
    fn heap_on_type(&mut self, cell: u64);
    fn heap_on_register(&mut self, cell: u64) -> bool;
    fn heap_on_unregister(&mut self, cell: u64);
    fn heap_deliver(&mut self, id: u32, listener: u64, ev: &mut [u32; 6]) -> bool;
    fn heap_realize(&mut self, a: u64, b: u32, c: u32) -> bool;
    fn read_u32(&mut self, addr: u64) -> Option<u32>;
    fn read_words(&mut self, addr: u64, out: &mut [u32; 6]) -> bool;
    fn read_u64(&mut self, addr: u64) -> Option<u64>;
    fn read_u64s(&mut self, addr: u64, out: &mut [u64; 3]) -> bool;
    fn write_u64(&mut self, addr: u64, value: u64) -> bool;
    fn query(
        &mut self,
        index: usize,
        table: u64,
        count: u16,
        group: u32,
        key: u32,
        out: u64,
    ) -> u8;
    fn check_pin(&mut self, data: u64, pin: u64, node: u64) -> u8;
    fn add_type(&mut self, cell: u64, context: u64);
    fn add_source(&mut self, cell: u64, context: u64);
    fn drop_source(&mut self, cell: u64, context: u64);
    fn visit(&mut self, thread: u64);
    fn deliver(&mut self, listener: u64, event: u64);
    fn invoke(&mut self, cell: u64);
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    pub keys: Vec<u32>,
}

#[derive(Debug, Clone)]
struct Opening {
    data: Catalog,
    ids: Vec<u32>,
    sidebar: Vec<Visible>,
    nav: Navigation,
    installed: bool,
    drawing: bool,
    changed: bool,
    first_focus: bool,
    refocus: bool,
    return_stock: bool,
    attempts: u32,
    templates: u32,
    warned_translation: bool,
    preview: u32,
}

impl Default for Opening {
    fn default() -> Self {
        Opening {
            data: Catalog::new(),
            ids: Vec::new(),
            sidebar: Vec::new(),
            nav: Navigation::default(),
            installed: false,
            drawing: false,
            changed: false,
            first_focus: false,
            refocus: false,
            return_stock: false,
            attempts: 0,
            templates: 0,
            warned_translation: false,
            preview: 0,
        }
    }
}

pub struct MapCategories {
    ready: bool,
    watching: bool,
    pending: bool,
    logging: bool,
    catalog: Catalog,
    selected: Option<Selection>,
    filtering: bool,
    opened: Opening,
    draining: bool,
    add_type: u64,
    add_source: u64,
    drop_source: u64,
    visit: u64,
    deliver: u64,
    invoke: u64,
    check_pin: u64,
    queries: [u64; 4],
}

impl Default for MapCategories {
    fn default() -> Self {
        MapCategories::new()
    }
}

fn read_event<H: Host + ?Sized>(host: &mut H, listener: u64, event: u64) -> Option<[u32; 6]> {
    if listener == 0 || event == 0 {
        return None;
    }
    if host.read_u32(listener.wrapping_sub(4)) != Some(K_QUEUE) {
        return None;
    }
    let mut words = [0u32; 6];
    if !host.read_words(event, &mut words) {
        return None;
    }
    Some(words)
}

fn delegate_args<H: Host + ?Sized>(host: &mut H, cell: u64, args: &mut [u64; 3]) -> bool {
    if cell == 0 {
        return false;
    }
    let Some(args_ptr) = host.read_u64(cell) else {
        return false;
    };
    if args_ptr == 0 {
        return false;
    }
    let Some(count) = host.read_u64(cell.wrapping_add(16)) else {
        return false;
    };
    if count != K_CALL_COUNT {
        return false;
    }
    host.read_u64s(args_ptr, args)
}

fn collect(data: &Catalog, key: u32, view: &mut Selection) {
    let Some(node) = data.nodes.get(&key) else {
        return;
    };
    if !node.visible {
        return;
    }
    for item in &node.items {
        if item.child != 0 {
            collect(data, item.child, view);
        }
        if item.row.kind == Kind::Marker {
            view.keys.push(item.row.value);
        }
    }
}

impl MapCategories {
    pub fn new() -> Self {
        MapCategories {
            ready: false,
            watching: false,
            pending: false,
            logging: false,
            catalog: Catalog::new(),
            selected: None,
            filtering: false,
            opened: Opening::default(),
            draining: false,
            add_type: 0,
            add_source: 0,
            drop_source: 0,
            visit: 0,
            deliver: 0,
            invoke: 0,
            check_pin: 0,
            queries: [0; 4],
        }
    }

    pub fn ready(&self) -> bool {
        self.ready
    }

    pub fn filtering(&self) -> bool {
        self.filtering
    }

    pub fn selected(&self) -> Option<&Selection> {
        self.selected.as_ref()
    }

    fn trace<H: Host + ?Sized>(&self, host: &mut H, line: &str) {
        if self.logging {
            host.log(line.to_string());
        }
    }

    fn clear_selection(&mut self) {
        self.filtering = false;
        self.selected = None;
    }

    pub fn pause_integration<H: Host + ?Sized>(&mut self, host: &mut H, at: &str) {
        if !self.ready {
            return;
        }
        self.ready = false;
        host.tint_close();
        self.watching = false;
        self.pending = false;
        self.clear_selection();
        self.trace(host, &format!("native categories disabled: {}", at));
    }

    fn reset_opening<H: Host + ?Sized>(&mut self, host: &mut H) {
        host.tint_close();
        self.clear_selection();
        self.pending = false;
        self.watching = false;
        self.opened = Opening::default();
    }

    pub fn init<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        image: u64,
        build: u32,
        log: bool,
    ) -> Option<String> {
        if self.ready {
            return None;
        }
        if image == 0 || build != K_BUILD || host.blip_base() == 0 {
            return Some("unsupported map layout".to_string());
        }
        self.logging = log;
        if let Some(why) = host.heap_init(image, build) {
            return Some(why);
        }
        if let Some(why) = host.text_init(image, build) {
            return Some(why);
        }
        if let Some(why) = host.detour(
            image,
            build,
            K_TYPE_RVA,
            &map_hooks::K_PREFIX_SOURCE,
            Handler::OnType,
            &mut self.add_type,
        ) {
            return Some(why);
        }
        if let Some(why) = host.detour(
            image,
            build,
            K_REGISTER_RVA,
            &map_hooks::K_PREFIX_SOURCE,
            Handler::OnRegister,
            &mut self.add_source,
        ) {
            return Some(why);
        }
        if let Some(why) = host.detour(
            image,
            build,
            K_UNREGISTER_RVA,
            &map_hooks::K_PREFIX_SOURCE,
            Handler::OnUnregister,
            &mut self.drop_source,
        ) {
            return Some(why);
        }
        if let Some(why) = host.redirect(
            image,
            build,
            K_VISIT_CALL_RVA,
            K_VISIT_TARGET_RVA,
            Handler::OnVisit,
            &mut self.visit,
        ) {
            return Some(why);
        }
        if let Some(why) = host.redirect(
            image,
            build,
            K_EVENT_CALL_RVA,
            K_EVENT_TARGET_RVA,
            Handler::OnEvent,
            &mut self.deliver,
        ) {
            return Some(why);
        }
        if let Some(why) = host.redirect(
            image,
            build,
            K_INVOKE_CALL_RVA,
            K_INVOKE_TARGET_RVA,
            Handler::OnInvoke,
            &mut self.invoke,
        ) {
            return Some(why);
        }
        if let Some(why) = host.detour(
            image,
            build,
            K_PIN_RVA,
            &map_hooks::K_PREFIX_FILTER,
            Handler::MatchesPin,
            &mut self.check_pin,
        ) {
            return Some(why);
        }
        for index in 0..K_SEARCH_CALL_RVAS.len() {
            if let Some(why) = host.redirect(
                image,
                build,
                K_SEARCH_CALL_RVAS[index],
                K_SEARCH_TARGET_RVA,
                Handler::Search(index),
                &mut self.queries[index],
            ) {
                return Some(why);
            }
        }
        if let Some(why) = host.tint_init(image, build, log) {
            self.trace(host, &format!("tab colours unavailable: {}", why));
        }
        self.ready = true;
        self.trace(host, "native categories ready");
        None
    }

    pub fn edit<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        r: &Request,
    ) -> Option<&'static str> {
        if !self.ready {
            return Some("map_unavailable");
        }
        if matches!(r.action, Action::IconColor | Action::HighlightColor)
            && !host.tint_available()
        {
            return Some("color_unavailable");
        }
        self.catalog.edit(r, |text| host.text_add(text))
    }

    pub fn forget(&mut self, owner: u64, handle: i32) {
        self.catalog.forget(owner, handle);
    }

    pub fn release(&mut self, owner: u64) {
        self.catalog.release(owner);
    }

    fn install<H: Host + ?Sized>(&mut self, host: &mut H) {
        let mut tabs = Vec::new();
        let mut ids = Vec::new();
        for (&key, node) in &self.opened.data.nodes {
            if node.parent != 0 || !node.visible || self.opened.data.list(key).is_empty() {
                continue;
            }
            ids.push(key);
            tabs.push(Tab {
                label: node.label,
                picture: node.icon,
                marked: node.marked,
                icon_color: node.icon_color,
                highlight_color: node.highlight_color,
            });
        }
        self.opened.ids = ids;
        let mut masks = Vec::new();
        for hidden in self.opened.data.hidden.values() {
            masks.extend(hidden.iter().copied());
        }
        if tabs.is_empty() && masks.is_empty() {
            self.opened.installed = true;
            return;
        }
        self.opened.drawing = true;
        let ok = host.heap_install(&tabs, &masks, &mut self.opened.sidebar);
        self.opened.drawing = false;
        if !ok {
            if !self.ready {
                return;
            }
            self.opened.attempts = self.opened.attempts.wrapping_add(1);
            self.pending = self.opened.attempts < K_ATTEMPT_LIMIT;
            if !self.pending {
                let error = host.heap_error();
                self.trace(host, &format!("sidebar skipped: {}", error));
            }
            return;
        }
        self.opened.installed = true;
    }

    fn process<H: Host + ?Sized>(&mut self, host: &mut H) {
        if self.opened.drawing
            || !self.watching
            || !host.heap_active()
            || !host.heap_owner()
        {
            return;
        }
        self.pending = false;
        if !self.opened.first_focus {
            return;
        }
        if self.opened.templates != K_TEMPLATE_COUNT {
            self.opened.templates = host.heap_observe();
            if !self.ready {
                return;
            }
        }
        if !self.opened.installed {
            self.install(host);
            return;
        }
        self.opened.drawing = true;
        self.process_installed(host);
        self.opened.drawing = false;
    }

    fn process_installed<H: Host + ?Sized>(&mut self, host: &mut H) {
        if self.opened.return_stock {
            let restored = host.heap_restore();
            if !restored && self.ready {
                let error = host.heap_error();
                self.trace(host, &format!("restore: {}", error));
            }
            if !self.ready {
                return;
            }
            let refreshed = host.heap_refresh();
            if !refreshed && self.ready {
                self.trace(host, "stock map refresh unavailable");
            }
            self.opened.return_stock = false;
        }
        if !self.ready || self.opened.nav.root == 0 || !self.opened.changed {
            return;
        }
        self.opened.changed = false;
        let root = self.opened.nav.root;
        let Some(cat) = self.opened.data.nodes.get(&root) else {
            return;
        };
        let label = cat.label;
        let current = self.opened.nav.current();
        let focus = self.opened.nav.focus;
        let refocus = self.opened.refocus;
        let items = self.opened.nav.items.clone();
        let mut rows = Vec::new();
        for item in &items {
            let mut row = item.row;
            if item.child != 0 {
                if let Some(child) = self.opened.data.nodes.get(&item.child) {
                    for member in &child.items {
                        if member.row.kind == Kind::Marker {
                            row.symbol = member.row.value;
                            break;
                        }
                    }
                }
            }
            rows.push(row);
        }
        let shown = if rows.is_empty() {
            false
        } else {
            host.heap_show(current, label, &rows, focus, refocus)
        };
        if !shown {
            if self.ready {
                let error = host.heap_error();
                let group = self.opened.nav.group;
                self.trace(
                    host,
                    &format!("strip skipped: tab={} group={} {}", root, group, error),
                );
            }
            self.clear_selection();
            return;
        }
        self.opened.refocus = false;
        let key = if self.opened.nav.inside && self.opened.nav.child() != 0 {
            self.opened.nav.child()
        } else {
            self.opened.nav.current()
        };
        if self.opened.preview != key || !self.filtering {
            let mut view = Selection::default();
            collect(&self.opened.data, key, &mut view);
            view.keys.sort();
            self.clear_selection();
            if !view.keys.is_empty() {
                self.selected = Some(view);
                self.filtering = true;
                if !host.heap_refresh() && self.ready {
                    self.trace(host, "map refresh unavailable");
                }
            }
            self.opened.preview = key;
        }
    }

    fn redraw(&mut self, focus: bool) {
        self.opened.refocus |= focus;
        self.opened.changed = true;
        self.pending = true;
    }

    pub fn on_visit<H: Host + ?Sized>(&mut self, host: &mut H, thread: u64) {
        if self.pending && self.ready && !self.draining && host.heap_owner() {
            self.draining = true;
            if self.pending {
                self.process(host);
            }
            self.draining = false;
        }
        host.visit(thread);
    }

    pub fn on_type<H: Host + ?Sized>(&mut self, host: &mut H, cell: u64, context: u64) {
        if self.ready {
            host.heap_on_type(cell);
        }
        host.add_type(cell, context);
    }

    pub fn on_register<H: Host + ?Sized>(&mut self, host: &mut H, cell: u64, context: u64) {
        host.add_source(cell, context);
        if !self.ready {
            return;
        }
        if !host.heap_on_register(cell) {
            if self.ready {
                let error = host.heap_error();
                if !error.is_empty() {
                    self.trace(host, &format!("registration: {}", error));
                }
            }
            return;
        }
        self.reset_opening(host);
        self.opened.data = self.catalog.clone();
        self.watching = !self.opened.data.nodes.is_empty() || !self.opened.data.hidden.is_empty();
        self.pending = false;
    }

    pub fn on_unregister<H: Host + ?Sized>(&mut self, host: &mut H, cell: u64, context: u64) {
        if self.ready && host.heap_active() {
            let active_before = host.heap_active();
            host.heap_on_unregister(cell);
            if active_before && !host.heap_active() {
                self.reset_opening(host);
            }
        }
        host.drop_source(cell, context);
    }

    pub fn handle<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        listener: u64,
        ev: &mut [u32; 6],
    ) -> bool {
        let ev_type = ev[0];
        let index = ev[1];
        let control = ev[2];
        if self.opened.drawing {
            return control == K_MENU || control == K_ROWS;
        }
        if control == K_MENU && (ev_type == K_FOCUS || ev_type == K_CHOOSE) {
            if !self.opened.installed {
                self.opened.first_focus = true;
                self.pending = true;
                return false;
            }
            if index as usize >= self.opened.sidebar.len() {
                if !self.opened.sidebar.is_empty() && !self.opened.warned_translation {
                    self.opened.warned_translation = true;
                    self.trace(host, &format!("ignored stale sidebar index {}", index));
                }
                return !self.opened.sidebar.is_empty();
            }
            let row = self.opened.sidebar[index as usize];
            if row.custom >= 0 {
                if row.custom as usize >= self.opened.ids.len() {
                    return true;
                }
                let key = self.opened.ids[row.custom as usize];
                if key != self.opened.nav.root {
                    self.opened.nav.open(&self.opened.data, key);
                    self.redraw(true);
                }
                if ev_type == K_CHOOSE {
                    self.opened.nav.inside = true;
                }
                return true;
            }
            if self.opened.nav.root != 0 {
                self.clear_selection();
                self.opened.nav = Navigation::default();
                self.opened.preview = 0;
                self.opened.return_stock = true;
                self.pending = true;
            }
            if row.id != index {
                ev[1] = row.id;
                let ok = host.heap_deliver(row.id.wrapping_add(1), listener, ev);
                if !ok && self.ready && !self.opened.warned_translation {
                    self.opened.warned_translation = true;
                    let error = host.heap_error();
                    self.trace(
                        host,
                        &format!(
                            "skipped sidebar event {} -> {}: {}",
                            index, row.id, error
                        ),
                    );
                }
                return true;
            }
            return false;
        }
        if self.opened.nav.root == 0 {
            if self.opened.templates != K_TEMPLATE_COUNT && control == K_ROWS && ev_type == K_FOCUS
            {
                self.pending = true;
            }
            return false;
        }
        if control == K_ROWS {
            if index as usize >= self.opened.nav.items.len() {
                return true;
            }
            if ev_type == K_FOCUS {
                self.opened.nav.move_focus(index);
                if self.opened.nav.focus != index || self.opened.nav.inside {
                    self.redraw(self.opened.nav.focus != index);
                }
            } else if ev_type == K_CHOOSE
                && selectable(self.opened.nav.items[index as usize].row.kind)
            {
                self.opened.nav.move_focus(index);
                if self.opened.nav.enter(&self.opened.data) {
                    self.redraw(true);
                }
            }
            return true;
        }
        if ev_type == K_CHOOSE && index == 1 {
            if control == K_RIGHT {
                if self.opened.nav.inside {
                    if self.opened.nav.enter(&self.opened.data) {
                        self.redraw(true);
                    }
                    return true;
                }
                self.opened.nav.inside = true;
                self.redraw(true);
            } else if control == K_LEFT || control == K_BACK {
                if self.opened.nav.back(&self.opened.data) {
                    self.redraw(true);
                    return true;
                }
                if self.opened.nav.inside {
                    self.opened.nav.inside = false;
                    self.redraw(false);
                }
            }
        }
        false
    }

    pub fn on_event<H: Host + ?Sized>(&mut self, host: &mut H, listener: u64, event: u64) {
        let mut first = false;
        if self.watching {
            if let Some(mut words) = read_event(host, listener, event) {
                if self.watching
                    && !self.opened.first_focus
                    && words[2] == K_MENU
                    && (words[0] == K_FOCUS || words[0] == K_CHOOSE)
                {
                    first = true;
                } else if self.watching && self.handle(host, listener, &mut words) {
                    return;
                }
            }
        }
        host.deliver(listener, event);
        if first {
            if self.watching && !self.opened.installed {
                self.opened.first_focus = true;
                self.pending = true;
            }
        }
    }

    pub fn on_invoke<H: Host + ?Sized>(&mut self, host: &mut H, cell: u64) {
        let mut args = [0u64; 3];
        let check = self.watching && delegate_args(host, cell, &mut args);
        host.invoke(cell);
        if !check {
            return;
        }
        if self.watching
            && self.opened.nav.root != 0
            && host.heap_owner()
            && host.heap_realize(args[0], args[1] as u32, args[2] as u32)
            && !self.opened.drawing
        {
            self.redraw(false);
        }
    }

    pub fn search<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        index: usize,
        table: u64,
        count: u16,
        group: u32,
        key: u32,
        out: u64,
    ) -> u8 {
        if out != 0 && self.filtering && self.selected.is_some() {
            let node = if index == 3 {
                K_NODE_HIGHLIGHT
            } else {
                K_NODE_SHOW
            };
            if host.write_u64(out, node) {
                return 1;
            }
            self.pause_integration(host, K_FILTER_WRITE_FAULT);
            return 0;
        }
        host.query(index, table, count, group, key, out)
    }

    pub fn matches_pin<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        data: u64,
        pin: u64,
        node: u64,
    ) -> u8 {
        if node == K_NODE_CHILDREN || node == K_NODE_HIGHLIGHT {
            let Some(view) = self.selected.clone() else {
                return 0;
            };
            if pin == 0 {
                return 0;
            }
            let Some(id) = host.read_u32(pin.wrapping_add(K_PIN_HANDLE_OFFSET)) else {
                self.pause_integration(host, K_PIN_READ_FAULT);
                return 0;
            };
            return if view.keys.binary_search(&id).is_ok() {
                1
            } else {
                0
            };
        }
        host.check_pin(data, pin, node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const IMAGE: u64 = 0x1_4000_0000;
    const OWNER: u64 = 0x5555_0000;
    const LISTENER: u64 = 0x7000_0004;
    const EVENT: u64 = 0x8000_0000;
    const OUT: u64 = 0x9000_0000;

    #[derive(Debug, Clone)]
    struct ShowCall {
        current: u32,
        label: u32,
        rows: Vec<Row>,
        focus: u32,
        refocus: bool,
    }

    struct Mock {
        logs: Vec<String>,
        calls: Vec<String>,
        mem: BTreeMap<u64, u8>,
        faults: Vec<(u64, u64)>,
        blip_base: u64,
        next_original: u64,
        text_labels: BTreeMap<String, u32>,
        next_label: u32,
        text_zero: bool,
        heap_init_err: Option<String>,
        text_init_err: Option<String>,
        tint_init_err: Option<String>,
        tint_avail: bool,
        detour_errs: BTreeMap<u32, String>,
        redirect_errs: BTreeMap<u32, String>,
        heap_active: bool,
        heap_owner: bool,
        heap_observe: u32,
        heap_install_ok: bool,
        sidebar: Vec<Visible>,
        heap_restore_ok: bool,
        heap_refresh_ok: bool,
        heap_show_ok: bool,
        heap_error: String,
        heap_register_ok: bool,
        heap_realize_ok: bool,
        heap_deliver_ok: bool,
        flip_active_on_unregister: bool,
        shows: Vec<ShowCall>,
        installs: Vec<(Vec<Tab>, Vec<u32>)>,
        deliver_calls: Vec<(u32, u64, [u32; 6])>,
        query_calls: Vec<(usize, u64, u16, u32, u32, u64)>,
        query_result: u8,
        query_write: Option<u64>,
        check_pin_result: u8,
        pin_calls: Vec<(u64, u64, u64)>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                logs: Vec::new(),
                calls: Vec::new(),
                mem: BTreeMap::new(),
                faults: Vec::new(),
                blip_base: 0x1000,
                next_original: 0xA000,
                text_labels: BTreeMap::new(),
                next_label: 0x100,
                text_zero: false,
                heap_init_err: None,
                text_init_err: None,
                tint_init_err: None,
                tint_avail: true,
                detour_errs: BTreeMap::new(),
                redirect_errs: BTreeMap::new(),
                heap_active: true,
                heap_owner: true,
                heap_observe: K_TEMPLATE_COUNT,
                heap_install_ok: true,
                sidebar: Vec::new(),
                heap_restore_ok: true,
                heap_refresh_ok: true,
                heap_show_ok: true,
                heap_error: String::new(),
                heap_register_ok: true,
                heap_realize_ok: true,
                heap_deliver_ok: true,
                flip_active_on_unregister: false,
                shows: Vec::new(),
                installs: Vec::new(),
                deliver_calls: Vec::new(),
                query_calls: Vec::new(),
                query_result: 0,
                query_write: None,
                check_pin_result: 0,
                pin_calls: Vec::new(),
            }
        }

        fn put_bytes(&mut self, addr: u64, bytes: &[u8]) {
            for (i, b) in bytes.iter().enumerate() {
                self.mem.insert(addr.wrapping_add(i as u64), *b);
            }
        }

        fn put_u32(&mut self, addr: u64, value: u32) {
            self.put_bytes(addr, &value.to_le_bytes());
        }

        fn put_u64(&mut self, addr: u64, value: u64) {
            self.put_bytes(addr, &value.to_le_bytes());
        }

        fn put_words(&mut self, addr: u64, words: [u32; 6]) {
            for (i, word) in words.iter().enumerate() {
                self.put_u32(addr + (i as u64) * 4, *word);
            }
        }

        fn fault(&mut self, addr: u64, len: u64) {
            self.faults.push((addr, addr + len));
        }

        fn blocked(&self, addr: u64, len: u64) -> bool {
            if addr == 0 {
                return true;
            }
            let Some(end) = addr.checked_add(len) else {
                return true;
            };
            self.faults
                .iter()
                .any(|&(lo, hi)| addr < hi && end > lo)
        }

        fn read_raw(&self, addr: u64, len: usize) -> Option<Vec<u8>> {
            if self.blocked(addr, len as u64) {
                return None;
            }
            let mut out = Vec::with_capacity(len);
            for i in 0..len {
                out.push(*self.mem.get(&addr.wrapping_add(i as u64))?);
            }
            Some(out)
        }

        fn get_u64_mem(&self, addr: u64) -> Option<u64> {
            let raw = self.read_raw(addr, 8)?;
            Some(u64::from_le_bytes(raw.try_into().ok()?))
        }

        fn get_u32_mem(&self, addr: u64) -> Option<u32> {
            let raw = self.read_raw(addr, 4)?;
            Some(u32::from_le_bytes(raw.try_into().ok()?))
        }

        fn setup_event(&mut self, listener: u64, event: u64, words: [u32; 6]) {
            self.put_u32(listener.wrapping_sub(4), K_QUEUE);
            self.put_words(event, words);
        }

        fn label_of(&self, text: &str) -> u32 {
            *self.text_labels.get(text).unwrap()
        }

    }

    fn hx(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{:02X}", b)).collect()
    }

    impl Host for Mock {
        fn blip_base(&self) -> u64 {
            self.blip_base
        }

        fn log(&mut self, line: String) {
            self.logs.push(line);
        }

        fn heap_init(&mut self, image: u64, build: u32) -> Option<String> {
            self.calls.push(format!("heap_init {:X} {}", image, build));
            self.heap_init_err.clone()
        }

        fn text_init(&mut self, image: u64, build: u32) -> Option<String> {
            self.calls.push(format!("text_init {:X} {}", image, build));
            self.text_init_err.clone()
        }

        fn tint_init(&mut self, image: u64, build: u32, log: bool) -> Option<String> {
            self.calls.push(format!("tint_init {:X} {} log={}", image, build, log));
            self.tint_init_err.clone()
        }

        fn tint_available(&mut self) -> bool {
            self.calls.push("tint_available".to_string());
            self.tint_avail
        }

        fn tint_close(&mut self) {
            self.calls.push("tint_close".to_string());
        }

        fn text_add(&mut self, text: &str) -> u32 {
            self.calls.push(format!("text_add {}", text));
            if self.text_zero {
                return 0;
            }
            if let Some(id) = self.text_labels.get(text) {
                return *id;
            }
            let id = self.next_label;
            self.next_label += 1;
            self.text_labels.insert(text.to_string(), id);
            id
        }

        fn detour(
            &mut self,
            image: u64,
            build: u32,
            rva: u32,
            prefix: &[u8],
            handler: Handler,
            original: &mut u64,
        ) -> Option<String> {
            self.calls.push(format!(
                "detour {:X} {} rva={:X} handler={:?} prefix={}",
                image,
                build,
                rva,
                handler,
                hx(prefix)
            ));
            if let Some(error) = self.detour_errs.get(&rva) {
                return Some(error.clone());
            }
            *original = self.next_original;
            self.next_original += 0x10;
            None
        }

        fn redirect(
            &mut self,
            image: u64,
            build: u32,
            call_rva: u32,
            target_rva: u32,
            handler: Handler,
            original: &mut u64,
        ) -> Option<String> {
            self.calls.push(format!(
                "redirect {:X} {} call={:X} target={:X} handler={:?}",
                image, build, call_rva, target_rva, handler
            ));
            if let Some(error) = self.redirect_errs.get(&call_rva) {
                return Some(error.clone());
            }
            *original = self.next_original;
            self.next_original += 0x10;
            None
        }

        fn heap_active(&mut self) -> bool {
            self.calls.push("heap_active".to_string());
            self.heap_active
        }

        fn heap_owner(&mut self) -> bool {
            self.calls.push("heap_owner".to_string());
            self.heap_owner
        }

        fn heap_observe(&mut self) -> u32 {
            self.calls.push("heap_observe".to_string());
            self.heap_observe
        }

        fn heap_install(&mut self, tabs: &[Tab], masks: &[u32], sidebar: &mut Vec<Visible>) -> bool {
            self.calls.push(format!(
                "heap_install tabs={:?} masks={:?}",
                tabs, masks
            ));
            self.installs.push((tabs.to_vec(), masks.to_vec()));
            if self.heap_install_ok {
                *sidebar = self.sidebar.clone();
            }
            self.heap_install_ok
        }

        fn heap_restore(&mut self) -> bool {
            self.calls.push("heap_restore".to_string());
            self.heap_restore_ok
        }

        fn heap_refresh(&mut self) -> bool {
            self.calls.push("heap_refresh".to_string());
            self.heap_refresh_ok
        }

        fn heap_show(
            &mut self,
            current: u32,
            label: u32,
            rows: &[Row],
            focus: u32,
            refocus: bool,
        ) -> bool {
            self.calls.push(format!(
                "heap_show current={} label={} focus={} refocus={} rows={:?}",
                current, label, focus, refocus, rows
            ));
            self.shows.push(ShowCall {
                current,
                label,
                rows: rows.to_vec(),
                focus,
                refocus,
            });
            self.heap_show_ok
        }

        fn heap_error(&mut self) -> String {
            self.calls.push("heap_error".to_string());
            self.heap_error.clone()
        }

        fn heap_on_type(&mut self, cell: u64) {
            self.calls.push(format!("heap_on_type {:X}", cell));
        }

        fn heap_on_register(&mut self, cell: u64) -> bool {
            self.calls.push(format!("heap_on_register {:X}", cell));
            self.heap_register_ok
        }

        fn heap_on_unregister(&mut self, cell: u64) {
            self.calls.push(format!("heap_on_unregister {:X}", cell));
            if self.flip_active_on_unregister {
                self.heap_active = false;
            }
        }

        fn heap_deliver(&mut self, id: u32, listener: u64, ev: &mut [u32; 6]) -> bool {
            self.calls.push(format!(
                "heap_deliver id={} listener={:X} ev={:?}",
                id, listener, ev
            ));
            self.deliver_calls.push((id, listener, *ev));
            self.heap_deliver_ok
        }

        fn heap_realize(&mut self, a: u64, b: u32, c: u32) -> bool {
            self.calls.push(format!("heap_realize {:X} {} {}", a, b, c));
            self.heap_realize_ok
        }

        fn read_u32(&mut self, addr: u64) -> Option<u32> {
            self.get_u32_mem(addr)
        }

        fn read_words(&mut self, addr: u64, out: &mut [u32; 6]) -> bool {
            let Some(raw) = self.read_raw(addr, 24) else {
                return false;
            };
            for i in 0..6 {
                out[i] = u32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap());
            }
            true
        }

        fn read_u64(&mut self, addr: u64) -> Option<u64> {
            self.get_u64_mem(addr)
        }

        fn read_u64s(&mut self, addr: u64, out: &mut [u64; 3]) -> bool {
            let Some(raw) = self.read_raw(addr, 24) else {
                return false;
            };
            for i in 0..3 {
                out[i] = u64::from_le_bytes(raw[i * 8..i * 8 + 8].try_into().unwrap());
            }
            true
        }

        fn write_u64(&mut self, addr: u64, value: u64) -> bool {
            if self.blocked(addr, 8) {
                return false;
            }
            self.put_bytes(addr, &value.to_le_bytes());
            true
        }

        fn query(
            &mut self,
            index: usize,
            table: u64,
            count: u16,
            group: u32,
            key: u32,
            out: u64,
        ) -> u8 {
            self.calls.push(format!(
                "query {} table={:X} count={} group={} key={} out={:X}",
                index, table, count, group, key, out
            ));
            self.query_calls
                .push((index, table, count, group, key, out));
            if let Some(value) = self.query_write {
                if out != 0 {
                    self.put_u64(out, value);
                }
            }
            self.query_result
        }

        fn check_pin(&mut self, data: u64, pin: u64, node: u64) -> u8 {
            self.calls
                .push(format!("check_pin data={:X} pin={:X} node={}", data, pin, node));
            self.pin_calls.push((data, pin, node));
            self.check_pin_result
        }

        fn add_type(&mut self, cell: u64, context: u64) {
            self.calls.push(format!("add_type {:X} {:X}", cell, context));
        }

        fn add_source(&mut self, cell: u64, context: u64) {
            self.calls.push(format!("add_source {:X} {:X}", cell, context));
        }

        fn drop_source(&mut self, cell: u64, context: u64) {
            self.calls.push(format!("drop_source {:X} {:X}", cell, context));
        }

        fn visit(&mut self, thread: u64) {
            self.calls.push(format!("visit {:X}", thread));
        }

        fn deliver(&mut self, listener: u64, event: u64) {
            self.calls
                .push(format!("deliver {:X} {:X}", listener, event));
        }

        fn invoke(&mut self, cell: u64) {
            self.calls.push(format!("invoke {:X}", cell));
        }
    }

    fn ev(ev_type: u32, index: u32, control: u32) -> [u32; 6] {
        [ev_type, index, control, 0, 0, 0]
    }

    fn setup_team(c: &mut MapCategories, m: &mut Mock) {
        let mut tab = Request::new(Action::Tab, Some(OWNER), "team");
        tab.text = "Team".to_string();
        assert_eq!(c.edit(m, &tab), None);
        let mut group = Request::new(Action::Group, Some(OWNER), "squad");
        group.parent = "team".to_string();
        group.text = "Squad".to_string();
        assert_eq!(c.edit(m, &group), None);
        let mut heading = Request::new(Action::Heading, Some(OWNER), "");
        heading.parent = "squad".to_string();
        heading.text = "Bosses".to_string();
        assert_eq!(c.edit(m, &heading), None);
        for handle in [42, 43] {
            let mut assign = Request::new(Action::Assign, Some(OWNER), "");
            assign.parent = "squad".to_string();
            assign.handle = handle;
            assert_eq!(c.edit(m, &assign), None);
        }
        let mut hide = Request::new(Action::Visibility, Some(OWNER), "personal");
        hide.visible = false;
        assert_eq!(c.edit(m, &hide), None);
    }

    fn ready(log: bool) -> (MapCategories, Mock) {
        let mut m = Mock::new();
        let mut c = MapCategories::new();
        assert_eq!(c.init(&mut m, IMAGE, K_BUILD, log), None);
        m.calls.clear();
        m.logs.clear();
        (c, m)
    }

    fn opened_module(log: bool) -> (MapCategories, Mock) {
        let (mut c, mut m) = ready(log);
        setup_team(&mut c, &mut m);
        let team_label = m.label_of("Team");
        m.sidebar = vec![Visible {
            id: 10,
            label: team_label,
            custom: 0,
        }];
        c.on_register(&mut m, 0x11, 0x22);
        let event = EVENT;
        m.setup_event(LISTENER, event, ev(K_FOCUS, 0, K_MENU));
        c.on_event(&mut m, LISTENER, event);
        assert!(c.opened.first_focus);
        assert!(c.pending);
        c.on_visit(&mut m, 0x33);
        assert!(c.opened.installed);
        m.calls.clear();
        m.logs.clear();
        (c, m)
    }

    #[test]
    fn constants_match_cpp() {
        assert_eq!(K_DEFAULT_COLOR, 0xFFFF_FFFF);
        assert_eq!(K_BUILD, 1_794_606_036);
        assert_eq!(K_RULE_ALWAYS, 0x1C2B_877D);
        assert_eq!(K_CUSTOM, 0x564D_464C);
        assert_eq!(K_FOCUS, 0x9847_50E7);
        assert_eq!(K_CHOOSE, 0xB841_988C);
        assert_eq!(K_MENU, 0x2992_CAE8);
        assert_eq!(K_ROWS, 0x612E_C968);
        assert_eq!(K_QUEUE, 0x7EE5_DFB9);
        assert_eq!(K_RIGHT, 0x79B7_A4BC);
        assert_eq!(K_LEFT, 0x3741_8674);
        assert_eq!(K_BACK, 0x48DA_7A6D);
        assert_eq!(K_ATTEMPT_LIMIT, 16);
        assert_eq!(K_TEMPLATE_COUNT, 15);
        assert_eq!(K_PIN_HANDLE_OFFSET, 0x140);
        assert_eq!(K_CALL_COUNT, 0x1_0000_0003);
        assert_eq!(K_TYPE_RVA, 0x44CD140);
        assert_eq!(K_REGISTER_RVA, 0x44CCEE0);
        assert_eq!(K_UNREGISTER_RVA, 0x44CE460);
        assert_eq!(K_VISIT_CALL_RVA, 0x3DE204F);
        assert_eq!(K_VISIT_TARGET_RVA, 0x3DE2540);
        assert_eq!(K_EVENT_CALL_RVA, 0x547A705);
        assert_eq!(K_EVENT_TARGET_RVA, 0xB449B0);
        assert_eq!(K_INVOKE_CALL_RVA, 0x2303B62);
        assert_eq!(K_INVOKE_TARGET_RVA, 0xB7B6B0);
        assert_eq!(K_PIN_RVA, 0x22AD500);
        assert_eq!(
            K_SEARCH_CALL_RVAS,
            [0x2B1822C, 0x2B18297, 0x2B182F5, 0x2B18173]
        );
        assert_eq!(K_SEARCH_TARGET_RVA, 0x22DDED0);
    }

    #[test]
    fn init_validates_and_installs_every_hook_in_order() {
        let mut m = Mock::new();
        let mut c = MapCategories::new();
        assert_eq!(
            c.init(&mut m, 0, K_BUILD, true),
            Some("unsupported map layout".to_string())
        );
        assert_eq!(
            c.init(&mut m, IMAGE, K_BUILD + 1, true),
            Some("unsupported map layout".to_string())
        );
        m.blip_base = 0;
        assert_eq!(
            c.init(&mut m, IMAGE, K_BUILD, true),
            Some("unsupported map layout".to_string())
        );
        assert!(m.calls.is_empty());
        assert!(m.logs.is_empty());
        assert!(!c.ready());

        m.blip_base = 0x1000;
        assert_eq!(c.init(&mut m, IMAGE, K_BUILD, true), None);
        let source = hx(&map_hooks::K_PREFIX_SOURCE);
        let filter = hx(&map_hooks::K_PREFIX_FILTER);
        let expected = vec![
            "heap_init 140000000 1794606036".to_string(),
            "text_init 140000000 1794606036".to_string(),
            format!(
                "detour 140000000 1794606036 rva=44CD140 handler=OnType prefix={}",
                source
            ),
            format!(
                "detour 140000000 1794606036 rva=44CCEE0 handler=OnRegister prefix={}",
                source
            ),
            format!(
                "detour 140000000 1794606036 rva=44CE460 handler=OnUnregister prefix={}",
                source
            ),
            "redirect 140000000 1794606036 call=3DE204F target=3DE2540 handler=OnVisit"
                .to_string(),
            "redirect 140000000 1794606036 call=547A705 target=B449B0 handler=OnEvent"
                .to_string(),
            "redirect 140000000 1794606036 call=2303B62 target=B7B6B0 handler=OnInvoke"
                .to_string(),
            format!(
                "detour 140000000 1794606036 rva=22AD500 handler=MatchesPin prefix={}",
                filter
            ),
            "redirect 140000000 1794606036 call=2B1822C target=22DDED0 handler=Search(0)"
                .to_string(),
            "redirect 140000000 1794606036 call=2B18297 target=22DDED0 handler=Search(1)"
                .to_string(),
            "redirect 140000000 1794606036 call=2B182F5 target=22DDED0 handler=Search(2)"
                .to_string(),
            "redirect 140000000 1794606036 call=2B18173 target=22DDED0 handler=Search(3)"
                .to_string(),
            "tint_init 140000000 1794606036 log=true".to_string(),
        ];
        assert_eq!(m.calls, expected);
        assert_eq!(m.logs, vec!["native categories ready".to_string()]);
        assert!(c.ready());
        assert_eq!(c.add_type, 0xA000);
        assert_eq!(c.add_source, 0xA010);
        assert_eq!(c.drop_source, 0xA020);
        assert_eq!(c.visit, 0xA030);
        assert_eq!(c.deliver, 0xA040);
        assert_eq!(c.invoke, 0xA050);
        assert_eq!(c.check_pin, 0xA060);
        assert_eq!(c.queries, [0xA070, 0xA080, 0xA090, 0xA0A0]);

        let len = m.calls.len();
        assert_eq!(c.init(&mut m, 0, 0, false), None);
        assert_eq!(m.calls.len(), len);
    }

    #[test]
    fn init_reports_heap_text_and_hook_failures_without_starting() {
        let mut m = Mock::new();
        m.heap_init_err = Some("heap init failed".to_string());
        let mut c = MapCategories::new();
        assert_eq!(
            c.init(&mut m, IMAGE, K_BUILD, true),
            Some("heap init failed".to_string())
        );
        assert_eq!(m.calls, vec!["heap_init 140000000 1794606036"]);
        assert!(!c.ready());
        assert!(m.logs.is_empty());

        let mut m = Mock::new();
        m.text_init_err = Some("text init failed".to_string());
        let mut c = MapCategories::new();
        assert_eq!(
            c.init(&mut m, IMAGE, K_BUILD, true),
            Some("text init failed".to_string())
        );
        assert_eq!(
            m.calls,
            vec![
                "heap_init 140000000 1794606036",
                "text_init 140000000 1794606036"
            ]
        );
        assert!(!c.ready());

        let detours = [
            K_TYPE_RVA,
            K_REGISTER_RVA,
            K_UNREGISTER_RVA,
            K_PIN_RVA,
        ];
        let redirects = [
            K_VISIT_CALL_RVA,
            K_EVENT_CALL_RVA,
            K_INVOKE_CALL_RVA,
            K_SEARCH_CALL_RVAS[0],
            K_SEARCH_CALL_RVAS[1],
            K_SEARCH_CALL_RVAS[2],
            K_SEARCH_CALL_RVAS[3],
        ];
        for rva in detours {
            let mut m = Mock::new();
            m.detour_errs.insert(rva, "detour failed".to_string());
            let mut c = MapCategories::new();
            assert_eq!(
                c.init(&mut m, IMAGE, K_BUILD, true),
                Some("detour failed".to_string())
            );
            assert!(!c.ready());
            assert!(m.logs.is_empty());
            assert!(!m.calls.iter().any(|s| s.starts_with("tint_init")));
            let last = m.calls.last().unwrap();
            assert!(last.starts_with(&format!("detour 140000000 1794606036 rva={:X} ", rva)));
        }
        for rva in redirects {
            let mut m = Mock::new();
            m.redirect_errs.insert(rva, "redirect failed".to_string());
            let mut c = MapCategories::new();
            assert_eq!(
                c.init(&mut m, IMAGE, K_BUILD, true),
                Some("redirect failed".to_string())
            );
            assert!(!c.ready());
            assert!(m.logs.is_empty());
            assert!(!m.calls.iter().any(|s| s.starts_with("tint_init")));
            let last = m.calls.last().unwrap();
            assert!(last.starts_with(&format!(
                "redirect 140000000 1794606036 call={:X} ",
                rva
            )));
        }
    }

    #[test]
    fn tint_warning_does_not_block_ready_and_obey_log_gate() {
        let mut m = Mock::new();
        m.tint_init_err = Some("no tint".to_string());
        let mut c = MapCategories::new();
        assert_eq!(c.init(&mut m, IMAGE, K_BUILD, true), None);
        assert_eq!(
            m.logs,
            vec![
                "tab colours unavailable: no tint".to_string(),
                "native categories ready".to_string()
            ]
        );
        assert!(c.ready());

        let mut m = Mock::new();
        m.tint_init_err = Some("no tint".to_string());
        let mut c = MapCategories::new();
        assert_eq!(c.init(&mut m, IMAGE, K_BUILD, false), None);
        assert!(m.logs.is_empty());
        assert_eq!(
            m.calls.last().unwrap(),
            "tint_init 140000000 1794606036 log=false"
        );
        assert!(c.ready());
    }

    #[test]
    fn edit_forget_and_release_follow_catalog_and_tint_rules() {
        let mut m = Mock::new();
        let mut c = MapCategories::new();
        let mut tab = Request::new(Action::Tab, Some(OWNER), "team");
        tab.text = "Team".to_string();
        assert_eq!(c.edit(&mut m, &tab), Some("map_unavailable"));
        assert!(m.calls.is_empty());
        assert_eq!(c.init(&mut m, IMAGE, K_BUILD, true), None);
        m.calls.clear();
        m.tint_avail = false;
        let mut color = Request::new(Action::IconColor, Some(OWNER), "team");
        color.icon_color = 0x112233;
        assert_eq!(c.edit(&mut m, &color), Some("color_unavailable"));
        let mut highlight = Request::new(Action::HighlightColor, Some(OWNER), "team");
        highlight.highlight_color = 0x445566;
        assert_eq!(c.edit(&mut m, &highlight), Some("color_unavailable"));
        assert_eq!(
            m.calls,
            vec!["tint_available".to_string(), "tint_available".to_string()]
        );
        m.calls.clear();
        assert_eq!(c.edit(&mut m, &tab), None);
        assert_eq!(m.calls, vec!["text_add Team".to_string()]);
        m.calls.clear();
        m.tint_avail = true;
        let mut missing = Request::new(Action::IconColor, Some(OWNER), "missing");
        missing.icon_color = 1;
        assert_eq!(c.edit(&mut m, &missing), Some("unknown_category"));
        assert_eq!(m.calls, vec!["tint_available".to_string()]);
        m.calls.clear();
        assert_eq!(c.edit(&mut m, &color), None);
        assert_eq!(c.catalog.nodes[&1].icon_color, 0x112233);
        assert_eq!(m.calls, vec!["tint_available".to_string()]);
        m.calls.clear();
        m.text_zero = true;
        let mut group = Request::new(Action::Group, Some(OWNER), "squad");
        group.parent = "team".to_string();
        group.text = "Squad".to_string();
        assert_eq!(c.edit(&mut m, &group), Some("invalid_label"));
        assert_eq!(m.calls, vec!["text_add Squad".to_string()]);
        m.calls.clear();
        m.text_zero = false;
        assert_eq!(c.edit(&mut m, &group), None);
        for handle in [42, 43] {
            let mut assign = Request::new(Action::Assign, Some(OWNER), "");
            assign.parent = "squad".to_string();
            assign.handle = handle;
            assert_eq!(c.edit(&mut m, &assign), None);
        }
        let markers = |c: &MapCategories| -> Vec<u32> {
            c.catalog.nodes[&2]
                .items
                .iter()
                .filter(|i| i.row.kind == Kind::Marker)
                .map(|i| i.row.value)
                .collect()
        };
        assert_eq!(markers(&c), vec![42, 43]);
        c.forget(OWNER, 42);
        assert_eq!(markers(&c), vec![43]);
        c.forget(OWNER, 999);
        assert_eq!(markers(&c), vec![43]);
        c.release(OWNER);
        assert!(c.catalog.nodes.is_empty());
        assert!(c.catalog.hidden.is_empty());
    }

    #[test]
    fn register_first_focus_install_and_show_selection_flow() {
        let (mut c, mut m) = ready(true);
        setup_team(&mut c, &mut m);
        let team_label = m.label_of("Team");
        let squad_label = m.label_of("Squad");
        m.sidebar = vec![Visible {
            id: 10,
            label: team_label,
            custom: 0,
        }];
        m.calls.clear();
        m.logs.clear();
        c.on_register(&mut m, 0x1111, 0x2222);
        assert_eq!(
            m.calls,
            vec![
                "add_source 1111 2222",
                "heap_on_register 1111",
                "tint_close"
            ]
        );
        assert!(c.watching);
        assert_eq!(c.opened.data.nodes.len(), 2);
        assert_eq!(c.opened.data.hidden.len(), 1);
        assert!(!c.pending);

        m.calls.clear();
        let event = EVENT;
        m.setup_event(LISTENER, event, ev(K_FOCUS, 0, K_MENU));
        c.on_event(&mut m, LISTENER, event);
        assert_eq!(
            m.calls,
            vec![format!("deliver {:X} {:X}", LISTENER, event)]
        );
        assert!(c.opened.first_focus);
        assert!(c.pending);
        assert_eq!(c.opened.nav.root, 0);

        m.calls.clear();
        c.on_visit(&mut m, 0x3333);
        assert_eq!(m.calls.len(), 6);
        assert_eq!(m.calls[0], "heap_owner");
        assert_eq!(m.calls[1], "heap_active");
        assert_eq!(m.calls[2], "heap_owner");
        assert_eq!(m.calls[3], "heap_observe");
        assert!(m.calls[4].starts_with("heap_install "));
        assert_eq!(m.calls[5], "visit 3333");
        assert!(c.opened.installed);
        assert_eq!(c.opened.templates, K_TEMPLATE_COUNT);
        assert_eq!(c.opened.ids, vec![1]);
        assert_eq!(c.opened.sidebar, m.sidebar);
        assert!(!c.pending);
        assert!(m.logs.is_empty());
        assert_eq!(m.installs.len(), 1);
        let (tabs, masks) = &m.installs[0];
        assert_eq!(
            tabs,
            &vec![Tab {
                label: team_label,
                picture: u64::from(crate::map_catalog::K_DEFAULT_TAB_ICON),
                marked: false,
                icon_color: K_DEFAULT_COLOR,
                highlight_color: K_DEFAULT_COLOR,
            }]
        );
        assert_eq!(masks, &vec![crate::map_catalog::stock("personal")]);

        m.calls.clear();
        let open_event = EVENT + 0x100;
        m.setup_event(LISTENER, open_event, ev(K_FOCUS, 0, K_MENU));
        c.on_event(&mut m, LISTENER, open_event);
        assert!(m.calls.is_empty());
        assert_eq!(c.opened.nav.root, 1);
        assert_eq!(c.opened.nav.items.len(), 1);
        assert!(c.opened.refocus);
        assert!(c.opened.changed);
        assert!(c.pending);

        m.calls.clear();
        c.on_visit(&mut m, 0x4444);
        assert_eq!(m.calls.len(), 6);
        assert_eq!(m.calls[0], "heap_owner");
        assert_eq!(m.calls[1], "heap_active");
        assert_eq!(m.calls[2], "heap_owner");
        assert!(m.calls[3].starts_with("heap_show "));
        assert_eq!(m.calls[4], "heap_refresh");
        assert_eq!(m.calls[5], "visit 4444");
        assert_eq!(m.shows.len(), 1);
        assert_eq!(m.shows[0].current, 1);
        assert_eq!(m.shows[0].label, team_label);
        assert_eq!(m.shows[0].focus, 0);
        assert!(m.shows[0].refocus);
        assert_eq!(
            m.shows[0].rows,
            vec![Row {
                kind: Kind::Group,
                value: squad_label,
                symbol: 42,
            }]
        );
        assert!(!c.opened.refocus);
        assert!(!c.opened.changed);
        assert!(!c.pending);
        assert!(c.filtering);
        assert_eq!(
            c.selected.as_ref().map(|s| s.keys.clone()),
            Some(vec![42, 43])
        );
        assert_eq!(c.opened.preview, 1);
        assert!(m.logs.is_empty());

        m.calls.clear();
        c.on_visit(&mut m, 0x5555);
        assert_eq!(m.calls, vec!["visit 5555".to_string()]);

        m.calls.clear();
        m.logs.clear();
        c.filtering = false;
        c.opened.changed = true;
        c.opened.refocus = false;
        c.pending = true;
        m.heap_refresh_ok = false;
        c.on_visit(&mut m, 0x6666);
        assert_eq!(m.logs, vec!["map refresh unavailable".to_string()]);
        assert_eq!(
            c.selected.as_ref().map(|s| s.keys.clone()),
            Some(vec![42, 43])
        );
        assert!(c.filtering);
        assert!(m.calls.iter().any(|s| s == "heap_refresh"));
        assert!(m.calls.iter().any(|s| s.starts_with("heap_show ")));
        assert!(!c.opened.refocus);
    }

    #[test]
    fn install_retries_capped_then_succeeds_and_empty_install_skips_heap() {
        let (mut c, mut m) = ready(true);
        setup_team(&mut c, &mut m);
        c.on_register(&mut m, 1, 2);
        c.opened.first_focus = true;
        let team_label = m.label_of("Team");
        m.sidebar = vec![Visible {
            id: 10,
            label: team_label,
            custom: 0,
        }];
        m.heap_install_ok = false;
        m.heap_error = "no sidebar".to_string();
        c.pending = true;
        for attempt in 1..=15u32 {
            m.calls.clear();
            m.logs.clear();
            c.on_visit(&mut m, u64::from(attempt));
            assert_eq!(c.opened.attempts, attempt);
            assert!(c.pending);
            assert!(!c.opened.installed);
            assert!(m.logs.is_empty());
            assert!(!m.calls.iter().any(|s| s == "heap_error"));
            assert_eq!(
                m.calls
                    .iter()
                    .filter(|s| s.starts_with("heap_install "))
                    .count(),
                1
            );
        }
        m.calls.clear();
        m.logs.clear();
        m.heap_error = "boom".to_string();
        c.on_visit(&mut m, 16);
        assert_eq!(c.opened.attempts, 16);
        assert!(!c.pending);
        assert!(!c.opened.installed);
        assert_eq!(m.logs, vec!["sidebar skipped: boom".to_string()]);
        assert_eq!(
            m.calls.iter().filter(|s| *s == "heap_error").count(),
            1
        );

        m.calls.clear();
        m.logs.clear();
        c.on_visit(&mut m, 17);
        assert_eq!(c.opened.attempts, 16);
        assert_eq!(m.calls, vec!["visit 11".to_string()]);

        m.heap_install_ok = true;
        c.pending = true;
        m.calls.clear();
        m.logs.clear();
        c.on_visit(&mut m, 18);
        assert!(c.opened.installed);
        assert!(!c.pending);
        assert_eq!(c.opened.attempts, 16);
        assert_eq!(c.opened.ids, vec![1]);
        assert_eq!(c.opened.sidebar, m.sidebar);
        assert!(m.logs.is_empty());

        let (mut c, mut m) = ready(true);
        c.watching = true;
        c.opened.first_focus = true;
        c.pending = true;
        m.calls.clear();
        m.logs.clear();
        c.on_visit(&mut m, 99);
        assert!(c.opened.installed);
        assert!(!c.pending);
        assert_eq!(c.opened.templates, K_TEMPLATE_COUNT);
        assert_eq!(
            m.calls,
            vec![
                "heap_owner",
                "heap_active",
                "heap_owner",
                "heap_observe",
                "visit 63"
            ]
        );
        assert!(m.logs.is_empty());
    }

    #[test]
    fn restore_and_strip_failure_paths_trace_and_clear() {
        let (mut c, mut m) = opened_module(true);
        c.opened.return_stock = true;
        c.opened.changed = false;
        c.pending = true;
        m.calls.clear();
        m.logs.clear();
        m.heap_restore_ok = false;
        m.heap_error = "restore broke".to_string();
        c.on_visit(&mut m, 7);
        assert_eq!(
            m.calls,
            vec![
                "heap_owner",
                "heap_active",
                "heap_owner",
                "heap_restore",
                "heap_error",
                "heap_refresh",
                "visit 7"
            ]
        );
        assert_eq!(m.logs, vec!["restore: restore broke".to_string()]);
        assert!(!c.opened.return_stock);

        c.opened.return_stock = true;
        c.pending = true;
        m.heap_restore_ok = true;
        m.calls.clear();
        m.logs.clear();
        c.on_visit(&mut m, 8);
        assert_eq!(
            m.calls,
            vec![
                "heap_owner",
                "heap_active",
                "heap_owner",
                "heap_restore",
                "heap_refresh",
                "visit 8"
            ]
        );
        assert!(m.logs.is_empty());

        c.opened.return_stock = true;
        c.pending = true;
        m.heap_refresh_ok = false;
        m.calls.clear();
        m.logs.clear();
        c.on_visit(&mut m, 0x1234);
        assert_eq!(
            m.calls,
            vec![
                "heap_owner",
                "heap_active",
                "heap_owner",
                "heap_restore",
                "heap_refresh",
                "visit 1234"
            ]
        );
        assert_eq!(
            m.logs,
            vec!["stock map refresh unavailable".to_string()]
        );
        assert!(!c.opened.return_stock);
        m.heap_refresh_ok = true;

        c.opened.return_stock = true;
        c.ready = false;
        c.watching = true;
        c.opened.installed = true;
        c.opened.first_focus = true;
        c.opened.templates = K_TEMPLATE_COUNT;
        c.opened.changed = false;
        m.calls.clear();
        m.logs.clear();
        c.process(&mut m);
        assert_eq!(
            m.calls,
            vec![
                "heap_active",
                "heap_owner",
                "heap_restore"
            ]
        );
        assert!(c.opened.return_stock);
        assert!(m.logs.is_empty());
        c.opened.return_stock = false;
        c.ready = true;

        c.opened.nav.open(&c.opened.data, 1);
        c.opened.changed = true;
        c.opened.refocus = true;
        c.pending = true;
        c.filtering = true;
        c.selected = Some(Selection { keys: vec![42] });
        m.heap_show_ok = false;
        m.heap_error = "show broke".to_string();
        m.calls.clear();
        m.logs.clear();
        c.on_visit(&mut m, 9);
        assert_eq!(m.calls.len(), 6);
        assert_eq!(m.calls[0], "heap_owner");
        assert_eq!(m.calls[1], "heap_active");
        assert_eq!(m.calls[2], "heap_owner");
        assert!(m.calls[3].starts_with("heap_show "));
        assert_eq!(m.calls[4], "heap_error");
        assert_eq!(m.calls[5], "visit 9");
        assert_eq!(
            m.logs,
            vec!["strip skipped: tab=1 group=0 show broke".to_string()]
        );
        assert!(c.opened.refocus);
        assert!(!c.filtering);
        assert!(c.selected.is_none());
        assert!(!c.opened.changed);

        c.opened.nav.items.clear();
        c.opened.changed = true;
        c.pending = true;
        c.filtering = true;
        c.selected = Some(Selection { keys: vec![7] });
        m.calls.clear();
        m.logs.clear();
        c.on_visit(&mut m, 10);
        assert_eq!(
            m.calls,
            vec![
                "heap_owner",
                "heap_active",
                "heap_owner",
                "heap_error",
                "visit A"
            ]
        );
        assert_eq!(
            m.logs,
            vec!["strip skipped: tab=1 group=0 show broke".to_string()]
        );
        assert!(!c.filtering);
        assert!(c.selected.is_none());

        c.opened.nav.items = c.opened.data.list(1);
        c.opened.changed = false;
        c.pending = true;
        m.heap_show_ok = true;
        m.calls.clear();
        m.logs.clear();
        c.on_visit(&mut m, 11);
        assert_eq!(
            m.calls,
            vec!["heap_owner", "heap_active", "heap_owner", "visit B"]
        );
        assert!(m.logs.is_empty());
    }

    #[test]
    fn pause_integration_disables_once_and_clears_selection() {
        let (mut c, mut m) = opened_module(true);
        c.watching = true;
        c.pending = true;
        c.filtering = true;
        c.selected = Some(Selection { keys: vec![1, 2] });
        m.calls.clear();
        m.logs.clear();
        c.pause_integration(&mut m, "updating the map");
        assert!(!c.ready());
        assert!(!c.watching);
        assert!(!c.pending);
        assert!(!c.filtering);
        assert!(c.selected.is_none());
        assert_eq!(m.calls, vec!["tint_close".to_string()]);
        assert_eq!(
            m.logs,
            vec!["native categories disabled: updating the map".to_string()]
        );
        assert!(c.opened.installed);
        m.calls.clear();
        m.logs.clear();
        c.pause_integration(&mut m, "again");
        assert!(m.calls.is_empty());
        assert!(m.logs.is_empty());
    }

    #[test]
    fn handle_gates_drawing_installation_stale_and_custom_rows() {
        let (mut c, mut m) = ready(true);
        setup_team(&mut c, &mut m);
        c.on_register(&mut m, 1, 2);
        let mut e = ev(K_FOCUS, 0, K_MENU);
        assert!(!c.handle(&mut m, LISTENER, &mut e));
        assert!(c.opened.first_focus);
        assert!(c.pending);
        assert_eq!(c.opened.nav.root, 0);

        let (mut c, mut m) = opened_module(true);
        c.opened.drawing = true;
        m.calls.clear();
        let original = ev(K_FOCUS, 0, K_MENU);
        let mut e = original;
        assert!(c.handle(&mut m, LISTENER, &mut e));
        let mut e = ev(K_FOCUS, 0, K_ROWS);
        assert!(c.handle(&mut m, LISTENER, &mut e));
        let right = ev(K_FOCUS, 0, K_RIGHT);
        let mut e = right;
        assert!(!c.handle(&mut m, LISTENER, &mut e));
        assert!(m.calls.is_empty());
        assert_eq!(e, right);
        assert_eq!(original, ev(K_FOCUS, 0, K_MENU));

        let (mut c, mut m) = opened_module(true);
        c.opened.sidebar = vec![Visible {
            id: 10,
            label: 1,
            custom: 0,
        }];
        let mut e = ev(K_FOCUS, 5, K_MENU);
        m.calls.clear();
        m.logs.clear();
        assert!(c.handle(&mut m, LISTENER, &mut e));
        assert_eq!(m.logs, vec!["ignored stale sidebar index 5".to_string()]);
        assert!(c.opened.warned_translation);
        m.logs.clear();
        assert!(c.handle(&mut m, LISTENER, &mut e));
        assert!(m.logs.is_empty());
        c.opened.warned_translation = false;
        c.opened.sidebar.clear();
        assert!(!c.handle(&mut m, LISTENER, &mut e));
        assert!(m.logs.is_empty());
        assert!(!c.opened.warned_translation);

        let (mut c, mut m) = opened_module(true);
        c.opened.sidebar = vec![Visible {
            id: 10,
            label: 1,
            custom: 5,
        }];
        let mut e = ev(K_FOCUS, 0, K_MENU);
        assert!(c.handle(&mut m, LISTENER, &mut e));
        assert_eq!(c.opened.nav.root, 0);
        assert!(!c.pending);

        let (mut c, mut m) = opened_module(true);
        let mut e = ev(K_FOCUS, 0, K_MENU);
        assert!(c.handle(&mut m, LISTENER, &mut e));
        assert_eq!(c.opened.nav.root, 1);
        assert_eq!(c.opened.nav.items.len(), 1);
        assert!(!c.opened.nav.inside);
        assert!(c.opened.refocus && c.opened.changed && c.pending);
        c.opened.refocus = false;
        c.opened.changed = false;
        c.pending = false;
        let mut e = ev(K_CHOOSE, 0, K_MENU);
        assert!(c.handle(&mut m, LISTENER, &mut e));
        assert_eq!(c.opened.nav.root, 1);
        assert!(c.opened.nav.inside);
        assert!(!c.opened.refocus && !c.opened.changed && !c.pending);
    }

    #[test]
    fn handle_translates_stock_rows_and_clears_custom_navigation() {
        let (mut c, mut m) = opened_module(true);
        c.opened.sidebar = vec![Visible {
            id: 99,
            label: 5,
            custom: -1,
        }];
        m.calls.clear();
        m.logs.clear();
        m.deliver_calls.clear();
        let mut e = ev(K_FOCUS, 0, K_MENU);
        assert!(c.handle(&mut m, LISTENER, &mut e));
        assert_eq!(e[1], 99);
        assert_eq!(m.deliver_calls.len(), 1);
        assert_eq!(m.deliver_calls[0].0, 100);
        assert_eq!(m.deliver_calls[0].1, LISTENER);
        assert_eq!(m.deliver_calls[0].2[1], 99);
        assert_eq!(m.calls.len(), 1);
        assert!(m.calls[0].starts_with("heap_deliver id=100 "));

        c.opened.sidebar = vec![Visible {
            id: 0,
            label: 5,
            custom: -1,
        }];
        m.calls.clear();
        m.deliver_calls.clear();
        let mut e = ev(K_FOCUS, 0, K_MENU);
        assert!(!c.handle(&mut m, LISTENER, &mut e));
        assert!(m.calls.is_empty());
        assert!(m.deliver_calls.is_empty());

        c.opened.nav.open(&c.opened.data, 1);
        c.filtering = true;
        c.selected = Some(Selection { keys: vec![42] });
        c.opened.preview = 1;
        c.pending = false;
        c.opened.return_stock = false;
        let mut e = ev(K_FOCUS, 0, K_MENU);
        assert!(!c.handle(&mut m, LISTENER, &mut e));
        assert_eq!(c.opened.nav.root, 0);
        assert_eq!(c.opened.nav.group, 0);
        assert_eq!(c.opened.nav.items.len(), 0);
        assert!(c.selected.is_none());
        assert!(!c.filtering);
        assert_eq!(c.opened.preview, 0);
        assert!(c.opened.return_stock);
        assert!(c.pending);
        assert!(m.deliver_calls.is_empty());

        c.opened.sidebar = vec![Visible {
            id: 7,
            label: 5,
            custom: -1,
        }];
        c.opened.warned_translation = false;
        c.pending = false;
        c.opened.return_stock = false;
        m.heap_deliver_ok = false;
        m.heap_error = "deliver broke".to_string();
        m.calls.clear();
        m.logs.clear();
        m.deliver_calls.clear();
        let mut e = ev(K_FOCUS, 0, K_MENU);
        assert!(c.handle(&mut m, LISTENER, &mut e));
        assert_eq!(m.deliver_calls.len(), 1);
        assert_eq!(m.deliver_calls[0].0, 8);
        assert!(c.opened.warned_translation);
        assert_eq!(
            m.logs,
            vec!["skipped sidebar event 0 -> 7: deliver broke".to_string()]
        );
        m.logs.clear();
        let mut e = ev(K_FOCUS, 0, K_MENU);
        assert!(c.handle(&mut m, LISTENER, &mut e));
        assert!(m.logs.is_empty());
        assert_eq!(m.deliver_calls.len(), 2);
    }

    #[test]
    fn rows_and_control_events_navigate_enter_and_back() {
        let (mut c, mut m) = opened_module(true);
        let mut open = ev(K_FOCUS, 0, K_MENU);
        assert!(c.handle(&mut m, LISTENER, &mut open));
        assert_eq!(c.opened.nav.root, 1);
        c.opened.refocus = false;
        c.opened.changed = false;
        c.pending = false;

        let mut e = ev(K_FOCUS, 9, K_ROWS);
        assert!(c.handle(&mut m, LISTENER, &mut e));
        assert!(!c.pending && !c.opened.changed && !c.opened.refocus);
        let mut e = ev(K_FOCUS, 0, K_ROWS);
        assert!(c.handle(&mut m, LISTENER, &mut e));
        assert_eq!(c.opened.nav.focus, 0);
        assert!(!c.opened.nav.inside);
        assert!(!c.pending && !c.opened.changed && !c.opened.refocus);

        let mut e = ev(K_CHOOSE, 0, K_ROWS);
        assert!(c.handle(&mut m, LISTENER, &mut e));
        assert_eq!(c.opened.nav.root, 1);
        assert_eq!(c.opened.nav.group, 2);
        assert!(c.opened.nav.inside);
        assert_eq!(c.opened.nav.items.len(), 4);
        assert_eq!(c.opened.nav.focus, 2);
        assert!(c.opened.refocus && c.opened.changed && c.pending);

        c.opened.refocus = false;
        c.opened.changed = false;
        c.pending = false;
        let mut e = ev(K_CHOOSE, 0, K_ROWS);
        assert!(c.handle(&mut m, LISTENER, &mut e));
        assert_eq!(c.opened.nav.focus, 2);
        assert!(!c.pending && !c.opened.changed && !c.opened.refocus);

        let mut e = ev(K_FOCUS, 0, K_ROWS);
        assert!(c.handle(&mut m, LISTENER, &mut e));
        assert_eq!(c.opened.nav.focus, 3);
        assert!(c.opened.refocus && c.opened.changed && c.pending);

        c.opened.refocus = false;
        c.opened.changed = false;
        c.pending = false;
        let mut e = ev(K_FOCUS, 3, K_ROWS);
        assert!(c.handle(&mut m, LISTENER, &mut e));
        assert_eq!(c.opened.nav.focus, 3);
        assert!(!c.opened.refocus);
        assert!(c.opened.changed);
        assert!(c.pending);

        c.opened.refocus = false;
        c.opened.changed = false;
        c.pending = false;
        let mut e = ev(K_CHOOSE, 2, K_ROWS);
        assert!(c.handle(&mut m, LISTENER, &mut e));
        assert_eq!(c.opened.nav.focus, 2);
        assert!(!c.opened.refocus && !c.opened.changed && !c.pending);
        assert_eq!(c.opened.nav.group, 2);

        let mut e = ev(K_CHOOSE, 1, K_LEFT);
        assert!(c.handle(&mut m, LISTENER, &mut e));
        assert_eq!(c.opened.nav.group, 0);
        assert_eq!(c.opened.nav.root, 1);
        assert_eq!(c.opened.nav.focus, 0);
        assert!(c.opened.nav.inside);
        assert!(c.opened.refocus && c.opened.changed && c.pending);

        c.opened.refocus = false;
        c.opened.changed = false;
        c.pending = false;
        let mut e = ev(K_CHOOSE, 1, K_LEFT);
        assert!(!c.handle(&mut m, LISTENER, &mut e));
        assert!(!c.opened.nav.inside);
        assert!(!c.opened.refocus);
        assert!(c.opened.changed);
        assert!(c.pending);

        c.opened.refocus = false;
        c.opened.changed = false;
        c.pending = false;
        let mut e = ev(K_CHOOSE, 1, K_BACK);
        assert!(!c.handle(&mut m, LISTENER, &mut e));
        assert!(!c.opened.refocus && !c.opened.changed && !c.pending);

        let mut e = ev(K_CHOOSE, 1, K_RIGHT);
        assert!(!c.handle(&mut m, LISTENER, &mut e));
        assert!(c.opened.nav.inside);
        assert!(c.opened.refocus && c.opened.changed && c.pending);
        assert_eq!(c.opened.nav.group, 0);

        c.opened.refocus = false;
        c.opened.changed = false;
        c.pending = false;
        let mut e = ev(K_CHOOSE, 1, K_RIGHT);
        assert!(c.handle(&mut m, LISTENER, &mut e));
        assert_eq!(c.opened.nav.group, 2);
        assert_eq!(c.opened.nav.focus, 2);
        assert!(c.opened.nav.inside);
        assert!(c.opened.refocus && c.opened.changed && c.pending);

        c.opened.refocus = false;
        c.opened.changed = false;
        c.pending = false;
        let mut e = ev(K_CHOOSE, 1, K_BACK);
        assert!(c.handle(&mut m, LISTENER, &mut e));
        assert_eq!(c.opened.nav.group, 0);
        assert_eq!(c.opened.nav.focus, 0);
        assert!(c.opened.refocus && c.opened.changed && c.pending);

        let (mut c, mut m) = ready(true);
        let mut e = ev(K_FOCUS, 0, K_ROWS);
        assert!(!c.handle(&mut m, LISTENER, &mut e));
        assert!(c.pending);
        c.pending = false;
        c.opened.templates = K_TEMPLATE_COUNT;
        let mut e = ev(K_FOCUS, 0, K_ROWS);
        assert!(!c.handle(&mut m, LISTENER, &mut e));
        assert!(!c.pending);
        let mut e = ev(K_FOCUS, 0, K_RIGHT);
        assert!(!c.handle(&mut m, LISTENER, &mut e));
    }

    #[test]
    fn visit_runs_only_when_pending_ready_owner_and_not_draining() {
        let (mut c, mut m) = ready(true);
        m.calls.clear();
        c.on_visit(&mut m, 1);
        assert_eq!(m.calls, vec!["visit 1".to_string()]);

        c.pending = true;
        c.ready = false;
        m.calls.clear();
        c.on_visit(&mut m, 2);
        assert_eq!(m.calls, vec!["visit 2".to_string()]);
        assert!(c.pending);
        c.ready = true;
        c.draining = true;
        m.calls.clear();
        c.on_visit(&mut m, 3);
        assert_eq!(m.calls, vec!["visit 3".to_string()]);
        assert!(c.pending);
        assert!(c.draining);
        c.draining = false;

        m.heap_owner = false;
        m.calls.clear();
        c.on_visit(&mut m, 4);
        assert_eq!(m.calls, vec!["heap_owner", "visit 4"]);
        assert!(c.pending);
        m.heap_owner = true;

        c.watching = false;
        m.calls.clear();
        c.on_visit(&mut m, 5);
        assert_eq!(m.calls, vec!["heap_owner", "visit 5"]);
        assert!(c.pending);
        assert!(!c.draining);

        c.watching = true;
        c.opened.drawing = true;
        m.calls.clear();
        c.on_visit(&mut m, 6);
        assert_eq!(m.calls, vec!["heap_owner", "visit 6"]);
        assert!(c.pending);
        c.opened.drawing = false;

        m.heap_active = false;
        m.calls.clear();
        c.on_visit(&mut m, 7);
        assert_eq!(m.calls, vec!["heap_owner", "heap_active", "visit 7"]);
        assert!(c.pending);
        m.heap_active = true;

        c.opened.installed = true;
        c.opened.first_focus = true;
        c.opened.templates = K_TEMPLATE_COUNT;
        m.calls.clear();
        c.on_visit(&mut m, 8);
        assert_eq!(
            m.calls,
            vec!["heap_owner", "heap_active", "heap_owner", "visit 8"]
        );
        assert!(!c.pending);
        assert!(!c.opened.drawing);
        assert!(!c.draining);
    }

    #[test]
    fn type_register_and_unregister_gate_on_ready_and_heap_state() {
        let mut m = Mock::new();
        let mut c = MapCategories::new();
        c.on_type(&mut m, 0x10, 0x20);
        c.on_register(&mut m, 0x30, 0x40);
        assert_eq!(
            m.calls,
            vec!["add_type 10 20", "add_source 30 40"]
        );

        let (mut c, mut m) = ready(true);
        c.on_type(&mut m, 0x10, 0x20);
        assert_eq!(
            m.calls,
            vec!["heap_on_type 10", "add_type 10 20"]
        );

        m.calls.clear();
        m.logs.clear();
        m.heap_register_ok = false;
        m.heap_error = "bad cell".to_string();
        c.on_register(&mut m, 0x30, 0x40);
        assert_eq!(
            m.calls,
            vec![
                "add_source 30 40",
                "heap_on_register 30",
                "heap_error"
            ]
        );
        assert_eq!(m.logs, vec!["registration: bad cell".to_string()]);
        assert!(!c.watching);

        m.calls.clear();
        m.logs.clear();
        m.heap_error.clear();
        c.on_register(&mut m, 0x30, 0x40);
        assert_eq!(m.calls.len(), 3);
        assert!(m.logs.is_empty());

        setup_team(&mut c, &mut m);
        m.heap_register_ok = true;
        c.opened.installed = true;
        c.pending = true;
        c.watching = false;
        m.calls.clear();
        m.logs.clear();
        c.on_register(&mut m, 0x31, 0x41);
        assert_eq!(
            m.calls,
            vec![
                "add_source 31 41",
                "heap_on_register 31",
                "tint_close"
            ]
        );
        assert!(c.watching);
        assert!(!c.pending);
        assert!(!c.opened.installed);
        assert_eq!(c.opened.data.nodes.len(), 2);

        let mut m = Mock::new();
        let mut c = MapCategories::new();
        c.on_unregister(&mut m, 1, 2);
        assert_eq!(m.calls, vec!["drop_source 1 2"]);

        let (mut c, mut m) = ready(true);
        c.watching = true;
        c.pending = true;
        m.heap_active = false;
        c.on_unregister(&mut m, 0x11, 0x22);
        assert_eq!(
            m.calls,
            vec!["heap_active", "drop_source 11 22"]
        );
        assert!(c.watching);

        let (mut c, mut m) = ready(true);
        c.watching = true;
        c.pending = true;
        m.calls.clear();
        c.on_unregister(&mut m, 0x11, 0x22);
        assert_eq!(
            m.calls,
            vec![
                "heap_active",
                "heap_active",
                "heap_on_unregister 11",
                "heap_active",
                "drop_source 11 22"
            ]
        );
        assert!(c.watching);
        assert!(c.pending);

        let (mut c, mut m) = opened_module(true);
        c.watching = true;
        c.pending = true;
        c.filtering = true;
        c.selected = Some(Selection { keys: vec![1, 2] });
        c.opened.changed = true;
        m.flip_active_on_unregister = true;
        m.calls.clear();
        m.logs.clear();
        c.on_unregister(&mut m, 0x11, 0x22);
        assert_eq!(
            m.calls,
            vec![
                "heap_active",
                "heap_active",
                "heap_on_unregister 11",
                "heap_active",
                "tint_close",
                "drop_source 11 22"
            ]
        );
        assert!(!c.watching);
        assert!(!c.pending);
        assert!(!c.filtering);
        assert!(c.selected.is_none());
        assert!(!c.opened.changed);
        assert!(!c.opened.installed);
        assert!(m.logs.is_empty());
    }

    #[test]
    fn event_read_faults_and_focus_rules_match_cpp() {
        let (mut c, mut m) = opened_module(true);
        c.pending = false;
        m.calls.clear();
        m.logs.clear();
        m.setup_event(LISTENER, EVENT, ev(K_FOCUS, 0, K_MENU));
        c.on_event(&mut m, 0, EVENT);
        assert_eq!(m.calls, vec![format!("deliver 0 {:X}", EVENT)]);

        m.calls.clear();
        c.on_event(&mut m, LISTENER, 0);
        assert_eq!(m.calls, vec![format!("deliver {:X} 0", LISTENER)]);

        m.calls.clear();
        m.put_u32(LISTENER - 4, 0x1234);
        c.on_event(&mut m, LISTENER, EVENT);
        assert_eq!(
            m.calls,
            vec![format!("deliver {:X} {:X}", LISTENER, EVENT)]
        );

        m.calls.clear();
        m.setup_event(LISTENER, EVENT, ev(K_FOCUS, 0, K_MENU));
        m.fault(LISTENER - 4, 4);
        c.on_event(&mut m, LISTENER, EVENT);
        assert_eq!(
            m.calls,
            vec![format!("deliver {:X} {:X}", LISTENER, EVENT)]
        );

        m.calls.clear();
        m.setup_event(LISTENER, EVENT, ev(K_FOCUS, 0, K_MENU));
        m.fault(EVENT, 24);
        c.on_event(&mut m, LISTENER, EVENT);
        assert_eq!(
            m.calls,
            vec![format!("deliver {:X} {:X}", LISTENER, EVENT)]
        );

        let (mut c, mut m) = ready(true);
        c.watching = false;
        m.setup_event(LISTENER, EVENT, ev(K_FOCUS, 0, K_MENU));
        c.on_event(&mut m, LISTENER, EVENT);
        assert_eq!(
            m.calls,
            vec![format!("deliver {:X} {:X}", LISTENER, EVENT)]
        );

        let (mut c, mut m) = ready(true);
        setup_team(&mut c, &mut m);
        c.on_register(&mut m, 1, 2);
        m.calls.clear();
        m.logs.clear();
        m.setup_event(LISTENER, EVENT, ev(K_CHOOSE, 0, K_MENU));
        c.on_event(&mut m, LISTENER, EVENT);
        assert_eq!(
            m.calls,
            vec![format!("deliver {:X} {:X}", LISTENER, EVENT)]
        );
        assert!(c.opened.first_focus);
        assert!(c.pending);
        assert_eq!(c.opened.nav.root, 0);

        let (mut c, mut m) = opened_module(true);
        c.opened.first_focus = false;
        c.opened.installed = true;
        c.pending = false;
        m.calls.clear();
        m.setup_event(LISTENER, EVENT, ev(K_FOCUS, 0, K_MENU));
        c.on_event(&mut m, LISTENER, EVENT);
        assert_eq!(
            m.calls,
            vec![format!("deliver {:X} {:X}", LISTENER, EVENT)]
        );
        assert!(!c.opened.first_focus);
        assert!(!c.pending);

        let (mut c, mut m) = opened_module(true);
        c.pending = false;
        c.opened.nav.root = 0;
        c.opened.first_focus = true;
        c.opened.installed = true;
        c.opened.sidebar = vec![Visible {
            id: 0,
            label: 5,
            custom: -1,
        }];
        m.calls.clear();
        m.setup_event(LISTENER, EVENT, ev(K_FOCUS, 0, K_MENU));
        c.on_event(&mut m, LISTENER, EVENT);
        assert_eq!(
            m.calls,
            vec![format!("deliver {:X} {:X}", LISTENER, EVENT)]
        );

        let (mut c, mut m) = opened_module(true);
        c.pending = false;
        m.calls.clear();
        m.setup_event(LISTENER, EVENT, ev(K_FOCUS, 0, K_MENU));
        c.on_event(&mut m, LISTENER, EVENT);
        assert!(m.calls.is_empty());
        assert_eq!(c.opened.nav.root, 1);
        assert!(c.pending);
    }

    #[test]
    fn invoke_delegates_args_before_original_and_realizes_when_watching() {
        let (mut c, mut m) = ready(true);
        c.watching = true;
        c.opened.nav.root = 42;
        let cell = 0x6000;
        let args = 0x6100;
        m.put_u64(cell, args);
        m.put_u64(cell + 16, K_CALL_COUNT);
        m.put_u64(args, 0x1234);
        m.put_u64(args + 8, 0x1_0000_0007);
        m.put_u64(args + 16, 0x2_0000_0009);
        m.calls.clear();
        c.on_invoke(&mut m, cell);
        assert_eq!(
            m.calls,
            vec![
                "invoke 6000",
                "heap_owner",
                "heap_realize 1234 7 9"
            ]
        );
        assert!(c.opened.changed);
        assert!(c.pending);
        assert!(!c.opened.refocus);

        c.opened.changed = false;
        c.pending = false;
        m.heap_realize_ok = false;
        m.calls.clear();
        c.on_invoke(&mut m, cell);
        assert_eq!(
            m.calls,
            vec![
                "invoke 6000",
                "heap_owner",
                "heap_realize 1234 7 9"
            ]
        );
        assert!(!c.opened.changed);
        assert!(!c.pending);
        m.heap_realize_ok = true;

        c.opened.changed = false;
        c.pending = false;
        m.heap_owner = false;
        m.calls.clear();
        c.on_invoke(&mut m, cell);
        assert_eq!(m.calls, vec!["invoke 6000", "heap_owner"]);
        assert!(!c.opened.changed);
        m.heap_owner = true;

        c.opened.changed = false;
        c.pending = false;
        c.opened.drawing = true;
        m.calls.clear();
        c.on_invoke(&mut m, cell);
        assert_eq!(
            m.calls,
            vec![
                "invoke 6000",
                "heap_owner",
                "heap_realize 1234 7 9"
            ]
        );
        assert!(!c.opened.changed);
        assert!(!c.pending);
        c.opened.drawing = false;

        c.opened.nav.root = 0;
        c.opened.changed = false;
        c.pending = false;
        m.calls.clear();
        c.on_invoke(&mut m, cell);
        assert_eq!(m.calls, vec!["invoke 6000"]);
        assert!(!c.opened.changed);

        c.watching = false;
        c.opened.nav.root = 42;
        m.calls.clear();
        c.on_invoke(&mut m, 0);
        assert_eq!(m.calls, vec!["invoke 0"]);
        c.watching = true;

        let failures: Vec<Box<dyn Fn(&mut Mock)>> = vec![
            Box::new(|m| {
                m.calls.clear();
            }),
            Box::new(|m| {
                m.put_u64(cell, 0);
            }),
            Box::new(|m| {
                m.put_u64(cell, args);
                m.put_u64(cell + 16, K_CALL_COUNT + 1);
            }),
            Box::new(|m| {
                m.put_u64(cell, args);
                m.put_u64(cell + 16, K_CALL_COUNT);
                m.fault(cell + 16, 8);
            }),
            Box::new(|m| {
                m.faults.clear();
                m.put_u64(cell, args);
                m.put_u64(cell + 16, K_CALL_COUNT);
                m.fault(args, 24);
            }),
            Box::new(|m| {
                m.faults.clear();
                m.fault(cell, 8);
            }),
        ];
        for (i, break_it) in failures.iter().enumerate() {
            m.faults.clear();
            m.put_u64(cell, args);
            m.put_u64(cell + 16, K_CALL_COUNT);
            m.put_u64(args, 0x1234);
            m.put_u64(args + 8, 0x1_0000_0007);
            m.put_u64(args + 16, 0x2_0000_0009);
            break_it(&mut m);
            c.opened.nav.root = 42;
            c.opened.changed = false;
            c.pending = false;
            c.opened.drawing = false;
            c.watching = true;
            m.calls.clear();
            let target = if i == 0 { 0 } else { cell };
            c.on_invoke(&mut m, target);
            assert_eq!(
                m.calls,
                vec![format!("invoke {:X}", target)],
                "case {i}"
            );
            assert!(!c.opened.changed, "case {i}");
            assert!(!c.pending, "case {i}");
        }
    }

    #[test]
    fn search_publishes_filters_and_delegates_original_queries() {
        let (mut c, mut m) = ready(true);
        c.filtering = true;
        c.selected = Some(Selection { keys: vec![42] });
        for index in 0..4usize {
            m.put_u64(OUT, 0);
            m.calls.clear();
            let result = c.search(&mut m, index, 0x1111, 5, 7, 9, OUT);
            assert_eq!(result, 1);
            let expected = if index == 3 {
                K_NODE_HIGHLIGHT
            } else {
                K_NODE_SHOW
            };
            assert_eq!(m.get_u64_mem(OUT), Some(expected));
            assert!(m.query_calls.is_empty());
            assert!(m.calls.is_empty());
        }

        m.query_result = 9;
        m.query_write = Some(0xBEEF);
        m.query_calls.clear();
        m.calls.clear();
        assert_eq!(c.search(&mut m, 2, 0x1111, 5, 7, 9, 0), 9);
        assert_eq!(m.query_calls, vec![(2, 0x1111, 5, 7, 9, 0)]);
        assert_eq!(
            m.calls,
            vec!["query 2 table=1111 count=5 group=7 key=9 out=0".to_string()]
        );

        c.clear_selection();
        m.query_result = 3;
        m.query_write = Some(0xCAFE);
        m.calls.clear();
        m.query_calls.clear();
        m.put_u64(OUT, 0x1234);
        assert_eq!(c.search(&mut m, 0, 0x2222, 6, 8, 10, OUT), 3);
        assert_eq!(m.get_u64_mem(OUT), Some(0xCAFE));
        assert_eq!(m.query_calls, vec![(0, 0x2222, 6, 8, 10, OUT)]);

        c.filtering = true;
        c.selected = None;
        m.put_u64(OUT, 0x55);
        m.query_write = Some(0x66);
        m.query_result = 4;
        m.calls.clear();
        assert_eq!(c.search(&mut m, 1, 1, 2, 3, 4, OUT), 4);
        assert_eq!(m.get_u64_mem(OUT), Some(0x66));
        assert!(c.filtering);
        assert_eq!(m.query_calls.len(), 2);

        c.filtering = true;
        c.selected = Some(Selection { keys: vec![1] });
        m.logs.clear();
        m.calls.clear();
        m.query_calls.clear();
        m.faults.clear();
        m.fault(OUT, 8);
        assert_eq!(c.search(&mut m, 0, 1, 2, 3, 4, OUT), 0);
        assert!(!c.ready());
        assert!(!c.watching);
        assert!(!c.pending);
        assert!(!c.filtering);
        assert!(c.selected.is_none());
        assert_eq!(m.calls, vec!["tint_close".to_string()]);
        assert_eq!(
            m.logs,
            vec![format!(
                "native categories disabled: {}",
                K_FILTER_WRITE_FAULT
            )]
        );
        assert!(m.query_calls.is_empty());
    }

    #[test]
    fn matches_pin_reads_handles_and_falls_through_to_original_check() {
        let (mut c, mut m) = ready(true);
        c.filtering = true;
        c.selected = Some(Selection {
            keys: vec![5, 9, 12],
        });
        let pin = 0x9000u64;
        m.put_u32(pin + K_PIN_HANDLE_OFFSET, 9);
        for node in [K_NODE_CHILDREN, K_NODE_HIGHLIGHT] {
            for (id, expected) in [(5u32, 1u8), (9, 1), (12, 1), (10, 0)] {
                m.put_u32(pin + K_PIN_HANDLE_OFFSET, id);
                assert_eq!(
                    c.matches_pin(&mut m, 0xAAAA, pin, node),
                    expected,
                    "node {node} id {id}"
                );
            }
        }
        assert!(m.pin_calls.is_empty());

        m.check_pin_result = 7;
        m.pin_calls.clear();
        m.calls.clear();
        assert_eq!(c.matches_pin(&mut m, 0xAAAA, pin, K_NODE_SHOW), 7);
        assert_eq!(c.matches_pin(&mut m, 0xBBBB, 0xCCCC, 77), 7);
        assert_eq!(
            m.pin_calls,
            vec![(0xAAAA, pin, K_NODE_SHOW), (0xBBBB, 0xCCCC, 77)]
        );
        assert_eq!(
            m.calls,
            vec![
                format!("check_pin data=AAAA pin=9000 node={}", K_NODE_SHOW),
                "check_pin data=BBBB pin=CCCC node=77".to_string()
            ]
        );

        c.selected = None;
        m.pin_calls.clear();
        m.calls.clear();
        assert_eq!(c.matches_pin(&mut m, 0xAAAA, pin, K_NODE_CHILDREN), 0);
        assert_eq!(c.matches_pin(&mut m, 0xAAAA, pin, K_NODE_HIGHLIGHT), 0);
        assert!(m.calls.is_empty());
        assert!(m.pin_calls.is_empty());

        c.selected = Some(Selection { keys: vec![9] });
        m.calls.clear();
        assert_eq!(c.matches_pin(&mut m, 0xAAAA, 0, K_NODE_CHILDREN), 0);
        assert!(m.calls.is_empty());

        m.check_pin_result = 2;
        m.calls.clear();
        assert_eq!(c.matches_pin(&mut m, 1, 0, K_NODE_SHOW), 2);
        assert_eq!(m.calls, vec!["check_pin data=1 pin=0 node=2".to_string()]);
    }

    #[test]
    fn matches_pin_handle_fault_disables_map_and_traces() {
        for use_fault in [true, false] {
            let (mut c, mut m) = ready(true);
            c.watching = true;
            c.pending = true;
            c.filtering = true;
            c.selected = Some(Selection { keys: vec![9] });
            let pin = 0x9000u64;
            if use_fault {
                m.put_u32(pin + K_PIN_HANDLE_OFFSET, 9);
                m.fault(pin + K_PIN_HANDLE_OFFSET, 4);
            }
            m.calls.clear();
            m.logs.clear();
            assert_eq!(c.matches_pin(&mut m, 0, pin, K_NODE_CHILDREN), 0);
            assert!(!c.ready());
            assert!(!c.watching);
            assert!(!c.pending);
            assert!(!c.filtering);
            assert!(c.selected.is_none());
            assert_eq!(m.calls, vec!["tint_close".to_string()]);
            assert_eq!(
                m.logs,
                vec![format!(
                    "native categories disabled: {}",
                    K_PIN_READ_FAULT
                )]
            );
        }
    }
}
