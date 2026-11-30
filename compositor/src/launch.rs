//! Launch hints: when the dock, home screen or start menu starts an app they
//! write where the icon was (`$XDG_RUNTIME_DIR/vamora-launch`, one line:
//! `x y w h radius`, output coordinates). The next window that opens within a
//! few seconds grows out of that icon, iOS style.

use std::{path::PathBuf, time::{Duration, SystemTime}};

use smithay::{
    backend::renderer::element::memory::MemoryRenderBuffer,
    utils::{Logical, Rectangle, Transform},
};
use smithay::backend::allocator::Fourcc;

/// Where an app was launched from.
#[derive(Clone)]
pub struct Hint {
    /// Icon rectangle, output coordinates.
    pub rect: Rectangle<i32, Logical>,
    /// Icon corner radius, logical px.
    pub radius: f32,
    /// The launcher closes with the launch (start menu): on close the card
    /// fades out where it is instead of landing on an icon that is gone.
    pub fade: bool,
    /// Home-screen page the icon was on; the close only returns to it while
    /// that page is still showing.
    pub page: Option<i32>,
    /// Snapshot of the icon, if the shell managed to take one.
    pub icon: Option<MemoryRenderBuffer>,
    /// Snapshot size in pixels (the buffer is uploaded at scale 1).
    pub icon_px: (f64, f64),
    /// The icon's background colour (the `BGColor=` of its .desktop file).
    pub bg: [f32; 3],
}

/// How long a closing window takes to fold back into its icon.
pub const CLOSE_ANIMATION: Duration = Duration::from_millis(700);

/// Part of CLOSE_ANIMATION spent folding into the icon; the rest the icon
/// stays put (the dock may still be sliding back in) and fades.
pub const CLOSE_FOLD: f32 = 0.5;

/// A window that has just closed and is folding back into the icon it came
/// from. The surface is already gone by then, so only a card is drawn.
pub struct Closing {
    /// Last window rectangle, output coordinates.
    pub rect: Rectangle<i32, Logical>,
    pub corner: f32,
    /// Was maximized/fullscreen: the screen behind it was fully covered.
    pub expanded: bool,
    pub hint: Hint,
    pub at: std::time::Instant,
}

thread_local! {
    pub static CLOSING: std::cell::RefCell<Vec<Closing>> = const { std::cell::RefCell::new(Vec::new()) };
}

thread_local! {
    static VCLOCK: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
}

fn virtual_clock() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("ALTHYN_VCLOCK").is_some())
}

/// Time for window animations. With ALTHYN_VCLOCK set it is a virtual clock
/// that advances exactly 1/60 s per rendered frame, so a slow software
/// renderer still produces a perfectly paced animation (for recording it).
pub fn clock() -> std::time::Instant {
    if virtual_clock() {
        VCLOCK.with(|c| *c.get().get_or_insert_with(std::time::Instant::now))
    } else {
        std::time::Instant::now()
    }
}

/// Call once per rendered frame.
pub fn tick() {
    if virtual_clock() {
        VCLOCK.with(|c| {
            let t = c.get().unwrap_or_else(std::time::Instant::now);
            c.set(Some(t + Duration::from_micros(16_667)));
        });
    }
}

/// Apps can take a while to show their first window.
const MAX_AGE: Duration = Duration::from_secs(8);

fn dir() -> PathBuf {
    PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into()))
}

/// Reads and removes the pending hint, if it is fresh.
pub fn take_hint() -> Option<Hint> {
    let path = dir().join("vamora-launch");
    let age = std::fs::metadata(&path).ok()?.modified().ok().and_then(|m| SystemTime::now().duration_since(m).ok());
    let text = std::fs::read_to_string(&path).ok();
    let _ = std::fs::remove_file(&path);
    if age? > MAX_AGE {
        return None;
    }
    let text = text?;
    let (rect, radius, has_icon) = parse(&text)?;
    let bg = parse_color(text.split_whitespace().nth(6));
    let png = dir().join("vamora-launch.png");
    let (icon, icon_px) = if has_icon { load_icon(&png).map_or((None, (0.0, 0.0)), |(b, px)| (Some(b), px)) } else { (None, (0.0, 0.0)) };
    let _ = std::fs::remove_file(&png);
    // Icons reported square (corner radius 0) still get an iOS-like rounding.
    let radius = if radius < 1.0 { 0.2 * rect.size.w.min(rect.size.h) as f32 } else { radius };
    let fade = text.split_whitespace().skip(7).any(|t| t == "fade");
    let page = text.split_whitespace().skip(7).find_map(|t| t.strip_prefix("page=")?.parse().ok());
    Some(Hint { rect, radius, fade, page, icon, icon_px, bg })
}

fn load_icon(path: &PathBuf) -> Option<(MemoryRenderBuffer, (f64, f64))> {
    let img = image::open(path).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    // straight RGBA -> premultiplied BGRA (Argb8888, little endian)
    let mut bytes = Vec::with_capacity((w * h * 4) as usize);
    for p in img.pixels() {
        let a = p[3] as u32;
        let m = |c: u8| ((c as u32 * a + 127) / 255) as u8;
        bytes.extend_from_slice(&[m(p[2]), m(p[1]), m(p[0]), p[3]]);
    }
    Some((MemoryRenderBuffer::from_slice(&bytes, Fourcc::Argb8888, (w as i32, h as i32), 1, Transform::Normal, None), (w as f64, h as f64)))
}

/// `rrggbb` (as written by the shells) → linear-ish 0..1 rgb; white if absent.
fn parse_color(t: Option<&str>) -> [f32; 3] {
    let t = t.unwrap_or("").trim_start_matches('#');
    if t.len() != 6 {
        return [1.0; 3];
    }
    let c = |i: usize| u8::from_str_radix(&t[i..i + 2], 16).map_or(1.0, |v| v as f32 / 255.0);
    [c(0), c(2), c(4)]
}

fn parse(text: &str) -> Option<(Rectangle<i32, Logical>, f32, bool)> {
    let v: Vec<f32> = text.split_whitespace().filter_map(|t| t.parse().ok()).collect();
    if v.len() < 5 || v.iter().any(|x| !x.is_finite()) || v[2] < 4.0 || v[3] < 4.0 {
        return None;
    }
    let has_icon = v.get(5).is_some_and(|x| *x > 0.5);
    Some((Rectangle::new((v[0] as i32, v[1] as i32).into(), (v[2] as i32, v[3] as i32).into()), v[4].max(0.0), has_icon))
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn parses_a_hint() {
        let (r, radius, icon) = parse("100 200 64 64 14 1\n").unwrap();
        assert_eq!((r.loc.x, r.loc.y, r.size.w, r.size.h), (100, 200, 64, 64));
        assert_eq!(radius, 14.0);
        assert!(icon);
        assert!(!parse("1 2 30 30 4").unwrap().2);
    }

    #[test]
    fn rejects_junk() {
        assert!(parse("1 2 3").is_none());
        assert!(parse("0 0 0 0 5").is_none());
        assert!(parse("a b c d e").is_none());
    }
}

/// Home-screen page currently showing, as reported by the home shell.
pub fn home_page() -> Option<i32> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
    std::fs::read_to_string(std::path::Path::new(&dir).join("vamora-home-page")).ok()?.trim().parse().ok()
}
