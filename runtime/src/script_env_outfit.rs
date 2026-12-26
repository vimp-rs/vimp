use crate::outfit;

pub const OUTFIT_BUILD: u32 = 1794606036;

#[derive(Default)]
pub struct EnvOutfitState {
    pub next_capture: u64,
    pub next_build: u64,
    pub next_edit: u64,
    pub next_read: [u64; 2],
}

pub trait Host {
    fn player_ped(&mut self) -> u64;
    fn ped_valid(&mut self, p: u64) -> bool;
    fn tick_count(&mut self) -> u64;
    fn game_version(&mut self) -> u32;
    fn outfit_sync(&mut self) -> bool;
    fn outfit_edit(&mut self) -> bool;
    fn outfit_piece(&mut self) -> bool;
    fn osync_on(&mut self) -> bool;
    fn osync_body(&mut self) -> bool;
    fn local_piece_active(&mut self) -> bool;
    fn local_refs_state(&mut self) -> i32;
    fn player_model_state(&mut self) -> i32;
    fn model_ask_state(&mut self) -> i32;
    fn has_clothes(&mut self, me: u64) -> bool;
    fn model_key(&mut self, me: u64) -> u64;
    fn capture_refs(&mut self, me: u64) -> Option<outfit::Refs>;
    fn wear_local_refs(&mut self, me: u64, refs: &outfit::Refs) -> Result<(), &'static str>;
    fn dress_local(
        &mut self,
        me: u64,
        list: &outfit::List,
        now: u64,
    ) -> Result<(), &'static str>;
    fn allow_us(&mut self, list: &outfit::List, now: u64);
    fn meta_ready(&mut self) -> bool;
    fn dress_ped(
        &mut self,
        me: u64,
        list: &outfit::List,
        each_in_style: bool,
    ) -> Result<(), &'static str>;
    fn change_local_piece(
        &mut self,
        me: u64,
        hash: u32,
        variant: u32,
        remove: bool,
    ) -> Result<(), &'static str>;
    fn rebuild_local(&mut self, me: u64) -> Result<(), &'static str>;
    fn n_slot(&mut self, hash: u32) -> u32;
    fn n_create(&mut self) -> Option<u32>;
    fn n_release(&mut self, h: u32);
    fn n_body(&mut self, me: u64, h: u32) -> bool;
    fn items(&mut self, h: u32, out: &mut outfit::List) -> bool;
    fn wears(&mut self, me: u64, out: &mut outfit::List) -> bool;
    fn component_owner(&mut self, me: u64) -> u64;
    fn components(&mut self, meta: u64, rows: &mut Vec<[u32; 3]>) -> bool;
    fn my_outfit(&mut self) -> outfit::List;
    fn log(&mut self, line: String);
}

pub fn set_outfit<H: Host>(host: &mut H, items: &[u32], variants: &[u32]) -> i32 {
    let me = host.player_ped();
    if !host.ped_valid(me) {
        return -1;
    }
    let mut list: outfit::List = Vec::new();
    for (i, &hash) in items.iter().enumerate() {
        let mut it = outfit::Item {
            hash,
            variant: 0,
            cat: 0,
        };
        if i < variants.len() {
            it.variant = variants[i];
        }
        list.push(it);
    }
    let now = host.tick_count();
    let mut why = host.dress_local(me, &list, now).err();
    if why == Some("not available") && host.meta_ready() {
        let allow_now = host.tick_count();
        host.allow_us(&list, allow_now);
        why = host.dress_ped(me, &list, !variants.is_empty()).err();
    }
    let ok = why.is_none();
    host.log(format!(
        "outfit: a resource dressed us in {} items{}: {}",
        list.len(),
        if variants.is_empty() {
            ""
        } else {
            ", each in its style"
        },
        if ok { "asked" } else { why.unwrap_or("") }
    ));
    if ok {
        1
    } else {
        0
    }
}

pub fn capture_outfit_refs<H: Host>(
    host: &mut H,
    state: &mut EnvOutfitState,
) -> Result<String, &'static str> {
    let build = host.game_version();
    if !host.outfit_sync() {
        return Err("outfit sync disabled");
    }
    if build != OUTFIT_BUILD || !host.osync_on() {
        return Err("unsupported build");
    }
    if host.player_model_state() == 1
        || host.local_piece_active()
        || host.local_refs_state() == 1
    {
        return Err("busy");
    }
    let now = host.tick_count();
    if now < state.next_capture {
        return Err("busy");
    }
    state.next_capture = now.wrapping_add(100);
    let me = host.player_ped();
    if !host.ped_valid(me) || !host.has_clothes(me) {
        return Err("no clothing component");
    }
    let model = host.model_key(me);
    if model == 0 {
        return Err("model not ready");
    }
    let refs = match host.capture_refs(me) {
        Some(r) => r,
        None => return Err("capture failed"),
    };
    if refs.empty() {
        return Err("no outfit refs");
    }
    let token = outfit::refs_token(build, model, &refs);
    if token.is_empty() {
        Err("invalid outfit refs")
    } else {
        Ok(token)
    }
}

pub fn wear_outfit_refs<H: Host>(host: &mut H, token: &str) -> Result<(), &'static str> {
    let build = host.game_version();
    if !host.outfit_sync() {
        return Err("outfit sync disabled");
    }
    if build != OUTFIT_BUILD || !host.osync_on() {
        return Err("unsupported build");
    }
    if host.player_model_state() == 1 {
        return Err("busy");
    }
    let me = host.player_ped();
    if !host.ped_valid(me) || !host.has_clothes(me) {
        return Err("no clothing component");
    }
    let model = host.model_key(me);
    if model == 0 {
        return Err("model not ready");
    }
    let mut refs = outfit::Refs::default();
    outfit::refs_from_token(token, build, model, &mut refs)?;
    host.wear_local_refs(me, &refs)
}

pub fn outfit_refs_state<H: Host>(host: &mut H) -> i32 {
    host.local_refs_state()
}

pub fn set_outfit_piece<H: Host>(
    host: &mut H,
    hash: u32,
    variant: u32,
    remove: bool,
) -> Result<(), &'static str> {
    if !host.outfit_edit() || !host.outfit_piece() {
        return Err("disabled");
    }
    if !remove {
        let now = host.tick_count();
        let list = vec![outfit::Item {
            hash,
            variant,
            cat: 0,
        }];
        host.allow_us(&list, now);
    }
    let me = host.player_ped();
    host.change_local_piece(me, hash, variant, remove)
}

pub fn rebuild_outfit<H: Host>(
    host: &mut H,
    state: &mut EnvOutfitState,
) -> Result<(), &'static str> {
    if !host.outfit_edit() {
        return Err("disabled");
    }
    let now = host.tick_count();
    if now < state.next_build {
        return Err("busy");
    }
    let me = host.player_ped();
    let why = host.rebuild_local(me);
    match why {
        Ok(()) => {
            state.next_build = now.wrapping_add(1000);
        }
        Err(e) if e != "busy" => {
            host.log(format!("outfit: our look not built again: {}", e));
        }
        Err(_) => {}
    }
    why
}

pub fn replace_outfit_item<H: Host>(
    host: &mut H,
    state: &mut EnvOutfitState,
    hash: u32,
    variant: u32,
) -> Result<(), &'static str> {
    if !host.outfit_edit() {
        return Err("disabled");
    }
    if !host.osync_on() || !host.osync_body() || !host.meta_ready() {
        return Err("not available");
    }
    let now = host.tick_count();
    if now < state.next_edit {
        return Err("busy");
    }
    let me = host.player_ped();
    if !host.ped_valid(me) || !host.has_clothes(me) {
        return Err("no clothing component");
    }
    let slot = host.n_slot(hash);
    if slot == 0 {
        return Err("unknown item");
    }
    let mut body: outfit::List = Vec::new();
    let mut worn: outfit::List = Vec::new();
    let h = match host.n_create() {
        Some(h) => h,
        None => return Err("no outfit handle"),
    };
    let captured = host.n_body(me, h) && host.items(h, &mut body);
    host.n_release(h);
    if !captured || !host.wears(me, &mut worn) {
        return Err("capture failed");
    }
    for it in body.iter_mut() {
        it.cat = host.n_slot(it.hash);
    }
    for it in worn.iter_mut() {
        it.cat = host.n_slot(it.hash);
    }
    outfit::replace_worn_item(
        &body,
        &mut worn,
        outfit::Item {
            hash,
            variant,
            cat: slot,
        },
    )?;
    state.next_edit = now.wrapping_add(1500);
    match host.dress_local(me, &worn, now) {
        Ok(()) => Ok(()),
        Err("not available") => host.dress_ped(me, &worn, true),
        Err(e) => Err(e),
    }
}

pub fn read_outfit<H: Host>(
    host: &mut H,
    state: &mut EnvOutfitState,
    components: bool,
    rows: &mut Vec<[u32; 3]>,
) -> Result<(), &'static str> {
    let now = host.tick_count();
    let idx = if components { 1 } else { 0 };
    if now < state.next_read[idx] {
        return Err("busy");
    }
    state.next_read[idx] = now.wrapping_add(100);
    let me = host.player_ped();
    if host.model_ask_state() != 0
        || !host.ped_valid(me)
        || !host.osync_on()
        || !host.has_clothes(me)
    {
        return Err("unavailable");
    }
    if components {
        let meta = host.component_owner(me);
        if host.components(meta, rows) {
            Ok(())
        } else {
            Err("unavailable")
        }
    } else {
        let mut worn: outfit::List = Vec::new();
        if !host.wears(me, &mut worn) {
            return Err("capture failed");
        }
        let body_on = host.osync_body();
        for it in worn {
            let cat = if body_on { host.n_slot(it.hash) } else { 0 };
            rows.push([it.hash, it.variant, cat]);
        }
        Ok(())
    }
}

pub fn my_outfit<H: Host>(host: &mut H) -> Vec<[u32; 3]> {
    host.my_outfit()
        .iter()
        .map(|it| [it.hash, it.variant, it.cat])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    struct Mock {
        calls: Vec<String>,
        ped: u64,
        ped_valid: bool,
        tick: u64,
        version: u32,
        sync_on: bool,
        edit_on: bool,
        piece_on: bool,
        on: bool,
        body_on: bool,
        piece_active: bool,
        refs_state: i32,
        model_state: i32,
        ask_state: i32,
        clothes: bool,
        model_key: u64,
        refs: Option<outfit::Refs>,
        wear_res: Result<(), &'static str>,
        dress_res: Result<(), &'static str>,
        allowed: Vec<(outfit::List, u64)>,
        meta_ready: bool,
        dress_ped_res: Result<(), &'static str>,
        change_res: Result<(), &'static str>,
        rebuild_res: Result<(), &'static str>,
        slots: BTreeMap<u32, u32>,
        next_handle: Option<u32>,
        nbody_ok: bool,
        items_ok: bool,
        items_list: outfit::List,
        wears_ok: bool,
        worn: outfit::List,
        meta_owner: u64,
        components_ok: bool,
        components_rows: Vec<[u32; 3]>,
        mine: outfit::List,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                calls: Vec::new(),
                ped: 55,
                ped_valid: true,
                tick: 1000,
                version: OUTFIT_BUILD,
                sync_on: true,
                edit_on: true,
                piece_on: true,
                on: true,
                body_on: true,
                piece_active: false,
                refs_state: 0,
                model_state: 0,
                ask_state: 0,
                clothes: true,
                model_key: 77,
                refs: Some(valid_refs()),
                wear_res: Ok(()),
                dress_res: Ok(()),
                allowed: Vec::new(),
                meta_ready: true,
                dress_ped_res: Ok(()),
                change_res: Ok(()),
                rebuild_res: Ok(()),
                slots: BTreeMap::new(),
                next_handle: Some(9),
                nbody_ok: true,
                items_ok: true,
                items_list: Vec::new(),
                wears_ok: true,
                worn: Vec::new(),
                meta_owner: 0,
                components_ok: false,
                components_rows: Vec::new(),
                mine: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    fn valid_refs() -> outfit::Refs {
        outfit::Refs {
            scale: 1.0,
            refs: vec![outfit::AssetRef {
                w: [1, 2, 0xFF00_0004],
            }],
        }
    }

    impl Host for Mock {
        fn player_ped(&mut self) -> u64 {
            self.calls.push("ped".into());
            self.ped
        }
        fn ped_valid(&mut self, _p: u64) -> bool {
            self.ped_valid
        }
        fn tick_count(&mut self) -> u64 {
            self.calls.push(format!("tick {}", self.tick));
            self.tick
        }
        fn game_version(&mut self) -> u32 {
            self.version
        }
        fn outfit_sync(&mut self) -> bool {
            self.sync_on
        }
        fn outfit_edit(&mut self) -> bool {
            self.edit_on
        }
        fn outfit_piece(&mut self) -> bool {
            self.piece_on
        }
        fn osync_on(&mut self) -> bool {
            self.on
        }
        fn osync_body(&mut self) -> bool {
            self.body_on
        }
        fn local_piece_active(&mut self) -> bool {
            self.piece_active
        }
        fn local_refs_state(&mut self) -> i32 {
            self.refs_state
        }
        fn player_model_state(&mut self) -> i32 {
            self.model_state
        }
        fn model_ask_state(&mut self) -> i32 {
            self.ask_state
        }
        fn has_clothes(&mut self, _me: u64) -> bool {
            self.clothes
        }
        fn model_key(&mut self, _me: u64) -> u64 {
            self.model_key
        }
        fn capture_refs(&mut self, _me: u64) -> Option<outfit::Refs> {
            self.refs.clone()
        }
        fn wear_local_refs(
            &mut self,
            _me: u64,
            refs: &outfit::Refs,
        ) -> Result<(), &'static str> {
            self.calls
                .push(format!("wear {}", outfit::pack_refs(refs).len()));
            self.wear_res
        }
        fn dress_local(
            &mut self,
            _me: u64,
            list: &outfit::List,
            now: u64,
        ) -> Result<(), &'static str> {
            self.calls
                .push(format!("dress_local {} {}", list.len(), now));
            self.dress_res
        }
        fn allow_us(&mut self, list: &outfit::List, now: u64) {
            self.calls.push(format!("allow {}", now));
            self.allowed.push((list.clone(), now));
        }
        fn meta_ready(&mut self) -> bool {
            self.meta_ready
        }
        fn dress_ped(
            &mut self,
            _me: u64,
            list: &outfit::List,
            each_in_style: bool,
        ) -> Result<(), &'static str> {
            self.calls
                .push(format!("dress_ped {} {}", list.len(), each_in_style));
            self.dress_ped_res
        }
        fn change_local_piece(
            &mut self,
            _me: u64,
            hash: u32,
            variant: u32,
            remove: bool,
        ) -> Result<(), &'static str> {
            self.calls
                .push(format!("change {} {} {}", hash, variant, remove));
            self.change_res
        }
        fn rebuild_local(&mut self, _me: u64) -> Result<(), &'static str> {
            self.calls.push("rebuild".into());
            self.rebuild_res
        }
        fn n_slot(&mut self, hash: u32) -> u32 {
            self.calls.push(format!("slot {}", hash));
            self.slots.get(&hash).copied().unwrap_or(0)
        }
        fn n_create(&mut self) -> Option<u32> {
            self.calls.push("create".into());
            self.next_handle
        }
        fn n_release(&mut self, h: u32) {
            self.calls.push(format!("release {}", h));
        }
        fn n_body(&mut self, _me: u64, _h: u32) -> bool {
            self.calls.push("body".into());
            self.nbody_ok
        }
        fn items(&mut self, _h: u32, out: &mut outfit::List) -> bool {
            self.calls.push("items".into());
            *out = self.items_list.clone();
            self.items_ok
        }
        fn wears(&mut self, _me: u64, out: &mut outfit::List) -> bool {
            self.calls.push("wears".into());
            *out = self.worn.clone();
            self.wears_ok
        }
        fn component_owner(&mut self, _me: u64) -> u64 {
            self.calls.push("owner".into());
            self.meta_owner
        }
        fn components(&mut self, _meta: u64, rows: &mut Vec<[u32; 3]>) -> bool {
            self.calls.push("components".into());
            if self.components_ok {
                *rows = self.components_rows.clone();
            }
            self.components_ok
        }
        fn my_outfit(&mut self) -> outfit::List {
            self.mine.clone()
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    #[test]
    fn set_outfit_invalid_ped_returns_minus_one_without_log() {
        let mut h = Mock::new();
        h.ped_valid = false;
        assert_eq!(set_outfit(&mut h, &[1, 2], &[]), -1);
        assert!(h.logs.is_empty());
        assert_eq!(h.calls, vec!["ped".to_string()]);
    }

    #[test]
    fn set_outfit_builds_items_and_logs_asked() {
        let mut h = Mock::new();
        assert_eq!(set_outfit(&mut h, &[1, 2, 3], &[]), 1);
        assert_eq!(
            h.logs,
            vec!["outfit: a resource dressed us in 3 items: asked".to_string()]
        );
        assert_eq!(h.calls, vec!["ped", "tick 1000", "dress_local 3 1000"]);
    }

    #[test]
    fn set_outfit_variants_style_suffix_and_zero_fill() {
        let mut h = Mock::new();
        assert_eq!(set_outfit(&mut h, &[1, 2, 3], &[9]), 1);
        assert_eq!(
            h.logs,
            vec!["outfit: a resource dressed us in 3 items, each in its style: asked".to_string()]
        );
    }

    #[test]
    fn set_outfit_dress_failure_logs_why_and_skips_fallback() {
        let mut h = Mock::new();
        h.dress_res = Err("busy");
        assert_eq!(set_outfit(&mut h, &[1], &[]), 0);
        assert_eq!(h.logs, vec!["outfit: a resource dressed us in 1 items: busy".to_string()]);
        assert_eq!(h.calls, vec!["ped", "tick 1000", "dress_local 1 1000"]);
    }

    #[test]
    fn set_outfit_not_available_falls_back_to_meta_when_ready() {
        let mut h = Mock::new();
        h.dress_res = Err("not available");
        h.tick = 2000;
        assert_eq!(set_outfit(&mut h, &[5, 6], &[3, 4]), 1);
        assert_eq!(h.allowed.len(), 1);
        assert_eq!(h.allowed[0].1, 2000);
        assert_eq!(
            h.allowed[0].0,
            vec![
                outfit::Item { hash: 5, variant: 3, cat: 0 },
                outfit::Item { hash: 6, variant: 4, cat: 0 },
            ]
        );
        assert_eq!(
            h.calls,
            vec![
                "ped",
                "tick 2000",
                "dress_local 2 2000",
                "tick 2000",
                "allow 2000",
                "dress_ped 2 true"
            ]
        );
        assert_eq!(
            h.logs,
            vec!["outfit: a resource dressed us in 2 items, each in its style: asked".to_string()]
        );
    }

    #[test]
    fn set_outfit_fallback_failure_reports_dress_ped_reason() {
        let mut h = Mock::new();
        h.dress_res = Err("not available");
        h.dress_ped_res = Err("no body");
        assert_eq!(set_outfit(&mut h, &[5], &[]), 0);
        assert_eq!(
            h.calls.last().map(String::as_str),
            Some("dress_ped 1 false")
        );
        assert_eq!(h.logs, vec!["outfit: a resource dressed us in 1 items: no body".to_string()]);
    }

    #[test]
    fn capture_outfit_refs_gate_order_and_reasons() {
        let mut h = Mock::new();
        let mut s = EnvOutfitState::default();

        h.sync_on = false;
        assert_eq!(capture_outfit_refs(&mut h, &mut s), Err("outfit sync disabled"));
        h.sync_on = true;
        h.on = false;
        assert_eq!(capture_outfit_refs(&mut h, &mut s), Err("unsupported build"));
        h.on = true;
        h.version = OUTFIT_BUILD - 1;
        assert_eq!(capture_outfit_refs(&mut h, &mut s), Err("unsupported build"));
        h.version = OUTFIT_BUILD;

        h.model_state = 1;
        assert_eq!(capture_outfit_refs(&mut h, &mut s), Err("busy"));
        h.model_state = 0;
        h.piece_active = true;
        assert_eq!(capture_outfit_refs(&mut h, &mut s), Err("busy"));
        h.piece_active = false;
        h.refs_state = 1;
        assert_eq!(capture_outfit_refs(&mut h, &mut s), Err("busy"));
        h.refs_state = 0;

        h.ped_valid = false;
        assert_eq!(
            capture_outfit_refs(&mut h, &mut s),
            Err("no clothing component")
        );
        assert_eq!(s.next_capture, 1100, "budget is stamped before later failures");

        h.tick = 1050;
        assert_eq!(capture_outfit_refs(&mut h, &mut s), Err("busy"));
        h.tick = 1100;
        h.ped_valid = true;
        h.clothes = false;
        assert_eq!(
            capture_outfit_refs(&mut h, &mut s),
            Err("no clothing component")
        );
        h.tick = 1300;
        h.clothes = true;
        h.model_key = 0;
        assert_eq!(capture_outfit_refs(&mut h, &mut s), Err("model not ready"));
        h.tick = 1500;
        h.model_key = 77;
        h.refs = None;
        assert_eq!(capture_outfit_refs(&mut h, &mut s), Err("capture failed"));
        h.tick = 1700;
        h.refs = Some(outfit::Refs::default());
        assert_eq!(capture_outfit_refs(&mut h, &mut s), Err("no outfit refs"));
        h.tick = 1900;
        h.refs = Some(outfit::Refs {
            scale: 1.0,
            refs: vec![outfit::AssetRef { w: [0, 0, 0] }],
        });
        assert_eq!(
            capture_outfit_refs(&mut h, &mut s),
            Err("invalid outfit refs")
        );
        h.tick = 2100;
        h.refs = Some(valid_refs());
        let token = capture_outfit_refs(&mut h, &mut s).unwrap();
        assert_eq!(token, outfit::refs_token(OUTFIT_BUILD, 77, &valid_refs()));
        assert_eq!(s.next_capture, 2200);
    }

    #[test]
    fn wear_outfit_refs_gates_and_delegates_token_parse() {
        let mut h = Mock::new();
        h.sync_on = false;
        assert_eq!(wear_outfit_refs(&mut h, "x"), Err("outfit sync disabled"));
        h.sync_on = true;
        h.on = false;
        assert_eq!(wear_outfit_refs(&mut h, "x"), Err("unsupported build"));
        h.on = true;
        h.model_state = 1;
        assert_eq!(wear_outfit_refs(&mut h, "x"), Err("busy"));
        h.model_state = 0;
        h.clothes = false;
        assert_eq!(wear_outfit_refs(&mut h, "x"), Err("no clothing component"));
        h.clothes = true;
        h.model_key = 0;
        assert_eq!(wear_outfit_refs(&mut h, "x"), Err("model not ready"));
        h.model_key = 77;
        assert_eq!(wear_outfit_refs(&mut h, "bad"), Err("not a snapshot"));

        let token = outfit::refs_token(OUTFIT_BUILD, 77, &valid_refs());
        assert_eq!(wear_outfit_refs(&mut h, &token), Ok(()));
        assert_eq!(
            h.calls.last().unwrap(),
            &format!("wear {}", outfit::pack_refs(&valid_refs()).len())
        );

        h.wear_res = Err("busy");
        assert_eq!(wear_outfit_refs(&mut h, &token), Err("busy"));
    }

    #[test]
    fn outfit_refs_state_reads_local_refs_state() {
        let mut h = Mock::new();
        h.refs_state = -1;
        assert_eq!(outfit_refs_state(&mut h), -1);
    }

    #[test]
    fn set_outfit_piece_gates_allows_only_on_put_and_delegates() {
        let mut h = Mock::new();
        h.edit_on = false;
        assert_eq!(set_outfit_piece(&mut h, 1, 2, false), Err("disabled"));
        h.edit_on = true;
        h.piece_on = false;
        assert_eq!(set_outfit_piece(&mut h, 1, 2, false), Err("disabled"));
        h.piece_on = true;

        h.tick = 3000;
        assert_eq!(set_outfit_piece(&mut h, 1, 2, false), Ok(()));
        assert_eq!(h.allowed.len(), 1);
        assert_eq!(h.allowed[0].1, 3000);
        assert_eq!(h.allowed[0].0, vec![outfit::Item { hash: 1, variant: 2, cat: 0 }]);
        assert_eq!(
            h.calls,
            vec!["tick 3000", "allow 3000", "ped", "change 1 2 false"]
        );

        let mut h2 = Mock::new();
        h2.change_res = Err("unknown item");
        assert_eq!(set_outfit_piece(&mut h2, 4, 5, true), Err("unknown item"));
        assert!(h2.allowed.is_empty());
        assert_eq!(h2.calls, vec!["ped".to_string(), "change 4 5 true".to_string()]);
    }

    #[test]
    fn rebuild_outfit_throttles_success_and_logs_only_real_failures() {
        let mut h = Mock::new();
        let mut s = EnvOutfitState::default();
        h.edit_on = false;
        assert_eq!(rebuild_outfit(&mut h, &mut s), Err("disabled"));
        assert_eq!(s.next_build, 0);

        let mut h = Mock::new();
        h.tick = 5000;
        assert_eq!(rebuild_outfit(&mut h, &mut s), Ok(()));
        assert_eq!(s.next_build, 6000);
        h.tick = 5999;
        assert_eq!(rebuild_outfit(&mut h, &mut s), Err("busy"));
        assert_eq!(h.calls.iter().filter(|c| *c == "rebuild").count(), 1);

        let mut h = Mock::new();
        h.tick = 7000;
        h.rebuild_res = Err("load failed");
        assert_eq!(rebuild_outfit(&mut h, &mut s), Err("load failed"));
        assert_eq!(s.next_build, 6000, "failure leaves throttle alone");
        assert_eq!(h.logs, vec!["outfit: our look not built again: load failed".to_string()]);

        let mut h = Mock::new();
        h.tick = 8000;
        h.rebuild_res = Err("busy");
        assert_eq!(rebuild_outfit(&mut h, &mut s), Err("busy"));
        assert!(h.logs.is_empty());
    }

    #[test]
    fn replace_outfit_item_gate_order_and_throttle() {
        let mut h = Mock::new();
        let mut s = EnvOutfitState::default();
        h.edit_on = false;
        assert_eq!(replace_outfit_item(&mut h, &mut s, 1, 2), Err("disabled"));
        h.edit_on = true;
        h.on = false;
        assert_eq!(replace_outfit_item(&mut h, &mut s, 1, 2), Err("not available"));
        h.on = true;
        h.body_on = false;
        assert_eq!(replace_outfit_item(&mut h, &mut s, 1, 2), Err("not available"));
        h.body_on = true;
        h.meta_ready = false;
        assert_eq!(replace_outfit_item(&mut h, &mut s, 1, 2), Err("not available"));
        h.meta_ready = true;
        h.ped_valid = false;
        assert_eq!(
            replace_outfit_item(&mut h, &mut s, 1, 2),
            Err("no clothing component")
        );
        h.ped_valid = true;
        h.clothes = false;
        assert_eq!(
            replace_outfit_item(&mut h, &mut s, 1, 2),
            Err("no clothing component")
        );
        h.clothes = true;
        assert_eq!(replace_outfit_item(&mut h, &mut s, 1, 2), Err("unknown item"));
        h.slots.insert(1, 5);
        h.next_handle = None;
        assert_eq!(
            replace_outfit_item(&mut h, &mut s, 1, 2),
            Err("no outfit handle")
        );
        assert_eq!(s.next_edit, 0);
    }

    #[test]
    fn replace_outfit_item_capture_and_replace_failures() {
        let mut h = Mock::new();
        let mut s = EnvOutfitState::default();
        h.slots.insert(1, 5);
        h.nbody_ok = false;
        assert_eq!(replace_outfit_item(&mut h, &mut s, 1, 2), Err("capture failed"));
        assert!(h.calls.contains(&"release 9".to_string()), "handle always released");

        let mut h = Mock::new();
        h.slots.insert(1, 5);
        h.items_ok = false;
        assert_eq!(replace_outfit_item(&mut h, &mut s, 1, 2), Err("capture failed"));

        let mut h = Mock::new();
        h.slots.insert(1, 5);
        h.wears_ok = false;
        assert_eq!(replace_outfit_item(&mut h, &mut s, 1, 2), Err("capture failed"));

        let mut h = Mock::new();
        h.slots.insert(1, 5);
        h.items_list = vec![outfit::Item { hash: 9, variant: 0, cat: 0 }];
        h.worn = vec![outfit::Item { hash: 10, variant: 0, cat: 0 }];
        h.slots.insert(9, 1);
        h.slots.insert(10, 2);
        assert_eq!(
            replace_outfit_item(&mut h, &mut s, 1, 2),
            Err("slot not worn"),
            "slot 5 is not worn in the captured copy"
        );
        assert_eq!(s.next_edit, 0);
    }

    #[test]
    fn replace_outfit_item_success_paths_and_fallbacks() {
        let mut h = Mock::new();
        let mut s = EnvOutfitState::default();
        h.tick = 4000;
        h.items_list = vec![outfit::Item { hash: 9, variant: 0, cat: 0 }];
        h.worn = vec![
            outfit::Item { hash: 10, variant: 0, cat: 0 },
            outfit::Item { hash: 11, variant: 0, cat: 0 },
        ];
        h.slots.insert(1, 2);
        h.slots.insert(9, 1);
        h.slots.insert(10, 2);
        h.slots.insert(11, 3);
        assert_eq!(replace_outfit_item(&mut h, &mut s, 1, 7), Ok(()));
        assert_eq!(s.next_edit, 5500);
        assert_eq!(
            h.calls,
            vec![
                "tick 4000",
                "ped",
                "slot 1",
                "create",
                "body",
                "items",
                "release 9",
                "wears",
                "slot 9",
                "slot 10",
                "slot 11",
                "dress_local 3 4000",
            ]
        );
        h.tick = 5499;
        assert_eq!(replace_outfit_item(&mut h, &mut s, 1, 7), Err("busy"));
        h.tick = 5500;
        h.dress_res = Err("not available");
        assert_eq!(replace_outfit_item(&mut h, &mut s, 1, 7), Ok(()));
        assert_eq!(s.next_edit, 7000);
        h.tick = 7000;
        h.dress_res = Err("busy");
        assert_eq!(replace_outfit_item(&mut h, &mut s, 1, 7), Err("busy"));
    }

    #[test]
    fn read_outfit_budgets_are_per_reader_and_gate_rules() {
        let mut h = Mock::new();
        let mut s = EnvOutfitState::default();
        let mut rows = Vec::new();
        h.ask_state = 1;
        assert_eq!(read_outfit(&mut h, &mut s, false, &mut rows), Err("unavailable"));
        assert_eq!(s.next_read, [1100, 0], "items budget stamped, components untouched");
        h.tick = 1050;
        assert_eq!(read_outfit(&mut h, &mut s, true, &mut rows), Err("unavailable"));
        assert_eq!(s.next_read, [1100, 1150]);
        assert_eq!(read_outfit(&mut h, &mut s, false, &mut rows), Err("busy"));

        h.tick = 1100;
        h.ask_state = 0;
        h.on = false;
        assert_eq!(read_outfit(&mut h, &mut s, false, &mut rows), Err("unavailable"));
        h.tick = 1200;
        h.on = true;
        h.ped_valid = false;
        assert_eq!(read_outfit(&mut h, &mut s, false, &mut rows), Err("unavailable"));
        h.tick = 1300;
        h.ped_valid = true;
        h.clothes = false;
        assert_eq!(read_outfit(&mut h, &mut s, false, &mut rows), Err("unavailable"));
    }

    #[test]
    fn read_outfit_components_and_worn_rows() {
        let mut h = Mock::new();
        let mut s = EnvOutfitState::default();
        let mut rows = vec![[0, 0, 0]];
        h.components_ok = true;
        h.components_rows = vec![[5, 0, 2]];
        assert_eq!(read_outfit(&mut h, &mut s, true, &mut rows), Ok(()));
        assert_eq!(h.calls, vec!["tick 1000", "ped", "owner", "components"]);
        assert_eq!(rows, vec![[5, 0, 2]]);

        let mut h = Mock::new();
        let mut s = EnvOutfitState::default();
        let mut rows = Vec::new();
        h.worn = vec![outfit::Item { hash: 20, variant: 3, cat: 0 }];
        h.slots.insert(20, 8);
        h.tick = 2000;
        assert_eq!(read_outfit(&mut h, &mut s, false, &mut rows), Ok(()));
        assert_eq!(rows, vec![[20, 3, 8]]);
        assert_eq!(h.calls, vec!["tick 2000", "ped", "wears", "slot 20"]);

        h.tick = 2100;
        h.body_on = false;
        h.worn = vec![outfit::Item { hash: 21, variant: 4, cat: 0 }];
        assert_eq!(read_outfit(&mut h, &mut s, false, &mut rows), Ok(()));
        assert_eq!(rows, vec![[20, 3, 8], [21, 4, 0]], "worn rows append");

        h.tick = 2200;
        h.wears_ok = false;
        assert_eq!(read_outfit(&mut h, &mut s, false, &mut rows), Err("capture failed"));
    }

    #[test]
    fn my_outfit_maps_mine_rows() {
        let mut h = Mock::new();
        h.mine = vec![outfit::Item { hash: 1, variant: 2, cat: 3 }];
        assert_eq!(my_outfit(&mut h), vec![[1, 2, 3]]);
    }
}
