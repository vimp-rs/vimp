pub const KIND_HELLO_LOGS: u8 = 25;
pub const KIND_LOG: u8 = 26;
pub const K_CHUNK: usize = 1024;
pub const K_BYTES_PER_SEC: u64 = 16 * 1024;
pub const K_BURST: f64 = 8.0 * 1024.0;
pub const K_READ_AHEAD: usize = 16 * 1024;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sender {
    pub asked: bool,
    pub read_to: u64,
    pub sent: u64,
    pub carry: Vec<u8>,
    pub budget: f64,
    pub last_at: u64,
}

impl Sender {
    pub fn new() -> Self {
        Sender {
            asked: false,
            read_to: 0,
            sent: 0,
            carry: Vec::new(),
            budget: K_BURST,
            last_at: 0,
        }
    }

    pub fn start(&mut self, now: u64) {
        *self = Sender {
            asked: true,
            last_at: now,
            ..Sender::new()
        };
    }

    pub fn wants_more(&self) -> bool {
        self.asked && self.carry.len() < K_READ_AHEAD
    }

    pub fn feed(&mut self, p: &[u8]) {
        self.carry.extend_from_slice(p);
        self.read_to += p.len() as u64;
    }

    pub fn pump(&mut self, now: u64, room: usize, mut send: impl FnMut(&[u8])) -> usize {
        if !self.asked {
            return 0;
        }
        self.budget += (now.wrapping_sub(self.last_at)) as f64 * K_BYTES_PER_SEC as f64 / 1000.0;
        if self.budget > K_BURST {
            self.budget = K_BURST;
        }
        self.last_at = now;
        let mut n = 0usize;
        while n < room && !self.carry.is_empty() {
            let window = self.carry.len().min(K_CHUNK);
            let nl = self.carry[..window].iter().rposition(|&b| b == b'\n');
            let cut = match nl {
                Some(pos) => pos + 1,
                None => {
                    if self.carry.len() >= K_CHUNK {
                        K_CHUNK
                    } else {
                        break;
                    }
                }
            };
            if cut as f64 > self.budget {
                break;
            }
            send(&self.carry[..cut]);
            self.carry.drain(..cut);
            self.budget -= cut as f64;
            self.sent += cut as u64;
            n += 1;
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_server_then_sends_whole_lines_within_rate() {
        let mut got: Vec<Vec<u8>> = Vec::new();
        let mut idle = Sender::new();
        idle.feed(b"a\n");
        assert!(idle.pump(1000, 8, |s| got.push(s.to_vec())) == 0 && got.is_empty());

        let mut s = Sender::new();
        s.start(0);
        let mut log = String::new();
        for i in 0..400 {
            log.push_str(&format!("[12:00:00.000] line {}\n", i));
        }
        log.push_str("unfinished");
        s.feed(log.as_bytes());
        assert_eq!(s.read_to, log.len() as u64);
        s.pump(0, 100, |p| got.push(p.to_vec()));
        let mut first = 0usize;
        for p in &got {
            first += p.len();
        }
        assert!(first > 0 && first <= K_BURST as usize);
        let mut whole = true;
        let mut small = true;
        for p in &got {
            whole = whole && !p.is_empty() && *p.last().unwrap() == b'\n';
            small = small && p.len() <= K_CHUNK;
        }
        assert!(whole && small);

        let before = got.len();
        s.pump(1000, 100, |p| got.push(p.to_vec()));
        let mut more = 0usize;
        for p in &got[before..] {
            more += p.len();
        }
        assert!(more <= K_BURST as usize && more > 0);
        let mut t = 2000u64;
        while t <= 12000 {
            s.pump(t, 4, |p| got.push(p.to_vec()));
            t += 100;
        }
        let mut joined = Vec::new();
        for p in &got {
            joined.extend_from_slice(p);
        }
        let mut expect = log.as_bytes().to_vec();
        expect.truncate(expect.len() - "unfinished".len());
        assert_eq!(joined, expect);
        assert_eq!(s.carry, b"unfinished");
        s.feed(b" now\n");
        s.pump(20000, 4, |p| got.push(p.to_vec()));
        assert_eq!(got.last().unwrap().as_slice(), b"unfinished now\n");

        s.feed(b"x\n");
        let n = got.len();
        assert!(s.pump(30000, 0, |p| got.push(p.to_vec())) == 0 && got.len() == n);
    }

    #[test]
    fn long_line_cut_and_restart() {
        let mut got: Vec<Vec<u8>> = Vec::new();
        let mut l = Sender::new();
        l.start(0);
        let mut big = vec![b'z'; 3000];
        big.push(b'\n');
        l.feed(&big);
        let mut t = 0u64;
        while t <= 2000 {
            l.pump(t, 4, |p| got.push(p.to_vec()));
            t += 100;
        }
        let mut back = Vec::new();
        for p in &got {
            back.extend_from_slice(p);
        }
        assert!(back == big && got.len() == 3 && got[0].len() == K_CHUNK);
        l.start(5000);
        assert!(l.read_to == 0 && l.sent == 0 && l.carry.is_empty() && l.asked);
    }
}
