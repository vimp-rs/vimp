use std::collections::BTreeMap;

pub const K_MAX_OUTSTANDING: usize = 32;
pub const K_MAX_PER_RESOURCE: usize = 12;
pub const K_READY_LIFETIME_MS: u64 = 30000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Poll {
    Missing,
    Pending,
    Ready,
    OtherResource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Job<R> {
    resource: String,
    ready: bool,
    ready_at: u64,
    reference: Option<R>,
}

#[derive(Debug, Clone)]
pub struct Registry<R> {
    jobs: BTreeMap<i32, Job<R>>,
}

impl<R> Default for Registry<R> {
    fn default() -> Self {
        Registry { jobs: BTreeMap::new() }
    }
}

impl<R: Clone> Registry<R> {
    pub fn ask(&mut self, ticket: i32, resource: &str) -> bool {
        if ticket <= 0 || resource.is_empty() || self.jobs.len() >= K_MAX_OUTSTANDING {
            return false;
        }
        let own = self.jobs.values().filter(|j| j.resource == resource).count();
        if own >= K_MAX_PER_RESOURCE {
            return false;
        }
        if self.jobs.contains_key(&ticket) {
            return false;
        }
        self.jobs.insert(
            ticket,
            Job { resource: resource.to_string(), ready: false, ready_at: 0, reference: None },
        );
        true
    }

    pub fn wanted(&self, ticket: i32) -> bool {
        self.jobs.contains_key(&ticket)
    }

    pub fn complete(&mut self, ticket: i32, reference: R, now: u64) -> bool {
        match self.jobs.get_mut(&ticket) {
            None => false,
            Some(job) if job.ready => false,
            Some(job) => {
                job.ready = true;
                job.ready_at = now;
                job.reference = Some(reference);
                true
            }
        }
    }

    pub fn failed(&mut self, ticket: i32) {
        if let Some(job) = self.jobs.get(&ticket) {
            if !job.ready {
                self.jobs.remove(&ticket);
            }
        }
    }

    pub fn poll(&mut self, ticket: i32, resource: &str, out: &mut R, consume: bool) -> Poll {
        let Some(job) = self.jobs.get(&ticket) else {
            return Poll::Missing;
        };
        if job.resource != resource {
            return Poll::OtherResource;
        }
        if !job.ready {
            return Poll::Pending;
        }
        if let Some(r) = &job.reference {
            *out = r.clone();
        }
        if consume {
            self.jobs.remove(&ticket);
        }
        Poll::Ready
    }

    pub fn expire_ready(&mut self, now: u64) -> Vec<R> {
        let mut abandoned = Vec::new();
        let keys: Vec<i32> = self
            .jobs
            .iter()
            .filter(|(_, j)| j.ready && now >= j.ready_at && now - j.ready_at >= K_READY_LIFETIME_MS)
            .map(|(k, _)| *k)
            .collect();
        for k in keys {
            if let Some(job) = self.jobs.remove(&k) {
                if let Some(r) = job.reference {
                    abandoned.push(r);
                }
            }
        }
        abandoned
    }

    pub fn stop(&mut self, resource: &str) -> Vec<R> {
        let mut abandoned = Vec::new();
        let keys: Vec<i32> = self
            .jobs
            .iter()
            .filter(|(_, j)| j.resource == resource)
            .map(|(k, _)| *k)
            .collect();
        for k in keys {
            if let Some(job) = self.jobs.remove(&k) {
                if job.ready {
                    if let Some(r) = job.reference {
                        abandoned.push(r);
                    }
                }
            }
        }
        abandoned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    struct Ref {
        index: i32,
        generation: i32,
    }

    #[test]
    fn queued_complete_poll_stop_and_restart() {
        let mut requests: Registry<Ref> = Registry::default();
        let mut received = Ref { index: 100, generation: 7 };
        assert!(requests.ask(1, "garage") && requests.ask(2, "garage") && requests.ask(3, "other"));
        assert!(requests.complete(1, Ref { index: 50, generation: 2 }, 1000));
        assert!(requests.complete(3, Ref { index: 51, generation: 9 }, 1000));
        assert!(requests.poll(1, "other", &mut received, true) == Poll::OtherResource
            && received == Ref { index: 100, generation: 7 });
        assert!(requests.poll(2, "garage", &mut received, true) == Poll::Pending);
        assert_eq!(requests.stop("garage"), vec![Ref { index: 50, generation: 2 }]);
        assert!(!requests.wanted(2));
        assert!(!requests.complete(2, Ref { index: 50, generation: 3 }, 1000));
        assert!(requests.ask(4, "garage"));
        assert!(requests.poll(2, "garage", &mut received, true) == Poll::Missing);
        assert!(requests.complete(4, Ref { index: 50, generation: 4 }, 1000));
        assert!(requests.poll(4, "garage", &mut received, true) == Poll::Ready
            && received == Ref { index: 50, generation: 4 });
        assert!(requests.stop("garage").is_empty());
        assert!(requests.poll(3, "other", &mut received, true) == Poll::Ready
            && received == Ref { index: 51, generation: 9 });
        assert!(requests.poll(3, "other", &mut received, true) == Poll::Missing);
        assert!(requests.ask(5, "garage"));
        requests.failed(5);
        assert!(requests.poll(5, "garage", &mut received, true) == Poll::Missing);
        assert!(requests.ask(6, "lost") && requests.complete(6, Ref { index: 72, generation: 1 }, 1000));
        assert!(requests.ask(7, "pending"));
        assert!(requests.expire_ready(30999).is_empty());
        assert_eq!(requests.expire_ready(31000), vec![Ref { index: 72, generation: 1 }]);
        assert!(requests.wanted(7));
        requests.failed(7);
        for i in 0..K_MAX_PER_RESOURCE {
            assert!(requests.ask(i as i32 + 10, "limit"));
        }
        assert!(!requests.ask(200, "limit"));
        for i in K_MAX_PER_RESOURCE..K_MAX_OUTSTANDING {
            assert!(requests.ask(i as i32 + 10, &format!("other{}", i)));
        }
        assert!(!requests.ask(200, "unrelated"));
        assert!(requests.stop("limit").is_empty() && requests.ask(200, "unrelated"));
    }
}
