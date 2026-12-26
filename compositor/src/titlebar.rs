//! Compositor-drawn window titlebar (server-side decoration).
//!
//! Clients that ask for server-side decorations (foot, Qt apps, ...) get a
//! titlebar drawn here, in the colours of `appearance.theme`. Clients that draw
//! their own (GTK, Althyn's own apps) are left alone: they follow VamoraSys
//! themselves.
//!
//! The strip is rasterised on the CPU into a small ARGB buffer (title text and
//! the maximize / close glyphs) and cached per window until something it shows
//! changes.

use std::sync::{OnceLock, atomic::{AtomicBool, AtomicU8, Ordering}};

use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use smithay::{
    desktop::Window,
    reexports::wayland_protocols::xdg::shell::server::xdg_toplevel,
    utils::{Logical, Point, Rectangle},
    wayland::{compositor::with_states, shell::xdg::XdgToplevelSurfaceData},
};

/// Titlebar height, logical px.
pub const HEIGHT: i32 = 38;
/// White / dark margin left, right and below a framed window, logical px.
pub const MARGIN: i32 = 6;

/// Set on a toplevel's surface once the client negotiated decorations with us.
/// `true` means the compositor draws the titlebar.
#[derive(Default)]
pub struct ServerDecorated(pub AtomicBool);

pub fn set_server_decorated(surface: &smithay::reexports::wayland_server::protocol::wl_surface::WlSurface, on: bool) {
    with_states(surface, |states| {
        states
            .data_map
            .get_or_insert_threadsafe(ServerDecorated::default)
            .0
            .store(on, Ordering::Relaxed);
    });
}

fn toplevel_state(window: &Window) -> (bool, bool, bool) {
    // (server decorated, maximized, fullscreen)
    if let Some(x) = window.x11_surface() {
        // X11 clients never negotiate: the compositor draws a titlebar unless the window
        // draws its own (`is_decorated` = client-side decorated, via Motif hints) or is a
        // menu / tooltip.
        return (!crate::xwin::is_unmanaged(window) && !x.is_decorated(), x.is_maximized(), x.is_fullscreen());
    }
    let Some(t) = window.toplevel() else { return (false, false, false) };
    let decorated = with_states(t.wl_surface(), |states| {
        states
            .data_map
            .get::<ServerDecorated>()
            .is_some_and(|d| d.0.load(Ordering::Relaxed))
    });
    let (max, full) = t.with_pending_state(|s| {
        (
            s.states.contains(xdg_toplevel::State::Maximized),
            s.states.contains(xdg_toplevel::State::Fullscreen),
        )
    });
    (decorated, max, full)
}

/// The compositor draws this window's titlebar.
pub fn is_ssd(window: &Window) -> bool {
    let (decorated, _, full) = toplevel_state(window);
    // monocle: no titlebar, no frame around the window
    decorated && !full && !crate::shell::MONOCLE.load(std::sync::atomic::Ordering::Relaxed) && !crate::render::is_self_decorated(&crate::render::app_id(window))
}

pub fn is_maximized(window: &Window) -> bool {
    toplevel_state(window).1
}

pub fn title_of(window: &Window) -> String {
    if let Some(x) = window.x11_surface() {
        let title = x.title();
        return if title.is_empty() { crate::xwin::app_id(window) } else { title };
    }
    window
        .toplevel()
        .and_then(|t| {
            with_states(t.wl_surface(), |states| {
                states.data_map.get::<XdgToplevelSurfaceData>().and_then(|d| {
                    let d = d.lock().unwrap();
                    d.title.clone().filter(|s| !s.is_empty()).or_else(|| d.app_id.clone())
                })
            })
        })
        .unwrap_or_default()
}

pub fn is_active(window: &Window) -> bool {
    crate::xwin::is_activated(window)
}

/// Side margin of the frame around this window (none when maximized).
pub fn side_margin(window: &Window) -> i32 {
    if is_maximized(window) { 0 } else { MARGIN }
}

/// The titlebar strip in global coordinates, given the client's location.
pub fn strip_rect(window: &Window, loc: Point<i32, Logical>) -> Rectangle<i32, Logical> {
    let m = side_margin(window);
    let size = window.geometry().size;
    Rectangle::new((loc.x - m, loc.y - HEIGHT).into(), (size.w + 2 * m, HEIGHT).into())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Bar,
    Minimize,
    Maximize,
    Close,
}

const BUTTON_W: i32 = 34;
const RIGHT_PAD: i32 = 10;

/// Which buttons are shown (`wm.button_*`), as bits.
pub const MINIMIZE: u8 = 1;
pub const MAXIMIZE: u8 = 2;
pub const CLOSE: u8 = 4;
static BUTTONS: AtomicU8 = AtomicU8::new(MINIMIZE | MAXIMIZE | CLOSE);

pub fn set_buttons(minimize: bool, maximize: bool, close: bool) {
    let mask = (minimize as u8 * MINIMIZE) | (maximize as u8 * MAXIMIZE) | (close as u8 * CLOSE);
    BUTTONS.store(mask, Ordering::Relaxed);
}

pub fn buttons() -> u8 {
    BUTTONS.load(Ordering::Relaxed)
}

/// The visible buttons and their centres relative to the strip, right to left.
/// A hidden button leaves no gap.
fn button_centers(strip_w: i32, mask: u8) -> Vec<(Part, i32)> {
    let mut x = strip_w - RIGHT_PAD - BUTTON_W / 2;
    let mut out = Vec::new();
    for (bit, part) in [(CLOSE, Part::Close), (MAXIMIZE, Part::Maximize), (MINIMIZE, Part::Minimize)] {
        if mask & bit != 0 {
            out.push((part, x));
            x -= BUTTON_W;
        }
    }
    out
}

/// Grab zone of a floating window's frame: this far outside its outer rectangle,
/// the frame margin inside it, and `CORNER` px along each edge for the corners.
const EDGE_OUT: i32 = 5;
const EDGE_TOP: i32 = 3;
const CORNER: i32 = 14;
/// How far the handle reaches outside the window's bottom-right corner.
const HANDLE_OUT: i32 = 10;

//
// VamoraUI handle (corner: resizes). Same geometry as Handle.qml: a slim arc, 4 px
// thick and 22 px long with round caps, 2 px outside the corner, zinc-300 (dark mode) / zinc-600 (light mode).
//
const HANDLE_THICK: f32 = 4.0;
const HANDLE_LEN: f32 = 22.0;
const HANDLE_GAP: f32 = 2.0;

#[derive(Clone, Copy, PartialEq)]
pub struct HandleKey {
    pub radius: i32,
    pub scale: i32,
    pub dark: bool,
}

/// Logical size of the handle texture and where its top-left sits relative to the
/// window's outer bottom-right corner.
pub fn handle_geometry(radius: i32) -> (i32, Point<i32, Logical>) {
    let rc = radius as f32 + HANDLE_GAP + HANDLE_THICK / 2.0;
    let leg = ((HANDLE_LEN - HANDLE_THICK) - rc * std::f32::consts::FRAC_PI_2).max(0.0) / 2.0;
    let pad = 4.0;
    let size = (leg + rc + 2.0 * pad).ceil() as i32;
    // corner-circle centre is `radius` inside the corner; texture starts leg+pad before it
    let off = -(radius as f32 + leg + pad).round() as i32;
    (size, (off, off).into())
}

pub fn rasterize_handle(key: &HandleKey) -> Vec<u8> {
    let (size, _) = handle_geometry(key.radius);
    let s = key.scale as f32;
    let px = (size as f32 * s).ceil() as i32;
    let mut c = Canvas::new(px, px);
    let rc = key.radius as f32 + HANDLE_GAP + HANDLE_THICK / 2.0;
    let leg = ((HANDLE_LEN - HANDLE_THICK) - rc * std::f32::consts::FRAC_PI_2).max(0.0) / 2.0;
    let pad = 4.0;
    // centre of the corner circle, in texture space
    let (cx, cy) = ((leg + pad) * s, (leg + pad) * s);
    // light handle in dark mode, dark handle in light mode (zinc-300 / zinc-600)
    let rgb = if key.dark { [0xd4 as f32 / 255.0, 0xd4 as f32 / 255.0, 0xd8 as f32 / 255.0] }
              else { [0x52 as f32 / 255.0, 0x52 as f32 / 255.0, 0x5b as f32 / 255.0] };
    let r = rc * s;
    let mut pts: Vec<(f32, f32)> = Vec::new();
    let arc_len = HANDLE_LEN - HANDLE_THICK;
    let span = arc_len / rc;
    let (a0, a1) = if span <= std::f32::consts::FRAC_PI_2 {
        // a short arc centred on the diagonal (same as Handle.qml)
        (std::f32::consts::FRAC_PI_4 - span / 2.0, std::f32::consts::FRAC_PI_4 + span / 2.0)
    } else {
        (0.0, std::f32::consts::FRAC_PI_2)
    };
    if leg > 0.0 {
        pts.push((cx + r, cy - leg * s));
    }
    let steps = 40;
    for i in 0..=steps {
        let a = a0 + (a1 - a0) * i as f32 / steps as f32;
        pts.push((cx + r * a.cos(), cy + r * a.sin()));
    }
    if leg > 0.0 {
        pts.push((cx - leg * s, cy + r));
    }
    for w in pts.windows(2) {
        c.line(w[0], w[1], HANDLE_THICK * s, rgb, 1.0);
    }
    c.into_argb()
}

/// False for a window whose client fixed its size (min size = max size in both directions,
/// e.g. dialogs): it has no resize handle and its frame cannot be dragged to resize.
pub fn is_resizable(window: &Window) -> bool {
    let Some(top) = window.toplevel() else { return true };
    let (min, max) = smithay::wayland::compositor::with_states(top.wl_surface(), |states| {
        let mut guard = states.cached_state.get::<smithay::wayland::shell::xdg::SurfaceCachedState>();
        let d = guard.current();
        (d.min_size, d.max_size)
    });
    // max 0 = unlimited. A direction is fixed when the maximum is set and the minimum reaches it.
    let fixed_w = max.w > 0 && min.w >= max.w;
    let fixed_h = max.h > 0 && min.h >= max.h;
    !(fixed_w && fixed_h)
}

/// The VamoraUI handle, drawn outside the bottom-right corner: grabbing it resizes.
pub fn handle_edge_at(
    window: &Window,
    loc: Point<i32, Logical>,
    pos: Point<f64, Logical>,
) -> Option<crate::grabs::resize_grab::ResizeEdge> {
    use crate::grabs::resize_grab::ResizeEdge;
    if !is_resizable(window) {
        return None;
    }
    let outer = crate::shell::outer_rect(window, loc);
    let p: Point<i32, Logical> = pos.to_i32_floor();
    let (br_x, br_y) = (outer.loc.x + outer.size.w, outer.loc.y + outer.size.h);
    (p.x >= br_x - CORNER && p.x < br_x + HANDLE_OUT && p.y >= br_y - CORNER && p.y < br_y + HANDLE_OUT)
        .then_some(ResizeEdge::RIGHT | ResizeEdge::BOTTOM)
}

/// Which edges a press at `pos` would resize, if it is on the frame of this
/// compositor-decorated window (none when maximized).
pub fn resize_edge_at(
    window: &Window,
    loc: Point<i32, Logical>,
    pos: Point<f64, Logical>,
) -> Option<crate::grabs::resize_grab::ResizeEdge> {
    use crate::grabs::resize_grab::ResizeEdge;
    if is_maximized(window) || !is_resizable(window) {
        return None;
    }
    let outer = crate::shell::outer_rect(window, loc);
    let p = pos.to_i32_floor();
    if let Some(edge) = handle_edge_at(window, loc, pos) {
        return Some(edge);
    }
    let zone = Rectangle::new(
        (outer.loc.x - EDGE_OUT, outer.loc.y - EDGE_OUT).into(),
        (outer.size.w + 2 * EDGE_OUT, outer.size.h + 2 * EDGE_OUT).into(),
    );
    if !zone.contains(p) {
        return None;
    }
    let (l, t) = (outer.loc.x, outer.loc.y);
    let (r, b) = (l + outer.size.w, t + outer.size.h);
    let band_l = p.x < l + MARGIN;
    let band_r = p.x >= r - MARGIN;
    let band_t = p.y < t + EDGE_TOP;
    let band_b = p.y >= b - MARGIN;
    if !(band_l || band_r || band_t || band_b) {
        return None;
    }
    let (near_l, near_r) = (p.x < l + CORNER, p.x >= r - CORNER);
    let (near_t, near_b) = (p.y < t + CORNER, p.y >= b - CORNER);
    let mut e = ResizeEdge::empty();
    if band_l || (!band_r && (band_t || band_b) && near_l) {
        e |= ResizeEdge::LEFT;
    } else if band_r || ((band_t || band_b) && near_r) {
        e |= ResizeEdge::RIGHT;
    }
    if band_t || (!band_b && (band_l || band_r) && near_t) {
        e |= ResizeEdge::TOP;
    } else if band_b || ((band_l || band_r) && near_b) {
        e |= ResizeEdge::BOTTOM;
    }
    (!e.is_empty()).then_some(e)
}

pub fn part_at(window: &Window, loc: Point<i32, Logical>, pos: Point<f64, Logical>) -> Option<Part> {
    let strip = strip_rect(window, loc);
    let p = pos.to_i32_floor();
    if !strip.contains(p) {
        return None;
    }
    let x = p.x - strip.loc.x;
    let hit = button_centers(strip.size.w, buttons())
        .into_iter()
        .find(|(_, c)| (x - c).abs() <= BUTTON_W / 2);
    Some(hit.map_or(Part::Bar, |(part, _)| part))
}

//
// Rasterising
//

#[derive(Clone, PartialEq)]
pub struct Key {
    pub title: String,
    pub width: i32,
    pub scale: i32,
    pub dark: bool,
    pub active: bool,
    pub maximized: bool,
    pub buttons: u8,
}

fn font() -> Option<&'static FontVec> {
    static FONT: OnceLock<Option<FontVec>> = OnceLock::new();
    FONT.get_or_init(|| {
        let mut paths: Vec<String> = Vec::new();
        if let Ok(out) = std::process::Command::new("fc-match")
            .args(["-f", "%{file}", "Inter:weight=500"])
            .output()
            && out.status.success()
        {
            paths.push(String::from_utf8_lossy(&out.stdout).trim().to_string());
        }
        for p in [
            "/usr/share/fonts/truetype/instrument-sans/InstrumentSans-Medium.ttf",
            "/usr/share/fonts/opentype/inter/Inter-Medium.otf",
            "/usr/share/fonts/truetype/inter/Inter-Medium.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Medium.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        ] {
            paths.push(p.to_string());
        }
        paths
            .into_iter()
            .filter_map(|p| std::fs::read(p).ok())
            .find_map(|data| FontVec::try_from_vec(data).ok())
    })
    .as_ref()
}

pub struct Canvas {
    w: i32,
    h: i32,
    /// Premultiplied RGBA (converted to BGRA bytes at the end).
    px: Vec<[f32; 4]>,
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Self {
        Self { w, h, px: vec![[0.0; 4]; (w * h) as usize] }
    }

    /// Draws `img` (straight RGBA) at (x, y) with rounded corners.
    pub fn blit(&mut self, img: &image::RgbaImage, x: i32, y: i32, radius: f32) {
        let (iw, ih) = (img.width() as f32, img.height() as f32);
        for (px, py, p) in img.enumerate_pixels() {
            let (fx, fy) = (px as f32 + 0.5 - iw / 2.0, py as f32 + 0.5 - ih / 2.0);
            let (qx, qy) = (fx.abs() - (iw / 2.0 - radius), fy.abs() - (ih / 2.0 - radius));
            let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - radius;
            let cov = (0.5 - d).clamp(0.0, 1.0);
            let a = p[3] as f32 / 255.0 * cov;
            self.blend(x + px as i32, y + py as i32, [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0], a);
        }
    }

    // Rounded fill, same signed-distance coverage as `blit`.
    pub fn rounded_rect(&mut self, x: i32, y: i32, w: i32, h: i32, radius: f32, rgb: [f32; 3], alpha: f32) {
        let r = radius.min(w as f32 / 2.0).min(h as f32 / 2.0);
        let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
        for py in 0..h {
            for px in 0..w {
                let fx = px as f32 + 0.5 - cx;
                let fy = py as f32 + 0.5 - cy;
                let qx = fx.abs() - (cx - r);
                let qy = fy.abs() - (cy - r);
                let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                self.blend(x + px, y + py, rgb, cov * alpha);
            }
        }
    }

    /// Round coloured badge with the app's initial (no icon available).
    pub fn avatar(&mut self, name: &str, x: i32, y: i32, size: i32, dark: bool) {
        let hash = name.chars().fold(7u32, |h, c| (h * 31 + c as u32) % 360);
        let hue = (hash % 360) as f32;
        let rgb = hsl(hue, if dark { 0.45 } else { 0.55 }, if dark { 0.42 } else { 0.5 });
        let r = size as f32 / 2.0;
        for py in 0..size {
            for px in 0..size {
                let d = ((px as f32 + 0.5 - r).powi(2) + (py as f32 + 0.5 - r).powi(2)).sqrt() - r;
                self.blend(x + px, y + py, rgb, (0.5 - d).clamp(0.0, 1.0));
            }
        }
        let initial: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
        let px = size as f32 * 0.46;
        let wd = text_width(&initial, px);
        draw_text(self, &initial, x as f32 + r - wd / 2.0, y as f32 + r + px * 0.36, px, [1.0, 1.0, 1.0], 1.0, x as f32 + size as f32);
    }

    /// ARGB8888 bytes (little-endian B, G, R, A), premultiplied.
    pub fn into_argb(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.px.len() * 4);
        for p in &self.px {
            out.extend_from_slice(&[
                (p[2] * 255.0).round() as u8,
                (p[1] * 255.0).round() as u8,
                (p[0] * 255.0).round() as u8,
                (p[3] * 255.0).round() as u8,
            ]);
        }
        out
    }

    fn blend(&mut self, x: i32, y: i32, rgb: [f32; 3], a: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || a <= 0.0 {
            return;
        }
        let p = &mut self.px[(y * self.w + x) as usize];
        let inv = 1.0 - a;
        p[0] = rgb[0] * a + p[0] * inv;
        p[1] = rgb[1] * a + p[1] * inv;
        p[2] = rgb[2] * a + p[2] * inv;
        p[3] = a + p[3] * inv;
    }

    /// Anti-aliased line segment of the given thickness.
    fn line(&mut self, a: (f32, f32), b: (f32, f32), thick: f32, rgb: [f32; 3], alpha: f32) {
        let pad = thick + 1.0;
        let (x0, x1) = ((a.0.min(b.0) - pad).floor() as i32, (a.0.max(b.0) + pad).ceil() as i32);
        let (y0, y1) = ((a.1.min(b.1) - pad).floor() as i32, (a.1.max(b.1) + pad).ceil() as i32);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let t = (((px - a.0) * dx + (py - a.1) * dy) / len2).clamp(0.0, 1.0);
                let (cx, cy) = (a.0 + t * dx, a.1 + t * dy);
                let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
                let cov = (thick * 0.5 + 0.5 - d).clamp(0.0, 1.0);
                self.blend(x, y, rgb, cov * alpha);
            }
        }
    }
}

/// Renders the strip: ARGB8888 (little-endian: B, G, R, A), premultiplied.
/// Fully transparent except text and glyphs; the colour behind is drawn by the
/// frame shader.
pub fn rasterize(key: &Key) -> Vec<u8> {
    let s = key.scale as f32;
    let (w, h) = (key.width * key.scale, HEIGHT * key.scale);
    let mut c = Canvas::new(w, h);
    let fg: [f32; 3] = if key.dark { [0.894, 0.894, 0.906] } else { [0.094, 0.094, 0.106] };
    let alpha = if key.active { 1.0 } else { 0.55 };

    let buttons = button_centers(key.width, key.buttons);

    // Title
    let right = buttons.last().map_or(key.width - 16, |(_, c)| c - BUTTON_W / 2 - 12);
    let baseline = h as f32 / 2.0 + 13.5 * s * 0.36;
    draw_text(&mut c, &key.title, 16.0 * s, baseline, 13.5 * s, fg, alpha, right as f32 * s);

    let cy = h as f32 / 2.0;
    let t = 1.6 * s;
    let r = 5.0 * s;
    for (part, center) in buttons {
        let x = center as f32 * s;
        match part {
            Part::Close => {
                c.line((x - r, cy - r), (x + r, cy + r), t, fg, alpha);
                c.line((x - r, cy + r), (x + r, cy - r), t, fg, alpha);
            }
            Part::Minimize => c.line((x - r, cy), (x + r, cy), t, fg, alpha),
            Part::Maximize if key.maximized => {
                // restore: two overlapping squares
                let q = 4.0 * s;
                let o = 1.8 * s;
                rect_outline(&mut c, x - q, cy - q + o, x + q - o, cy + q + o, t, fg, alpha);
                c.line((x - q + o, cy - q + o), (x - q + o, cy - q - o * 0.2), t, fg, alpha);
                c.line((x - q + o, cy - q - o * 0.2), (x + q + o, cy - q - o * 0.2), t, fg, alpha);
                c.line((x + q + o, cy - q - o * 0.2), (x + q + o, cy + q - o), t, fg, alpha);
            }
            Part::Maximize => rect_outline(&mut c, x - r, cy - r, x + r, cy + r, t, fg, alpha),
            Part::Bar => {}
        }
    }

    c.into_argb()
}

fn rect_outline(c: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, t: f32, rgb: [f32; 3], a: f32) {
    c.line((x0, y0), (x1, y0), t, rgb, a);
    c.line((x1, y0), (x1, y1), t, rgb, a);
    c.line((x1, y1), (x0, y1), t, rgb, a);
    c.line((x0, y1), (x0, y0), t, rgb, a);
}

fn id_glyph(id: ab_glyph::GlyphId, px: f32, x: f32, baseline: f32) -> ab_glyph::Glyph {
    id.with_scale_and_position(PxScale::from(px), ab_glyph::point(x, baseline))
}

fn draw_glyph(c: &mut Canvas, font: &FontVec, glyph: ab_glyph::Glyph, rgb: [f32; 3], alpha: f32) {
    if let Some(og) = font.outline_glyph(glyph) {
        let b = og.px_bounds();
        og.draw(|gx, gy, cov| {
            c.blend(b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32, rgb, cov * alpha);
        });
    }
}

/// Width of `text` at `px` pixels.
pub fn text_width(text: &str, px: f32) -> f32 {
    let Some(font) = font() else { return text.chars().count() as f32 * px * 0.55 };
    let scaled = font.as_scaled(PxScale::from(px));
    text.chars().map(|c| scaled.h_advance(scaled.glyph_id(c))).sum()
}

/// Draws one line, cut with an ellipsis at `max_x`. `baseline` is the y of the
/// text baseline.
#[allow(clippy::too_many_arguments)]
pub fn draw_text(c: &mut Canvas, text: &str, x: f32, baseline: f32, px: f32, rgb: [f32; 3], alpha: f32, max_x: f32) {
    let Some(font) = font() else { return };
    let scaled = font.as_scaled(PxScale::from(px));
    let ellipsis = scaled.glyph_id('…');
    let ell_w = scaled.h_advance(ellipsis);
    let total: f32 = text.chars().map(|ch| scaled.h_advance(scaled.glyph_id(ch))).sum();
    let truncate = x + total > max_x;
    let mut x = x;
    for ch in text.chars() {
        let id = scaled.glyph_id(ch);
        let adv = scaled.h_advance(id);
        if truncate && x + adv + ell_w > max_x {
            draw_glyph(c, font, id_glyph(ellipsis, px, x, baseline), rgb, alpha);
            break;
        }
        draw_glyph(c, font, id_glyph(id, px, x, baseline), rgb, alpha);
        x += adv;
    }
}

fn hsl(h: f32, s: f32, l: f32) -> [f32; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [r + m, g + m, b + m]
}

#[cfg(test)]
mod button_tests {
    use super::*;

    #[test]
    fn hidden_buttons_leave_no_gap() {
        let all = button_centers(400, MINIMIZE | MAXIMIZE | CLOSE);
        assert_eq!(all, [(Part::Close, 373), (Part::Maximize, 339), (Part::Minimize, 305)]);
        assert_eq!(button_centers(400, MINIMIZE | CLOSE), [(Part::Close, 373), (Part::Minimize, 339)]);
        assert_eq!(button_centers(400, MINIMIZE), [(Part::Minimize, 373)]);
        assert!(button_centers(400, 0).is_empty());
    }
}

#[cfg(test)]
mod handle_tests {
    use super::*;

    #[test]
    fn handle_raster_has_ink_inside_the_texture() {
        for radius in [8, 18, 30] {
            let key = HandleKey { radius, scale: 2, dark: false };
            let (size, off) = handle_geometry(radius);
            let bytes = rasterize_handle(&key);
            if let Some(dir) = std::env::var_os("HANDLE_DUMP") {
                let _ = std::fs::write(std::path::Path::new(&dir).join(format!("handle-{radius}.argb")), &bytes);
            }
            assert_eq!(bytes.len() as i32, size * 2 * size * 2 * 4);
            assert!(bytes.chunks(4).any(|p| p[3] > 200), "radius {radius}: nothing drawn");
            // starts before the corner circle and the window edge: it hangs outside the frame
            assert!(off.x < 0 && off.y < 0);
            // nothing is drawn on the texture's border (not clipped)
            let w = (size * 2) as usize;
            assert!(bytes[..w * 4].chunks(4).all(|p| p[3] == 0), "top row clipped");
            assert!(bytes.chunks(w * 4).all(|row| row[(w - 1) * 4 + 3] == 0), "right column clipped");
        }
    }
}
