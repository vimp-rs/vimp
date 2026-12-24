pub const K_ALL: i32 = -2;
pub const K_NONE: i32 = -1;

pub fn parse(text: &str, choice: &mut i32) -> bool {
    let mut s = String::new();
    for c in text.chars() {
        if c != ' ' && c != '\t' {
            s.push(if c.is_ascii_uppercase() {
                ((c as u8) + 32) as char
            } else {
                c
            });
        }
    }
    if s.is_empty() || s == "all" || s == "any" {
        *choice = K_ALL;
    } else if s == "none" || s == "0" || s == "off" || s == "mnk" || s == "keyboard" {
        *choice = K_NONE;
    } else if s.len() == 1 && s.as_bytes()[0] >= b'1' && s.as_bytes()[0] <= b'4' {
        *choice = (s.as_bytes()[0] - b'1') as i32;
    } else {
        return false;
    }
    true
}

pub fn route(choice: i32, slot: u32) -> i32 {
    if choice == K_ALL {
        return slot as i32;
    }
    if choice >= 0 && slot == 0 {
        choice
    } else {
        -1
    }
}

pub fn pass(choice: i32, slot: u32, calls: &mut u32, real: Option<u32>) -> Result<u32, i32> {
    *calls += 1;
    let to = route(choice, slot);
    match (to, real) {
        (t, Some(r)) if t >= 0 => Ok(r),
        _ => Err(-1),
    }
}

pub const ERROR_DEVICE_NOT_CONNECTED: i32 = 1167;

fn read_u16(b: &[u8], at: usize) -> Option<u16> {
    let s = b.get(at..at + 2)?;
    Some(u16::from_le_bytes([s[0], s[1]]))
}

fn read_u32(b: &[u8], at: usize) -> Option<u32> {
    let s = b.get(at..at + 4)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_u64(b: &[u8], at: usize) -> Option<u64> {
    let s = b.get(at..at + 8)?;
    Some(u64::from_le_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
    ]))
}

fn read_cstr(b: &[u8], at: usize) -> Option<&[u8]> {
    let tail = b.get(at..)?;
    let n = tail.iter().position(|&c| c == 0)?;
    Some(&tail[..n])
}

fn starts_with_ci(hay: &[u8], needle: &[u8]) -> bool {
    if hay.len() < needle.len() {
        return false;
    }
    hay[..needle.len()]
        .iter()
        .zip(needle)
        .all(|(a, b)| a.to_ascii_uppercase() == b.to_ascii_uppercase())
}

pub fn import_slot(image: &[u8], dll: &str, func: &str, ordinal: u16) -> Option<usize> {
    let e_lfanew = read_u32(image, 0x3C)? as usize;
    if read_u16(image, 0)? != 0x5A4D {
        return None;
    }
    if read_u32(image, e_lfanew)? != 0x0000_4550 {
        return None;
    }
    let opt = e_lfanew + 24;
    if read_u16(image, opt)? != 0x20B {
        return None;
    }
    let size = read_u32(image, opt + 56)?;
    let at = read_u32(image, opt + 112)?;
    if at == 0 || at >= size {
        return None;
    }
    let mut d = at as usize;
    loop {
        let name_rva = read_u32(image, d + 12)?;
        if name_rva == 0 || name_rva >= size {
            break;
        }
        let name = read_cstr(image, name_rva as usize)?;
        if starts_with_ci(name, dll.as_bytes()) {
            let thunk = read_u32(image, d)?;
            let names = if thunk != 0 { thunk } else { read_u32(image, d + 16)? };
            let first = read_u32(image, d + 16)?;
            if names != 0 && names < size && first < size {
                let mut i = 0usize;
                loop {
                    let Some(n) = read_u64(image, names as usize + i * 8) else {
                        return None;
                    };
                    if n == 0 {
                        break;
                    }
                    let by = if n >> 63 != 0 {
                        ordinal != 0 && (n & 0xFFFF) == ordinal as u64
                    } else if n < size as u64 {
                        read_cstr(image, n as usize + 2)
                            .map(|f| f == func.as_bytes())
                            .unwrap_or(false)
                    } else {
                        false
                    };
                    if by {
                        return Some(first as usize + i * 8);
                    }
                    i += 1;
                }
            }
        }
        d += 20;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_route() {
        let mut c = 99;
        assert!(parse("", &mut c) && c == K_ALL);
        assert!(parse(" None ", &mut c) && c == K_NONE);
        assert!(parse("2", &mut c) && c == 1);
        assert!(parse("ANY", &mut c) && c == K_ALL);
        assert!(parse("keyboard", &mut c) && c == K_NONE);
        assert!(!parse("5", &mut c) && !parse("both", &mut c));
        assert_eq!(route(K_ALL, 3), 3);
        assert_eq!(route(K_NONE, 0), -1);
        assert_eq!(route(1, 0), 1);
        assert_eq!(route(1, 1), -1);
        let mut calls = 0;
        assert_eq!(pass(K_NONE, 0, &mut calls, Some(7)), Err(-1));
        assert_eq!(pass(K_ALL, 2, &mut calls, Some(7)), Ok(7));
        assert_eq!(pass(K_ALL, 2, &mut calls, None), Err(-1));
        assert_eq!(calls, 3);
    }

    fn build_image(dll: &str, funcs: &[(&str, u16)]) -> Vec<u8> {
        let mut img = vec![0u8; 0x400];
        let e_lfanew = 0x80usize;
        img[0..2].copy_from_slice(&0x5A4Du16.to_le_bytes());
        img[0x3C..0x40].copy_from_slice(&(e_lfanew as u32).to_le_bytes());
        img[e_lfanew..e_lfanew + 4].copy_from_slice(&0x0000_4550u32.to_le_bytes());
        let opt = e_lfanew + 24;
        img[opt..opt + 2].copy_from_slice(&0x20Bu16.to_le_bytes());
        let size = img.len() as u32;
        img[opt + 56..opt + 60].copy_from_slice(&size.to_le_bytes());
        let desc = 0x100u32;
        img[opt + 112..opt + 116].copy_from_slice(&desc.to_le_bytes());
        let dll_rva = 0x180u32;
        img[dll_rva as usize..dll_rva as usize + dll.len()].copy_from_slice(dll.as_bytes());
        let names = 0x1C0u32;
        let iat = 0x280u32;
        let mut str_at = 0x300usize;
        for (i, (name, ord)) in funcs.iter().enumerate() {
            let at = names as usize + i * 8;
            if *ord != 0 {
                let v: u64 = (1u64 << 63) | *ord as u64;
                img[at..at + 8].copy_from_slice(&v.to_le_bytes());
            } else {
                let hint_at = str_at;
                img[str_at + 2..str_at + 2 + name.len()].copy_from_slice(name.as_bytes());
                str_at += 2 + name.len() + 1;
                img[at..at + 8].copy_from_slice(&(hint_at as u64).to_le_bytes());
            }
        }
        img[names as usize + funcs.len() * 8] = 0;
        img[desc as usize..desc as usize + 4].copy_from_slice(&names.to_le_bytes());
        img[desc as usize + 12..desc as usize + 16].copy_from_slice(&dll_rva.to_le_bytes());
        img[desc as usize + 16..desc as usize + 20].copy_from_slice(&iat.to_le_bytes());
        img[desc as usize + 20..desc as usize + 24].copy_from_slice(&0u32.to_le_bytes());
        img
    }

    #[test]
    fn import_slot_by_name_and_ordinal() {
        let img = build_image("xinput1_4.dll", &[("XInputGetState", 2), ("XInputSetState", 3)]);
        assert_eq!(import_slot(&img, "XINPUT", "XInputGetState", 2), Some(0x280));
        assert_eq!(import_slot(&img, "xinput1_", "XInputSetState", 3), Some(0x288));
        assert_eq!(import_slot(&img, "xinput1_", "XInputGetState", 9), None);
        assert_eq!(import_slot(&img, "XINPUT", "XInputGetState", 0), None);
        assert_eq!(import_slot(&img, "kernel32", "XInputGetState", 0), None);
        assert_eq!(import_slot(&img, "xinput", "NoSuchFunction", 0), None);
        let named = build_image("xinput1_4.dll", &[("XInputGetState", 0), ("XInputSetState", 0)]);
        assert_eq!(import_slot(&named, "xinput", "XInputGetState", 0), Some(0x280));
        assert_eq!(import_slot(&named, "xinput", "XInputSetState", 0), Some(0x288));
        assert_eq!(import_slot(&[], "xinput", "XInputGetState", 0), None);
    }
}
