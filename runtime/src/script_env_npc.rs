use crate::outfit;
use crate::wire::ENTITY_PED;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MineEntry {
    pub net: u16,
    pub r#ref: u64,
    pub ptr: u64,
    pub model: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteEntry {
    pub id: u16,
    pub kind: u8,
    pub spawned: bool,
    pub left: bool,
    pub ped: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvNpc {
    pub net: u16,
    pub entity: u64,
}

#[derive(Default)]
pub struct EnvNpcState {
    pub next: [u64; 2],
}

pub trait Host {
    fn npcs_active(&mut self) -> bool;
    fn npc_mine(&mut self) -> Vec<MineEntry>;
    fn entity_exists(&mut self, e: u64) -> bool;
    fn resolve_entity(&mut self, e: u64) -> u64;
    fn remotes(&mut self) -> Vec<RemoteEntry>;
    fn npc_outfit_enabled(&mut self) -> bool;
    fn osync_on(&mut self) -> bool;
    fn osync_body(&mut self) -> bool;
    fn outfit_edit(&mut self) -> bool;
    fn outfit_piece(&mut self) -> bool;
    fn model_of(&mut self, e: u64) -> u64;
    fn player_ped(&mut self) -> u64;
    fn guarded_mission(&mut self, e: u64) -> Option<(bool, bool)>;
    fn tick_count(&mut self) -> u64;
    fn change_local_piece(
        &mut self,
        ped: u64,
        hash: u32,
        variant: u32,
        remove: bool,
        category: u32,
    ) -> Result<(), &'static str>;
    fn npc_outfit_edited(&mut self, net: u16, outfit_at: u64);
    fn wears(&mut self, ped: u64, out: &mut outfit::List) -> bool;
    fn n_slot(&mut self, hash: u32) -> u32;
}

pub fn shared_npcs<H: Host>(host: &mut H) -> Vec<EnvNpc> {
    let mut peds = Vec::new();
    if !host.npcs_active() {
        return peds;
    }
    for m in host.npc_mine() {
        if m.net != 0 && host.entity_exists(m.r#ref) && host.resolve_entity(m.r#ref) == m.ptr {
            peds.push(EnvNpc {
                net: m.net,
                entity: m.r#ref,
            });
        }
    }
    for r in host.remotes() {
        if r.kind == ENTITY_PED && r.spawned && !r.left && host.entity_exists(r.ped) {
            peds.push(EnvNpc {
                net: r.id,
                entity: r.ped,
            });
        }
    }
    peds
}

pub fn npc_outfit<H: Host>(
    host: &mut H,
    state: &mut EnvNpcState,
    net: u16,
    hash: u32,
    variant: u32,
    category: u32,
    rows: &mut Vec<[u32; 3]>,
) -> Result<(), &'static str> {
    if !host.npcs_active()
        || !host.npc_outfit_enabled()
        || !host.osync_on()
        || !host.osync_body()
    {
        return Err("not available");
    }
    if hash != 0 && (!host.outfit_edit() || !host.outfit_piece()) {
        return Err("disabled");
    }
    let mine = host.npc_mine();
    let mut found: Option<MineEntry> = None;
    for m in mine {
        if m.net == net {
            found = Some(m);
            break;
        }
    }
    let m = match found {
        Some(m) => m,
        None => return Err("not owner"),
    };
    if m.ptr == 0
        || !host.entity_exists(m.r#ref)
        || host.resolve_entity(m.r#ref) != m.ptr
        || host.model_of(m.r#ref) != m.model
        || m.r#ref == host.player_ped()
    {
        return Err("stale NPC");
    }
    match host.guarded_mission(m.r#ref) {
        Some((_, true)) | None => return Err("not an NPC"),
        Some((_, false)) => {}
    }
    let idx = if hash != 0 { 1 } else { 0 };
    let now = host.tick_count();
    if now < state.next[idx] {
        return Err("busy");
    }
    state.next[idx] = now.wrapping_add(100);
    if hash != 0 {
        host.change_local_piece(m.r#ref, hash, variant, true, category)?;
        host.npc_outfit_edited(net, now.wrapping_add(450));
        return Ok(());
    }
    let mut worn: outfit::List = Vec::new();
    if !host.wears(m.r#ref, &mut worn) || worn.is_empty() {
        return Err("capture failed");
    }
    for it in worn {
        let slot = host.n_slot(it.hash);
        rows.push([it.hash, it.variant, slot]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{ENTITY_PLAYER, ENTITY_VEHICLE};

    struct Mock {
        calls: Vec<String>,
        active: bool,
        mine: Vec<MineEntry>,
        exists: Vec<(u64, bool)>,
        resolved: Vec<(u64, u64)>,
        remotes: Vec<RemoteEntry>,
        npc_outfit_enabled: bool,
        on: bool,
        body_on: bool,
        edit_on: bool,
        piece_on: bool,
        models: Vec<(u64, u64)>,
        player: u64,
        mission: Option<(bool, bool)>,
        tick: u64,
        change_res: Result<(), &'static str>,
        edited: Vec<(u16, u64)>,
        wears_ok: bool,
        worn: outfit::List,
        slots: Vec<(u32, u32)>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                calls: Vec::new(),
                active: true,
                mine: Vec::new(),
                exists: Vec::new(),
                resolved: Vec::new(),
                remotes: Vec::new(),
                npc_outfit_enabled: true,
                on: true,
                body_on: true,
                edit_on: true,
                piece_on: true,
                models: Vec::new(),
                player: 100,
                mission: Some((true, false)),
                tick: 1000,
                change_res: Ok(()),
                edited: Vec::new(),
                wears_ok: true,
                worn: Vec::new(),
                slots: Vec::new(),
            }
        }

        fn with_npc(net: u16) -> Mock {
            let mut h = Mock::new();
            h.mine.push(MineEntry {
                net,
                r#ref: 200,
                ptr: 0xABC,
                model: 999,
            });
            h.exists.push((200, true));
            h.resolved.push((200, 0xABC));
            h.models.push((200, 999));
            h
        }
    }

    impl Host for Mock {
        fn npcs_active(&mut self) -> bool {
            self.calls.push("active".into());
            self.active
        }
        fn npc_mine(&mut self) -> Vec<MineEntry> {
            self.calls.push("mine".into());
            self.mine.clone()
        }
        fn entity_exists(&mut self, e: u64) -> bool {
            self.calls.push(format!("exists {}", e));
            self.exists
                .iter()
                .find(|(k, _)| *k == e)
                .map(|(_, v)| *v)
                .unwrap_or(false)
        }
        fn resolve_entity(&mut self, e: u64) -> u64 {
            self.calls.push(format!("resolve {}", e));
            self.resolved
                .iter()
                .find(|(k, _)| *k == e)
                .map(|(_, v)| *v)
                .unwrap_or(0)
        }
        fn remotes(&mut self) -> Vec<RemoteEntry> {
            self.calls.push("remotes".into());
            self.remotes.clone()
        }
        fn npc_outfit_enabled(&mut self) -> bool {
            self.npc_outfit_enabled
        }
        fn osync_on(&mut self) -> bool {
            self.on
        }
        fn osync_body(&mut self) -> bool {
            self.body_on
        }
        fn outfit_edit(&mut self) -> bool {
            self.edit_on
        }
        fn outfit_piece(&mut self) -> bool {
            self.piece_on
        }
        fn model_of(&mut self, e: u64) -> u64 {
            self.calls.push(format!("model_of {}", e));
            self.models
                .iter()
                .find(|(k, _)| *k == e)
                .map(|(_, v)| *v)
                .unwrap_or(0)
        }
        fn player_ped(&mut self) -> u64 {
            self.calls.push("player".into());
            self.player
        }
        fn guarded_mission(&mut self, e: u64) -> Option<(bool, bool)> {
            self.calls.push(format!("mission {}", e));
            self.mission
        }
        fn tick_count(&mut self) -> u64 {
            self.calls.push(format!("tick {}", self.tick));
            self.tick
        }
        fn change_local_piece(
            &mut self,
            ped: u64,
            hash: u32,
            variant: u32,
            remove: bool,
            category: u32,
        ) -> Result<(), &'static str> {
            self.calls
                .push(format!("change {} {} {} {} {}", ped, hash, variant, remove, category));
            self.change_res
        }
        fn npc_outfit_edited(&mut self, net: u16, outfit_at: u64) {
            self.calls.push(format!("edited {} {}", net, outfit_at));
            self.edited.push((net, outfit_at));
        }
        fn wears(&mut self, ped: u64, out: &mut outfit::List) -> bool {
            self.calls.push(format!("wears {}", ped));
            *out = self.worn.clone();
            self.wears_ok
        }
        fn n_slot(&mut self, hash: u32) -> u32 {
            self.calls.push(format!("slot {}", hash));
            self.slots
                .iter()
                .find(|(k, _)| *k == hash)
                .map(|(_, v)| *v)
                .unwrap_or(0)
        }
    }

    #[test]
    fn shared_npcs_inactive_returns_empty_without_scanning() {
        let mut h = Mock::new();
        h.active = false;
        assert!(shared_npcs(&mut h).is_empty());
        assert_eq!(h.calls, vec!["active".to_string()]);
    }

    #[test]
    fn shared_npcs_filters_mine_and_remotes_in_order() {
        let mut h = Mock::new();
        h.mine = vec![
            MineEntry { net: 0, r#ref: 1, ptr: 10, model: 0 },
            MineEntry { net: 2, r#ref: 2, ptr: 20, model: 0 },
            MineEntry { net: 3, r#ref: 3, ptr: 99, model: 0 },
            MineEntry { net: 4, r#ref: 4, ptr: 44, model: 0 },
        ];
        h.exists = vec![(1, true), (2, false), (3, true), (4, true), (10, true), (11, true), (12, true), (13, true)];
        h.resolved = vec![(3, 30), (4, 44)];
        h.remotes = vec![
            RemoteEntry { id: 20, kind: ENTITY_VEHICLE, spawned: true, left: false, ped: 10 },
            RemoteEntry { id: 21, kind: ENTITY_PED, spawned: false, left: false, ped: 11 },
            RemoteEntry { id: 22, kind: ENTITY_PED, spawned: true, left: true, ped: 12 },
            RemoteEntry { id: 23, kind: ENTITY_PED, spawned: true, left: false, ped: 13 },
            RemoteEntry { id: 24, kind: ENTITY_PED, spawned: true, left: false, ped: 14 },
            RemoteEntry { id: 25, kind: ENTITY_PLAYER, spawned: true, left: false, ped: 10 },
        ];
        let npcs = shared_npcs(&mut h);
        assert_eq!(
            npcs,
            vec![
                EnvNpc { net: 4, entity: 4 },
                EnvNpc { net: 23, entity: 13 },
            ]
        );
        assert_eq!(
            h.calls,
            vec![
                "active".to_string(),
                "mine".to_string(),
                "exists 2".to_string(),
                "exists 3".to_string(),
                "resolve 3".to_string(),
                "exists 4".to_string(),
                "resolve 4".to_string(),
                "remotes".to_string(),
                "exists 13".to_string(),
                "exists 14".to_string(),
            ]
        );
    }

    #[test]
    fn npc_outfit_availability_gates() {
        let mut h = Mock::with_npc(7);
        let mut s = EnvNpcState::default();
        let mut rows = Vec::new();
        h.active = false;
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 0, 0, 0, &mut rows), Err("not available"));
        h.active = true;
        h.npc_outfit_enabled = false;
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 0, 0, 0, &mut rows), Err("not available"));
        h.npc_outfit_enabled = true;
        h.on = false;
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 0, 0, 0, &mut rows), Err("not available"));
        h.on = true;
        h.body_on = false;
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 0, 0, 0, &mut rows), Err("not available"));
        h.body_on = true;
        h.edit_on = false;
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 5, 0, 1, &mut rows), Err("disabled"));
        h.piece_on = false;
        h.edit_on = true;
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 5, 0, 1, &mut rows), Err("disabled"));
        h.piece_on = true;
        assert!(h.calls.iter().all(|c| c == "active"));
    }

    #[test]
    fn npc_outfit_missing_net_is_not_owner() {
        let mut h = Mock::with_npc(7);
        let mut s = EnvNpcState::default();
        let mut rows = Vec::new();
        assert_eq!(npc_outfit(&mut h, &mut s, 8, 0, 0, 0, &mut rows), Err("not owner"));
        assert_eq!(h.calls, vec!["active".to_string(), "mine".to_string()]);
    }

    #[test]
    fn npc_outfit_stale_checks_and_mission_refusal() {
        let mut s = EnvNpcState::default();
        let mut rows = Vec::new();

        let mut h = Mock::with_npc(7);
        h.mine[0].ptr = 0;
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 0, 0, 0, &mut rows), Err("stale NPC"));

        let mut h = Mock::with_npc(7);
        h.exists[0].1 = false;
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 0, 0, 0, &mut rows), Err("stale NPC"));

        let mut h = Mock::with_npc(7);
        h.resolved[0].1 = 1;
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 0, 0, 0, &mut rows), Err("stale NPC"));

        let mut h = Mock::with_npc(7);
        h.models[0].1 = 1;
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 0, 0, 0, &mut rows), Err("stale NPC"));

        let mut h = Mock::with_npc(7);
        h.player = 200;
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 0, 0, 0, &mut rows), Err("stale NPC"));

        let mut h = Mock::with_npc(7);
        h.mission = None;
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 0, 0, 0, &mut rows), Err("not an NPC"));

        h.mission = Some((true, true));
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 0, 0, 0, &mut rows), Err("not an NPC"));
        assert_eq!(s.next, [0, 0], "refusals never stamp budgets");
    }

    #[test]
    fn npc_outfit_edit_budget_and_change() {
        let mut h = Mock::with_npc(7);
        let mut s = EnvNpcState::default();
        let mut rows = Vec::new();
        h.tick = 2000;
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 5, 2, 9, &mut rows), Ok(()));
        assert_eq!(s.next, [0, 2100]);
        assert_eq!(h.edited, vec![(7, 2450)]);
        assert_eq!(
            h.calls,
            vec![
                "active".to_string(),
                "mine".to_string(),
                "exists 200".to_string(),
                "resolve 200".to_string(),
                "model_of 200".to_string(),
                "player".to_string(),
                "mission 200".to_string(),
                "tick 2000".to_string(),
                "change 200 5 2 true 9".to_string(),
                "edited 7 2450".to_string(),
            ]
        );
        h.tick = 2099;
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 5, 2, 9, &mut rows), Err("busy"));
        h.tick = 2100;
        h.change_res = Err("busy");
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 5, 2, 9, &mut rows), Err("busy"));
        assert_eq!(s.next, [0, 2200], "budget stamped before change failure");
        assert_eq!(h.edited, vec![(7, 2450)]);
    }

    #[test]
    fn npc_outfit_edit_budget_does_not_block_reading() {
        let mut h = Mock::with_npc(7);
        let mut s = EnvNpcState::default();
        let mut rows = Vec::new();
        h.worn = vec![outfit::Item { hash: 30, variant: 1, cat: 0 }];
        h.slots.push((30, 4));
        h.tick = 2000;
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 0, 0, 0, &mut rows), Ok(()));
        assert_eq!(s.next, [2100, 0]);
        assert_eq!(rows, vec![[30, 1, 4]]);
        h.tick = 2050;
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 0, 0, 0, &mut rows), Err("busy"));
        h.tick = 2100;
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 0, 0, 0, &mut rows), Ok(()));
        assert_eq!(rows, vec![[30, 1, 4], [30, 1, 4]]);
        assert_eq!(s.next, [2200, 0]);
    }

    #[test]
    fn npc_outfit_wear_failures_and_rows_append() {
        let mut h = Mock::with_npc(7);
        let mut s = EnvNpcState::default();
        let mut rows = vec![[9, 9, 9]];
        h.wears_ok = false;
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 0, 0, 0, &mut rows), Err("capture failed"));
        assert_eq!(rows, vec![[9, 9, 9]]);

        let mut h = Mock::with_npc(7);
        let mut s = EnvNpcState::default();
        assert_eq!(npc_outfit(&mut h, &mut s, 7, 0, 0, 0, &mut rows), Err("capture failed"));
        assert_eq!(h.calls.last().unwrap(), "wears 200");
    }
}
