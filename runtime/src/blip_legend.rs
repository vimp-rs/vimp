pub const K_PERSONAL: i32 = 1;
pub const K_PERSONAL_KEY: u32 = 0xA40B0CC4;
pub const K_MAX_STYLES: u32 = 4096;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Membership {
    pub added: bool,
    pub tagged: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Keys {
    pub capacity: u32,
    pub count: u32,
    pub values: Option<Vec<u32>>,
}

pub fn reserve_default(keys: &mut Keys, capacity: u32) {
    let mut values = keys.values.take().unwrap_or_default();
    values.resize(capacity as usize, 0);
    keys.values = Some(values);
    keys.capacity = capacity;
}

pub fn filter<F: FnMut(&mut Keys, u32)>(
    keys: &mut Keys,
    visible: bool,
    m: &mut Membership,
    mut reserve: F,
) -> Result<(), &'static str> {
    if keys.count > keys.capacity
        || keys.capacity > K_MAX_STYLES
        || (keys.capacity != 0 && keys.values.is_none())
    {
        return Err("invalid_styles");
    }
    if !visible {
        if !m.tagged {
            return Ok(());
        }
        if let Some(values) = keys.values.as_mut() {
            for i in 1..keys.count as usize {
                if values[i] != K_PERSONAL_KEY {
                    continue;
                }
                keys.count -= 1;
                let end = keys.count as usize + 1;
                values.copy_within(i + 1..end, i);
                break;
            }
        }
        m.tagged = false;
        return Ok(());
    }
    if keys.count == 0 {
        return Err("sprite_pending");
    }
    if let Some(values) = keys.values.as_ref() {
        for i in 0..keys.count as usize {
            if values[i] == K_PERSONAL_KEY {
                return Ok(());
            }
        }
    }
    if keys.count == keys.capacity {
        if keys.count > 4092 {
            return Err("invalid_styles");
        }
        reserve(keys, keys.count + 4);
    }
    let ok = match keys.values.as_mut() {
        Some(values) if keys.count < keys.capacity && values.len() >= keys.count as usize + 1 => {
            values[keys.count as usize] = K_PERSONAL_KEY;
            true
        }
        _ => false,
    };
    if !ok {
        return Err("invalid_styles");
    }
    keys.count += 1;
    m.tagged = true;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(capacity: u32, values: &[u32]) -> Keys {
        let mut all = vec![0u32; capacity as usize];
        for (i, v) in values.iter().enumerate() {
            all[i] = *v;
        }
        Keys {
            capacity,
            count: values.len() as u32,
            values: Some(all),
        }
    }

    #[test]
    fn filter_adds_dedupes_and_removes_only_tagged() {
        let mut k = keys(8, &[11, 22, 33]);
        let mut m = Membership::default();
        assert_eq!(filter(&mut k, true, &mut m, reserve_default), Ok(()));
        assert!(m.tagged && k.count == 4 && k.values.as_ref().unwrap()[3] == K_PERSONAL_KEY);
        assert_eq!(filter(&mut k, true, &mut m, reserve_default), Ok(()));
        assert_eq!(k.count, 4);
        assert_eq!(filter(&mut k, false, &mut m, reserve_default), Ok(()));
        assert!(!m.tagged && k.count == 3);
        assert_eq!(&k.values.as_ref().unwrap()[..3], &[11, 22, 33]);
        assert_eq!(filter(&mut k, false, &mut m, reserve_default), Ok(()));
        assert_eq!(k.count, 3);

        let mut no_tag = keys(4, &[K_PERSONAL_KEY, 7, 8]);
        let mut m = Membership { added: true, tagged: false };
        assert_eq!(filter(&mut no_tag, false, &mut m, reserve_default), Ok(()));
        assert_eq!(no_tag.count, 3);
        assert_eq!(no_tag.values.as_ref().unwrap()[0], K_PERSONAL_KEY);

        let mut mid = keys(4, &[K_PERSONAL_KEY, 7, K_PERSONAL_KEY, 9]);
        let mut m = Membership { added: true, tagged: true };
        assert_eq!(filter(&mut mid, false, &mut m, reserve_default), Ok(()));
        assert_eq!(mid.count, 3);
        assert_eq!(&mid.values.as_ref().unwrap()[..3], &[K_PERSONAL_KEY, 7, 9]);
    }

    #[test]
    fn filter_bounds_and_reserve() {
        let mut m = Membership::default();
        let mut empty = keys(0, &[]);
        assert_eq!(filter(&mut empty, true, &mut m, reserve_default), Err("sprite_pending"));
        assert_eq!(filter(&mut empty, false, &mut m, reserve_default), Ok(()));

        let mut bad = Keys { capacity: 4, count: 5, values: Some(vec![0; 4]) };
        assert_eq!(filter(&mut bad, true, &mut m, reserve_default), Err("invalid_styles"));
        let mut bad = Keys { capacity: 4097, count: 0, values: Some(vec![0; 4097]) };
        assert_eq!(filter(&mut bad, true, &mut m, reserve_default), Err("invalid_styles"));
        let mut bad = Keys { capacity: 4, count: 0, values: None };
        assert_eq!(filter(&mut bad, true, &mut m, reserve_default), Err("invalid_styles"));
        let mut bad = Keys { capacity: 0, count: 0, values: None };
        assert_eq!(filter(&mut bad, true, &mut m, reserve_default), Err("sprite_pending"));

        let mut grow = keys(2, &[11, 12]);
        assert_eq!(filter(&mut grow, true, &mut m, reserve_default), Ok(()));
        assert!(grow.capacity == 6 && grow.count == 3 && m.tagged);
        assert_eq!(grow.values.as_ref().unwrap()[2], K_PERSONAL_KEY);

        let mut stuck = keys(2, &[11, 12]);
        let mut m2 = Membership::default();
        assert_eq!(filter(&mut stuck, true, &mut m2, |_, _| {}), Err("invalid_styles"));
        assert!(!m2.tagged);

        let mut big = keys(4093, &[1; 4093]);
        let mut m3 = Membership::default();
        assert_eq!(filter(&mut big, true, &mut m3, reserve_default), Err("invalid_styles"));
        let mut edge = keys(4096, &[1; 4092]);
        assert_eq!(filter(&mut edge, true, &mut m3, reserve_default), Ok(()));
        assert_eq!(edge.count, 4093);
    }
}
