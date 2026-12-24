use crate::bodyshape::Control;

pub struct Name {
    pub key: &'static str,
    pub more: u32,
    pub less: u32,
    pub kind: i32,
}

pub const K_NAMES: &[Name] = &[
    Name { key: "chest_fat", more: 0xFBC18785, less: 0x47164EB7, kind: 1 },
    Name { key: "chest_muscle", more: 0xF8CA1901, less: 0, kind: 2 },
    Name { key: "breast_size", more: 0x377B0101, less: 0x48F90678, kind: 0 },
    Name { key: "breast_height", more: 0xF9BC636E, less: 0x12B6DD5F, kind: 0 },
    Name { key: "breast_spacing", more: 0xB3E7142F, less: 0x36C800C8, kind: 0 },
    Name { key: "breast_round", more: 0x8A7D0C78, less: 0xB2EFCB7F, kind: 0 },
    Name { key: "cleavage", more: 0xF9DC7B4C, less: 0xC7717EDF, kind: 0 },
    Name { key: "chest_height", more: 0xA064C82B, less: 0x9B89A2B0, kind: 0 },
    Name { key: "belly_fat", more: 0xEFC858C0, less: 0x74A5940E, kind: 1 },
    Name { key: "belly_muscle", more: 0x860A629A, less: 0, kind: 2 },
    Name { key: "belly_round", more: 0xA1AEDE2A, less: 0, kind: 0 },
    Name { key: "love_handles", more: 0xB0C81E7F, less: 0x9FFEC641, kind: 1 },
    Name { key: "love_handles_muscle", more: 0x3F088CD7, less: 0, kind: 2 },
    Name { key: "hip_fat", more: 0x0978BF99, less: 0x596B89F1, kind: 1 },
    Name { key: "hip_muscle", more: 0xFC1AAED3, less: 0, kind: 2 },
    Name { key: "hip_width", more: 0x6C83D62B, less: 0, kind: 0 },
    Name { key: "hip_height", more: 0xA64A2B22, less: 0xEE16A69C, kind: 0 },
    Name { key: "butt_fat", more: 0xB65F7951, less: 0x1D70BFC2, kind: 1 },
    Name { key: "butt_muscle", more: 0x2267FEEB, less: 0, kind: 2 },
    Name { key: "butt_size", more: 0x5A502AE2, less: 0, kind: 0 },
    Name { key: "thigh_fat", more: 0x525A6395, less: 0x7636CA63, kind: 1 },
    Name { key: "thigh_muscle", more: 0x9E37DC2E, less: 0, kind: 2 },
    Name { key: "calf_fat", more: 0x4C92B04A, less: 0xB3925C52, kind: 1 },
    Name { key: "calf_muscle", more: 0x798AA11F, less: 0, kind: 2 },
    Name { key: "shoulder_fat", more: 0x6D8264CA, less: 0xFB039566, kind: 1 },
    Name { key: "shoulder_muscle", more: 0xAB82DA7B, less: 0, kind: 2 },
    Name { key: "upper_arm_fat", more: 0xC8A41369, less: 0x5A7029E5, kind: 1 },
    Name { key: "upper_arm_muscle", more: 0x37657A6B, less: 0, kind: 2 },
    Name { key: "biceps", more: 0xC0FD5915, less: 0, kind: 2 },
    Name { key: "triceps", more: 0xA981E727, less: 0, kind: 2 },
    Name { key: "forearm_fat", more: 0x7E5F130B, less: 0x49C5AC98, kind: 1 },
    Name { key: "forearm_muscle", more: 0x33C4E1EA, less: 0, kind: 2 },
    Name { key: "back_fat", more: 0x722B3991, less: 0xE79422CF, kind: 1 },
    Name { key: "back_muscle", more: 0x083E8443, less: 0, kind: 2 },
    Name { key: "neck_fat", more: 0x334633C1, less: 0xEFC4DBFF, kind: 1 },
    Name { key: "neck_muscle", more: 0x97D111CF, less: 0, kind: 2 },
];

pub fn find(key: &str) -> Option<&'static Name> {
    K_NAMES.iter().find(|n| n.key == key)
}

pub fn of(id: u32) -> Option<(&'static Name, bool)> {
    for n in K_NAMES {
        if n.more == id {
            return Some((n, false));
        }
        if n.less != 0 && n.less == id {
            return Some((n, true));
        }
    }
    None
}

pub fn expand(n: &Name, value: f32, out: &mut Vec<Control>) {
    if n.less == 0 {
        out.push(Control {
            id: n.more,
            value,
        });
        return;
    }
    out.push(Control {
        id: n.more,
        value: if value > 0.0 { value } else { 0.0 },
    });
    out.push(Control {
        id: n.less,
        value: if value < 0.0 { -value } else { 0.0 },
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bodyshape::{never, parse_id, same};

    #[test]
    fn names_expand_and_resolve() {
        let neck = find("neck_fat").unwrap();
        assert_eq!(neck.more, 0x334633C1);
        assert!(find("334633c1").is_none());
        let mut out = Vec::new();
        expand(neck, 0.4, &mut out);
        assert!(out.len() == 2 && out[0].id == neck.more && same(out[0].value, 0.4) && same(out[1].value, 0.0));
        out.clear();
        expand(neck, -0.3, &mut out);
        assert!(out.len() == 2 && same(out[0].value, 0.0) && out[1].id == neck.less && same(out[1].value, 0.3));
        out.clear();
        expand(find("biceps").unwrap(), -0.2, &mut out);
        assert!(out.len() == 1 && same(out[0].value, -0.2));
        assert_eq!(of(neck.less).unwrap().0 as *const Name, neck as *const Name);
        assert_eq!(of(neck.less).unwrap().1, true);
        assert_eq!(of(neck.more).unwrap().0 as *const Name, neck as *const Name);
        assert_eq!(of(neck.more).unwrap().1, false);
        assert!(find("334633c1").is_none());
        for n in K_NAMES {
            let mut id = 0u32;
            assert!(!parse_id(n.key, &mut id));
            assert!(!never(n.more) && !never(n.less));
        }
    }
}
