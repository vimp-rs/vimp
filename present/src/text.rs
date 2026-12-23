use vimp_ui::Font;

pub const SEMI_TTF: &[u8] = include_bytes!("../../assets/fonts/BarlowCondensed-SemiBold.ttf");
pub const BOLD_TTF: &[u8] = include_bytes!("../../assets/fonts/BarlowCondensed-Bold.ttf");
pub const XBOLD_TTF: &[u8] = include_bytes!("../../assets/fonts/BarlowCondensed-ExtraBold.ttf");
pub const BLACK_IT_TTF: &[u8] = include_bytes!("../../assets/fonts/BarlowCondensed-BlackItalic.ttf");

pub const BARLOW_FAMILY: &str = "Barlow Condensed";
pub const PLAIN_FAMILY: &str = "Segoe UI Semibold";

pub const EMBEDDED_FONTS: [(&str, &[u8]); 4] = [
    ("BarlowCondensed-SemiBold.ttf", SEMI_TTF),
    ("BarlowCondensed-Bold.ttf", BOLD_TTF),
    ("BarlowCondensed-ExtraBold.ttf", XBOLD_TTF),
    ("BarlowCondensed-BlackItalic.ttf", BLACK_IT_TTF),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    pub family: &'static str,
    pub weight: u16,
    pub italic: bool,
    pub bytes: &'static [u8],
}

pub fn face(font: Font) -> Face {
    match font {
        Font::Semi => Face {
            family: BARLOW_FAMILY,
            weight: 600,
            italic: false,
            bytes: SEMI_TTF,
        },
        Font::Bold => Face {
            family: BARLOW_FAMILY,
            weight: 700,
            italic: false,
            bytes: BOLD_TTF,
        },
        Font::XBold => Face {
            family: BARLOW_FAMILY,
            weight: 800,
            italic: false,
            bytes: XBOLD_TTF,
        },
        Font::BlackIt => Face {
            family: BARLOW_FAMILY,
            weight: 900,
            italic: true,
            bytes: BLACK_IT_TTF,
        },
        Font::Plain => Face {
            family: PLAIN_FAMILY,
            weight: 400,
            italic: false,
            bytes: &[],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_assets_are_truetype_programs() {
        for (name, bytes) in EMBEDDED_FONTS {
            assert!(bytes.len() > 50_000, "{name} is too small: {}", bytes.len());
            assert_eq!(&bytes[..4], &[0x00, 0x01, 0x00, 0x00], "{name} is not TrueType");
        }
    }

    #[test]
    fn ui_fonts_map_to_distinct_barlow_weights() {
        let semi = face(Font::Semi);
        let bold = face(Font::Bold);
        let xbold = face(Font::XBold);
        let black = face(Font::BlackIt);
        let plain = face(Font::Plain);
        assert_eq!(semi.weight, 600);
        assert_eq!(bold.weight, 700);
        assert_eq!(xbold.weight, 800);
        assert_eq!(black.weight, 900);
        assert!(black.italic);
        assert_eq!(semi.family, "Barlow Condensed");
        assert_eq!(plain.family, "Segoe UI Semibold");
        assert!(plain.bytes.is_empty());
        assert!(!std::ptr::eq(semi.bytes, bold.bytes));
        assert!(!std::ptr::eq(bold.bytes, xbold.bytes));
        assert!(!std::ptr::eq(xbold.bytes, black.bytes));
    }
}
