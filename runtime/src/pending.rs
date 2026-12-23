pub const MANAGER_RVA: u32 = 0x99AAD30;
pub const VEHICLE_SET: u64 = 0x3290;
pub const REF_POOL_RVA: u32 = 0x98F84A0;
pub const CAPACITY: u32 = 100;
pub const MAX_PENDING: u32 = 60;
pub const SETTLE_MS: u64 = 3000;
pub const REF_POOL_MAX_USE: f32 = 0.25;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Table {
    pub capacity: u32,
    pub ids: Vec<u32>,
}

impl Table {
    pub fn room(&self) -> bool {
        self.capacity == CAPACITY && (self.ids.len() as u32) < MAX_PENDING
    }

    pub fn has(&self, id: u32) -> bool {
        self.ids.contains(&id)
    }
}

pub fn read_table<R>(manager: u64, mut read: R) -> Option<Table>
where
    R: FnMut(u64, &mut [u8]) -> bool,
{
    if manager < 0x10000 {
        return None;
    }
    let mut head = [0u8; 8];
    if !read(manager + VEHICLE_SET, &mut head) {
        return None;
    }
    let capacity = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
    let count = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
    if capacity != CAPACITY {
        return None;
    }
    let n = count.min(capacity) as usize;
    let mut ids = vec![0u32; n];
    if n != 0 {
        let mut raw = vec![0u8; n * 4];
        if !read(manager + VEHICLE_SET + 8, &mut raw) {
            return None;
        }
        for (i, slot) in ids.iter_mut().enumerate() {
            let at = i * 4;
            *slot = u32::from_le_bytes([raw[at], raw[at + 1], raw[at + 2], raw[at + 3]]);
        }
    }
    Some(Table { capacity, ids })
}

pub fn pool_use(header: &[u8; 0x14]) -> f32 {
    let cap = u32::from_le_bytes([header[0x0C], header[0x0D], header[0x0E], header[0x0F]]);
    let used = u32::from_le_bytes([header[0x10], header[0x11], header[0x12], header[0x13]]);
    if cap == 0 || used > cap {
        return -1.0;
    }
    used as f32 / cap as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: u64 = 0x700000000;

    fn table(cap: u32, count: u32, ids: &[u32]) -> Vec<u8> {
        let mut mem = vec![0u8; VEHICLE_SET as usize];
        mem.extend_from_slice(&cap.to_le_bytes());
        mem.extend_from_slice(&count.to_le_bytes());
        for i in 0..100usize {
            let value = ids.get(i).copied().unwrap_or(0);
            mem.extend_from_slice(&value.to_le_bytes());
        }
        mem.extend_from_slice(&0u32.to_le_bytes());
        mem
    }

    fn reader(mem: &[u8]) -> impl FnMut(u64, &mut [u8]) -> bool + '_ {
        move |addr, buf| {
            if addr < AT {
                return false;
            }
            let offset = (addr - AT) as usize;
            let Some(end) = offset.checked_add(buf.len()) else {
                return false;
            };
            let Some(src) = mem.get(offset..end) else {
                return false;
            };
            buf.copy_from_slice(src);
            true
        }
    }

    #[test]
    fn table_reads_and_bounds_pending_vehicles() {
        let mem = table(100, 3, &[7, 8, 9]);
        let t = read_table(AT, reader(&mem)).expect("table");
        assert_eq!(t.ids, vec![7, 8, 9]);
        assert!(t.room() && t.has(8) && !t.has(10));

        let full: Vec<u32> = (1..=60).collect();
        let mem = table(100, 60, &full);
        let t = read_table(AT, reader(&mem)).expect("full table");
        assert!(!t.room());

        let run_over = table(100, 101, &full);
        let t = read_table(AT, reader(&run_over)).expect("clamped table");
        assert_eq!(t.ids.len(), 100);
        assert!(!t.room());
    }

    #[test]
    fn other_layouts_and_unreadable_managers_fail() {
        let mem = table(64, 1, &[1]);
        assert_eq!(read_table(AT, reader(&mem)), None);
        assert_eq!(read_table(AT, |_, _| false), None);
        assert_eq!(read_table(0, reader(&mem)), None);
        let mut short = |_: u64, buf: &mut [u8]| {
            if buf.len() == 8 {
                buf[0..4].copy_from_slice(&100u32.to_le_bytes());
                buf[4..8].copy_from_slice(&1u32.to_le_bytes());
                true
            } else {
                false
            }
        };
        assert_eq!(read_table(AT, &mut short), None);
        let mut ok = |_: u64, buf: &mut [u8]| {
            if buf.len() == 8 {
                buf[0..4].copy_from_slice(&100u32.to_le_bytes());
                buf[4..8].copy_from_slice(&0u32.to_le_bytes());
                true
            } else {
                false
            }
        };
        assert_eq!(read_table(AT, &mut ok).expect("empty table").ids, Vec::<u32>::new());
    }

    #[test]
    fn pool_use_reads_the_header() {
        let mut header = [0u8; 0x14];
        header[0x0C..0x10].copy_from_slice(&1000u32.to_le_bytes());
        header[0x10..0x14].copy_from_slice(&250u32.to_le_bytes());
        assert_eq!(pool_use(&header), 0.25);
        header[0x10..0x14].copy_from_slice(&2000u32.to_le_bytes());
        assert!(pool_use(&header) < 0.0);
        let empty = [0u8; 0x14];
        assert!(pool_use(&empty) < 0.0);
    }
}
