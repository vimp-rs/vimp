use crate::animsync::K_MIRROR_ID;
use crate::pedbody::Entity;
use crate::wire::{ENTITY_PED, ENTITY_PLAYER, ENTITY_VEHICLE};

pub struct RemoteRow {
    pub net: u16,
    pub name: String,
    pub kind: u8,
    pub spawned: bool,
    pub left: bool,
    pub ped: Entity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvRemote {
    pub id: i32,
    pub name: String,
    pub ped: Entity,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnvShared {
    pub entity: Entity,
    pub kind: u8,
    pub pos: [f32; 3],
}

pub trait Host {
    fn player_ped(&mut self) -> Entity;
    fn entity_exists(&mut self, e: Entity) -> bool;
    fn entity_coords(&mut self, e: Entity) -> [f32; 3];
    fn remotes(&mut self) -> Vec<RemoteRow>;
    fn my_vehicles(&mut self) -> Vec<Entity>;
    fn traffic_mine(&mut self) -> Vec<Entity>;
    fn npc_mine(&mut self) -> Vec<Entity>;
}

pub fn env_remotes<H: Host>(host: &mut H) -> Vec<EnvRemote> {
    let mut out = Vec::new();
    for rm in host.remotes() {
        if rm.net != K_MIRROR_ID && rm.kind == ENTITY_PLAYER && !rm.left {
            out.push(EnvRemote {
                id: rm.net as i32,
                name: rm.name,
                ped: if rm.spawned { rm.ped } else { Entity::default() },
            });
        }
    }
    out
}

fn add<H: Host>(host: &mut H, out: &mut Vec<EnvShared>, e: Entity, kind: u8) {
    if !e.valid() || !host.entity_exists(e) {
        return;
    }
    let pos = host.entity_coords(e);
    out.push(EnvShared {
        entity: e,
        kind,
        pos,
    });
}

pub fn env_shared<H: Host>(host: &mut H) -> Vec<EnvShared> {
    let mut out = Vec::new();
    let me = host.player_ped();
    add(host, &mut out, me, ENTITY_PLAYER);
    for rm in host.remotes() {
        if rm.net < 0xFF00 && rm.spawned && !rm.left {
            add(host, &mut out, rm.ped, rm.kind);
        }
    }
    for v in host.my_vehicles() {
        add(host, &mut out, v, ENTITY_VEHICLE);
    }
    for v in host.traffic_mine() {
        add(host, &mut out, v, ENTITY_VEHICLE);
    }
    for v in host.npc_mine() {
        add(host, &mut out, v, ENTITY_PED);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        calls: Vec<String>,
        me: Entity,
        exists: Vec<(Entity, bool)>,
        coords: Vec<(Entity, [f32; 3])>,
        remotes: Vec<RemoteRow>,
        vehicles: Vec<Entity>,
        traffic: Vec<Entity>,
        npcs: Vec<Entity>,
    }

    impl Mock {
        fn new() -> Mock {
            Mock {
                calls: Vec::new(),
                me: Entity::default(),
                exists: Vec::new(),
                coords: Vec::new(),
                remotes: Vec::new(),
                vehicles: Vec::new(),
                traffic: Vec::new(),
                npcs: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn player_ped(&mut self) -> Entity {
            self.calls.push("ped".into());
            self.me
        }
        fn entity_exists(&mut self, e: Entity) -> bool {
            self.calls.push(format!("exists {} {}", e.a, e.b));
            self.exists
                .iter()
                .find(|(k, _)| *k == e)
                .map(|(_, v)| *v)
                .unwrap_or(false)
        }
        fn entity_coords(&mut self, e: Entity) -> [f32; 3] {
            self.calls.push(format!("coords {} {}", e.a, e.b));
            self.coords
                .iter()
                .find(|(k, _)| *k == e)
                .map(|(_, v)| *v)
                .unwrap_or([0.0; 3])
        }
        fn remotes(&mut self) -> Vec<RemoteRow> {
            self.calls.push("remotes".into());
            std::mem::take(&mut self.remotes)
        }
        fn my_vehicles(&mut self) -> Vec<Entity> {
            self.calls.push("vehicles".into());
            self.vehicles.clone()
        }
        fn traffic_mine(&mut self) -> Vec<Entity> {
            self.calls.push("traffic".into());
            self.traffic.clone()
        }
        fn npc_mine(&mut self) -> Vec<Entity> {
            self.calls.push("npcs".into());
            self.npcs.clone()
        }
    }

    fn row(net: u16, name: &str, kind: u8, spawned: bool, left: bool, ped: Entity) -> RemoteRow {
        RemoteRow {
            net,
            name: name.to_string(),
            kind,
            spawned,
            left,
            ped,
        }
    }

    #[test]
    fn env_remotes_filters_mirror_kind_left_and_defaults_unspawned_ped() {
        let mut h = Mock::new();
        let ped = Entity { a: 1, b: 2 };
        h.remotes = vec![
            row(1, "alice", ENTITY_PLAYER, true, false, ped),
            row(K_MIRROR_ID, "mirror", ENTITY_PLAYER, true, false, ped),
            row(2, "car", ENTITY_VEHICLE, true, false, ped),
            row(3, "bob", ENTITY_PLAYER, false, false, ped),
            row(4, "left", ENTITY_PLAYER, true, true, ped),
            row(5, "carl", ENTITY_PLAYER, true, false, Entity { a: 0, b: 8 }),
        ];
        assert_eq!(
            env_remotes(&mut h),
            vec![
                EnvRemote { id: 1, name: "alice".into(), ped },
                EnvRemote { id: 3, name: "bob".into(), ped: Entity::default() },
                EnvRemote { id: 5, name: "carl".into(), ped: Entity { a: 0, b: 8 } },
            ]
        );
        assert_eq!(h.calls, vec!["remotes".to_string()]);
    }

    #[test]
    fn env_shared_skips_invalid_and_missing_and_uses_entity_kinds() {
        let mut h = Mock::new();
        let me = Entity { a: 10, b: 0 };
        let veh = Entity { a: 20, b: 0 };
        let traffic = Entity { a: 30, b: 0 };
        let npc = Entity { a: 40, b: 0 };
        let missing = Entity { a: 50, b: 0 };
        h.me = me;
        h.remotes = vec![
            row(1, "a", ENTITY_PLAYER, true, false, Entity { a: 1, b: 0 }),
            row(2, "v", ENTITY_VEHICLE, true, false, Entity { a: 2, b: 0 }),
            row(0xFF00, "edge", ENTITY_PLAYER, true, false, Entity { a: 3, b: 0 }),
            row(K_MIRROR_ID, "m", ENTITY_PLAYER, true, false, Entity { a: 4, b: 0 }),
            row(4, "unspawned", ENTITY_PLAYER, false, false, Entity { a: 5, b: 0 }),
            row(5, "left", ENTITY_PLAYER, true, true, Entity { a: 6, b: 0 }),
            row(6, "badped", ENTITY_PED, true, false, Entity::default()),
        ];
        h.vehicles = vec![veh];
        h.traffic = vec![traffic];
        h.npcs = vec![npc];
        h.exists = vec![
            (me, true),
            (Entity { a: 1, b: 0 }, true),
            (Entity { a: 2, b: 0 }, true),
            (veh, true),
            (missing, true),
        ];
        h.coords = vec![
            (me, [1.0, 2.0, 3.0]),
            (Entity { a: 1, b: 0 }, [4.0, 5.0, 6.0]),
            (Entity { a: 2, b: 0 }, [7.0, 8.0, 9.0]),
            (veh, [10.0, 11.0, 12.0]),
        ];
        let out = env_shared(&mut h);
        assert_eq!(
            out,
            vec![
                EnvShared { entity: me, kind: ENTITY_PLAYER, pos: [1.0, 2.0, 3.0] },
                EnvShared { entity: Entity { a: 1, b: 0 }, kind: ENTITY_PLAYER, pos: [4.0, 5.0, 6.0] },
                EnvShared { entity: Entity { a: 2, b: 0 }, kind: ENTITY_VEHICLE, pos: [7.0, 8.0, 9.0] },
                EnvShared { entity: veh, kind: ENTITY_VEHICLE, pos: [10.0, 11.0, 12.0] },
            ]
        );
        assert_eq!(
            h.calls,
            vec![
                "ped".to_string(),
                "exists 10 0".to_string(),
                "coords 10 0".to_string(),
                "remotes".to_string(),
                "exists 1 0".to_string(),
                "coords 1 0".to_string(),
                "exists 2 0".to_string(),
                "coords 2 0".to_string(),
                "vehicles".to_string(),
                "exists 20 0".to_string(),
                "coords 20 0".to_string(),
                "traffic".to_string(),
                "exists 30 0".to_string(),
                "npcs".to_string(),
                "exists 40 0".to_string(),
            ]
        );
    }

    #[test]
    fn env_shared_invalid_player_ped_skips_exists_and_continues_remotes() {
        let mut h = Mock::new();
        h.me = Entity::default();
        let ped = Entity { a: 9, b: 9 };
        h.remotes = vec![row(0xFEFF, "edge", ENTITY_PED, true, false, ped)];
        h.exists = vec![(ped, true)];
        h.coords = vec![(ped, [0.5, 0.25, 1.5])];
        let out = env_shared(&mut h);
        assert_eq!(
            out,
            vec![EnvShared { entity: ped, kind: ENTITY_PED, pos: [0.5, 0.25, 1.5] }]
        );
        assert_eq!(
            h.calls,
            vec![
                "ped".to_string(),
                "remotes".to_string(),
                "exists 9 9".to_string(),
                "coords 9 9".to_string(),
                "vehicles".to_string(),
                "traffic".to_string(),
                "npcs".to_string(),
            ]
        );
    }
}
