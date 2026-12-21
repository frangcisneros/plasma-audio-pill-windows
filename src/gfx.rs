use std::collections::HashMap;
use windows::core::*;
use windows_numerics::{Matrix3x2, Vector2};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;

pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a }
}

#[derive(Clone, Copy)]
#[derive(Debug)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self { Self { x, y, w, h } }
    pub fn contains(&self, px: f32, py: f32) -> bool { px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h }
    pub fn inset(&self, d: f32) -> Self { Self { x: self.x + d, y: self.y + d, w: self.w - 2.0 * d, h: self.h - 2.0 * d } }
    pub fn d2d(&self) -> D2D_RECT_F { D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h } }
}

pub struct Gfx {
    pub d2d: ID2D1Factory,
    pub dwrite: IDWriteFactory,
    pub wic: IWICImagingFactory,
    formats: HashMap<(u32, u32, String, i32), IDWriteTextFormat>,
    trunc_cache: HashMap<(String, u32, u32, u32), String>,
}

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().collect() }

impl Gfx {
    pub fn new() -> Result<Self> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            Ok(Self { d2d, dwrite, wic, formats: HashMap::new(), trunc_cache: HashMap::new() })
        }
    }

    pub fn format(&mut self, size: f32, weight: u32, family: &str, align: i32) -> Result<IDWriteTextFormat> {
        let key = ((size * 10.0) as u32, weight, family.to_string(), align);
        if let Some(f) = self.formats.get(&key) { return Ok(f.clone()); }
        let fam: Vec<u16> = family.encode_utf16().chain(std::iter::once(0)).collect();
        let loc: Vec<u16> = "en-us".encode_utf16().chain(std::iter::once(0)).collect();
        let f: IDWriteTextFormat = unsafe {
            self.dwrite.CreateTextFormat(
                PCWSTR(fam.as_ptr()), None, DWRITE_FONT_WEIGHT(weight as i32),
                DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, PCWSTR(loc.as_ptr()),
            )?
        };
        unsafe {
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = f.SetTextAlignment(match align { 1 => DWRITE_TEXT_ALIGNMENT_CENTER, 2 => DWRITE_TEXT_ALIGNMENT_TRAILING, _ => DWRITE_TEXT_ALIGNMENT_LEADING });
        }
        self.formats.insert(key, f.clone());
        Ok(f)
    }

    pub fn measure(&mut self, text: &str, size: f32, weight: u32, family: &str) -> f32 {
        let Ok(fmt) = self.format(size, weight, family, 0) else { return 0.0 };
        let w = wide(text);
        unsafe {
            let Ok(layout) = self.dwrite.CreateTextLayout(&w, &fmt, 10000.0, 1000.0) else { return 0.0 };
            let mut m = DWRITE_TEXT_METRICS::default();
            if layout.GetMetrics(&mut m).is_ok() { m.widthIncludingTrailingWhitespace } else { 0.0 }
        }
    }

    pub fn truncate(&mut self, text: &str, size: f32, weight: u32, family: &str, maxw: f32) -> String {
        if maxw <= 0.0 { return String::new(); }
        let key = (text.to_string(), (size * 10.0) as u32, weight, maxw.round() as u32);
        if let Some(cached) = self.trunc_cache.get(&key) {
            return cached.clone();
        }
        let result = if self.measure(text, size, weight, family) <= maxw {
            text.to_string()
        } else {
            let chars: Vec<char> = text.chars().collect();
            let mut lo = 0usize; let mut hi = chars.len();
            while lo < hi {
                let mid = (lo + hi + 1) / 2;
                let s: String = chars[..mid].iter().collect::<String>() + "…";
                if self.measure(&s, size, weight, family) <= maxw { lo = mid; } else { hi = mid - 1; }
            }
            let mut s: String = chars[..lo].iter().collect();
            s.push('…');
            s
        };
        if self.trunc_cache.len() > 64 { self.trunc_cache.clear(); }
        self.trunc_cache.insert(key, result.clone());
        result
    }
}

pub struct Surface {
    pub hwnd: HWND,
    pub rt: ID2D1HwndRenderTarget,
    brush: Option<ID2D1SolidColorBrush>,
    brushes: HashMap<u64, ID2D1SolidColorBrush>,
    text_keep: Vec<Vec<u16>>,
    pub w: f32,
    pub h: f32,
    pub art_key: u64,
    pub art: Option<ID2D1Bitmap>,
    pub art_small: Option<ID2D1Bitmap>,
    pub art_thumb: Option<ID2D1Bitmap>,
    icon_cache: HashMap<String, Option<ID2D1Bitmap>>,
    pub dominant: (f32, f32, f32),
}

impl Surface {
    pub fn new(gfx: &Gfx, hwnd: HWND, w: f32, h: f32) -> Result<Self> {
        let rt = unsafe { Self::make_rt(gfx, hwnd, w, h) }?;
        Ok(Self { hwnd, rt, brush: None, brushes: HashMap::new(), text_keep: Vec::new(), w, h, art_key: 0, art: None, art_small: None, art_thumb: None, icon_cache: HashMap::new(), dominant: (0.4, 0.55, 0.9) })
    }

    unsafe fn make_rt(gfx: &Gfx, hwnd: HWND, w: f32, h: f32) -> Result<ID2D1HwndRenderTarget> {
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            // Software rasterizer: avoids loading the GPU driver (saves ~40 MB private memory)
            // and flyouts are tiny, so repaint cost stays negligible.
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0, dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let hp = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd,
            pixelSize: D2D_SIZE_U { width: w.max(1.0) as u32, height: h.max(1.0) as u32 },
            presentOptions: D2D1_PRESENT_OPTIONS_NONE,
        };
        gfx.d2d.CreateHwndRenderTarget(&props, &hp)
    }

    pub fn recreate(&mut self, gfx: &Gfx) -> Result<()> {
        self.rt = unsafe { Self::make_rt(gfx, self.hwnd, self.w, self.h) }?;
        self.brush = None;
        self.brushes.clear();
        self.art = None; self.art_small = None; self.art_thumb = None; self.icon_cache.clear(); self.art_key = 0;
        Ok(())
    }

    pub fn resize(&mut self, gfx: &Gfx, w: f32, h: f32) {
        if (self.w - w).abs() < 0.5 && (self.h - h).abs() < 0.5 { return; }
        self.w = w; self.h = h;
        let size = D2D_SIZE_U { width: w.max(1.0) as u32, height: h.max(1.0) as u32 };
        unsafe {
            if self.rt.Resize(&size).is_err() {
                let _ = self.recreate(gfx);
            }
        }
    }

    pub fn begin(&mut self) -> Result<()> {
        self.text_keep.clear();
        unsafe {
            self.rt.BeginDraw();
            self.rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            self.rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        }
        Ok(())
    }

    pub fn end(&mut self) {
        unsafe { let _ = self.rt.EndDraw(None, None); }
        self.text_keep.clear();
    }

    pub fn clear(&mut self, c: D2D1_COLOR_F) {
        unsafe { let _ = self.rt.Clear(Some(&c)); }
    }

    fn brush(&mut self, c: D2D1_COLOR_F) -> ID2D1SolidColorBrush {
        // Immutable brushes cached per RGBA value; kept for the life of the render target.
        let key = ((c.r.clamp(0.0, 1.0) * 1000.0).round() as u64)
            | (((c.g.clamp(0.0, 1.0) * 1000.0).round() as u64) << 10)
            | (((c.b.clamp(0.0, 1.0) * 1000.0).round() as u64) << 20)
            | (((c.a.clamp(0.0, 1.0) * 1000.0).round() as u64) << 30);
        if let Some(b) = self.brushes.get(&key) { return b.clone(); }
        if let Ok(b) = unsafe { self.rt.CreateSolidColorBrush(&c, None) } {
            self.brushes.insert(key, b.clone());
            return b;
        }
        if self.brush.is_none() { self.brush = unsafe { self.rt.CreateSolidColorBrush(&c, None).ok() }; }
        let b = self.brush.clone().unwrap();
        unsafe { b.SetColor(&c); }
        b
    }

    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: D2D1_COLOR_F) {
        let b = self.brush(c);
        let r = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h };
        unsafe { let _ = self.rt.FillRectangle(&r, &b); }
    }

    pub fn fill_round(&mut self, x: f32, y: f32, w: f32, h: f32, rad: f32, c: D2D1_COLOR_F) {
        if w <= 0.0 || h <= 0.0 { return; }
        let b = self.brush(c);
        let r = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }, radiusX: rad.min(w / 2.0), radiusY: rad.min(h / 2.0) };
        unsafe { let _ = self.rt.FillRoundedRectangle(&r, &b); }
    }

    pub fn stroke_round(&mut self, x: f32, y: f32, w: f32, h: f32, rad: f32, width: f32, c: D2D1_COLOR_F) {
        let b = self.brush(c);
        let r = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }, radiusX: rad.min(w / 2.0), radiusY: rad.min(h / 2.0) };
        unsafe { let _ = self.rt.DrawRoundedRectangle(&r, &b, width, None); }
    }

    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, c: D2D1_COLOR_F) {
        let b = self.brush(c);
        unsafe { let _ = self.rt.DrawLine(Vector2 { X: x1, Y: y1 }, Vector2 { X: x2, Y: y2 }, &b, width, None); }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, c: D2D1_COLOR_F) {
        let b = self.brush(c);
        let e = D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: r, radiusY: r };
        unsafe { let _ = self.rt.FillEllipse(&e, &b); }
    }

    pub fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, width: f32, c: D2D1_COLOR_F) {
        let b = self.brush(c);
        let e = D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: r, radiusY: r };
        unsafe { let _ = self.rt.DrawEllipse(&e, &b, width, None); }
    }

    pub fn text(&mut self, gfx: &mut Gfx, text: &str, x: f32, y: f32, w: f32, h: f32, size: f32, weight: u32, family: &str, color: D2D1_COLOR_F, align: i32) {
        if text.is_empty() || w <= 0.0 { return; }
        let shown = gfx.truncate(text, size, weight, family, w);
        let Ok(fmt) = gfx.format(size, weight, family, align) else { return; };
        let idx = self.text_keep.len();
        self.text_keep.push(wide(&shown));
        let b = self.brush(color);
        let r = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h };
        let wtext = &self.text_keep[idx];
        unsafe { let _ = self.rt.DrawText(wtext, &fmt, &r, &b, D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL); }
    }

    pub fn load_art(&mut self, gfx: &Gfx, bytes: &[u8], key: u64) -> bool {
        if key == 0 || bytes.is_empty() { self.art = None; self.art_small = None; self.art_key = key; return false; }
        if self.art_key == key && self.art.is_some() { return true; }
        self.art_key = key; self.art = None; self.art_small = None; self.art_thumb = None;
        unsafe {
            let res = (|| -> Result<()> {
                let mut data = bytes.to_vec();
                let stream: IWICStream = gfx.wic.CreateStream()?;
                stream.InitializeFromMemory(&mut data)?;
                let decoder = gfx.wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?;
                let frame = decoder.GetFrame(0)?;
                let converter: IWICFormatConverter = gfx.wic.CreateFormatConverter()?;
                converter.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)?;
                let full = self.rt.CreateBitmapFromWicBitmap(&converter, None)?;
                // Exact 1:1 HighQualityCubic downscale (32x32) for the taskbar cover — zero bilinear aliasing.
                let thumb_scaler = gfx.wic.CreateBitmapScaler()?;
                thumb_scaler.Initialize(&converter, 32, 32, WICBitmapInterpolationModeHighQualityCubic)?;
                let thumb = self.rt.CreateBitmapFromWicBitmap(&thumb_scaler, None).ok();
                // 20x20 copy for the blurred background and colour extraction
                let scaler = gfx.wic.CreateBitmapScaler()?;
                scaler.Initialize(&converter, 20, 20, WICBitmapInterpolationModeFant)?;
                let small = self.rt.CreateBitmapFromWicBitmap(&scaler, None)?;
                let mut px = vec![0u8; 20 * 20 * 4];
                let rc = WICRect { X: 0, Y: 0, Width: 20, Height: 20 };
                let copy = scaler.CopyPixels(&rc, 80, &mut px);
                if copy.is_ok() {
                    let (mut sr, mut sg, mut sb, mut n) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                    for p in px.chunks_exact(4) {
                        let (b, g, r) = (p[0] as f32, p[1] as f32, p[2] as f32);
                        let mx = r.max(g).max(b); let mn = r.min(g).min(b);
                        let sat = if mx > 0.0 { (mx - mn) / mx } else { 0.0 };
                        let w = 0.15 + sat * 2.0;
                        sr += r * w; sg += g * w; sb += b * w; n += w;
                    }
                    if n > 0.0 {
                        let mut r = sr / n / 255.0; let mut g = sg / n / 255.0; let mut b = sb / n / 255.0;
                        let mx = r.max(g).max(b); let mn = r.min(g).min(b);
                        if mx > 0.0 {
                            let boost = 1.25f32;
                            let l = (mx + mn) * 0.5;
                            r = (l + (r - l) * boost).clamp(0.0, 1.0);
                            g = (l + (g - l) * boost).clamp(0.0, 1.0);
                            b = (l + (b - l) * boost).clamp(0.0, 1.0);
                        }
                        let lum = 0.299 * r + 0.587 * g + 0.114 * b;
                        if lum < 0.35 { r = (r * 1.4 + 0.08).min(1.0); g = (g * 1.4 + 0.08).min(1.0); b = (b * 1.4 + 0.08).min(1.0); }
                        self.dominant = (r, g, b);
                    }
                }
                self.art = Some(full);
                self.art_small = Some(small);
                self.art_thumb = thumb;
                Ok(())
            })();
            res.is_ok() && self.art.is_some()
        }
    }

    pub fn clear_art(&mut self) { self.art_key = 0; self.art = None; self.art_small = None; self.art_thumb = None; self.dominant = (0.4, 0.55, 0.9); }

    fn push_round_clip(&mut self, gfx: &Gfx, x: f32, y: f32, w: f32, h: f32, rad: f32) -> Option<(ID2D1Layer, ID2D1RoundedRectangleGeometry)> {
        unsafe {
            let geo = gfx.d2d.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }, radiusX: rad, radiusY: rad,
            }).ok()?;
            let layer = self.rt.CreateLayer(None).ok()?;
            let params = D2D1_LAYER_PARAMETERS {
                contentBounds: D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h },
                geometricMask: std::mem::ManuallyDrop::new(Some(geo.clone().into())),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: 0.0, M32: 0.0 },
                opacity: 1.0,
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            self.rt.PushLayer(&params, &layer);
            Some((layer, geo))
        }
    }

    pub fn draw_art(&mut self, gfx: &Gfx, x: f32, y: f32, w: f32, h: f32, rad: f32, opacity: f32) -> bool {
        let Some(bitmap) = (if (w - 32.0).abs() < 1.0 { self.art_thumb.clone().or_else(|| self.art.clone()) } else { self.art.clone() }) else { return false; };
        let clip = self.push_round_clip(gfx, x, y, w, h, rad);
        unsafe {
            let (iw, ih) = { let sz = bitmap.GetSize(); (sz.width, sz.height) };
            let mut src = D2D_RECT_F { left: 0.0, top: 0.0, right: iw, bottom: ih };
            let (bw, bh) = (iw.max(1.0), ih.max(1.0));
            let target_aspect = w / h;
            let src_aspect = bw / bh;
            if src_aspect > target_aspect {
                let nw = bh * target_aspect; let off = (bw - nw) / 2.0;
                src.left = off; src.right = off + nw;
            } else {
                let nh = bw / target_aspect; let off = (bh - nh) / 2.0;
                src.top = off; src.bottom = off + nh;
            }
            let dst = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h };
            let _ = self.rt.DrawBitmap(&bitmap, Some(&dst), opacity, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&src));
        }
        unsafe { let _ = self.rt.PopLayer(); }
        drop(clip);
        true
    }

    pub fn fill_polygon(&mut self, gfx: &Gfx, pts: &[(f32, f32)], c: D2D1_COLOR_F) {
        if pts.len() < 3 { return; }
        unsafe {
            let Ok(geo) = gfx.d2d.CreatePathGeometry() else { return; };
            let Ok(sink) = geo.Open() else { return; };
            sink.BeginFigure(Vector2 { X: pts[0].0, Y: pts[0].1 }, D2D1_FIGURE_BEGIN_FILLED);
            let rest: Vec<Vector2> = pts[1..].iter().map(|p| Vector2 { X: p.0, Y: p.1 }).collect();
            sink.AddLines(&rest);
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            if sink.Close().is_err() { return; }
            let b = self.brush(c);
            let _ = self.rt.FillGeometry(&geo, &b, None);
        }
    }

    pub fn stroke_polyline(&mut self, gfx: &Gfx, pts: &[(f32, f32)], closed: bool, width: f32, c: D2D1_COLOR_F) {
        if pts.len() < 2 { return; }
        unsafe {
            let Ok(geo) = gfx.d2d.CreatePathGeometry() else { return; };
            let Ok(sink) = geo.Open() else { return; };
            sink.BeginFigure(Vector2 { X: pts[0].0, Y: pts[0].1 }, D2D1_FIGURE_BEGIN_HOLLOW);
            let rest: Vec<Vector2> = pts[1..].iter().map(|p| Vector2 { X: p.0, Y: p.1 }).collect();
            sink.AddLines(&rest);
            sink.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
            if sink.Close().is_err() { return; }
            let props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 2.0, dashStyle: D2D1_DASH_STYLE_SOLID, dashOffset: 0.0,
            };
            let style = gfx.d2d.CreateStrokeStyle(&props, None).ok();
            let b = self.brush(c);
            let _ = self.rt.DrawGeometry(&geo, &b, width, style.as_ref());
        }
    }

    pub fn load_art_checked(&mut self, gfx: &Gfx, bytes: &[u8], key: u64) -> bool {
        if key == 0 {
            if self.art_key != 0 { self.clear_art(); }
            return false;
        }
        self.load_art(gfx, bytes, key)
    }

    pub fn push_round_clip_public(&mut self, gfx: &Gfx, x: f32, y: f32, w: f32, h: f32, rad: f32) -> Option<(ID2D1Layer, ID2D1RoundedRectangleGeometry)> {
        self.push_round_clip(gfx, x, y, w, h, rad)
    }

    pub fn draw_small_art(&mut self, gfx: &Gfx, x: f32, y: f32, w: f32, h: f32, opacity: f32) {
        let Some(bitmap) = self.art_small.clone() else { return; };
        let dst = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h };
        unsafe { let _ = self.rt.DrawBitmap(&bitmap, Some(&dst), opacity, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None); }
    }

    pub fn draw_exe_icon(&mut self, gfx: &Gfx, path: &str, icon_path: &str, x: f32, y: f32, sz: f32, opacity: f32) -> bool {
        let key = if !icon_path.is_empty() { format!("{}|{}", path, icon_path) } else { path.to_string() };
        if key.is_empty() { return false; }
        let bmp = if let Some(cached) = self.icon_cache.get(&key) {
            cached.clone()
        } else {
            let loaded = unsafe { load_session_icon_bitmap(gfx, &self.rt, path, icon_path) };
            self.icon_cache.insert(key, loaded.clone());
            loaded
        };
        let Some(bitmap) = bmp else { return false; };
        let dst = D2D_RECT_F { left: x, top: y, right: x + sz, bottom: y + sz };
        unsafe {
            let _ = self.rt.DrawBitmap(&bitmap, Some(&dst), opacity, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
        }
        true
    }
}

unsafe fn generic_exe_icon_index() -> i32 {
    use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
    use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_SYSICONINDEX, SHGFI_USEFILEATTRIBUTES};
    static IDX: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
    *IDX.get_or_init(|| {
        let w: Vec<u16> = "a.exe".encode_utf16().chain(std::iter::once(0)).collect();
        let mut info = SHFILEINFOW::default();
        let r = SHGetFileInfoW(
            PCWSTR(w.as_ptr()),
            FILE_ATTRIBUTE_NORMAL,
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_SYSICONINDEX | SHGFI_USEFILEATTRIBUTES,
        );
        if r != 0 { info.iIcon } else { -1 }
    })
}

unsafe fn hicon_to_d2d(gfx: &Gfx, rt: &ID2D1HwndRenderTarget, hicon: windows::Win32::UI::WindowsAndMessaging::HICON) -> Option<ID2D1Bitmap> {
    use windows::Win32::UI::WindowsAndMessaging::DestroyIcon;
    if hicon.is_invalid() { return None; }
    let wic_bmp = gfx.wic.CreateBitmapFromHICON(hicon).ok();
    let _ = DestroyIcon(hicon);
    let wic_bmp = wic_bmp?;
    let conv: IWICFormatConverter = gfx.wic.CreateFormatConverter().ok()?;
    conv.Initialize(
        &wic_bmp,
        &GUID_WICPixelFormat32bppPBGRA,
        WICBitmapDitherTypeNone,
        None,
        0.0,
        WICBitmapPaletteTypeMedianCut,
    ).ok()?;
    rt.CreateBitmapFromWicBitmap(&conv, None).ok()
}

unsafe fn load_session_icon_bitmap(gfx: &Gfx, rt: &ID2D1HwndRenderTarget, path: &str, icon_path: &str) -> Option<ID2D1Bitmap> {
    use windows::Win32::UI::Shell::{ExtractIconExW, SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_SYSICONINDEX};
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

    // 1. Try WASAPI-provided IconPath (e.g. "app.dll,-101" or "app.ico")
    if !icon_path.is_empty() && !icon_path.starts_with('@') {
        let (file, idx) = if let Some((f, i)) = icon_path.rsplit_once(',') {
            (f.trim().trim_matches('"'), i.trim().parse::<i32>().unwrap_or(0))
        } else {
            (icon_path.trim().trim_matches('"'), 0)
        };
        if !file.is_empty() {
            let wfile: Vec<u16> = file.encode_utf16().chain(std::iter::once(0)).collect();
            let mut large: HICON = HICON::default();
            let n = ExtractIconExW(PCWSTR(wfile.as_ptr()), idx, Some(&mut large), None, 1);
            if n > 0 && !large.is_invalid() {
                if let Some(b) = hicon_to_d2d(gfx, rt, large) { return Some(b); }
                let _ = DestroyIcon(large);
            }
        }
    }

    // 2. Try exe icon via SHGetFileInfoW, rejecting Windows' generic blank-window exe icon.
    if path.is_empty() { return None; }
    let wpath: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut info = SHFILEINFOW::default();
    let res = SHGetFileInfoW(
        PCWSTR(wpath.as_ptr()),
        windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
        Some(&mut info),
        std::mem::size_of::<SHFILEINFOW>() as u32,
        SHGFI_ICON | SHGFI_LARGEICON | SHGFI_SYSICONINDEX,
    );
    if res == 0 || info.hIcon.is_invalid() { return None; }
    let generic_idx = generic_exe_icon_index();
    if generic_idx >= 0 && info.iIcon == generic_idx {
        let _ = DestroyIcon(info.hIcon);
        return None;
    }
    hicon_to_d2d(gfx, rt, info.hIcon)
}
