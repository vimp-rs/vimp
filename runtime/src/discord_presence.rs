pub const K_CAPACITY: usize = 8192;
pub const K_LOCK_BYTES: usize = 4;
pub const K_PRESENCE_ENV: &str = "VIMP_PRESENCE";
pub const K_PRESENCE_PREFIX: &str = "Local\\vimp-presence-";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    pub fields: [String; 11],
    pub revision: u64,
}

impl Default for Activity {
    fn default() -> Self {
        Activity {
            fields: std::array::from_fn(|_| String::new()),
            revision: 0,
        }
    }
}

#[derive(Debug, Default)]
pub struct Mailbox {
    mapping: u64,
    view: u64,
    tried: bool,
}

pub trait Host {
    fn env_presence(&mut self) -> Option<String>;
    fn open_file_mapping(&mut self, name: &str) -> Option<u64>;
    fn map_view(&mut self, mapping: u64, capacity: usize) -> Option<u64>;
    fn unmap_view(&mut self, view: u64);
    fn close_handle(&mut self, mapping: u64);
    fn view_compare_exchange(&mut self, view: u64, offset: usize, compare: u32, exchange: u32) -> u32;
    fn view_exchange(&mut self, view: u64, offset: usize, value: u32) -> u32;
    fn view_zero(&mut self, view: u64, offset: usize, len: usize);
    fn view_write(&mut self, view: u64, offset: usize, data: &[u8]);
}

impl Mailbox {
    pub fn new() -> Self {
        Mailbox::default()
    }

    fn open<H: Host + ?Sized>(&mut self, host: &mut H) {
        self.tried = true;
        let Some(name) = host.env_presence() else {
            return;
        };
        let units = name.encode_utf16().count();
        if units == 0 || units >= 128 {
            return;
        }
        if !name.starts_with(K_PRESENCE_PREFIX) {
            return;
        }
        let Some(mapping) = host.open_file_mapping(&name) else {
            return;
        };
        if mapping == 0 {
            return;
        }
        self.mapping = mapping;
        self.view = host.map_view(mapping, K_CAPACITY).unwrap_or(0);
    }

    pub fn publish<H: Host + ?Sized>(
        &mut self,
        host: &mut H,
        activity: Option<&Activity>,
    ) -> bool {
        if !self.tried {
            self.open(host);
        }
        if self.view == 0 {
            return true;
        }
        if host.view_compare_exchange(self.view, 0, 0, 1) != 0 {
            return false;
        }
        host.view_zero(self.view, K_LOCK_BYTES, K_CAPACITY - K_LOCK_BYTES);
        if let Some(activity) = activity {
            let mut dst = K_LOCK_BYTES;
            for field in &activity.fields {
                let remaining = K_CAPACITY - dst;
                if field.len() >= remaining {
                    host.view_zero(self.view, K_LOCK_BYTES, K_CAPACITY - K_LOCK_BYTES);
                    break;
                }
                host.view_write(self.view, dst, field.as_bytes());
                dst += field.len() + 1;
            }
        }
        host.view_exchange(self.view, 0, 0);
        true
    }

    pub fn close<H: Host + ?Sized>(&mut self, host: &mut H) {
        if self.view != 0 {
            host.unmap_view(self.view);
        }
        if self.mapping != 0 {
            host.close_handle(self.mapping);
        }
        self.view = 0;
        self.mapping = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "Local\\vimp-presence-test";
    const MAPPING: u64 = 0x6000;
    const VIEW: u64 = 0x9000;

    struct Mock {
        env: Option<String>,
        open_result: Option<u64>,
        map_result: Option<u64>,
        initial_lock: u32,
        buffer: Vec<u8>,
        mapped: bool,
        env_calls: usize,
        open_calls: Vec<String>,
        map_calls: Vec<(u64, usize)>,
        unmap_calls: Vec<u64>,
        close_calls: Vec<u64>,
        cx_calls: Vec<(u64, usize, u32, u32)>,
        exchange_calls: Vec<(u64, usize, u32)>,
        zero_calls: Vec<(u64, usize, usize)>,
        write_calls: Vec<(u64, usize, Vec<u8>)>,
        events: Vec<&'static str>,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                env: Some(NAME.to_string()),
                open_result: Some(MAPPING),
                map_result: Some(VIEW),
                initial_lock: 0,
                buffer: Vec::new(),
                mapped: false,
                env_calls: 0,
                open_calls: Vec::new(),
                map_calls: Vec::new(),
                unmap_calls: Vec::new(),
                close_calls: Vec::new(),
                cx_calls: Vec::new(),
                exchange_calls: Vec::new(),
                zero_calls: Vec::new(),
                write_calls: Vec::new(),
                events: Vec::new(),
            }
        }

        fn read_lock(&self) -> u32 {
            let mut raw = [0u8; 4];
            raw.copy_from_slice(&self.buffer[..4]);
            u32::from_le_bytes(raw)
        }

        fn write_lock(&mut self, value: u32) {
            self.buffer[..4].copy_from_slice(&value.to_le_bytes());
        }

        fn unpack_fields(&self) -> Vec<String> {
            let mut fields = Vec::new();
            let mut start = K_LOCK_BYTES;
            while start < self.buffer.len() && fields.len() < 11 {
                let end = self.buffer[start..]
                    .iter()
                    .position(|&b| b == 0)
                    .map(|p| start + p);
                let Some(end) = end else { break };
                fields.push(String::from_utf8(self.buffer[start..end].to_vec()).unwrap());
                start = end + 1;
            }
            fields
        }
    }

    impl Host for Mock {
        fn env_presence(&mut self) -> Option<String> {
            self.events.push("env");
            self.env_calls += 1;
            self.env.clone()
        }

        fn open_file_mapping(&mut self, name: &str) -> Option<u64> {
            self.events.push("open");
            self.open_calls.push(name.to_string());
            self.open_result
        }

        fn map_view(&mut self, mapping: u64, capacity: usize) -> Option<u64> {
            self.events.push("map");
            self.map_calls.push((mapping, capacity));
            match self.map_result {
                Some(view) => {
                    self.buffer = vec![0u8; capacity];
                    if self.initial_lock != 0 {
                        self.write_lock(self.initial_lock);
                    }
                    self.mapped = true;
                    Some(view)
                }
                None => None,
            }
        }

        fn unmap_view(&mut self, view: u64) {
            self.events.push("unmap");
            self.unmap_calls.push(view);
            assert_eq!(view, VIEW);
            assert!(self.mapped);
            self.mapped = false;
        }

        fn close_handle(&mut self, mapping: u64) {
            self.events.push("close");
            self.close_calls.push(mapping);
        }

        fn view_compare_exchange(
            &mut self,
            view: u64,
            offset: usize,
            compare: u32,
            exchange: u32,
        ) -> u32 {
            self.events.push("cx");
            self.cx_calls.push((view, offset, compare, exchange));
            assert_eq!(view, VIEW);
            assert!(self.mapped);
            let current = self.read_lock();
            if current == compare {
                self.write_lock(exchange);
            }
            current
        }

        fn view_exchange(&mut self, view: u64, offset: usize, value: u32) -> u32 {
            self.events.push("exchange");
            self.exchange_calls.push((view, offset, value));
            assert_eq!(view, VIEW);
            let current = self.read_lock();
            self.write_lock(value);
            current
        }

        fn view_zero(&mut self, view: u64, offset: usize, len: usize) {
            self.events.push("zero");
            self.zero_calls.push((view, offset, len));
            assert_eq!(view, VIEW);
            assert!(self.mapped);
            self.buffer[offset..offset + len].fill(0);
        }

        fn view_write(&mut self, view: u64, offset: usize, data: &[u8]) {
            self.events.push("write");
            self.write_calls.push((view, offset, data.to_vec()));
            assert_eq!(view, VIEW);
            assert!(self.mapped);
            self.buffer[offset..offset + data.len()].copy_from_slice(data);
        }
    }

    fn activity_of(fields: [&str; 11]) -> Activity {
        Activity {
            fields: std::array::from_fn(|i| fields[i].to_string()),
            revision: 99,
        }
    }

    fn expected_buffer(fields: &[&str; 11]) -> Vec<u8> {
        let mut want = vec![0u8; K_CAPACITY];
        let mut dst = K_LOCK_BYTES;
        for field in fields {
            want[dst..dst + field.len()].copy_from_slice(field.as_bytes());
            dst += field.len() + 1;
        }
        want
    }

    #[test]
    fn activity_default_is_eleven_empty_fields_and_zero_revision() {
        let activity = Activity::default();
        assert_eq!(activity.fields.len(), 11);
        assert!(activity.fields.iter().all(|f| f.is_empty()));
        assert_eq!(activity.revision, 0);
        assert_eq!(K_CAPACITY, 8192);
        assert_eq!(K_PRESENCE_ENV, "VIMP_PRESENCE");
    }

    #[test]
    fn publish_without_mailbox_marks_tried_and_always_succeeds() {
        let mut host = Mock::new();
        host.env = None;
        let mut mailbox = Mailbox::new();
        let activity = activity_of(["a", "", "", "", "", "", "", "", "", "", ""]);
        assert!(mailbox.publish(&mut host, Some(&activity)));
        assert_eq!(host.env_calls, 1);
        assert_eq!(host.events, vec!["env"]);
        assert!(host.open_calls.is_empty());
        assert!(host.map_calls.is_empty());
        assert!(host.cx_calls.is_empty());
        assert_eq!(host.buffer, Vec::<u8>::new());

        assert!(mailbox.publish(&mut host, Some(&activity)));
        assert_eq!(host.env_calls, 1);
        assert_eq!(host.events, vec!["env"]);
        assert_eq!(host.buffer, Vec::<u8>::new());
    }

    #[test]
    fn open_filters_environment_length_and_prefix_once() {
        let long_with_prefix = format!(
            "{}{}",
            K_PRESENCE_PREFIX,
            "a".repeat(128 - K_PRESENCE_PREFIX.encode_utf16().count())
        );
        assert_eq!(long_with_prefix.encode_utf16().count(), 128);
        for (env, open_expected) in [
            (None, None),
            (Some(String::new()), None),
            (Some("Local\\vimp-presence".to_string()), None),
            (Some("Other\\vimp-presence-test".to_string()), None),
            (Some(long_with_prefix), None),
        ] {
            let mut host = Mock::new();
            host.env = env;
            let mut mailbox = Mailbox::new();
            assert!(mailbox.publish(&mut host, None));
            assert_eq!(host.env_calls, 1);
            assert_eq!(host.events, vec!["env"]);
            assert_eq!(host.open_calls.len(), open_expected.map_or(0, |_: ()| 1));
            assert!(!mailbox.tried || host.events.len() == 1);
        }

        let max_ok = format!(
            "{}{}",
            K_PRESENCE_PREFIX,
            "b".repeat(127 - K_PRESENCE_PREFIX.encode_utf16().count())
        );
        assert_eq!(max_ok.encode_utf16().count(), 127);
        let mut host = Mock::new();
        host.env = Some(max_ok.clone());
        let mut mailbox = Mailbox::new();
        assert_eq!(mailbox.publish(&mut host, None), true);
        assert_eq!(
            host.events,
            vec!["env", "open", "map", "cx", "zero", "exchange"]
        );
        assert_eq!(host.open_calls, vec![max_ok]);

        let unicode_name = format!("{}ß", K_PRESENCE_PREFIX);
        assert_eq!(unicode_name.encode_utf16().count(), K_PRESENCE_PREFIX.len() + 1);
        let mut host = Mock::new();
        host.env = Some(unicode_name.clone());
        let mut mailbox = Mailbox::new();
        assert!(mailbox.publish(&mut host, None));
        assert_eq!(host.open_calls, vec![unicode_name]);

        let mut host = Mock::new();
        host.open_result = None;
        let mut mailbox = Mailbox::new();
        assert!(mailbox.publish(&mut host, None));
        assert_eq!(host.events, vec!["env", "open"]);
        assert_eq!(host.open_calls, vec![NAME.to_string()]);
        assert!(host.map_calls.is_empty());

        let mut host = Mock::new();
        host.open_result = Some(0);
        let mut mailbox = Mailbox::new();
        assert!(mailbox.publish(&mut host, None));
        assert_eq!(host.events, vec!["env", "open"]);
        assert!(host.map_calls.is_empty());

        let mut host = Mock::new();
        host.map_result = None;
        let mut mailbox = Mailbox::new();
        assert!(mailbox.publish(&mut host, None));
        assert_eq!(host.events, vec!["env", "open", "map"]);
        assert_eq!(host.map_calls, vec![(MAPPING, K_CAPACITY)]);
        assert_eq!(host.cx_calls.len(), 0);

        let mut mailbox = Mailbox::new();
        let mut host = Mock::new();
        host.env = None;
        assert!(mailbox.publish(&mut host, None));
        host.env = Some(NAME.to_string());
        assert!(mailbox.publish(&mut host, None));
        assert_eq!(host.env_calls, 1);
        assert!(host.events.contains(&"env"));
        assert!(!host.events.contains(&"open"));
    }

    #[test]
    fn publish_writes_all_eleven_nul_terminated_fields_and_releases_lock() {
        let mut host = Mock::new();
        let mut mailbox = Mailbox::new();
        let fields = [
            "app", "details", "large-img", "large-text", "small-img", "small-text", "label1",
            "url-one", "label2", "url-two", "state",
        ];
        let activity = activity_of(fields);
        assert!(mailbox.publish(&mut host, Some(&activity)));
        assert_eq!(mailbox.mapping, MAPPING);
        assert_eq!(mailbox.view, VIEW);
        assert_eq!(
            host.events,
            vec![
                "env", "open", "map", "cx", "zero", "write", "write", "write", "write", "write",
                "write", "write", "write", "write", "write", "write", "exchange"
            ]
        );
        assert_eq!(host.cx_calls, vec![(VIEW, 0, 0, 1)]);
        assert_eq!(host.exchange_calls, vec![(VIEW, 0, 0)]);
        assert_eq!(
            host.zero_calls,
            vec![(VIEW, K_LOCK_BYTES, K_CAPACITY - K_LOCK_BYTES)]
        );
        assert_eq!(host.write_calls.len(), 11);
        let mut offset = K_LOCK_BYTES;
        for (index, field) in fields.iter().enumerate() {
            assert_eq!(
                host.write_calls[index],
                (VIEW, offset, field.as_bytes().to_vec())
            );
            offset += field.len() + 1;
        }
        assert_eq!(host.buffer, expected_buffer(&fields));
        assert_eq!(host.read_lock(), 0);
        assert_eq!(host.unpack_fields(), fields.iter().map(|f| f.to_string()).collect::<Vec<_>>());
        assert_eq!(activity.revision, 99);
        assert_eq!(host.buffer[offset], 0);
        assert!(host.buffer[offset + 1..].iter().all(|&b| b == 0));

        host.events.clear();
        host.write_calls.clear();
        host.zero_calls.clear();
        host.cx_calls.clear();
        host.exchange_calls.clear();
        assert!(mailbox.publish(&mut host, None));
        assert_eq!(host.events, vec!["cx", "zero", "exchange"]);
        assert_eq!(host.events.iter().filter(|&&e| e == "env" || e == "open" || e == "map").count(), 0);
        assert!(host.write_calls.is_empty());
        assert_eq!(host.buffer, vec![0u8; K_CAPACITY]);
    }

    #[test]
    fn publish_retries_later_when_lock_is_busy() {
        let mut host = Mock::new();
        host.initial_lock = 1;
        let mut mailbox = Mailbox::new();
        let fields = ["x", "", "", "", "", "", "", "", "", "", ""];
        let activity = activity_of(fields);
        assert!(!mailbox.publish(&mut host, Some(&activity)));
        assert_eq!(host.events, vec!["env", "open", "map", "cx"]);
        assert!(host.write_calls.is_empty());
        assert!(host.zero_calls.is_empty());
        assert!(host.exchange_calls.is_empty());
        assert_eq!(host.read_lock(), 1);
        assert_eq!(host.buffer[4..].iter().filter(|&&b| b != 0).count(), 0);

        host.write_lock(0);
        host.events.clear();
        assert!(mailbox.publish(&mut host, Some(&activity)));
        assert_eq!(
            host.events,
            vec!["cx", "zero", "write", "write", "write", "write", "write", "write", "write", "write", "write", "write", "write", "exchange"]
        );
        assert_eq!(host.env_calls, 1);
        assert_eq!(host.buffer, expected_buffer(&fields));
        assert_eq!(host.read_lock(), 0);
    }

    #[test]
    fn publish_overflow_zeroes_whole_payload_and_stops() {
        let mut host = Mock::new();
        let mut mailbox = Mailbox::new();
        let fields = ["A".repeat(8188), String::new(), String::new(), String::new(), String::new(), String::new(), String::new(), String::new(), String::new(), String::new(), String::new()];
        let activity = Activity {
            fields: std::array::from_fn(|i| fields[i].clone()),
            revision: 0,
        };
        assert!(mailbox.publish(&mut host, Some(&activity)));
        assert_eq!(host.zero_calls.len(), 2);
        assert_eq!(host.zero_calls[0], (VIEW, K_LOCK_BYTES, K_CAPACITY - K_LOCK_BYTES));
        assert_eq!(host.zero_calls[1], (VIEW, K_LOCK_BYTES, K_CAPACITY - K_LOCK_BYTES));
        assert!(host.write_calls.is_empty());
        assert_eq!(host.exchange_calls, vec![(VIEW, 0, 0)]);
        assert_eq!(host.buffer, vec![0u8; K_CAPACITY]);

        let mut host = Mock::new();
        let mut mailbox = Mailbox::new();
        let fields = ["abc".to_string(), "B".repeat(8180), "tail".to_string(), String::new(), String::new(), String::new(), String::new(), String::new(), String::new(), String::new(), String::new()];
        let activity = Activity {
            fields: std::array::from_fn(|i| fields[i].clone()),
            revision: 0,
        };
        assert!(mailbox.publish(&mut host, Some(&activity)));
        assert_eq!(host.write_calls.len(), 2);
        assert_eq!(host.write_calls[0], (VIEW, 4, b"abc".to_vec()));
        assert_eq!(host.write_calls[1], (VIEW, 8, vec![b'B'; 8180]));
        assert_eq!(host.zero_calls.len(), 2);
        assert_eq!(host.buffer, vec![0u8; K_CAPACITY]);
        assert_eq!(host.exchange_calls, vec![(VIEW, 0, 0)]);
        assert_eq!(host.read_lock(), 0);
    }

    #[test]
    fn publish_boundary_empty_field_at_full_buffer_clears_payload() {
        let mut host = Mock::new();
        let mut mailbox = Mailbox::new();
        let fields = ["a".repeat(8187), String::new(), String::new(), String::new(), String::new(), String::new(), String::new(), String::new(), String::new(), String::new(), String::new()];
        let activity = Activity {
            fields: std::array::from_fn(|i| fields[i].clone()),
            revision: 0,
        };
        assert!(mailbox.publish(&mut host, Some(&activity)));
        assert_eq!(host.write_calls.len(), 1);
        assert_eq!(host.write_calls[0].1, K_LOCK_BYTES);
        assert_eq!(host.write_calls[0].2.len(), 8187);
        assert_eq!(host.zero_calls.len(), 2);
        assert!(host.buffer.iter().all(|&b| b == 0));
    }

    #[test]
    fn close_unmaps_view_before_closing_mapping_and_is_idempotent() {
        let mut host = Mock::new();
        let mut mailbox = Mailbox::new();
        assert!(mailbox.publish(&mut host, None));
        host.events.clear();
        mailbox.close(&mut host);
        assert_eq!(host.events, vec!["unmap", "close"]);
        assert_eq!(host.unmap_calls, vec![VIEW]);
        assert_eq!(host.close_calls, vec![MAPPING]);
        assert_eq!(mailbox.view, 0);
        assert_eq!(mailbox.mapping, 0);
        host.events.clear();
        mailbox.close(&mut host);
        assert!(host.events.is_empty());
        assert_eq!(host.unmap_calls, vec![VIEW]);
        assert_eq!(host.close_calls, vec![MAPPING]);

        let mut host = Mock::new();
        host.map_result = None;
        let mut mailbox = Mailbox::new();
        assert!(mailbox.publish(&mut host, None));
        assert_eq!(host.events, vec!["env", "open", "map"]);
        host.events.clear();
        mailbox.close(&mut host);
        assert_eq!(host.events, vec!["close"]);
        assert_eq!(host.close_calls, vec![MAPPING]);
        assert!(host.unmap_calls.is_empty());

        let mut host = Mock::new();
        host.env = None;
        let mut mailbox = Mailbox::new();
        assert!(mailbox.publish(&mut host, None));
        host.events.clear();
        mailbox.close(&mut host);
        assert!(host.events.is_empty());
    }
}
