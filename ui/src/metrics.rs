use crate::palette::Font;

pub trait Metrics {
    fn advance(&self, text: &str, font: Font, px: i32, tracking: i32) -> f32;

    fn plain_advance(&self, text: &str, px: i32) -> f32 {
        self.advance(text, Font::Plain, px, 0)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ApproxMetrics;

fn weight(font: Font) -> f32 {
    match font {
        Font::Semi => 0.96,
        Font::Bold => 1.0,
        Font::XBold => 1.04,
        Font::BlackIt => 1.08,
        Font::Plain => 1.0,
    }
}

fn char_width(ch: char) -> f32 {
    match ch {
        'i' | 'l' | 'I' | '1' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' | ' ' | '(' | ')' | '[' | ']' | '/' | '\\' => 0.30,
        'm' | 'w' | 'M' | 'W' | '@' => 0.86,
        'f' | 't' | 'j' | 'r' | 'J' => 0.38,
        'A'..='Z' => 0.64,
        '0'..='9' => 0.56,
        'a'..='z' => 0.52,
        c if (c as u32) > 0x7F => 0.62,
        _ => 0.56,
    }
}

impl Metrics for ApproxMetrics {
    fn advance(&self, text: &str, font: Font, px: i32, tracking: i32) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let w = weight(font);
        let extra = if font == Font::Plain || tracking == 0 { 0.0 } else { px as f32 * tracking as f32 / 1000.0 };
        let mut x = 0.0f32;
        for ch in text.chars() {
            x += char_width(ch) * px as f32 * w + extra;
        }
        if extra != 0.0 {
            x -= extra;
        }
        x.ceil()
    }

    fn plain_advance(&self, text: &str, px: i32) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        0.5 * px as f32 * text.chars().count() as f32
    }
}

pub fn px_of(size: f32) -> i32 {
    (size + 0.5) as i32
}

pub fn measure(metrics: &dyn Metrics, text: &str, size: f32, font: Font, track: i32) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let px = px_of(size).max(6);
    metrics.advance(text, font, px, track)
}

pub fn plain_measure(metrics: &dyn Metrics, text: &str, size: f32) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let px = px_of(size).max(6);
    metrics.plain_advance(text, px)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_text_has_zero_advance() {
        assert_eq!(ApproxMetrics.advance("", Font::Bold, 20, 0), 0.0);
        assert_eq!(ApproxMetrics.plain_advance("", 20), 0.0);
    }

    #[test]
    fn longer_and_bigger_text_measures_wider() {
        let m = ApproxMetrics;
        let short = m.advance("Ana", Font::Bold, 20, 0);
        let long = m.advance("Anastasia", Font::Bold, 20, 0);
        let big = m.advance("Ana", Font::Bold, 40, 0);
        assert!(short > 0.0);
        assert!(long > short);
        assert!(big > short);
    }

    #[test]
    fn tracking_adds_space_between_characters_only() {
        let m = ApproxMetrics;
        let plain = m.advance("ABC", Font::Bold, 20, 0);
        let tracked = m.advance("ABC", Font::Bold, 20, 100);
        assert!((tracked - plain - 4.0).abs() <= 1.0, "plain {plain} tracked {tracked}");
        assert_eq!(m.advance("A", Font::Bold, 20, 100), m.advance("A", Font::Bold, 20, 0));
    }

    #[test]
    fn plain_text_is_half_px_per_character() {
        assert_eq!(ApproxMetrics.plain_advance("hello", 20), 50.0);
        assert_eq!(ApproxMetrics.plain_advance("héllo", 20), 50.0);
    }
}
