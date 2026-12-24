use std::collections::BTreeMap;

use crate::emote::{self, Clip, Do, In, Mine, Theirs, NODE_EMOTE};

pub const K_DICT_EXISTS: u64 = 0xF280_EAF2_AC80_BB34;
pub const K_LINES: i32 = 60;

pub type Ped = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Remote {
    pub ped: Ped,
}

pub trait Host {
    fn my_id(&mut self) -> i32;
    fn now_ms(&mut self) -> u64;
    fn shared_now(&mut self, now: u64) -> u32;
    fn ped_valid(&mut self, ped: Ped) -> bool;
    fn entity_dead(&mut self, ped: Ped) -> bool;
    fn ped_in_any_vehicle(&mut self, ped: Ped) -> bool;
    fn ped_ragdoll(&mut self, ped: Ped) -> bool;
    fn dict_exists(&mut self, dict: u32) -> bool;
    fn dict_loaded(&mut self, dict: u32) -> bool;
    fn playing_anim(&mut self, ped: Ped, dict: u32, clip: u32) -> i32;
    fn play_on(&mut self, ped: Ped, dict: u32, clip: u32, duration_ms: i32) -> bool;
    fn request_dict(&mut self, dict: u32) -> bool;
    fn stop_anim(&mut self, ped: Ped, dict: u32, clip: u32) -> bool;
    fn ped_id(&mut self, ped: Ped) -> u32;
    fn push_node(&mut self, to: u16, node: u8, data: Vec<u8>);
    fn log(&mut self, line: String);
}

#[derive(Debug, Default)]
pub struct EmoteSync {
    pub mine: Mine,
    pub said: Clip,
    pub next_at: u64,
    pub theirs: BTreeMap<u16, Theirs>,
    pub lines: i32,
}

impl EmoteSync {
    pub fn new() -> Self {
        Self::default()
    }

    fn able<H: Host>(host: &mut H, me: Ped) -> bool {
        host.ped_valid(me)
            && !host.entity_dead(me)
            && !host.ped_in_any_vehicle(me)
            && !host.ped_ragdoll(me)
    }

    pub fn play<H: Host>(
        &mut self,
        host: &mut H,
        me: Ped,
        dict: u32,
        clip: u32,
        duration_ms: i32,
    ) -> Result<(), &'static str> {
        if !Self::able(host, me) {
            return Err("you are dead, down or in a vehicle");
        }
        if !host.dict_loaded(dict) {
            return Err("the dictionary is not loaded");
        }
        if !host.play_on(me, dict, clip, duration_ms) {
            return Err("the game failed");
        }
        let now = host.now_ms();
        let c = Clip {
            dict,
            clip,
            at: host.shared_now(now),
            ms: if duration_ms > 0 {
                duration_ms as u32
            } else {
                0
            },
        };
        self.mine.start(c, now);
        Ok(())
    }

    pub fn step<H: Host>(&mut self, host: &mut H, me: Ped, now: u64) {
        if now < self.next_at {
            return;
        }
        self.next_at = now + emote::K_LOOK_MS;
        if self.mine.now.any() {
            let clip = self.mine.now;
            let plays = host.playing_anim(me, clip.dict, clip.clip) == 1;
            let able = Self::able(host, me);
            self.mine.look(plays, able, now);
        }
        let id = host.my_id();
        if id < 0 || self.mine.now == self.said {
            return;
        }
        self.said = self.mine.now;
        host.push_node(id as u16, NODE_EMOTE, emote::write(&self.said));
        self.lines += 1;
        if self.lines <= K_LINES {
            if self.said.any() {
                host.log(format!(
                    "emote: we play 0x{:08X}/0x{:08X} ({} ms, 0: until stopped); sent",
                    self.said.dict, self.said.clip, self.said.ms
                ));
            } else {
                host.log("emote: ours is over; sent".to_string());
            }
        }
    }

    pub fn on_node(&mut self, from: u16, node: u8, d: &[u8]) -> bool {
        if node != NODE_EMOTE {
            return false;
        }
        if let Some(c) = emote::read(d) {
            self.theirs.entry(from).or_default().heard(c);
        }
        true
    }

    pub fn copy<H: Host>(
        &mut self,
        host: &mut H,
        id: u16,
        rm: &Remote,
        ours: bool,
        may_start: bool,
        may_go_on: bool,
        now: u64,
    ) -> Do {
        let Some(t) = self.theirs.get_mut(&id) else {
            return if ours { Do::Stop } else { Do::None };
        };
        if !t.due(now) && !(ours && !may_go_on) && ours == t.on {
            return Do::None;
        }
        if !ours {
            t.on = false;
        }
        let ped = host.ped_id(rm.ped);
        let server = host.shared_now(now);
        let exists = t.on || host.dict_exists(t.want.dict);
        let loaded = exists && host.dict_loaded(t.want.dict);
        let plays = t.on && host.playing_anim(rm.ped, t.played.dict, t.played.clip) == 1;
        let i = In {
            ped: u64::from(ped),
            server,
            may_start,
            may_go_on,
            exists,
            loaded,
            plays,
        };
        let what = t.step(&i, now);
        let say = what != Do::None
            && what != Do::Ask
            && {
                self.lines += 1;
                self.lines <= K_LINES
            };
        match what {
            Do::Ask => {
                host.request_dict(t.want.dict);
            }
            Do::Play => {
                if !host.play_on(rm.ped, t.want.dict, t.want.clip, t.left) {
                    host.log("emote: PLAY_ENTITY_SCRIPTED_ANIM faulted (guarded)".to_string());
                }
                if say {
                    host.log(format!(
                        "emote: player {}'s copy plays 0x{:08X}/0x{:08X}, {} ms (-1: until stopped)",
                        id, t.want.dict, t.want.clip, t.left
                    ));
                }
            }
            Do::Stop => {
                host.stop_anim(rm.ped, t.played.dict, t.played.clip);
                if say {
                    host.log(format!("emote: player {}'s copy stops", id));
                }
            }
            Do::Over | Do::GiveUp => {
                if say {
                    let reason = if what == Do::Over {
                        "is over on its copy"
                    } else if i.exists {
                        "did not load in 8 s: not played"
                    } else {
                        "is not in this game: not played"
                    };
                    host.log(format!(
                        "emote: player {}'s 0x{:08X}/0x{:08X} {}",
                        id, t.want.dict, t.want.clip, reason
                    ));
                }
            }
            Do::None => {}
        }
        what
    }

    pub fn forget(&mut self, id: u16) {
        self.theirs.remove(&id);
    }

    pub fn hello(&mut self) {
        self.theirs.clear();
        self.said = Clip::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        id: i32,
        now: u64,
        shared_off: u32,
        valid: BTreeMap<Ped, bool>,
        dead: BTreeMap<Ped, bool>,
        in_veh: BTreeMap<Ped, bool>,
        ragdoll: BTreeMap<Ped, bool>,
        dict_exists: BTreeMap<u32, bool>,
        dict_loaded: BTreeMap<u32, bool>,
        ped_ids: BTreeMap<Ped, u32>,
        playing: BTreeMap<(Ped, u32, u32), i32>,
        anim_calls: Vec<(Ped, u32, u32)>,
        play_on_ok: bool,
        plays: Vec<(Ped, u32, u32, i32)>,
        requests: Vec<u32>,
        stops: Vec<(Ped, u32, u32)>,
        nodes: Vec<(u16, u8, Vec<u8>)>,
        logs: Vec<String>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                id: 1,
                now: 0,
                shared_off: 0,
                valid: BTreeMap::new(),
                dead: BTreeMap::new(),
                in_veh: BTreeMap::new(),
                ragdoll: BTreeMap::new(),
                dict_exists: BTreeMap::new(),
                dict_loaded: BTreeMap::new(),
                ped_ids: BTreeMap::new(),
                playing: BTreeMap::new(),
                anim_calls: Vec::new(),
                play_on_ok: true,
                plays: Vec::new(),
                requests: Vec::new(),
                stops: Vec::new(),
                nodes: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    impl Host for Mock {
        fn my_id(&mut self) -> i32 {
            self.id
        }

        fn now_ms(&mut self) -> u64 {
            self.now
        }

        fn shared_now(&mut self, now: u64) -> u32 {
            (now as u32).wrapping_add(self.shared_off)
        }

        fn ped_valid(&mut self, ped: Ped) -> bool {
            self.valid.get(&ped).copied().unwrap_or(false)
        }

        fn entity_dead(&mut self, ped: Ped) -> bool {
            self.dead.get(&ped).copied().unwrap_or(false)
        }

        fn ped_in_any_vehicle(&mut self, ped: Ped) -> bool {
            self.in_veh.get(&ped).copied().unwrap_or(false)
        }

        fn ped_ragdoll(&mut self, ped: Ped) -> bool {
            self.ragdoll.get(&ped).copied().unwrap_or(false)
        }

        fn dict_exists(&mut self, dict: u32) -> bool {
            self.dict_exists.get(&dict).copied().unwrap_or(false)
        }

        fn dict_loaded(&mut self, dict: u32) -> bool {
            self.dict_loaded.get(&dict).copied().unwrap_or(false)
        }

        fn playing_anim(&mut self, ped: Ped, dict: u32, clip: u32) -> i32 {
            self.anim_calls.push((ped, dict, clip));
            self.playing
                .get(&(ped, dict, clip))
                .copied()
                .unwrap_or(0)
        }

        fn play_on(&mut self, ped: Ped, dict: u32, clip: u32, duration_ms: i32) -> bool {
            self.plays.push((ped, dict, clip, duration_ms));
            self.play_on_ok
        }

        fn request_dict(&mut self, dict: u32) -> bool {
            self.requests.push(dict);
            true
        }

        fn stop_anim(&mut self, ped: Ped, dict: u32, clip: u32) -> bool {
            self.stops.push((ped, dict, clip));
            true
        }

        fn ped_id(&mut self, ped: Ped) -> u32 {
            self.ped_ids.get(&ped).copied().unwrap_or(0)
        }

        fn push_node(&mut self, to: u16, node: u8, data: Vec<u8>) {
            self.nodes.push((to, node, data));
        }

        fn log(&mut self, line: String) {
            self.logs.push(line);
        }
    }

    #[test]
    fn play_guards_and_step_sends_clip() {
        let mut host = Mock::new();
        let me = 100;
        let mut sync = EmoteSync::new();
        assert_eq!(
            sync.play(&mut host, me, 0x1111, 0x2222, 1500),
            Err("you are dead, down or in a vehicle")
        );
        host.valid.insert(me, true);
        host.dead.insert(me, true);
        assert_eq!(
            sync.play(&mut host, me, 0x1111, 0x2222, 1500),
            Err("you are dead, down or in a vehicle")
        );
        host.dead.insert(me, false);
        host.in_veh.insert(me, true);
        assert_eq!(
            sync.play(&mut host, me, 0x1111, 0x2222, 1500),
            Err("you are dead, down or in a vehicle")
        );
        host.in_veh.insert(me, false);
        host.ragdoll.insert(me, true);
        assert_eq!(
            sync.play(&mut host, me, 0x1111, 0x2222, 1500),
            Err("you are dead, down or in a vehicle")
        );
        host.ragdoll.insert(me, false);
        assert_eq!(
            sync.play(&mut host, me, 0x1111, 0x2222, 1500),
            Err("the dictionary is not loaded")
        );
        host.dict_loaded.insert(0x1111, true);
        host.play_on_ok = false;
        assert_eq!(
            sync.play(&mut host, me, 0x1111, 0x2222, 1500),
            Err("the game failed")
        );
        assert_eq!(host.plays, vec![(me, 0x1111, 0x2222, 1500)]);
        assert_eq!(sync.mine.now, Clip::default());

        host.play_on_ok = true;
        host.plays.clear();
        host.now = 1000;
        host.shared_off = 5000;
        assert_eq!(
            sync.play(&mut host, me, 0x1111, 0x2222, 1500),
            Ok(())
        );
        assert_eq!(
            sync.mine.now,
            Clip {
                dict: 0x1111,
                clip: 0x2222,
                at: 6000,
                ms: 1500
            }
        );
        assert_eq!(sync.mine.since, 1000);
        host.id = 1;
        host.playing.insert((me, 0x1111, 0x2222), 1);
        sync.step(&mut host, me, 1000);
        assert_eq!(sync.next_at, 1100);
        assert_eq!(host.nodes.len(), 1);
        assert_eq!(
            host.nodes[0],
            (1, NODE_EMOTE, emote::write(&sync.said))
        );
        assert_eq!(host.logs.len(), 1);
        assert_eq!(
            host.logs[0],
            "emote: we play 0x00001111/0x00002222 (1500 ms, 0: until stopped); sent"
        );
        assert_eq!(sync.lines, 1);

        sync.step(&mut host, me, 1099);
        assert_eq!(sync.next_at, 1100);
        assert_eq!(host.nodes.len(), 1);

        sync.said = Clip::default();
        host.id = -1;
        sync.step(&mut host, me, 1100);
        assert_eq!(sync.next_at, 1200);
        assert_eq!(sync.said, Clip::default());
        assert_eq!(host.nodes.len(), 1);

        host.id = 2;
        host.dict_loaded.insert(0x3333, true);
        host.plays.clear();
        host.now = 2000;
        assert_eq!(sync.play(&mut host, me, 0x3333, 0x4444, 0), Ok(()));
        assert_eq!(host.plays, vec![(me, 0x3333, 0x4444, 0)]);
        assert_eq!(
            sync.mine.now,
            Clip {
                dict: 0x3333,
                clip: 0x4444,
                at: 7000,
                ms: 0
            }
        );
        sync.step(&mut host, me, 2000);
        assert_eq!(host.nodes.len(), 2);
        assert_eq!(
            host.nodes[1],
            (
                2,
                NODE_EMOTE,
                emote::write(&Clip {
                    dict: 0x3333,
                    clip: 0x4444,
                    at: 7000,
                    ms: 0
                })
            )
        );
        assert_eq!(
            host.logs[1],
            "emote: we play 0x00003333/0x00004444 (0 ms, 0: until stopped); sent"
        );

        host.dict_loaded.insert(0x5555, true);
        host.plays.clear();
        host.now = 3000;
        assert_eq!(sync.play(&mut host, me, 0x5555, 0x6666, -5), Ok(()));
        assert_eq!(host.plays, vec![(me, 0x5555, 0x6666, -5)]);
        assert_eq!(sync.mine.now.ms, 0);
        assert_eq!(sync.mine.now.at, 8000);
    }

    #[test]
    fn step_look_clears_over_clip_and_caps_logs() {
        let mut host = Mock::new();
        let me = 7;
        host.valid.insert(me, true);
        host.id = 1;
        host.dict_loaded.insert(0xA, true);
        host.now = 1000;
        let mut sync = EmoteSync::new();
        assert_eq!(sync.play(&mut host, me, 0xA, 0xB, 0), Ok(()));
        sync.step(&mut host, me, 1000);
        assert_eq!(host.nodes.len(), 1);
        assert_eq!(sync.next_at, 1100);
        host.playing.insert((me, 0xA, 0xB), 1);
        sync.step(&mut host, me, 1100);
        assert_eq!(host.nodes.len(), 1);
        assert_eq!(sync.mine.seen_at, 1100);
        host.playing.insert((me, 0xA, 0xB), 0);
        sync.step(&mut host, me, 1400);
        assert_eq!(sync.next_at, 1500);
        assert_eq!(sync.mine.now, Clip::default());
        assert_eq!(host.nodes.len(), 2);
        assert_eq!(host.nodes[1], (1, NODE_EMOTE, Vec::new()));
        assert_eq!(sync.said, Clip::default());
        assert_eq!(host.logs.len(), 2);
        assert_eq!(host.logs[1], "emote: ours is over; sent");
        sync.step(&mut host, me, 1500);
        assert_eq!(host.nodes.len(), 2);

        let mut host = Mock::new();
        let me = 8;
        host.valid.insert(me, true);
        host.id = 1;
        host.dict_loaded.insert(0xA, true);
        host.now = 1000;
        let mut sync = EmoteSync::new();
        assert_eq!(sync.play(&mut host, me, 0xA, 0xB, 0), Ok(()));
        sync.step(&mut host, me, 1000);
        host.playing.insert((me, 0xA, 0xB), 1);
        host.dead.insert(me, true);
        sync.step(&mut host, me, 1100);
        assert_eq!(sync.mine.now, Clip::default());
        assert_eq!(host.nodes.len(), 2);
        assert_eq!(host.logs[1], "emote: ours is over; sent");

        let mut host = Mock::new();
        host.valid.insert(1, true);
        host.id = 3;
        let mut sync = EmoteSync::new();
        for i in 1..=65u32 {
            let now = 10_000 + u64::from(i) * 1000;
            host.now = now;
            host.dict_loaded.insert(i, true);
            assert_eq!(sync.play(&mut host, 1, i, i + 1, 0), Ok(()));
            sync.step(&mut host, 1, now);
        }
        assert_eq!(host.nodes.len(), 65);
        assert_eq!(sync.lines, 65);
        assert_eq!(host.logs.len(), 60);
        assert_eq!(
            host.logs[0],
            "emote: we play 0x00000001/0x00000002 (0 ms, 0: until stopped); sent"
        );
        assert_eq!(
            host.logs[59],
            "emote: we play 0x0000003C/0x0000003D (0 ms, 0: until stopped); sent"
        );
        assert_eq!(
            host.nodes[64],
            (
                3,
                NODE_EMOTE,
                emote::write(&Clip {
                    dict: 65,
                    clip: 66,
                    at: 75_000,
                    ms: 0
                })
            )
        );
    }

    #[test]
    fn copy_remote_ask_play_stop_forget_and_hello() {
        let mut host = Mock::new();
        let ped = 100;
        let rm = Remote { ped };
        host.ped_ids.insert(ped, 55);
        let mut sync = EmoteSync::new();
        assert_eq!(sync.copy(&mut host, 9, &rm, true, true, true, 1000), Do::Stop);
        assert_eq!(sync.copy(&mut host, 9, &rm, false, true, true, 1000), Do::None);
        assert!(!sync.on_node(9, 77, &[]));
        assert!(sync.theirs.is_empty());
        assert!(sync.on_node(9, NODE_EMOTE, &[1, 2]));
        assert!(sync.theirs.is_empty());
        let c = Clip {
            dict: 0x1111,
            clip: 0x2222,
            at: 1000,
            ms: 2000,
        };
        assert!(sync.on_node(9, NODE_EMOTE, &emote::write(&c)));
        assert_eq!(sync.theirs[&9].want, c);
        host.dict_exists.insert(0x1111, true);
        assert_eq!(sync.copy(&mut host, 9, &rm, false, true, true, 1000), Do::Ask);
        assert_eq!(host.requests, vec![0x1111]);
        assert_eq!(sync.theirs[&9].ped, 55);
        assert_eq!(sync.lines, 0);
        assert!(host.logs.is_empty());
        assert!(host.anim_calls.is_empty());
        assert_eq!(sync.copy(&mut host, 9, &rm, false, true, true, 1100), Do::None);
        assert_eq!(host.requests, vec![0x1111]);
        assert!(host.logs.is_empty());

        host.dict_loaded.insert(0x1111, true);
        assert_eq!(sync.copy(&mut host, 9, &rm, false, true, true, 1200), Do::Play);
        assert_eq!(host.plays, vec![(ped, 0x1111, 0x2222, 1800)]);
        assert_eq!(sync.lines, 1);
        assert_eq!(host.logs.len(), 1);
        assert_eq!(
            host.logs[0],
            "emote: player 9's copy plays 0x00001111/0x00002222, 1800 ms (-1: until stopped)"
        );
        assert!(sync.theirs[&9].on);
        assert_eq!(sync.theirs[&9].left, 1800);

        assert_eq!(sync.copy(&mut host, 9, &rm, true, true, true, 1200), Do::None);
        assert_eq!(host.plays.len(), 1);
        assert_eq!(host.requests.len(), 1);
        assert_eq!(host.logs.len(), 1);
        assert!(host.anim_calls.is_empty());

        assert_eq!(
            sync.copy(&mut host, 9, &rm, true, true, false, 1200),
            Do::Stop
        );
        assert_eq!(host.stops, vec![(ped, 0x1111, 0x2222)]);
        assert_eq!(sync.lines, 2);
        assert_eq!(host.logs.len(), 2);
        assert_eq!(host.logs[1], "emote: player 9's copy stops");
        assert!(!sync.theirs[&9].on);

        assert!(sync.on_node(4, NODE_EMOTE, &emote::write(&c)));
        assert!(sync.on_node(5, NODE_EMOTE, &emote::write(&c)));
        sync.forget(4);
        assert!(!sync.theirs.contains_key(&4));
        assert!(sync.theirs.contains_key(&5));
        let mine_before = sync.mine;
        let lines_before = sync.lines;
        sync.said = c;
        sync.hello();
        assert!(sync.theirs.is_empty());
        assert_eq!(sync.said, Clip::default());
        assert_eq!(sync.mine, mine_before);
        assert_eq!(sync.lines, lines_before);
    }

    #[test]
    fn copy_give_up_and_over_paths() {
        let mut host = Mock::new();
        let rm20 = Remote { ped: 200 };
        host.ped_ids.insert(200, 77);
        let mut sync = EmoteSync::new();
        let missing = Clip {
            dict: 0x3333,
            clip: 0x4444,
            at: 2000,
            ms: 0,
        };
        assert!(sync.on_node(10, NODE_EMOTE, &emote::write(&missing)));
        assert_eq!(
            sync.copy(&mut host, 10, &rm20, false, true, true, 2000),
            Do::GiveUp
        );
        assert!(host.requests.is_empty());
        assert!(host.plays.is_empty());
        assert_eq!(
            host.logs,
            vec!["emote: player 10's 0x00003333/0x00004444 is not in this game: not played"]
        );
        assert_eq!(sync.lines, 1);
        assert!(sync.theirs[&10].done);
        assert_eq!(sync.theirs[&10].ped, 77);

        let slow = Clip {
            dict: 0x5555,
            clip: 0x6666,
            at: 3000,
            ms: 0,
        };
        host.dict_exists.insert(0x5555, true);
        assert!(sync.on_node(11, NODE_EMOTE, &emote::write(&slow)));
        assert_eq!(
            sync.copy(&mut host, 11, &rm20, false, true, true, 3000),
            Do::Ask
        );
        assert_eq!(host.requests, vec![0x5555]);
        assert_eq!(sync.lines, 1);
        assert_eq!(
            sync.copy(&mut host, 11, &rm20, false, true, true, 10_999),
            Do::None
        );
        assert_eq!(
            sync.copy(&mut host, 11, &rm20, false, true, true, 11_000),
            Do::GiveUp
        );
        assert_eq!(sync.lines, 2);
        assert_eq!(host.logs.len(), 2);
        assert_eq!(
            host.logs[1],
            "emote: player 11's 0x00005555/0x00006666 did not load in 8 s: not played"
        );

        let mut host = Mock::new();
        let rm30 = Remote { ped: 300 };
        host.ped_ids.insert(300, 88);
        let mut sync = EmoteSync::new();
        let held = Clip {
            dict: 0x7777,
            clip: 0x8888,
            at: 1000,
            ms: 0,
        };
        host.dict_exists.insert(0x7777, true);
        host.dict_loaded.insert(0x7777, true);
        assert!(sync.on_node(30, NODE_EMOTE, &emote::write(&held)));
        assert_eq!(sync.copy(&mut host, 30, &rm30, true, true, true, 1000), Do::Ask);
        assert_eq!(host.requests, vec![0x7777]);
        assert_eq!(sync.copy(&mut host, 30, &rm30, true, true, true, 1000), Do::Play);
        assert_eq!(host.plays, vec![(300, 0x7777, 0x8888, -1)]);
        assert_eq!(sync.lines, 1);
        assert_eq!(
            host.logs[0],
            "emote: player 30's copy plays 0x00007777/0x00008888, -1 ms (-1: until stopped)"
        );
        for t in [1500u64, 2000, 2500] {
            assert_eq!(sync.copy(&mut host, 30, &rm30, true, true, true, t), Do::Play);
        }
        assert_eq!(host.plays.len(), 4);
        assert_eq!(sync.lines, 4);
        assert_eq!(sync.theirs[&30].again, 3);
        assert_eq!(sync.copy(&mut host, 30, &rm30, true, true, true, 3000), Do::Over);
        assert_eq!(sync.lines, 5);
        assert_eq!(host.logs.len(), 5);
        assert_eq!(
            host.logs[4],
            "emote: player 30's 0x00007777/0x00008888 is over on its copy"
        );
        assert!(!sync.theirs[&30].on);
        assert!(sync.theirs[&30].done);
        assert_eq!(host.plays.len(), 4);
    }

    #[test]
    fn copy_fault_logs_override_and_cap() {
        let mut host = Mock::new();
        let rm = Remote { ped: 555 };
        host.ped_ids.insert(555, 66);
        host.dict_exists.insert(0x9999, true);
        host.dict_loaded.insert(0x9999, true);
        host.play_on_ok = false;
        let mut sync = EmoteSync::new();
        let clip = Clip {
            dict: 0x9999,
            clip: 0xAAAA,
            at: 500,
            ms: 1000,
        };
        assert!(sync.on_node(40, NODE_EMOTE, &emote::write(&clip)));
        assert_eq!(sync.copy(&mut host, 40, &rm, false, true, true, 500), Do::Ask);
        assert_eq!(host.requests, vec![0x9999]);
        assert_eq!(sync.copy(&mut host, 40, &rm, false, true, true, 500), Do::Play);
        assert_eq!(host.plays, vec![(555, 0x9999, 0xAAAA, 1000)]);
        assert_eq!(sync.lines, 1);
        assert_eq!(
            host.logs,
            vec![
                "emote: PLAY_ENTITY_SCRIPTED_ANIM faulted (guarded)".to_string(),
                "emote: player 40's copy plays 0x00009999/0x0000AAAA, 1000 ms (-1: until stopped)"
                    .to_string()
            ]
        );

        sync.lines = 60;
        host.logs.clear();
        host.dict_exists.insert(0xBBBB, true);
        host.dict_loaded.insert(0xBBBB, true);
        let capped = Clip {
            dict: 0xBBBB,
            clip: 0xCCCC,
            at: 600,
            ms: 1000,
        };
        assert!(sync.on_node(41, NODE_EMOTE, &emote::write(&capped)));
        assert_eq!(sync.copy(&mut host, 41, &rm, false, true, true, 600), Do::Ask);
        assert_eq!(sync.copy(&mut host, 41, &rm, false, true, true, 600), Do::Play);
        assert_eq!(sync.lines, 61);
        assert_eq!(
            host.logs,
            vec!["emote: PLAY_ENTITY_SCRIPTED_ANIM faulted (guarded)".to_string()]
        );
        assert_eq!(
            host.plays.last(),
            Some(&(555, 0xBBBB, 0xCCCC, 1000))
        );

        let mut host = Mock::new();
        let rm = Remote { ped: 600 };
        host.ped_ids.insert(600, 99);
        host.dict_exists.insert(0xDDDD, true);
        host.dict_loaded.insert(0xDDDD, true);
        let mut sync = EmoteSync::new();
        let clip = Clip {
            dict: 0xDDDD,
            clip: 0xEEEE,
            at: 500,
            ms: 0,
        };
        assert!(sync.on_node(50, NODE_EMOTE, &emote::write(&clip)));
        assert_eq!(sync.copy(&mut host, 50, &rm, true, true, true, 500), Do::Ask);
        assert_eq!(sync.copy(&mut host, 50, &rm, true, true, true, 500), Do::Play);
        assert!(sync.theirs[&50].on);
        assert_eq!(sync.lines, 1);
        assert_eq!(host.logs.len(), 1);
        host.dict_exists.insert(0xDDDD, false);
        host.anim_calls.clear();
        assert_eq!(sync.copy(&mut host, 50, &rm, false, true, true, 500), Do::GiveUp);
        assert!(host.anim_calls.is_empty());
        assert_eq!(sync.lines, 2);
        assert_eq!(host.logs.len(), 2);
        assert_eq!(
            host.logs[1],
            "emote: player 50's 0x0000DDDD/0x0000EEEE is not in this game: not played"
        );
        assert!(!sync.theirs[&50].on);
    }
}
