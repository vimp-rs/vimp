use std::fmt;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED,
    D2D1_FILL_MODE_ALTERNATE, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1Brush, ID2D1DCRenderTarget, ID2D1Factory, ID2D1PathGeometry,
    ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_MULTI_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{IDWriteTextLayout, DWRITE_TEXT_METRICS};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER,
    BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, RGBQUAD, BI_RGB,
};
use windows::Win32::Graphics::Imaging::{
    IWICImagingFactory, CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone,
    WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, UpdateLayeredWindow, ULW_ALPHA};
use windows_numerics::Vector2;

use crate::dwrite::{TextEngine, TextMetrics};
use crate::scene::{Item, Scene, TextRun};
use crate::window::{create_overlay_window, game_client_area, hide_window, show_window, RawHwnd};

#[derive(Debug)]
pub enum PresentError {
    Windows(windows::core::Error),
    Other(String),
}

impl fmt::Display for PresentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PresentError::Windows(err) => write!(f, "{err}"),
            PresentError::Other(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for PresentError {}

impl From<windows::core::Error> for PresentError {
    fn from(err: windows::core::Error) -> Self {
        PresentError::Windows(err)
    }
}

pub struct Presenter {
    hwnd: HWND,
    factory: ID2D1Factory,
    target: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    text: Arc<Mutex<TextEngine>>,
    wic: IWICImagingFactory,
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
    visible: bool,
    textures: Vec<PathBuf>,
    bitmaps: Vec<Option<ID2D1Bitmap>>,
    failed: Vec<bool>,
}

unsafe impl Send for Presenter {}

impl Presenter {
    pub fn new() -> Result<Self, PresentError> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let hwnd = create_overlay_window()?;
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None)?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let target = factory.CreateDCRenderTarget(&props)?;
            target.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let clear = D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
            let brush = target.CreateSolidColorBrush(&clear, None)?;
            let text = Arc::new(Mutex::new(TextEngine::new()?));
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            Ok(Presenter {
                hwnd,
                factory,
                target,
                brush,
                text,
                wic,
                dc: HDC::default(),
                bitmap: HBITMAP::default(),
                old: HGDIOBJ::default(),
                bits: std::ptr::null_mut(),
                width: 0,
                height: 0,
                visible: false,
                textures: Vec::new(),
                bitmaps: Vec::new(),
                failed: Vec::new(),
            })
        }
    }

    pub fn metrics(&self) -> TextMetrics {
        TextMetrics::shared(self.text.clone())
    }

    pub fn hide(&mut self) {
        if self.visible {
            hide_window(self.hwnd);
            self.visible = false;
        }
    }

    fn release_surface(&mut self) {
        unsafe {
            if !self.dc.0.is_null() {
                if !self.old.0.is_null() {
                    SelectObject(self.dc, self.old);
                    self.old = HGDIOBJ::default();
                }
                let _ = DeleteDC(self.dc);
                self.dc = HDC::default();
            }
            if !self.bitmap.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
                self.bitmap = HBITMAP::default();
            }
        }
        self.bits = std::ptr::null_mut();
        self.width = 0;
        self.height = 0;
    }

    fn ensure_surface(&mut self, width: i32, height: i32) -> Result<(), PresentError> {
        if self.width == width && self.height == height && !self.dc.0.is_null() {
            return Ok(());
        }
        self.release_surface();
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.0.is_null() {
                return Err(PresentError::Other("CreateCompatibleDC failed".to_string()));
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [RGBQUAD::default()],
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bitmap = match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(bitmap) if !bits.is_null() => bitmap,
                Ok(_) => {
                    let _ = DeleteDC(dc);
                    return Err(PresentError::Other("CreateDIBSection returned no pixels".to_string()));
                }
                Err(err) => {
                    let _ = DeleteDC(dc);
                    return Err(err.into());
                }
            };
            let old = SelectObject(dc, HGDIOBJ(bitmap.0));
            let rect = RECT { left: 0, top: 0, right: width, bottom: height };
            if let Err(err) = self.target.BindDC(dc, &rect) {
                SelectObject(dc, old);
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
                let _ = DeleteDC(dc);
                return Err(err.into());
            }
            self.dc = dc;
            self.bitmap = bitmap;
            self.old = old;
            self.bits = bits.cast();
            self.width = width;
            self.height = height;
        }
        Ok(())
    }

    fn sync_textures(&mut self, textures: &[PathBuf]) {
        if self.textures.len() == textures.len() && self.textures == textures {
            return;
        }
        self.textures = textures.to_vec();
        self.bitmaps = vec![None; textures.len()];
        self.failed = vec![false; textures.len()];
    }

    fn load_texture(&self, path: &Path) -> Result<ID2D1Bitmap, PresentError> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        unsafe {
            let decoder = self.wic.CreateDecoderFromFilename(
                PCWSTR(wide.as_ptr()),
                None,
                windows::Win32::Foundation::GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )?;
            let frame = decoder.GetFrame(0)?;
            let converter = self.wic.CreateFormatConverter()?;
            converter.Initialize(
                &frame,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            let bitmap = self.target.CreateBitmapFromWicBitmap(&converter, None)?;
            Ok(bitmap)
        }
    }

    fn bitmap_for(&mut self, texture: i32) -> Option<ID2D1Bitmap> {
        if texture < 0 {
            return None;
        }
        let idx = texture as usize;
        if idx >= self.textures.len() {
            return None;
        }
        if let Some(Some(bitmap)) = self.bitmaps.get(idx) {
            return Some(bitmap.clone());
        }
        if self.failed.get(idx).copied().unwrap_or(false) {
            return None;
        }
        let path = self.textures[idx].clone();
        match self.load_texture(&path) {
            Ok(bitmap) => {
                self.bitmaps[idx] = Some(bitmap.clone());
                Some(bitmap)
            }
            Err(_) => {
                self.failed[idx] = true;
                None
            }
        }
    }

    fn fill_rect(&self, x: f32, y: f32, w: f32, h: f32, color: vimp_ui::Color) -> Result<(), PresentError> {
        if w <= 0.0 || h <= 0.0 || color.a == 0 {
            return Ok(());
        }
        let rect = D2D_RECT_F {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        unsafe {
            self.brush.SetColor(&color_f(color));
            self.target.FillRectangle(&rect, &self.brush);
        }
        Ok(())
    }

    fn fill_poly(&self, points: &[[f32; 2]], color: vimp_ui::Color) -> Result<(), PresentError> {
        if points.len() < 3 || color.a == 0 {
            return Ok(());
        }
        unsafe {
            let geometry: ID2D1PathGeometry = self.factory.CreatePathGeometry()?;
            let sink = geometry.Open()?;
            sink.SetFillMode(D2D1_FILL_MODE_ALTERNATE);
            sink.BeginFigure(Vector2::new(points[0][0], points[0][1]), D2D1_FIGURE_BEGIN_FILLED);
            for point in &points[1..] {
                sink.AddLine(Vector2::new(point[0], point[1]));
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            self.brush.SetColor(&color_f(color));
            let opacity: Option<&ID2D1Brush> = None;
            self.target.FillGeometry(&geometry, &self.brush, opacity);
        }
        Ok(())
    }

    fn layout_width(layout: &IDWriteTextLayout) -> f32 {
        unsafe {
            let mut metrics = DWRITE_TEXT_METRICS::default();
            if layout.GetMetrics(&mut metrics).is_ok() {
                metrics.widthIncludingTrailingWhitespace
            } else {
                0.0
            }
        }
    }

    fn draw_text(&mut self, run: &TextRun) -> Result<(), PresentError> {
        if run.text.is_empty() || run.color.a == 0 {
            return Ok(());
        }
        let layout = {
            let Ok(mut text) = self.text.lock() else {
                return Ok(());
            };
            match text.layout(&run.text, run.font, run.px, run.tracking) {
                Ok(layout) => layout,
                Err(_) => return Ok(()),
            }
        };
        let width = Self::layout_width(&layout);
        let left = match run.align {
            1 => run.x - width / 2.0,
            2 => run.x - width,
            _ => run.x,
        };
        unsafe {
            if run.shadow {
                let offset = (run.px as f32 / 18.0).max(1.0);
                let alpha = ((f32::from(run.color.a) / 255.0) * 0.72 * 255.0).round() as u8;
                self.brush.SetColor(&D2D1_COLOR_F {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: f32::from(alpha) / 255.0,
                });
                self.target.DrawTextLayout(
                    Vector2::new(left, run.y + offset),
                    &layout,
                    &self.brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                );
            }
            self.brush.SetColor(&color_f(run.color));
            self.target.DrawTextLayout(
                Vector2::new(left, run.y),
                &layout,
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
        }
        Ok(())
    }

    fn draw_scene(&mut self, scene: &Scene) -> Result<(), PresentError> {
        for item in scene.items() {
            match item {
                Item::Rect { x, y, w, h, color } => self.fill_rect(*x, *y, *w, *h, *color)?,
                Item::Quad { points, color } => self.fill_poly(points, *color)?,
                Item::Triangle { points, color } => self.fill_poly(points, *color)?,
                Item::Text(run) => self.draw_text(run)?,
                Item::Image { texture, x, y, w, h, opacity } => {
                    if let Some(bitmap) = self.bitmap_for(*texture) {
                        let dest = D2D_RECT_F {
                            left: *x,
                            top: *y,
                            right: *x + *w,
                            bottom: *y + *h,
                        };
                        unsafe {
                            self.target.DrawBitmap(
                                &bitmap,
                                Some(&dest),
                                opacity.clamp(0.0, 1.0),
                                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                                None,
                            );
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn draw_to_dib(&mut self, width: i32, height: i32, scene: &Scene) -> Result<(), PresentError> {
        self.sync_textures(scene.textures());
        self.ensure_surface(width, height)?;
        unsafe {
            self.target.BeginDraw();
            let clear = D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
            self.target.Clear(Some(&clear));
        }
        let drawn = self.draw_scene(scene);
        let ended = unsafe { self.target.EndDraw(None, None) };
        drawn?;
        ended?;
        Ok(())
    }

    pub fn render(&mut self, game: RawHwnd, scene: &Scene) -> Result<(), PresentError> {
        if scene.is_empty() {
            self.hide();
            return Ok(());
        }
        let Some((x, y, width, height)) = game_client_area(game) else {
            self.hide();
            return Ok(());
        };
        self.draw_to_dib(width, height, scene)?;
        unsafe {
            let dst = POINT { x, y };
            let size = SIZE { cx: width, cy: height };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&dst),
                Some(&size),
                Some(self.dc),
                Some(&src),
                windows::Win32::Foundation::COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )?;
        }
        if !self.visible {
            show_window(self.hwnd);
            self.visible = true;
        }
        Ok(())
    }
}

impl Drop for Presenter {
    fn drop(&mut self) {
        self.hide();
        self.release_surface();
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn color_f(color: vimp_ui::Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: f32::from(color.r) / 255.0,
        g: f32::from(color.g) / 255.0,
        b: f32::from(color.b) / 255.0,
        a: f32::from(color.a) / 255.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vimp_ui::{Color, Font, Viewport};

    fn pixel(presenter: &Presenter, x: i32, y: i32) -> [u8; 4] {
        let offset = ((y * presenter.width + x) * 4) as usize;
        unsafe {
            let slice = std::slice::from_raw_parts(presenter.bits.add(offset), 4);
            [slice[0], slice[1], slice[2], slice[3]]
        }
    }

    #[test]
    fn presenter_draws_rect_and_text_into_the_layered_dib() {
        let mut presenter = Presenter::new().unwrap();
        let mut scene = Scene::new(Viewport::new(220, 80, 1.0));
        scene.push_rect(8.0, 8.0, 16.0, 16.0, Color { r: 255, g: 0, b: 0, a: 255 });
        scene.push(Item::Text(TextRun {
            text: "VI:MP".into(),
            x: 40.0,
            y: 8.0,
            px: 32,
            font: Font::Bold,
            color: Color { r: 255, g: 255, b: 255, a: 255 },
            tracking: 0,
            shadow: false,
            advance: 0.0,
            align: 0,
        }));
        presenter.draw_to_dib(220, 80, &scene).unwrap();
        assert_eq!(pixel(&presenter, 10, 10), [0, 0, 255, 255]);
        assert_eq!(pixel(&presenter, 4, 4), [0, 0, 0, 0]);
        let mut lit = 0;
        for y in 8..48 {
            for x in 40..200 {
                if pixel(&presenter, x, y)[3] > 0 {
                    lit += 1;
                }
            }
        }
        assert!(lit > 50, "text produced {lit} lit pixels");
    }

    #[test]
    fn presenter_rasterizes_triangles_with_alpha() {
        let mut presenter = Presenter::new().unwrap();
        let mut scene = Scene::new(Viewport::new(64, 64, 1.0));
        scene.push(Item::Triangle {
            points: [[0.0, 0.0], [64.0, 0.0], [0.0, 64.0]],
            color: Color { r: 0, g: 255, b: 0, a: 128 },
        });
        presenter.draw_to_dib(64, 64, &scene).unwrap();
        let inside = pixel(&presenter, 8, 8);
        assert_eq!(inside[0], 0);
        assert!((120..=136).contains(&inside[1]), "green {inside:?}");
        assert_eq!(inside[2], 0);
        assert!((120..=136).contains(&inside[3]), "alpha {inside:?}");
        assert_eq!(pixel(&presenter, 60, 60), [0, 0, 0, 0]);
    }

    #[test]
    fn presenter_metrics_share_the_renderer_engine() {
        let presenter = Presenter::new().unwrap();
        let metrics = presenter.metrics();
        use vimp_ui::metrics::Metrics;
        let width = metrics.advance("VI:MP 123", Font::Bold, 24, 0);
        assert!(width > 20.0 && width < 200.0, "width {width}");
    }
}
