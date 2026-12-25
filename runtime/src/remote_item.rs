use crate::anim;
use crate::carry;
use crate::crimesync;
use crate::outfit;
use crate::pedactivity;
use crate::platesync;
use crate::player_spawn;
use crate::polishsync;
use crate::vehstate;
use crate::wire;
use crate::{npcsync, trafficsync};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeHandler {
    Plates,
    VehState,
    Outfit,
    OutfitRefs,
    Carry,
    PedActivity,
    NpcReact,
    Traffic,
    Wanted,
    Polish,
    Gear,
    LookAt,
    Grime,
    Typing,
    Ride,
    Emote,
    Indoors,
    Tow,
    Fuel,
}

pub trait Host {
    fn handle_node(
        &mut self,
        handler: NodeHandler,
        net: u16,
        node: u8,
        version: u16,
        data: &[u8],
        now: u64,
    ) -> bool;
    fn apply_node(&mut self, net: u16, node: u8, data: &[u8]) -> bool;
    fn bad_model(&mut self, model: u64) -> bool;
    fn cfg_model(&mut self) -> u64;
    fn delete_ped(&mut self, net: u16);
    fn tuningsync_appearance(&mut self, net: u16, model: u64);
    fn deformationsync_appearance(&mut self, net: u16, model: u64);
    fn log(&mut self, line: String);
}

#[derive(Clone, Debug)]
pub struct ItemRemote {
    pub name: String,
    pub kind: u8,
    pub spawned: bool,
    pub spawned_model: u64,
    pub model: u64,
    pub have_info: bool,
    pub player_spawn: player_spawn::Stamp,
    pub next_spawn_try: u64,
    pub spawn_fails: i32,
}

impl Default for ItemRemote {
    fn default() -> Self {
        ItemRemote {
            name: String::new(),
            kind: wire::ENTITY_PLAYER,
            spawned: false,
            spawned_model: 0,
            model: 0,
            have_info: false,
            player_spawn: player_spawn::Stamp::default(),
            next_spawn_try: 0,
            spawn_fails: 0,
        }
    }
}

pub fn apply_item_node<H: Host>(
    host: &mut H,
    remotes: &mut BTreeMap<u16, ItemRemote>,
    controls_version: &mut BTreeMap<u16, u16>,
    net: u16,
    node: u8,
    version: u16,
    data: &[u8],
    now: u64,
) {
    if node == platesync::K_NODE_PLATE {
        host.handle_node(NodeHandler::Plates, net, node, version, data, now);
        return;
    }
    if node == vehstate::NODE_VEHSTATE {
        host.handle_node(NodeHandler::VehState, net, node, version, data, now);
        return;
    }
    if outfit::is_node(node) {
        host.handle_node(NodeHandler::Outfit, net, node, version, data, now);
        return;
    }
    if node == outfit::NODE_OUTFIT_REF {
        host.handle_node(NodeHandler::OutfitRefs, net, node, version, data, now);
        return;
    }
    if node == carry::NODE_CARRY {
        host.handle_node(NodeHandler::Carry, net, node, version, data, now);
        return;
    }
    if node == pedactivity::NODE_ACTIVITY {
        host.handle_node(NodeHandler::PedActivity, net, node, version, data, now);
        return;
    }
    if node == npcsync::NODE_NPC_REACT {
        host.handle_node(NodeHandler::NpcReact, net, node, version, data, now);
        return;
    }
    if node == trafficsync::NODE_TRAFFIC {
        host.handle_node(NodeHandler::Traffic, net, node, version, data, now);
        return;
    }
    if node == crimesync::NODE_WANTED {
        host.handle_node(NodeHandler::Wanted, net, node, version, data, now);
        return;
    }
    if node == polishsync::NODE_AIRCRAFT
        || node == polishsync::NODE_VEH_DAMAGE
        || node == polishsync::NODE_PED_PROPS
    {
        host.handle_node(NodeHandler::Polish, net, node, version, data, now);
        return;
    }
    for handler in [
        NodeHandler::Gear,
        NodeHandler::LookAt,
        NodeHandler::Grime,
        NodeHandler::Typing,
        NodeHandler::Ride,
        NodeHandler::Emote,
        NodeHandler::Indoors,
        NodeHandler::Tow,
        NodeHandler::Fuel,
    ] {
        if host.handle_node(handler, net, node, version, data, now) {
            return;
        }
    }
    if node == anim::NODE_CONTROLS {
        controls_version.insert(net, version);
    }
    let Some(rm) = remotes.get_mut(&net) else {
        return;
    };
    if host.apply_node(net, node, data) {
        return;
    }
    if node == wire::NODE_IDENTITY {
        rm.name = String::from_utf8_lossy(data).into_owned();
        return;
    }
    if node == wire::NODE_APPEARANCE && data.len() >= 8 {
        let model = u64::from_le_bytes([
            data[0], data[1], data[2], data[3], data[4], data[5], data[6], data[7],
        ]);
        if rm.kind == wire::ENTITY_VEHICLE {
            host.tuningsync_appearance(net, model);
            host.deformationsync_appearance(net, model);
        }
        host.log(format!(
            "entity {} ({}): model 0x{:016X}",
            net, rm.name, model
        ));
        if rm.spawned && model != rm.spawned_model {
            let bad = host.bad_model(model);
            let same_cfg = bad && rm.spawned_model == host.cfg_model();
            if !same_cfg {
                host.delete_ped(net);
                rm.next_spawn_try = now;
            }
        }
        if rm.kind == wire::ENTITY_PLAYER && (!rm.have_info || model != rm.model) {
            rm.player_spawn.new_appearance();
            rm.next_spawn_try = now;
            rm.spawn_fails = 0;
        }
        rm.model = model;
        rm.have_info = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        handled: Vec<NodeHandler>,
        bad: bool,
        cfg: u64,
        apply_result: bool,
        calls: Vec<String>,
        logs: Vec<String>,
    }

    impl Host for Mock {
        fn handle_node(
            &mut self,
            handler: NodeHandler,
            net: u16,
            node: u8,
            version: u16,
            data: &[u8],
            now: u64,
        ) -> bool {
            self.calls.push(format!(
                "node {:?} {} {} {} {:?} {}",
                handler, net, node, version, data, now
            ));
            self.handled.contains(&handler)
        }
        fn apply_node(&mut self, net: u16, node: u8, data: &[u8]) -> bool {
            self.calls.push(format!("apply {} {} {:?}", net, node, data));
            self.apply_result
        }
        fn bad_model(&mut self, model: u64) -> bool {
            self.calls.push(format!("bad {}", model));
            self.bad
        }
        fn cfg_model(&mut self) -> u64 {
            self.calls.push("cfg".to_string());
            self.cfg
        }
        fn delete_ped(&mut self, net: u16) {
            self.calls.push(format!("delete {}", net));
        }
        fn tuningsync_appearance(&mut self, net: u16, model: u64) {
            self.calls.push(format!("tuning_app {} {}", net, model));
        }
        fn deformationsync_appearance(&mut self, net: u16, model: u64) {
            self.calls.push(format!("deform_app {} {}", net, model));
        }
        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    fn mock() -> Mock {
        Mock {
            handled: Vec::new(),
            bad: false,
            cfg: 0,
            apply_result: false,
            calls: Vec::new(),
            logs: Vec::new(),
        }
    }

    fn remotes_with(net: u16, rm: ItemRemote) -> BTreeMap<u16, ItemRemote> {
        let mut m = BTreeMap::new();
        m.insert(net, rm);
        m
    }

    fn model_bytes(model: u64) -> Vec<u8> {
        model.to_le_bytes().to_vec()
    }

    #[test]
    fn fixed_node_handlers_route_and_return_before_remote_lookup() {
        let cases = [
            (platesync::K_NODE_PLATE, NodeHandler::Plates),
            (vehstate::NODE_VEHSTATE, NodeHandler::VehState),
            (outfit::NODE_OUTFIT, NodeHandler::Outfit),
            (outfit::NODE_OUTFIT + 1, NodeHandler::Outfit),
            (outfit::NODE_OUTFIT_REF, NodeHandler::OutfitRefs),
            (carry::NODE_CARRY, NodeHandler::Carry),
            (pedactivity::NODE_ACTIVITY, NodeHandler::PedActivity),
            (npcsync::NODE_NPC_REACT, NodeHandler::NpcReact),
            (trafficsync::NODE_TRAFFIC, NodeHandler::Traffic),
            (crimesync::NODE_WANTED, NodeHandler::Wanted),
            (polishsync::NODE_AIRCRAFT, NodeHandler::Polish),
            (polishsync::NODE_VEH_DAMAGE, NodeHandler::Polish),
            (polishsync::NODE_PED_PROPS, NodeHandler::Polish),
        ];
        for (node, handler) in cases {
            let mut h = mock();
            let mut remotes = BTreeMap::new();
            let mut controls = BTreeMap::new();
            apply_item_node(&mut h, &mut remotes, &mut controls, 9, node, 77, &[1, 2], 500);
            assert_eq!(h.calls.len(), 1, "node {}", node);
            assert_eq!(
                h.calls[0],
                format!("node {:?} 9 {} 77 [1, 2] 500", handler, node)
            );
            assert!(controls.is_empty());
            assert!(h.logs.is_empty());
        }
    }

    #[test]
    fn fallible_handlers_run_in_order_and_short_circuit() {
        let order = [
            NodeHandler::Gear,
            NodeHandler::LookAt,
            NodeHandler::Grime,
            NodeHandler::Typing,
            NodeHandler::Ride,
            NodeHandler::Emote,
            NodeHandler::Indoors,
            NodeHandler::Tow,
            NodeHandler::Fuel,
        ];
        let mut h = mock();
        let mut remotes = remotes_with(4, ItemRemote::default());
        let mut controls = BTreeMap::new();
        apply_item_node(&mut h, &mut remotes, &mut controls, 4, 99, 1, &[7], 10);
        assert_eq!(h.calls.len(), 10);
        for (i, handler) in order.iter().enumerate() {
            assert!(h.calls[i].starts_with(&format!("node {:?} ", handler)));
        }
        assert_eq!(h.calls[9], "apply 4 99 [7]");

        for (idx, stop) in order.iter().enumerate() {
            let mut h = mock();
            h.handled = vec![*stop];
            let mut remotes = remotes_with(4, ItemRemote::default());
            let mut controls = BTreeMap::new();
            apply_item_node(&mut h, &mut remotes, &mut controls, 4, 99, 1, &[7], 10);
            assert_eq!(h.calls.len(), idx + 1);
            assert!(h.calls[idx].starts_with(&format!("node {:?} ", stop)));
        }
    }

    #[test]
    fn controls_version_updates_before_remote_lookup_and_with_apply() {
        let mut h = mock();
        let mut remotes = BTreeMap::new();
        let mut controls = BTreeMap::new();
        apply_item_node(
            &mut h,
            &mut remotes,
            &mut controls,
            5,
            anim::NODE_CONTROLS,
            42,
            &[1],
            400,
        );
        assert_eq!(controls.get(&5), Some(&42));
        assert!(!h.calls.iter().any(|c| c.starts_with("apply ")));

        let mut remotes = remotes_with(5, ItemRemote::default());
        h.calls.clear();
        apply_item_node(
            &mut h,
            &mut remotes,
            &mut controls,
            5,
            anim::NODE_CONTROLS,
            43,
            &[2],
            401,
        );
        assert_eq!(controls[&5], 43);
        let non_handlers: Vec<String> = h
            .calls
            .iter()
            .filter(|c| !c.starts_with("node "))
            .cloned()
            .collect();
        assert_eq!(non_handlers, vec!["apply 5 7 [2]"]);

        h.calls.clear();
        apply_item_node(&mut h, &mut remotes, &mut controls, 5, 99, 1, &[3], 402);
        assert_eq!(controls[&5], 43);
        assert_eq!(h.calls.last().unwrap(), "apply 5 99 [3]");
    }

    #[test]
    fn identity_data_sets_remote_name() {
        let mut h = mock();
        let mut rm = ItemRemote::default();
        rm.name = "old".to_string();
        let mut remotes = remotes_with(6, rm);
        remotes.insert(
            7,
            ItemRemote {
                name: "other".to_string(),
                ..ItemRemote::default()
            },
        );
        let mut controls = BTreeMap::new();
        apply_item_node(
            &mut h,
            &mut remotes,
            &mut controls,
            6,
            wire::NODE_IDENTITY,
            1,
            b"Bob",
            100,
        );
        assert_eq!(remotes[&6].name, "Bob");
        assert_eq!(remotes[&7].name, "other");
        assert_eq!(h.calls.last().unwrap(), "apply 6 1 [66, 111, 98]");
        assert_eq!(h.calls.iter().filter(|c| c.starts_with("apply ")).count(), 1);
        assert!(h.logs.is_empty());
    }

    #[test]
    fn appearance_updates_player_model_stamp_and_logs() {
        let mut h = mock();
        let mut rm = ItemRemote::default();
        rm.name = "Ann".to_string();
        rm.kind = wire::ENTITY_PLAYER;
        rm.player_spawn.timeouts = 3;
        rm.spawn_fails = 2;
        rm.next_spawn_try = 55;
        let mut remotes = remotes_with(5, rm);
        let mut controls = BTreeMap::new();
        let model = 0x1234u64;
        apply_item_node(
            &mut h,
            &mut remotes,
            &mut controls,
            5,
            wire::NODE_APPEARANCE,
            1,
            &model_bytes(model),
            900,
        );
        let rm = &remotes[&5];
        assert_eq!(rm.model, model);
        assert!(rm.have_info);
        assert_eq!(rm.player_spawn.appearance, 1);
        assert_eq!(rm.player_spawn.timeouts, 0);
        assert_eq!(rm.next_spawn_try, 900);
        assert_eq!(rm.spawn_fails, 0);
        assert_eq!(h.logs, vec!["entity 5 (Ann): model 0x0000000000001234"]);
        assert_eq!(h.calls.last().unwrap(), "apply 5 2 [52, 18, 0, 0, 0, 0, 0, 0]");
        assert!(!h.calls.iter().any(|c| c.starts_with("bad ")));

        h.calls.clear();
        h.logs.clear();
        apply_item_node(
            &mut h,
            &mut remotes,
            &mut controls,
            5,
            wire::NODE_APPEARANCE,
            2,
            &model_bytes(model),
            950,
        );
        let rm = &remotes[&5];
        assert_eq!(rm.player_spawn.appearance, 1);
        assert_eq!(rm.next_spawn_try, 900);
        assert!(!h.calls.iter().any(|c| c.starts_with("bad ")));
        assert_eq!(h.logs.len(), 1);

        apply_item_node(
            &mut h,
            &mut remotes,
            &mut controls,
            5,
            wire::NODE_APPEARANCE,
            3,
            &model_bytes(9),
            960,
        );
        let rm = &remotes[&5];
        assert_eq!(rm.model, 9);
        assert_eq!(rm.player_spawn.appearance, 2);
        assert_eq!(rm.next_spawn_try, 960);
    }

    #[test]
    fn appearance_vehicle_callbacks_and_spawn_rules() {
        let mut h = mock();
        let mut rm = ItemRemote::default();
        rm.kind = wire::ENTITY_VEHICLE;
        rm.spawned = true;
        rm.spawned_model = 100;
        rm.have_info = true;
        rm.model = 100;
        rm.next_spawn_try = 77;
        let mut remotes = remotes_with(8, rm);
        let mut controls = BTreeMap::new();
        apply_item_node(
            &mut h,
            &mut remotes,
            &mut controls,
            8,
            wire::NODE_APPEARANCE,
            1,
            &model_bytes(200),
            1200,
        );
        let non_handlers: Vec<String> = h
            .calls
            .iter()
            .filter(|c| !c.starts_with("node "))
            .cloned()
            .collect();
        assert_eq!(
            non_handlers,
            vec![
                "apply 8 2 [200, 0, 0, 0, 0, 0, 0, 0]".to_string(),
                "tuning_app 8 200".to_string(),
                "deform_app 8 200".to_string(),
                "bad 200".to_string(),
                "delete 8".to_string()
            ]
        );
        assert!(h.calls.contains(&"delete 8".to_string()));
        assert_eq!(remotes[&8].next_spawn_try, 1200);
        assert_eq!(remotes[&8].model, 200);
        assert_eq!(remotes[&8].player_spawn.appearance, 0);
        assert_eq!(
            h.logs,
            vec!["entity 8 (): model 0x00000000000000C8".to_string()]
        );

        h.calls.clear();
        h.logs.clear();
        h.bad = true;
        h.cfg = 100;
        apply_item_node(
            &mut h,
            &mut remotes,
            &mut controls,
            8,
            wire::NODE_APPEARANCE,
            2,
            &model_bytes(300),
            1300,
        );
        assert!(h.calls.contains(&"bad 300".to_string()));
        assert!(h.calls.contains(&"cfg".to_string()));
        assert!(!h.calls.contains(&"delete 8".to_string()));
        assert_eq!(remotes[&8].next_spawn_try, 1200);
        assert_eq!(remotes[&8].spawned_model, 100);

        h.calls.clear();
        h.bad = true;
        h.cfg = 999;
        apply_item_node(
            &mut h,
            &mut remotes,
            &mut controls,
            8,
            wire::NODE_APPEARANCE,
            3,
            &model_bytes(400),
            1400,
        );
        assert!(h.calls.contains(&"delete 8".to_string()));
        assert_eq!(remotes[&8].next_spawn_try, 1400);
        assert_eq!(remotes[&8].spawned_model, 100);

        h.calls.clear();
        remotes.get_mut(&8).unwrap().spawned_model = 500;
        apply_item_node(
            &mut h,
            &mut remotes,
            &mut controls,
            8,
            wire::NODE_APPEARANCE,
            4,
            &model_bytes(500),
            1500,
        );
        assert!(!h.calls.iter().any(|c| c.starts_with("bad ")));
        assert!(!h.calls.contains(&"delete 8".to_string()));

        h.calls.clear();
        remotes.get_mut(&8).unwrap().spawned = false;
        apply_item_node(
            &mut h,
            &mut remotes,
            &mut controls,
            8,
            wire::NODE_APPEARANCE,
            5,
            &model_bytes(600),
            1600,
        );
        assert!(!h.calls.iter().any(|c| c.starts_with("bad ")));
        assert!(!h.calls.contains(&"delete 8".to_string()));
        assert_eq!(remotes[&8].model, 600);
    }

    #[test]
    fn appearance_short_or_handled_node_leaves_state() {
        let mut h = mock();
        let mut rm = ItemRemote::default();
        rm.name = "Z".to_string();
        rm.model = 7;
        rm.have_info = true;
        let mut remotes = remotes_with(3, rm);
        let mut controls = BTreeMap::new();
        apply_item_node(
            &mut h,
            &mut remotes,
            &mut controls,
            3,
            wire::NODE_APPEARANCE,
            1,
            &[1, 2, 3, 4, 5, 6, 7],
            100,
        );
        assert_eq!(remotes[&3].model, 7);
        assert_eq!(remotes[&3].name, "Z");
        assert!(h.logs.is_empty());

        h.apply_result = true;
        h.calls.clear();
        apply_item_node(
            &mut h,
            &mut remotes,
            &mut controls,
            3,
            wire::NODE_APPEARANCE,
            2,
            &model_bytes(88),
            200,
        );
        assert_eq!(remotes[&3].model, 7);
        assert!(h.logs.is_empty());
        apply_item_node(
            &mut h,
            &mut remotes,
            &mut controls,
            3,
            wire::NODE_IDENTITY,
            3,
            b"New",
            300,
        );
        assert_eq!(remotes[&3].name, "Z");
    }
}
