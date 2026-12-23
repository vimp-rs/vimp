use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use vimp_ui::metrics::{ApproxMetrics, Metrics};
use vimp_ui::palette::Font;
use windows::core::{w, Interface, HSTRING, PCWSTR};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteFactory5, IDWriteFontCollection1, IDWriteInMemoryFontFileLoader,
    IDWriteTextFormat, IDWriteTextLayout, IDWriteTextLayout1, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_ITALIC, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_LINE_SPACING_METHOD_DEFAULT,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE,
    DWRITE_WORD_WRAPPING_NO_WRAP,
};

use crate::text::{face, BARLOW_FAMILY, EMBEDDED_FONTS, PLAIN_FAMILY};

const MAX_TEXT_CACHE: usize = 4096;
const LOCALE: PCWSTR = w!("en-us");

unsafe fn collection_family_name(
    collection: &IDWriteFontCollection1,
    preferred: &str,
) -> windows::core::Result<HSTRING> {
    let mut exists = windows::core::BOOL(0);
    let mut index = 0u32;
    let wanted = HSTRING::from(preferred);
    let _ = (Interface::vtable(collection).base__.FindFamilyName)(
        Interface::as_raw(collection),
        PCWSTR(wanted.as_ptr()),
        &mut index,
        &mut exists,
    );
    let index = if exists.as_bool() {
        index
    } else {
        if collection.GetFontFamilyCount() == 0 {
            return Err(windows::core::Error::from(windows::Win32::Foundation::E_FAIL));
        }
        0
    };
    let family = collection.GetFontFamily(index)?;
    let names = family.GetFamilyNames()?;
    let len = names.GetStringLength(0)? as usize;
    let mut buffer = vec![0u16; len + 1];
    names.GetString(0, &mut buffer)?;
    Ok(HSTRING::from_wide(&buffer[..len]))
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct LayoutKey {
    text: String,
    font: u8,
    px: i32,
    tracking: i32,
}

pub struct TextEngine {
    factory: IDWriteFactory5,
    collection: IDWriteFontCollection1,
    family: HSTRING,
    _loader: IDWriteInMemoryFontFileLoader,
    formats: HashMap<(u8, i32), IDWriteTextFormat>,
    layouts: HashMap<LayoutKey, IDWriteTextLayout>,
}

unsafe impl Send for TextEngine {}

impl TextEngine {
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            let base: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let factory: IDWriteFactory5 = base.cast()?;
            let loader = factory.CreateInMemoryFontFileLoader()?;
            factory.RegisterFontFileLoader(&loader)?;
            let builder = factory.CreateFontSetBuilder()?;
            for (_, bytes) in EMBEDDED_FONTS {
                let file = loader.CreateInMemoryFontFileReference(
                    &base,
                    bytes.as_ptr().cast(),
                    bytes.len() as u32,
                    None::<&windows::core::IUnknown>,
                )?;
                builder.AddFontFile(&file)?;
            }
            let set = builder.CreateFontSet()?;
            let collection = factory.CreateFontCollectionFromFontSet(&set)?;
            let family = collection_family_name(&collection, BARLOW_FAMILY)?;
            Ok(TextEngine {
                factory,
                collection,
                family,
                _loader: loader,
                formats: HashMap::new(),
                layouts: HashMap::new(),
            })
        }
    }

    fn create_format(&self, font: Font, px: i32) -> windows::core::Result<IDWriteTextFormat> {
        let px = px.max(6);
        let format = unsafe {
            if font == Font::Plain {
                let family: HSTRING = PLAIN_FAMILY.into();
                self.factory
                    .CreateTextFormat(
                        PCWSTR(family.as_ptr()),
                        None,
                        DWRITE_FONT_WEIGHT(400),
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        px as f32,
                        LOCALE,
                    )
                    .or_else(|_| {
                        self.factory.CreateTextFormat(
                            w!("Segoe UI"),
                            None,
                            DWRITE_FONT_WEIGHT(400),
                            DWRITE_FONT_STYLE_NORMAL,
                            DWRITE_FONT_STRETCH_NORMAL,
                            px as f32,
                            LOCALE,
                        )
                    })?
            } else {
                let spec = face(font);
                let weight = DWRITE_FONT_WEIGHT(spec.weight as i32);
                let style = if spec.italic {
                    DWRITE_FONT_STYLE_ITALIC
                } else {
                    DWRITE_FONT_STYLE_NORMAL
                };
                self.factory.CreateTextFormat(
                    PCWSTR(self.family.as_ptr()),
                    &self.collection,
                    weight,
                    style,
                    DWRITE_FONT_STRETCH_NORMAL,
                    px as f32,
                    LOCALE,
                )?
            }
        };
        unsafe {
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
            let _ = format.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_DEFAULT, 0.0, 0.0);
        }
        Ok(format)
    }

    fn try_layout(
        &mut self,
        text: &str,
        font: Font,
        px: i32,
        tracking: i32,
    ) -> windows::core::Result<IDWriteTextLayout> {
        let px = px.max(6);
        let key = LayoutKey {
            text: text.to_string(),
            font: font_code(font),
            px,
            tracking,
        };
        if let Some(layout) = self.layouts.get(&key) {
            return Ok(layout.clone());
        }
        if self.layouts.len() >= MAX_TEXT_CACHE {
            self.layouts.clear();
        }
        let format = if let Some(format) = self.formats.get(&(font_code(font), px)) {
            format.clone()
        } else {
            let format = self.create_format(font, px)?;
            self.formats.insert((font_code(font), px), format.clone());
            format
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        let layout = unsafe {
            let layout = self
                .factory
                .CreateTextLayout(&wide, &format, f32::MAX / 4.0, f32::MAX / 4.0)?;
            if tracking != 0 && font != Font::Plain && wide.len() > 1 {
                let extra = px as f32 * tracking as f32 / 1000.0;
                let last_units = text.chars().last().map(char::len_utf16).unwrap_or(0);
                let length = wide.len().saturating_sub(last_units) as u32;
                if length > 0 {
                    if let Ok(layout1) = layout.cast::<IDWriteTextLayout1>() {
                        layout1.SetCharacterSpacing(
                            0.0,
                            extra,
                            0.0,
                            DWRITE_TEXT_RANGE {
                                startPosition: 0,
                                length,
                            },
                        )?;
                    }
                }
            }
            layout
        };
        self.layouts.insert(key, layout.clone());
        Ok(layout)
    }

    pub fn layout(
        &mut self,
        text: &str,
        font: Font,
        px: i32,
        tracking: i32,
    ) -> windows::core::Result<IDWriteTextLayout> {
        self.try_layout(text, font, px, tracking)
    }

    pub fn advance_result(&mut self, text: &str, font: Font, px: i32, tracking: i32) -> windows::core::Result<f32> {
        if text.is_empty() {
            return Ok(0.0);
        }
        let layout = self.try_layout(text, font, px, tracking)?;
        unsafe {
            let mut metrics = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut metrics)?;
            Ok(metrics.widthIncludingTrailingWhitespace.ceil())
        }
    }

    pub fn advance(&mut self, text: &str, font: Font, px: i32, tracking: i32) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        match self.advance_result(text, font, px, tracking) {
            Ok(width) => width,
            Err(_) => ApproxMetrics.advance(text, font, px.max(6), tracking),
        }
    }

    #[cfg(test)]
    pub fn font_family_count(&self) -> u32 {
        unsafe { self.collection.GetFontFamilyCount() }
    }
}

fn font_code(font: Font) -> u8 {
    match font {
        Font::Semi => 0,
        Font::Bold => 1,
        Font::XBold => 2,
        Font::BlackIt => 3,
        Font::Plain => 4,
    }
}

#[derive(Clone)]
pub struct TextMetrics {
    engine: Option<Arc<Mutex<TextEngine>>>,
}

impl TextMetrics {
    pub fn new() -> Self {
        TextMetrics {
            engine: TextEngine::new().ok().map(|engine| Arc::new(Mutex::new(engine))),
        }
    }

    pub fn shared(engine: Arc<Mutex<TextEngine>>) -> Self {
        TextMetrics {
            engine: Some(engine),
        }
    }
}

impl Default for TextMetrics {
    fn default() -> Self {
        TextMetrics::new()
    }
}

impl Metrics for TextMetrics {
    fn advance(&self, text: &str, font: Font, px: i32, tracking: i32) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        if let Some(engine) = &self.engine {
            if let Ok(mut engine) = engine.lock() {
                return engine.advance(text, font, px, tracking);
            }
        }
        ApproxMetrics.advance(text, font, px, tracking)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_registers_only_the_embedded_barlow_family() {
        let engine = TextEngine::new().unwrap();
        assert_eq!(engine.font_family_count(), 1);
    }

    #[test]
    fn embedded_barlow_and_plain_fonts_measure_text() {
        let mut engine = TextEngine::new().unwrap();
        let bold = engine.advance_result("VI:MP 123", Font::Bold, 24, 0).unwrap();
        let semi = engine.advance_result("VI:MP 123", Font::Semi, 24, 0).unwrap();
        let xbold = engine.advance_result("VI:MP 123", Font::XBold, 24, 0).unwrap();
        let black = engine.advance_result("VI:MP 123", Font::BlackIt, 24, 0).unwrap();
        let plain = engine.advance_result("Hello", Font::Plain, 20, 0).unwrap();
        assert!(bold > 20.0, "bold width {bold}");
        assert!(semi > 20.0, "semi width {semi}");
        assert!(xbold > 20.0, "xbold width {xbold}");
        assert!(black > 20.0, "black width {black}");
        assert!(plain > 10.0, "plain width {plain}");
        assert_eq!(engine.advance_result("", Font::Bold, 24, 0).unwrap(), 0.0);
        let longer = engine.advance_result("longer text here", Font::Bold, 24, 0).unwrap();
        assert!(longer > bold);
        let double = engine.advance_result("VI:MP 123", Font::Bold, 48, 0).unwrap();
        assert!(double > bold * 1.8, "24px {bold} 48px {double}");
        let condensed = engine.advance_result("VI:MP 123", Font::Plain, 24, 0).unwrap();
        assert!(bold < condensed, "condensed {bold} plain {condensed}");
    }

    #[test]
    fn tracking_widens_every_gap_but_the_last() {
        let mut engine = TextEngine::new().unwrap();
        let plain = engine.advance_result("ABC", Font::Bold, 40, 0).unwrap();
        let tracked = engine.advance_result("ABC", Font::Bold, 40, 100).unwrap();
        assert!(tracked > plain + 3.0, "plain {plain} tracked {tracked}");
        assert!((tracked - plain - 8.0).abs() < 2.5, "plain {plain} tracked {tracked}");
        let single = engine.advance_result("A", Font::Semi, 40, 0).unwrap();
        let single_tracked = engine.advance_result("A", Font::Semi, 40, 100).unwrap();
        assert_eq!(single, single_tracked);
    }

    #[test]
    fn engine_returns_cached_layouts_for_the_same_key() {
        let mut engine = TextEngine::new().unwrap();
        let a = engine.layout("same", Font::Bold, 20, 0).unwrap();
        let b = engine.layout("same", Font::Bold, 20, 0).unwrap();
        let c = engine.layout("same", Font::Bold, 21, 0).unwrap();
        assert!(a == b);
        assert!(a != c);
    }
}
