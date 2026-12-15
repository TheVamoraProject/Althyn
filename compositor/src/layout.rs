//! Window arrangement for `wm.mode`: pure geometry, no Smithay state.
//!
//! Every rectangle is an *outer* rectangle (titlebar and frame margin included),
//! in the same logical coordinates as the zone it was computed for.

use smithay::utils::{Logical, Rectangle};

use crate::config::WmMode;

type Rect = Rectangle<i32, Logical>;

/// Space between tiles and around the edge of the zone.
pub const GAP: i32 = 8;
/// Share of the zone's width the side previews of master-stack take.
const STAGE_STRIP: f64 = 0.17;

fn shrink(r: Rect, by: i32) -> Rect {
    Rectangle::new(
        (r.loc.x + by, r.loc.y + by).into(),
        ((r.size.w - 2 * by).max(1), (r.size.h - 2 * by).max(1)).into(),
    )
}

/// Rectangles for `n` windows, in window order. Empty for modes that do not
/// place windows (stacking, overview).
pub fn arrange(mode: WmMode, zone: Rect, n: usize) -> Vec<Rect> {
    if n == 0 {
        return Vec::new();
    }
    let area = shrink(zone, GAP);
    match mode {
        WmMode::Monocle => vec![shrink(zone, 0); n],
        WmMode::MasterStack => master_stack(zone, n),
        WmMode::Tiling => dwindle(area, n),
        WmMode::Stacking | WmMode::Overview | WmMode::Recents => Vec::new(),
    }
}

/// Master-stack: the focused window floats in the main area on the right. Every window gets
/// this size; the others are shown as previews in `stage_cells` and keep it when promoted.
fn master_stack(zone: Rect, n: usize) -> Vec<Rect> {
    vec![stage_main(zone); n]
}

/// The main area of master-stack: right of the preview strip, floating with room around it.
pub fn stage_main(zone: Rect) -> Rect {
    let strip = (zone.size.w as f64 * STAGE_STRIP).round() as i32;
    let area = Rectangle::new((zone.loc.x + strip, zone.loc.y).into(), ((zone.size.w - strip).max(1), zone.size.h).into());
    shrink(area, GAP * 3)
}

/// Preview cells of the other windows, stacked top to bottom on the left (most recent first).
pub fn stage_cells(zone: Rect, n: usize) -> Vec<Rect> {
    if n == 0 {
        return Vec::new();
    }
    let strip = (zone.size.w as f64 * STAGE_STRIP).round() as i32;
    let area = shrink(Rectangle::new(zone.loc, (strip, zone.size.h).into()), GAP * 2);
    // previews keep the zone's shape; shrink them evenly when there are many
    let shape_h = (area.size.w as f64 * zone.size.h as f64 / zone.size.w as f64) as i32;
    let gap = GAP * 2;
    let h = shape_h.min((area.size.h - gap * (n as i32 - 1)) / n as i32).max(1);
    // the column is centred vertically
    let top = area.loc.y + (area.size.h - (h * n as i32 + gap * (n as i32 - 1))).max(0) / 2;
    (0..n as i32).map(|i| Rectangle::new((area.loc.x, top + i * (h + gap)).into(), (area.size.w, h).into())).collect()
}

/// Each window takes half of what is left, splitting the longer side.
fn dwindle(area: Rect, n: usize) -> Vec<Rect> {
    let mut out = Vec::with_capacity(n);
    let mut rest = area;
    for i in 0..n {
        if i == n - 1 {
            out.push(rest);
            break;
        }
        if rest.size.w >= rest.size.h {
            let w = (rest.size.w - GAP) / 2;
            out.push(Rectangle::new(rest.loc, (w, rest.size.h).into()));
            rest = Rectangle::new((rest.loc.x + w + GAP, rest.loc.y).into(), ((rest.size.w - w - GAP).max(1), rest.size.h).into());
        } else {
            let h = (rest.size.h - GAP) / 2;
            out.push(Rectangle::new(rest.loc, (rest.size.w, h).into()));
            rest = Rectangle::new((rest.loc.x, rest.loc.y + h + GAP).into(), (rest.size.w, (rest.size.h - h - GAP).max(1)).into());
        }
    }
    out
}

/// Thumbnail cells for the overview: a grid that keeps the zone's aspect ratio.
pub fn overview_cells(zone: Rect, n: usize) -> Vec<Rect> {
    if n == 0 {
        return Vec::new();
    }
    let pad = GAP * 4;
    let area = shrink(zone, pad);
    // the column count that gives the biggest thumbnails (windows are about the zone's shape)
    let thumb = |cols: usize| {
        let rows = n.div_ceil(cols);
        let cw = (area.size.w - GAP * (cols as i32 - 1)) as f64 / cols as f64;
        let ch = (area.size.h - GAP * (rows as i32 - 1)) as f64 / rows as f64;
        (cw / area.size.w as f64).min(ch / area.size.h as f64)
    };
    let cols = (1..=n).max_by(|a, b| thumb(*a).total_cmp(&thumb(*b))).unwrap_or(1);
    let rows = n.div_ceil(cols);
    let cell_w = (area.size.w - GAP * (cols as i32 - 1)) / cols as i32;
    let cell_h = (area.size.h - GAP * (rows as i32 - 1)) / rows as i32;
    (0..n)
        .map(|i| {
            let (c, r) = ((i % cols) as i32, (i / cols) as i32);
            // freeform look: each preview is a little smaller than its cell and sits off-centre,
            // by amounts that stay the same for the same window index
            let jitter = |salt: u64| {
                let mut x = (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt.wrapping_mul(0xBF58_476D_1CE4_E5B9);
                x ^= x >> 29;
                (x % 1000) as f64 / 1000.0
            };
            // a short last row is centred
            let in_row = if r as usize == rows - 1 { n - (rows - 1) * cols } else { cols } as i32;
            let shift = (cols as i32 - in_row) * (cell_w + GAP) / 2;
            let scale = 0.8 + 0.2 * jitter(1);
            let (w, h) = (((cell_w as f64) * scale) as i32, ((cell_h as f64) * scale) as i32);
            let (dx, dy) = (((cell_w - w) as f64 * jitter(2)) as i32, ((cell_h - h) as f64 * jitter(3)) as i32);
            Rectangle::new(
                (area.loc.x + shift + c * (cell_w + GAP) + dx, area.loc.y + r * (cell_h + GAP) + dy).into(),
                (w.max(1), h.max(1)).into(),
            )
        })
        .collect()
}

/// The cell a window's content (`from`, its natural outer rectangle) gets when it
/// is fitted into `cell`: uniformly scaled, centred. Returns (rectangle, scale).
pub fn fit(from: Rect, cell: Rect) -> (Rect, f64) {
    let s = (cell.size.w as f64 / from.size.w.max(1) as f64).min(cell.size.h as f64 / from.size.h.max(1) as f64);
    let (w, h) = ((from.size.w as f64 * s).round() as i32, (from.size.h as f64 * s).round() as i32);
    (
        Rectangle::new(
            (cell.loc.x + (cell.size.w - w) / 2, cell.loc.y + (cell.size.h - h) / 2).into(),
            (w.max(1), h.max(1)).into(),
        ),
        s,
    )
}

pub fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    let l = |x: i32, y: i32| (x as f32 + (y - x) as f32 * t).round() as i32;
    Rectangle::new((l(a.loc.x, b.loc.x), l(a.loc.y, b.loc.y)).into(), (l(a.size.w, b.size.w).max(1), l(a.size.h, b.size.h).max(1)).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone() -> Rect {
        Rectangle::new((0, 30).into(), (1280, 770).into())
    }

    fn inside(r: Rect, z: Rect) -> bool {
        r.loc.x >= z.loc.x && r.loc.y >= z.loc.y && r.loc.x + r.size.w <= z.loc.x + z.size.w && r.loc.y + r.size.h <= z.loc.y + z.size.h
    }

    fn overlap(a: Rect, b: Rect) -> bool {
        a.loc.x < b.loc.x + b.size.w && b.loc.x < a.loc.x + a.size.w && a.loc.y < b.loc.y + b.size.h && b.loc.y < a.loc.y + a.size.h
    }

    #[test]
    fn tiles_never_overlap_and_stay_inside() {
        for mode in [WmMode::Tiling] {
            for n in 1..=9 {
                let rects = arrange(mode, zone(), n);
                assert_eq!(rects.len(), n, "{mode:?} {n}");
                for (i, a) in rects.iter().enumerate() {
                    assert!(inside(*a, zone()), "{mode:?} {n} #{i} {a:?}");
                    assert!(a.size.w > 0 && a.size.h > 0);
                    for b in &rects[i + 1..] {
                        assert!(!overlap(*a, *b), "{mode:?} {n}: {a:?} vs {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn monocle_fills_the_zone() {
        let rects = arrange(WmMode::Monocle, zone(), 3);
        assert!(rects.iter().all(|r| *r == zone()));
    }

    #[test]
    fn master_stack_floats_main_on_the_right_previews_on_the_left() {
        let rects = arrange(WmMode::MasterStack, zone(), 3);
        assert!(rects.iter().all(|r| *r == stage_main(zone())));
        let main = stage_main(zone());
        assert!(main.loc.x > zone().loc.x + zone().size.w / 6, "main area is right of the strip");
        assert!(main.size.h < zone().size.h, "main window floats, it does not fill the zone");
        let cells = stage_cells(zone(), 3);
        assert_eq!(cells.len(), 3);
        for (i, c) in cells.iter().enumerate() {
            assert!(inside(*c, zone()));
            assert!(c.loc.x + c.size.w <= main.loc.x, "previews stay left of the main window");
            for d in &cells[i + 1..] {
                assert!(!overlap(*c, *d));
                assert!(c.loc.y < d.loc.y);
            }
        }
    }

    #[test]
    fn floating_modes_place_nothing() {
        assert!(arrange(WmMode::Stacking, zone(), 3).is_empty());
        assert!(arrange(WmMode::Overview, zone(), 3).is_empty());
    }

    #[test]
    fn overview_cells_fit_and_do_not_overlap() {
        for n in 1..=12 {
            let cells = overview_cells(zone(), n);
            assert_eq!(cells.len(), n);
            for (i, a) in cells.iter().enumerate() {
                assert!(inside(*a, zone()), "{n} #{i} {a:?}");
                for b in &cells[i + 1..] {
                    assert!(!overlap(*a, *b), "{n}: {a:?} vs {b:?}");
                }
            }
        }
    }

    #[test]
    fn fit_keeps_aspect_and_centres() {
        let from = Rectangle::new((100, 100).into(), (800, 400).into());
        let cell = Rectangle::new((0, 0).into(), (200, 200).into());
        let (r, s) = fit(from, cell);
        assert!((s - 0.25).abs() < 1e-9);
        assert_eq!((r.size.w, r.size.h), (200, 100));
        assert_eq!((r.loc.x, r.loc.y), (0, 50));
    }
}
