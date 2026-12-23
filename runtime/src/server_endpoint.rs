use std::net::{Ipv4Addr, Ipv6Addr};

pub const AF_INET: u16 = 2;
pub const AF_INET6: u16 = 23;
pub const STORAGE_LEN: i32 = 128;
pub const INET_LEN: i32 = 16;
pub const INET6_LEN: i32 = 28;

pub fn numeric(storage: &[u8], length: i32) -> String {
    if storage.len() < STORAGE_LEN as usize || length < 0 {
        return String::new();
    }
    let family = u16::from_le_bytes([storage[0], storage[1]]);
    let port = u16::from_be_bytes([storage[2], storage[3]]);
    if family == AF_INET {
        if length < INET_LEN || length > STORAGE_LEN {
            return String::new();
        }
        let host = Ipv4Addr::new(storage[4], storage[5], storage[6], storage[7]);
        format!("{host}:{port}")
    } else if family == AF_INET6 {
        if length < INET6_LEN || length > STORAGE_LEN {
            return String::new();
        }
        let mut octets = [0u8; 16];
        octets.copy_from_slice(&storage[8..24]);
        let host = Ipv6Addr::from(octets);
        format!("[{host}]:{port}")
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn storage_v4(addr: [u8; 4], port: u16) -> Vec<u8> {
        let mut s = vec![0u8; STORAGE_LEN as usize];
        s[0..2].copy_from_slice(&AF_INET.to_le_bytes());
        s[2..4].copy_from_slice(&port.to_be_bytes());
        s[4..8].copy_from_slice(&addr);
        s
    }

    fn storage_v6(addr: [u8; 16], port: u16) -> Vec<u8> {
        let mut s = vec![0u8; STORAGE_LEN as usize];
        s[0..2].copy_from_slice(&AF_INET6.to_le_bytes());
        s[2..4].copy_from_slice(&port.to_be_bytes());
        s[8..24].copy_from_slice(&addr);
        s
    }

    #[test]
    fn unset_family_and_bad_lengths_give_nothing() {
        let empty = [0u8; 128];
        assert_eq!(numeric(&empty, 128), "");
        let v4 = storage_v4([127, 0, 0, 1], 7788);
        assert_eq!(numeric(&v4, 15), "");
        assert_eq!(numeric(&v4, -1), "");
        assert_eq!(numeric(&v4, 129), "");
        assert_eq!(numeric(&v4[..100], 128), "");
    }

    #[test]
    fn numeric_ipv4_prints_host_and_port() {
        let v4 = storage_v4([127, 0, 0, 1], 7788);
        assert_eq!(numeric(&v4, INET_LEN), "127.0.0.1:7788");
        assert_eq!(numeric(&v4, 128), "127.0.0.1:7788");
        let other = storage_v4([192, 168, 1, 20], 1);
        assert_eq!(numeric(&other, INET_LEN), "192.168.1.20:1");
    }

    #[test]
    fn numeric_ipv6_is_bracketed() {
        let mut addr = [0u8; 16];
        addr[15] = 1;
        let v6 = storage_v6(addr, 7790);
        assert_eq!(numeric(&v6, INET6_LEN), "[::1]:7790");
        assert_eq!(numeric(&v6, 27), "");
        assert_eq!(numeric(&v6, 128), "[::1]:7790");
    }
}
