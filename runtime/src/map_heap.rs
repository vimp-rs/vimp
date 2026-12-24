pub const K_PICTURE_PERSONAL: u64 = 0x15FC_66AF_A273_BAB9;
pub const K_PICTURE_STORY: u64 = 0x101C_585E_0968_CE4A;
pub const K_PICTURE_OPPORTUNITIES: u64 = 0x4A67_FF81_EF40_8E04;
pub const K_PICTURE_ACTIVITIES: u64 = 0x68B3_AFA5_D8EF_C63C;
pub const K_PICTURE_VEHICLES: u64 = 0x48DC_DF98_429D_EDB6;
pub const K_PICTURE_WEAPONS: u64 = 0xE5AD_BD2B_BBC5_32C0;
pub const K_PICTURE_CLOTHING: u64 = 0x5015_564C_EC66_FD5B;
pub const K_PICTURE_FOOD: u64 = 0x7B26_00BE_BA16_0184;

pub const K_PICTURES: [u64; 8] = [
    K_PICTURE_PERSONAL,
    K_PICTURE_STORY,
    K_PICTURE_OPPORTUNITIES,
    K_PICTURE_ACTIVITIES,
    K_PICTURE_VEHICLES,
    K_PICTURE_WEAPONS,
    K_PICTURE_CLOTHING,
    K_PICTURE_FOOD,
];

pub fn resolve_tab_picture(icon: u64, stock: &[u64]) -> u64 {
    if icon > u32::MAX as u64 {
        return icon;
    }
    for &picture in stock {
        if picture > u32::MAX as u64 && (picture as u32) as u64 == icon {
            return picture;
        }
    }
    for &picture in &K_PICTURES {
        if (picture as u32) as u64 == icon {
            return picture;
        }
    }
    icon
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tab {
    pub label: u32,
    pub picture: u64,
    pub marked: bool,
    pub icon_color: u32,
    pub highlight_color: u32,
}

impl Default for Tab {
    fn default() -> Self {
        Tab {
            label: 0,
            picture: 0,
            marked: false,
            icon_color: u32::MAX,
            highlight_color: u32::MAX,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Visible {
    pub id: u32,
    pub label: u32,
    pub custom: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Marker,
    Group,
    Heading,
    Section,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub kind: Kind,
    pub value: u32,
    pub symbol: u32,
}

impl Row {
    pub fn of(kind: Kind, value: u32) -> Self {
        Row {
            kind,
            value,
            symbol: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapper::name64;

    #[test]
    fn tab_picture_resolves_low_and_full_keys() {
        let icons = [
            (0xA273BAB9u32, "filter_personal"),
            (0x0968CE4A, "filter_story"),
            (0xEF408E04, "filter_opportunities"),
            (0xD8EFC63C, "filter_activities"),
            (0x429DEDB6, "filter_vehicles"),
            (0xBBC532C0, "filter_weapons"),
            (0xEC66FD5B, "filter_shop_clothing"),
            (0xBA160184, "filter_shop_food"),
        ];
        for (icon, name) in icons {
            let full = name64(name);
            assert_eq!(full as u32, icon);
            assert_eq!(resolve_tab_picture(icon as u64, &[]), full);
        }
        let freeroam = [
            name64("filter_personal"),
            name64("filter_story"),
            name64("filter_activities"),
            name64("filter_vehicles"),
        ];
        assert_eq!(
            resolve_tab_picture(0xEF408E04, &freeroam),
            name64("filter_opportunities")
        );
        assert_eq!(
            resolve_tab_picture(0xEF408E04, &[0x1234_5678_EF40_8E04]),
            0x1234_5678_EF40_8E04
        );
        assert_eq!(
            resolve_tab_picture(0x1234_5678_EF40_8E04, &freeroam),
            0x1234_5678_EF40_8E04
        );
        assert_eq!(resolve_tab_picture(123, &freeroam), 123);
    }
}
