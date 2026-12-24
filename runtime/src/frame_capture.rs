pub const K_MAX_REQUESTS: usize = 8;
pub const K_WAIT_MS: u64 = 5000;
pub const K_MAX_BYTES: u64 = 256 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Result {
    pub id: u32,
    pub data: String,
    pub error: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Request {
    pub id: u32,
    pub width: u32,
    pub quality: f32,
    pub at: u64,
}

#[derive(Debug, Clone, PartialEq)]
struct Slot {
    req: Request,
    ready: bool,
    result: Option<Result>,
}

#[derive(Debug, Clone, Default)]
pub struct Queue {
    slots: Vec<Slot>,
    next: u32,
    active: u32,
    pending: bool,
    has_copy: bool,
}

impl Queue {
    pub fn new() -> Self {
        Queue::default()
    }

    pub fn pending(&self) -> bool {
        self.pending
    }

    pub fn active(&self) -> u32 {
        self.active
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    fn expired(req: &Request, now: u64) -> bool {
        now.saturating_sub(req.at) >= K_WAIT_MS
    }

    fn refresh(&mut self) {
        self.pending = self.active == 0 && self.slots.iter().any(|s| !s.ready);
    }

    pub fn request(&mut self, width: u32, quality: f32, error: Option<&str>, now: u64) -> u32 {
        if self.slots.len() >= K_MAX_REQUESTS {
            return 0;
        }
        loop {
            self.next = self.next.wrapping_add(1);
            if self.next != 0 && self.next != self.active {
                break;
            }
        }
        let id = self.next;
        let ready = error.is_some();
        self.slots.push(Slot {
            req: Request {
                id,
                width,
                quality,
                at: now,
            },
            ready,
            result: error.map(|e| Result {
                id,
                data: String::new(),
                error: e.to_string(),
            }),
        });
        self.refresh();
        id
    }

    pub fn cancel(&mut self, id: u32) {
        self.slots.retain(|s| s.req.id != id);
        self.refresh();
    }

    pub fn take_results(&mut self, now: u64) -> Vec<Result> {
        let mut out = Vec::new();
        let mut keep = Vec::new();
        for slot in self.slots.drain(..) {
            if !slot.ready && !Self::expired(&slot.req, now) {
                keep.push(slot);
                continue;
            }
            out.push(slot.result.unwrap_or_else(|| Result {
                id: slot.req.id,
                data: String::new(),
                error: "no game frame captured in 5 s".to_string(),
            }));
        }
        self.slots = keep;
        self.refresh();
        out
    }

    pub fn begin_submit(&mut self, now: u64) -> Option<Request> {
        if self.active != 0 {
            return None;
        }
        for slot in self.slots.iter_mut() {
            if slot.ready || Self::expired(&slot.req, now) {
                continue;
            }
            let req = slot.req;
            self.active = req.id;
            self.refresh();
            return Some(req);
        }
        None
    }

    pub fn record_error(buffer_ok: bool, hdr10: bool, format_ok: bool, bytes: u64) -> Option<&'static str> {
        if !buffer_ok {
            return Some("the game's back buffer could not be read");
        }
        if hdr10 {
            return Some("the game outputs HDR10");
        }
        if !format_ok {
            return Some("unsupported game frame format");
        }
        if bytes == 0 || bytes > K_MAX_BYTES {
            return Some("the game's frame is too large to capture");
        }
        None
    }

    pub fn finish(&mut self, answer: Result, now: u64) {
        for slot in self.slots.iter_mut() {
            if slot.req.id != answer.id {
                continue;
            }
            if !Self::expired(&slot.req, now) {
                slot.result = Some(answer);
                slot.ready = true;
            }
            break;
        }
        self.has_copy = false;
        self.active = 0;
        self.refresh();
    }

    pub fn submit(&mut self, now: u64, buffer_ok: bool, hdr10: bool, format_ok: bool, bytes: u64) -> bool {
        let Some(req) = self.begin_submit(now) else {
            return false;
        };
        self.has_copy = true;
        if let Some(error) = Self::record_error(buffer_ok, hdr10, format_ok, bytes) {
            self.finish(
                Result {
                    id: req.id,
                    data: String::new(),
                    error: error.to_string(),
                },
                now,
            );
        }
        true
    }

    pub fn before_resize(&mut self, gpu_done: bool) -> bool {
        if self.has_copy && !gpu_done {
            return false;
        }
        self.has_copy = false;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_limits_cancel_and_timeout() {
        let mut q = Queue::new();
        let mut ids = [0u32; 8];
        for id in ids.iter_mut() {
            *id = q.request(129, 0.9, None, 1000);
            assert_ne!(*id, 0);
        }
        assert_eq!(q.request(129, 0.9, None, 1000), 0);
        assert!(q.pending());
        for id in &ids[1..] {
            q.cancel(*id);
        }
        assert_eq!(q.len(), 1);
        assert!(q.take_results(5999).is_empty());
        let out = q.take_results(6000);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, ids[0]);
        assert!(out[0].error.contains("no game frame captured in 5 s"));
        assert!(!q.pending());

        let a = q.request(129, 0.9, Some("the game outputs HDR10"), 100);
        let b = q.request(129, 0.9, None, 100);
        assert_ne!(a, b);
        let out = q.take_results(100);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, a);
        assert_eq!(out[0].error, "the game outputs HDR10");
        q.cancel(b);
        assert!(q.slots.is_empty());
    }

    #[test]
    fn submit_resize_and_late_result() {
        let mut q = Queue::new();
        let id = q.request(129, 0.9, None, 0);
        assert!(q.submit(10, true, false, true, 1000));
        assert_eq!(q.active(), id);
        assert!(!q.pending());
        assert!(!q.submit(10, true, false, true, 1000));
        assert!(!q.before_resize(false));
        assert!(q.before_resize(true));
        q.finish(
            Result {
                id,
                data: "data:image/jpeg;base64,AAAA".to_string(),
                error: String::new(),
            },
            20,
        );
        assert_eq!(q.active(), 0);
        assert!(!q.pending());
        let out = q.take_results(20);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, id);
        assert!(out[0].data.starts_with("data:image/jpeg;base64,"));

        let id = q.request(129, 0.9, None, 100);
        assert!(q.submit(100, true, false, true, 1000));
        q.finish(
            Result {
                id,
                data: String::new(),
                error: "capture cancelled".to_string(),
            },
            6000,
        );
        let out = q.take_results(6000);
        assert_eq!(out.len(), 1);
        assert!(out[0].error.contains("no game frame captured in 5 s"));

        let id = q.request(129, 0.9, None, 100);
        assert!(q.submit(100, true, false, true, 1000));
        q.cancel(id);
        q.finish(
            Result {
                id,
                data: String::new(),
                error: "capture cancelled".to_string(),
            },
            200,
        );
        assert!(q.take_results(200).is_empty());

        let id = q.request(129, 0.9, None, 7000);
        assert!(q.submit(7000, true, true, true, 1000));
        let out = q.take_results(7000);
        assert_eq!(out.len(), 1);
        assert!(out[0].id == id && out[0].error == "the game outputs HDR10");

        assert_eq!(
            Queue::record_error(false, false, true, 1),
            Some("the game's back buffer could not be read")
        );
        assert_eq!(
            Queue::record_error(true, false, false, 1),
            Some("unsupported game frame format")
        );
        assert_eq!(
            Queue::record_error(true, false, true, 0),
            Some("the game's frame is too large to capture")
        );
        assert_eq!(
            Queue::record_error(true, false, true, K_MAX_BYTES + 1),
            Some("the game's frame is too large to capture")
        );
        assert_eq!(Queue::record_error(true, false, true, K_MAX_BYTES), None);
    }
}
