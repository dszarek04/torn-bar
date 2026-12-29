//! Drawing: Direct2D into a memory picture, which a layered window then shows with per-pixel transparency.
use crate::theme::Rgb;
use windows::{Win32::{Foundation::*, Graphics::{Direct2D::{Common::*, *}, DirectWrite::*, Dxgi::Common::*, Gdi::*, Imaging::*}, System::Com::*, UI::{Shell::SHCreateStreamOnFileEx, WindowsAndMessaging::*}}, core::*};
use windows_numerics::{Matrix3x2, Vector2};

/// The picture of one window, kept between paints and made again only when its size changes.
pub struct Canvas { dc: HDC, bmp: HBITMAP, old: HGDIOBJ, pub w: i32, pub h: i32, #[cfg(test)] bits: *mut core::ffi::c_void }

impl Canvas {
    pub fn new(w: i32, h: i32) -> Result<Canvas> {
        unsafe {
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(bmp) => Ok(Canvas { dc, bmp, old: SelectObject(dc, bmp.into()), w, h, #[cfg(test)] bits }),
                Err(e) => { let _ = DeleteDC(dc); Err(e) }
            }
        }
    }

    /// Puts the picture on screen as the window `h`, with its top left corner at (x, y).
    pub fn show(&self, h: HWND, x: i32, y: i32) {
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        unsafe { let _ = UpdateLayeredWindow(h, None, Some(&POINT { x, y }), Some(&SIZE { cx: self.w, cy: self.h }), Some(self.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA); }
    }
}

impl Canvas {
    /// Copies the picture into a window that is being painted.
    pub fn copy_to(&self, dc: HDC) {
        unsafe { let _ = BitBlt(dc, 0, 0, self.w, self.h, Some(self.dc), 0, 0, SRCCOPY); }
    }

    /// The picture as a .bmp file, to look at what a test drew.
    #[cfg(test)]
    pub fn save(&self, path: &std::path::Path) {
        let size = (self.w * self.h * 4) as usize;
        let mut file = vec![b'B', b'M'];
        for v in [54 + size as u32, 0, 54, 40, self.w as u32, (-self.h) as u32, 1 | 32 << 16, 0, size as u32, 2835, 2835, 0, 0] { file.extend(v.to_le_bytes()) }
        file.extend(unsafe { std::slice::from_raw_parts(self.bits as *const u8, size) });
        let _ = std::fs::write(path, file);
    }
}

impl Drop for Canvas {
    fn drop(&mut self) { unsafe { SelectObject(self.dc, self.old); let _ = DeleteObject(self.bmp.into()); let _ = DeleteDC(self.dc); } }
}

pub struct Gfx { dw: IDWriteFactory, rt: ID2D1DCRenderTarget }

/// A text laid out once: measured, then drawn.
pub struct Label { layout: IDWriteTextLayout, pub w: f32, pub h: f32 }

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F { D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h } }

fn color(c: Rgb, a: f32) -> D2D1_COLOR_F { D2D1_COLOR_F { r: c.0 as f32 / 255.0, g: c.1 as f32 / 255.0, b: c.2 as f32 / 255.0, a: a.clamp(0.0, 1.0) } }

fn rounded(r: D2D_RECT_F, radius: f32) -> D2D1_ROUNDED_RECT {
    let m = radius.min((r.right - r.left) / 2.0).min((r.bottom - r.top) / 2.0).max(0.0);
    D2D1_ROUNDED_RECT { rect: r, radiusX: m, radiusY: m }
}

impl Gfx {
    pub fn new() -> Result<Gfx> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let props = D2D1_RENDER_TARGET_PROPERTIES { r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE, pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, ..Default::default() };
            let rt = d2d.CreateDCRenderTarget(&props)?;
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Ok(Gfx { dw: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?, rt })
        }
    }

    /// One whole frame: starts transparent, `draw` works in 96 DPI pixels.
    pub fn paint(&self, c: &Canvas, scale: f32, draw: impl FnOnce(&Gfx)) {
        unsafe {
            if self.rt.BindDC(c.dc, &RECT { left: 0, top: 0, right: c.w, bottom: c.h }).is_err() { return }
            self.rt.SetDpi(96.0 * scale, 96.0 * scale);
            self.rt.BeginDraw();
            self.rt.SetTransform(&Matrix3x2::identity());
            self.rt.Clear(Some(&D2D1_COLOR_F::default()));
            draw(self);
            let _ = self.rt.EndDraw(None, None);
        }
    }

    /// Draws with everything moved by (x, y).
    pub fn shift(&self, x: f32, y: f32, draw: impl FnOnce(&Gfx)) {
        unsafe {
            self.rt.SetTransform(&Matrix3x2 { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, m31: x, m32: y });
            draw(self);
            self.rt.SetTransform(&Matrix3x2::identity());
        }
    }

    /// Draws only inside the rectangle.
    pub fn clip(&self, r: D2D_RECT_F, draw: impl FnOnce(&Gfx)) {
        unsafe {
            self.rt.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_ALIASED);
            draw(self);
            self.rt.PopAxisAlignedClip();
        }
    }

    fn brush(&self, c: Rgb, a: f32) -> Option<ID2D1SolidColorBrush> { unsafe { self.rt.CreateSolidColorBrush(&color(c, a), None).ok() } }

    pub fn fill(&self, r: D2D_RECT_F, radius: f32, c: Rgb, a: f32) {
        if let Some(b) = self.brush(c, a) { unsafe { self.rt.FillRoundedRectangle(&rounded(r, radius), &b) } }
    }

    /// A one pixel line just inside the rectangle.
    pub fn outline(&self, r: D2D_RECT_F, radius: f32, c: Rgb, a: f32) {
        let r = D2D_RECT_F { left: r.left + 0.5, top: r.top + 0.5, right: r.right - 0.5, bottom: r.bottom - 0.5 };
        if let Some(b) = self.brush(c, a) { unsafe { self.rt.DrawRoundedRectangle(&rounded(r, radius - 0.5), &b, 1.0, None) } }
    }

    pub fn dot(&self, x: f32, y: f32, radius: f32, c: Rgb, a: f32) {
        if let Some(b) = self.brush(c, a) { unsafe { self.rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x, y }, radiusX: radius, radiusY: radius }, &b) } }
    }

    /// Top to bottom shades of one colour: each stop is (place 0..1, opacity).
    pub fn shade(&self, r: D2D_RECT_F, radius: f32, c: Rgb, stops: &[(f32, f32)], line: bool) {
        let s: Vec<_> = stops.iter().map(|(p, a)| D2D1_GRADIENT_STOP { position: *p, color: color(c, *a) }).collect();
        unsafe {
            let Ok(s) = self.rt.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { x: r.left, y: r.top }, endPoint: Vector2 { x: r.left, y: r.bottom } };
            let Ok(b) = self.rt.CreateLinearGradientBrush(&ends, None, &s) else { return };
            if line {
                let r = D2D_RECT_F { left: r.left + 0.5, top: r.top + 0.5, right: r.right - 0.5, bottom: r.bottom - 0.5 };
                self.rt.DrawRoundedRectangle(&rounded(r, radius - 0.5), &b, 1.0, None);
            } else {
                self.rt.FillRoundedRectangle(&rounded(r, radius), &b);
            }
        }
    }

    /// The first font of the list this Windows has.
    pub fn font(&self, names: &[String]) -> String {
        unsafe {
            let mut all = None;
            if self.dw.GetSystemFontCollection(&mut all, false).is_ok() && let Some(all) = all {
                for n in names {
                    let (mut index, mut found) = (0, BOOL(0));
                    if all.FindFamilyName(&HSTRING::from(n.as_str()), &mut index, &mut found).is_ok() && found.as_bool() { return n.clone() }
                }
            }
        }
        "Segoe UI".into()
    }

    pub fn label(&self, text: &str, font: &str, size: f32, weight: i32) -> Option<Label> {
        unsafe {
            let f = self.dw.CreateTextFormat(&HSTRING::from(font), None, DWRITE_FONT_WEIGHT(weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("")).ok()?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).ok()?;
            let wide: Vec<u16> = text.encode_utf16().collect();
            let layout = self.dw.CreateTextLayout(&wide, &f, 4000.0, 200.0).ok()?;
            let mut m = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut m).ok()?;
            Some(Label { layout, w: m.widthIncludingTrailingWhitespace.ceil(), h: m.height })
        }
    }

    /// A text that goes on in the next line where it is wider than `width`.
    pub fn para(&self, text: &str, font: &str, size: f32, width: f32) -> Option<Label> {
        unsafe {
            let f = self.dw.CreateTextFormat(&HSTRING::from(font), None, DWRITE_FONT_WEIGHT(400), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("")).ok()?;
            let wide: Vec<u16> = text.encode_utf16().collect();
            let layout = self.dw.CreateTextLayout(&wide, &f, width, 400.0).ok()?;
            let mut m = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut m).ok()?;
            Some(Label { layout, w: m.widthIncludingTrailingWhitespace.ceil(), h: m.height })
        }
    }

    /// Draws a label with its top left corner at (x, y).
    pub fn write(&self, l: &Option<Label>, x: f32, y: f32, c: Rgb, a: f32) {
        if let (Some(l), Some(b)) = (l, self.brush(c, a)) { unsafe { self.rt.DrawTextLayout(Vector2 { x, y }, &l.layout, &b, D2D1_DRAW_TEXT_OPTIONS_NONE) } }
    }

    /// A picture file (PNG, ICO...) as a bitmap to draw; None when it is missing or broken.
    pub fn picture(&self, path: &std::path::Path) -> Option<ID2D1Bitmap> {
        unsafe {
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
            let decoder = wic.CreateDecoderFromFilename(&HSTRING::from(path.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?;
            // an .ico holds several sizes: the largest one
            let frames = decoder.GetFrameCount().ok()?;
            let frame = (0..frames).filter_map(|i| decoder.GetFrame(i).ok()).max_by_key(|f| { let (mut w, mut h) = (0, 0); let _ = f.GetSize(&mut w, &mut h); w * h })?;
            let converter = wic.CreateFormatConverter().ok()?;
            converter.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut).ok()?;
            self.rt.CreateBitmapFromWicBitmap(&converter, None).ok()
        }
    }

    /// Icons cut out of Torn's sheet of status icons (an SVG, 16 pixels high, one icon every 18 pixels, in the order
    /// of Torn's icon numbers), each drawn once at four times its size and kept as a bitmap.
    pub fn sheet_icons(&self, path: &std::path::Path, numbers: &[u32]) -> Vec<(u32, ID2D1Bitmap)> {
        let one = |n: u32| -> Option<ID2D1Bitmap> {
            unsafe {
                // a compatible target can only be made from a target that has a picture to draw on
                let tiny = Canvas::new(1, 1).ok()?;
                self.rt.BindDC(tiny.dc, &RECT { left: 0, top: 0, right: 1, bottom: 1 }).ok()?;
                let target = self.rt.CreateCompatibleRenderTarget(Some(&D2D_SIZE_F { width: 16.0, height: 16.0 }), Some(&D2D_SIZE_U { width: 64, height: 64 }), None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE).ok()?;
                let dc: ID2D1DeviceContext5 = target.cast().ok()?;
                let stream = SHCreateStreamOnFileEx(&HSTRING::from(path.as_os_str()), 0, 0, false, None).ok()?;
                let doc = dc.CreateSvgDocument(&stream, D2D_SIZE_F { width: 1636.0, height: 16.0 }).ok()?;
                dc.BeginDraw();
                dc.Clear(Some(&D2D1_COLOR_F::default()));
                dc.SetTransform(&Matrix3x2 { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, m31: -((n - 1) as f32) * 18.0, m32: 0.0 });
                dc.DrawSvgDocument(&doc);
                dc.EndDraw(None, None).ok()?;
                target.GetBitmap().ok()
            }
        };
        if !path.is_file() { return vec![] }
        numbers.iter().filter_map(|n| Some((*n, one(*n)?))).collect()
    }

    /// The whole bitmap, fitted inside the rectangle without changing its shape.
    pub fn draw(&self, b: &ID2D1Bitmap, r: D2D_RECT_F, a: f32) {
        unsafe {
            let s = b.GetSize();
            if s.width <= 0.0 || s.height <= 0.0 { return }
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let k = (w / s.width).min(h / s.height);
            let (dw, dh) = (s.width * k, s.height * k);
            let to = rect(r.left + (w - dw) / 2.0, r.top + (h - dh) / 2.0, dw, dh);
            self.rt.DrawBitmap(b, Some(&to), a, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
        }
    }
}

fn monitor_of(h: HWND) -> MONITORINFO {
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi); }
    mi
}

/// The monitor a window is on: its whole rectangle.
pub fn screen_of(h: HWND) -> RECT { monitor_of(h).rcMonitor }

/// The part of that monitor windows may use.
pub fn room_of(h: HWND) -> RECT { monitor_of(h).rcWork }

