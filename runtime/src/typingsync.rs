use std::collections::BTreeMap;

use crate::typing::{self, Sender, NODE_TYPING};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Theirs {
    pub on: bool,
    pub at: u64,
}

#[derive(Debug, Default)]
pub struct TypingSync {
    pub theirs: BTreeMap<u16, Theirs>,
    pub sent: Sender,
}

impl TypingSync {
    pub fn step<F, G>(
        &mut self,
        now: u64,
        my_id: Option<u16>,
        on: bool,
        remote_exists: F,
        mut push: G,
    ) where
        F: Fn(u16) -> bool,
        G: FnMut(u16, u8, Vec<u8>),
    {
        self.theirs.retain(|&id, _| remote_exists(id));
        let Some(id) = my_id else {
            return;
        };
        if !self.sent.due(on, now) {
            return;
        }
        push(id, NODE_TYPING, typing::write(on));
        self.sent.done(on, now);
    }

    pub fn on_node(&mut self, from: u16, node: u8, data: &[u8], now: u64) -> bool {
        if node != NODE_TYPING {
            return false;
        }
        let mut on = false;
        if !typing::read(data, &mut on) {
            return true;
        }
        self.theirs.insert(from, Theirs { on, at: now });
        true
    }

    pub fn typing_now(&self, id: u16, now: u64) -> bool {
        self.theirs
            .get(&id)
            .is_some_and(|theirs| typing::shown(theirs.on, theirs.at, now))
    }

    pub fn hello(&mut self) {
        self.sent = Sender::default();
        self.theirs.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typing::{MIN_GAP_MS, REPEAT_MS, SHOW_MS};

    #[test]
    fn step_cleans_remotes_and_paces_our_typing() {
        let mut sync = TypingSync::default();
        sync.theirs.insert(7, Theirs { on: true, at: 50 });
        sync.theirs.insert(8, Theirs { on: true, at: 50 });
        let mut sent = Vec::new();
        sync.step(1000, Some(5), true, |id| id == 8, |id, node, data| {
            sent.push((id, node, data));
        });
        assert_eq!(sync.theirs.keys().copied().collect::<Vec<_>>(), vec![8]);
        assert_eq!(sent, vec![(5, NODE_TYPING, vec![1])]);
        sync.step(1500, Some(5), true, |_| true, |id, node, data| {
            sent.push((id, node, data));
        });
        assert_eq!(sent.len(), 1);
        sync.step(1000 + REPEAT_MS, Some(5), true, |_| true, |id, node, data| {
            sent.push((id, node, data));
        });
        assert_eq!(sent.len(), 2);
        sync.step(1000 + REPEAT_MS + 100, Some(5), false, |_| true, |id, node, data| {
            sent.push((id, node, data));
        });
        assert_eq!(sent.len(), 2);
        sync.step(1000 + REPEAT_MS + 100 + MIN_GAP_MS, Some(5), false, |_| true, |id, node, data| {
            sent.push((id, node, data));
        });
        assert_eq!(sent.len(), 3);
        assert_eq!(sent[2], (5, NODE_TYPING, vec![0]));
        sync.step(2000, None, true, |_| true, |id, node, data| {
            sent.push((id, node, data));
        });
        assert_eq!(sent.len(), 3);
    }

    #[test]
    fn nodes_update_their_dots_and_respect_typing_window() {
        let mut sync = TypingSync::default();
        assert!(!sync.on_node(3, 99, &[1], 100));
        assert!(sync.theirs.is_empty());
        assert!(sync.on_node(3, NODE_TYPING, &[], 100));
        assert!(sync.theirs.is_empty());
        assert!(sync.on_node(3, NODE_TYPING, &[1, 8], 1000));
        assert!(sync.typing_now(3, 1000));
        assert!(sync.typing_now(3, 1000 + SHOW_MS - 1));
        assert!(!sync.typing_now(3, 1000 + SHOW_MS));
        assert!(!sync.typing_now(3, 999));
        assert!(!sync.typing_now(4, 1000));
        assert!(sync.on_node(3, NODE_TYPING, &[0], 2000));
        assert!(!sync.typing_now(3, 2000));
        assert_eq!(sync.theirs[&3], Theirs { on: false, at: 2000 });
        assert!(sync.on_node(3, NODE_TYPING, &[2], 2100));
        assert_eq!(sync.theirs[&3], Theirs { on: false, at: 2100 });
    }

    #[test]
    fn hello_resets_our_sender_and_their_state() {
        let mut sync = TypingSync::default();
        assert!(sync.on_node(9, NODE_TYPING, &[1], 100));
        let mut sent = Vec::new();
        sync.step(100, Some(2), true, |_| true, |id, node, data| {
            sent.push((id, node, data));
        });
        assert_eq!(sent.len(), 1);
        sync.step(200, Some(2), true, |_| true, |id, node, data| {
            sent.push((id, node, data));
        });
        assert_eq!(sent.len(), 1);
        sync.hello();
        assert!(sync.theirs.is_empty());
        assert_eq!(sync.sent, Sender::default());
        sync.step(200, Some(2), true, |_| true, |id, node, data| {
            sent.push((id, node, data));
        });
        assert_eq!(sent.len(), 2);
        assert_eq!(sync.sent.said, true);
        assert_eq!(sync.sent.at, 200);
    }
}
