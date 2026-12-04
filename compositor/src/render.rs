//! Window look: rounded corners for windows that do not draw their own, and
//! the open animation. Shared by the nested (winit) and the real (udev) backend.
//!
//! Smithay's `Space` helper cannot be told to treat one window differently, so
//! the scene is assembled here: layer surfaces and windows in the same order
//! `Space` uses (overlay, top, windows, bottom, background), with every window's
//! toplevel surface drawn through a small rounded-corner shader.

use std::time::{Duration, Instant};

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
        element::{
            AsRenderElements, Element, Id, Kind, RenderElement, UnderlyingStorage,
            memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
            surface::WaylandSurfaceRenderElement,
            utils::{CropRenderElement, RescaleRenderElement},
        },
        gles::{
            element::PixelShaderElement, GlesPixelProgram,
            GlesError, GlesFrame, GlesRenderer, GlesTexProgram, Uniform, UniformName, UniformType,
        },
        utils::{CommitCounter, DamageSet, OpaqueRegions},
        },
    },
    desktop::{Space, Window, layer_map_for_output},
    output::Output,
    reexports::wayland_protocols::xdg::shell::server::xdg_toplevel,
    utils::{Buffer as BufferCoords, Logical, Physical, Point, Rectangle, Scale, Transform},
    wayland::{
        compositor::with_states,
        shell::{wlr_layer::Layer, xdg::XdgToplevelSurfaceData},
    },
};

use crate::shell::window_data;
use crate::titlebar;

const SHADER: &str = r#"#version 100

//_DEFINES_

#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif

precision highp float;
#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif

uniform float alpha;
uniform vec2 size;   // whole window, px
uniform vec2 off;    // this surface's top-left inside the window, px
uniform vec2 esize;  // this surface's size, px
uniform float radius;      // bottom corners
uniform float top_radius;  // top corners
varying vec2 v_coords;

#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

void main() {
    vec4 color = texture2D(tex, v_coords);
#if defined(NO_ALPHA)
    color = vec4(color.rgb, 1.0);
#endif

    // Signed distance to a rounded rectangle, in pixels; 1 px anti-aliased edge.
    vec2 p = off + v_coords * esize - size * 0.5;
    float r = p.y < 0.0 ? top_radius : radius;
    vec2 q = abs(p) - (size * 0.5 - vec2(r));
    float d = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - r;
    float coverage = clamp(0.5 - d, 0.0, 1.0);

    color = color * alpha * coverage;

#if defined(DEBUG_FLAGS)
    if (tint == 1.0)
        color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
#endif

    gl_FragColor = color;
}
"#;

const FRAME_SHADER: &str = r#"
precision mediump float;
uniform float alpha;
uniform vec2 size;
uniform float radius;
uniform vec3 tint_rgb;
varying vec2 v_coords;
void main() {
    vec2 p = (v_coords - vec2(0.5)) * size;
    vec2 q = abs(p) - (size * 0.5 - vec2(radius));
    float d = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - radius;
    float coverage = clamp(0.5 - d, 0.0, 1.0);
    gl_FragColor = vec4(tint_rgb, 1.0) * alpha * coverage;
}
"#;

struct FrameCell(Option<GlesPixelProgram>);

/// The white frame program, compiled once per GL context.
fn frame_program(renderer: &mut GlesRenderer) -> Option<GlesPixelProgram> {
    if let Some(cell) = renderer.egl_context().user_data().get::<FrameCell>() {
        return cell.0.clone();
    }
    let program = renderer
        .compile_custom_pixel_shader(FRAME_SHADER, &[UniformName::new("radius", UniformType::_1f), UniformName::new("tint_rgb", UniformType::_3f)])
        .map_err(|err| tracing::warn!("frame shader failed to compile: {err}"))
        .ok();
    renderer
        .egl_context()
        .user_data()
        .insert_if_missing(|| FrameCell(program.clone()));
    program
}

/// Margin (white, or dark with `appearance.theme=dark`) drawn left, right and below a rounded window (logical px).
pub use titlebar::MARGIN as FRAME_MARGIN;

struct ShaderCell(Option<GlesTexProgram>);

/// The rounding program, compiled once per GL context.
fn rounded_program(renderer: &mut GlesRenderer) -> Option<GlesTexProgram> {
    if let Some(cell) = renderer.egl_context().user_data().get::<ShaderCell>() {
        return cell.0.clone();
    }
    let program = renderer
        .compile_custom_texture_shader(
            SHADER,
            &[
                UniformName::new("size", UniformType::_2f),
                UniformName::new("top_radius", UniformType::_1f),
                UniformName::new("off", UniformType::_2f),
                UniformName::new("esize", UniformType::_2f),
                UniformName::new("radius", UniformType::_1f),
            ],
        )
        .map_err(|err| tracing::warn!("rounded-corner shader failed to compile: {err}"))
        .ok();
    renderer
        .egl_context()
        .user_data()
        .insert_if_missing(|| ShaderCell(program.clone()));
    program
}

/// A window surface drawn with rounded corners (radius 0 draws it unchanged).
pub struct RoundedSurfaceElement {
    inner: WaylandSurfaceRenderElement<GlesRenderer>,
    program: Option<GlesTexProgram>,
    /// Physical pixels.
    radius: f32,
    /// Top corners, physical pixels (0 under a compositor-drawn titlebar).
    top_radius: f32,
    /// The whole window (its geometry, unscaled), so every surface of it
    /// (CSD titlebar, subsurfaces) is cut by the same rounded outline.
    win: Rectangle<i32, Physical>,
    /// Open-animation scale about `center`; 1.0 when idle.
    anim: f32,
    center: Point<i32, Physical>,
}

impl Element for RoundedSurfaceElement {
    fn id(&self) -> &Id {
        self.inner.id()
    }
    fn current_commit(&self) -> CommitCounter {
        self.inner.current_commit()
    }
    fn location(&self, scale: Scale<f64>) -> Point<i32, Physical> {
        self.inner.location(scale)
    }
    fn src(&self) -> Rectangle<f64, BufferCoords> {
        self.inner.src()
    }
    fn transform(&self) -> smithay::utils::Transform {
        self.inner.transform()
    }
    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.inner.geometry(scale)
    }
    fn damage_since(&self, scale: Scale<f64>, commit: Option<CommitCounter>) -> DamageSet<i32, Physical> {
        self.inner.damage_since(scale, commit)
    }
    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        if self.radius > 0.0 || self.top_radius > 0.0 {
            OpaqueRegions::default() // the corners are transparent
        } else {
            self.inner.opaque_regions(scale)
        }
    }
    fn alpha(&self) -> f32 {
        self.inner.alpha()
    }
    fn kind(&self) -> Kind {
        self.inner.kind()
    }
}

impl RenderElement<GlesRenderer> for RoundedSurfaceElement {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        src: Rectangle<f64, BufferCoords>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
        cache: Option<&smithay::utils::user_data::UserDataMap>,
    ) -> Result<(), GlesError> {
        let Some(program) = self.program.clone().filter(|_| self.radius > 0.0 || self.top_radius > 0.0) else {
            return RenderElement::<GlesRenderer>::draw(&self.inner, frame, src, dst, damage, opaque_regions, cache);
        };
        let a = self.anim;
        let (cx, cy) = (self.center.x as f32, self.center.y as f32);
        let wx = cx + (self.win.loc.x as f32 - cx) * a;
        let wy = cy + (self.win.loc.y as f32 - cy) * a;
        let (ww, wh) = (self.win.size.w as f32 * a, self.win.size.h as f32 * a);
        let radius = (self.radius * a).min(ww.min(wh) / 2.0);
        let top_radius = (self.top_radius * a).min(ww.min(wh) / 2.0);
        frame.override_default_tex_program(
            program,
            vec![
                Uniform::new("size", (ww, wh)),
                Uniform::new("off", (dst.loc.x as f32 - wx, dst.loc.y as f32 - wy)),
                Uniform::new("esize", (dst.size.w as f32, dst.size.h as f32)),
                Uniform::new("radius", radius),
                Uniform::new("top_radius", top_radius),
            ],
        );
        let result =
            RenderElement::<GlesRenderer>::draw(&self.inner, frame, src, dst, damage, opaque_regions, cache);
        frame.clear_tex_program_override();
        result
    }

    fn underlying_storage(&self, _renderer: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        // Never scan a rounded window out directly: the corners need the shader.
        if self.radius > 0.0 || self.top_radius > 0.0 { None } else { self.inner.underlying_storage(_renderer) }
    }
}

smithay::backend::renderer::element::render_elements! {
    /// Everything that can appear in a frame, front to back.
    pub SceneElement<=GlesRenderer>;
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
    ZoomedSurface=RescaleRenderElement<WaylandSurfaceRenderElement<GlesRenderer>>,
    Window=RoundedSurfaceElement,
    Animated=RescaleRenderElement<RoundedSurfaceElement>,
    Title=MemoryRenderBufferRenderElement<GlesRenderer>,
    AnimatedTitle=RescaleRenderElement<MemoryRenderBufferRenderElement<GlesRenderer>>,
    Frame=PixelShaderElement,
    AnimatedFrame=RescaleRenderElement<PixelShaderElement>,
    CropWindow=CropRenderElement<RescaleRenderElement<RoundedSurfaceElement>>,
    CropTitle=CropRenderElement<RescaleRenderElement<MemoryRenderBufferRenderElement<GlesRenderer>>>,
    CropFrame=CropRenderElement<RescaleRenderElement<PixelShaderElement>>,
}

/// Apps that draw their own rounded frame (Althyn's own, e.g. Settings): the
/// compositor leaves their corners alone.
pub fn is_self_decorated(app_id: &str) -> bool {
    let id = app_id.to_ascii_lowercase();
    id.starts_with("vamora-") || id.starts_with("althyn-") || id.starts_with("service.vamora.")
        || id.starts_with("app.vamora.")
}

pub const OPEN_ANIMATION: Duration = Duration::from_millis(220);

/// 0 → 1 over [`OPEN_ANIMATION`], ease-out.
pub fn open_progress(opened_at: Option<Instant>, now: Instant) -> f32 {
    progress_over(opened_at, now, OPEN_ANIMATION, 3)
}

/// ALTHYN_ANIM_SLOW=<n> stretches every window animation n times (for
/// stepping through it frame by frame when testing).
pub fn stretch(d: Duration) -> Duration {
    static F: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    let f = *F.get_or_init(|| std::env::var("ALTHYN_ANIM_SLOW").ok().and_then(|v| v.parse().ok()).filter(|v: &f32| *v >= 1.0).unwrap_or(1.0));
    d.mul_f32(f)
}

/// How long a window launched from an icon takes to grow out of it.
pub const LAUNCH_ANIMATION: Duration = Duration::from_millis(700);

/// Progress of a window's launch animation (spring), 1.0 when done.
pub fn launch_progress(opened_at: Option<Instant>, now: Instant) -> f32 {
    let u = progress_over(opened_at, now, LAUNCH_ANIMATION, 1);
    // progress_over is eased; recover linear time for the spring
    let t = opened_at.map_or(1.0, |o| now.saturating_duration_since(o).as_secs_f32() / stretch(LAUNCH_ANIMATION).as_secs_f32());
    if u >= 1.0 { 1.0 } else { spring(t) }
}

/// Damped spring 0 → 1 (a little overshoot), `u` in 0..=1 over the launch animation.
pub fn spring(u: f32) -> f32 {
    if u >= 1.0 {
        return 1.0;
    }
    // Fitted to a reference launcher's card growth (docs/ANIMATIONS.md): 3.7 px rmse of 380 px.
    let (zeta, omega) = (0.80f32, 14.0f32);
    let t = u.max(0.0) * LAUNCH_ANIMATION.as_secs_f32();
    let wd = omega * (1.0 - zeta * zeta).sqrt();
    1.0 - (-zeta * omega * t).exp() * ((wd * t).cos() + zeta * omega / wd * (wd * t).sin())
}

/// 0 → 1 over `dur`, ease-out with the given power (3 = cubic, 4 = quartic).
pub fn progress_over(opened_at: Option<Instant>, now: Instant, dur: Duration, power: i32) -> f32 {
    let Some(start) = opened_at else { return 1.0 };
    let t = now.saturating_duration_since(start).as_secs_f32() / stretch(dur).as_secs_f32();
    if t >= 1.0 { 1.0 } else { 1.0 - (1.0 - t.max(0.0)).powi(power) }
}

/// Clients lay out their own titlebar buttons/text for square corners; past
/// this radius the rounding starts eating them, so it is capped for them.
const MAX_CLIENT_RADIUS: u32 = 18;

/// Window starts at this fraction of its size and grows to 1.
const OPEN_FROM_SCALE: f64 = 0.94;

pub(crate) fn app_id(window: &Window) -> String {
    window
        .toplevel()
        .and_then(|t| {
            with_states(t.wl_surface(), |states| {
                states
                    .data_map
                    .get::<XdgToplevelSurfaceData>()
                    .and_then(|d| d.lock().unwrap().app_id.clone())
            })
        })
        .unwrap_or_default()
}

pub fn is_expanded(window: &Window) -> bool {
    window.toplevel().is_some_and(|t| {
        t.with_pending_state(|s| {
            s.states.contains(xdg_toplevel::State::Maximized) || s.states.contains(xdg_toplevel::State::Fullscreen)
        })
    })
}

/// Layer surfaces and windows of one output, front to back.
pub fn scene_elements(
    renderer: &mut GlesRenderer,
    space: &Space<Window>,
    output: &Output,
    corner_radius: u32,
    animations: bool,
    dark: bool,
) -> Vec<SceneElement> {
    let Some(output_geo) = space.output_geometry(output) else {
        return Vec::new();
    };
    let scale = Scale::from(output.current_scale().fractional_scale());
    let program = rounded_program(renderer);
    let frame_prog = frame_program(renderer);
    crate::launch::tick();
    let now = crate::launch::clock();
    let mut out: Vec<SceneElement> = Vec::new();

    let layer_map = layer_map_for_output(output);
    // A maximized or fullscreen app on top hides the dock: its icons are
    // "inside" the app (the open animation grew out of them).
    let hide_dock = space.elements().next_back().is_some_and(|w| {
        (is_expanded(w) && open_progress(window_data(w).borrow().opened_at, now) >= 1.0)
            // Althyn's own full-screen popups (power menu, ...) never sit under the dock.
            || { let id = app_id(w).to_ascii_lowercase(); id.starts_with("althyn-") || id.starts_with("service.vamora.althyn") }
    });
    // The screen behind an app that is opening or closing reacts: the home
    // screen zooms towards you, fades and dims, like iOS. 1.0 = fully "under"
    // an app; a floating window only pulses it.
    let react = if animations {
        let mut r = 0.0f32;
        for w in space.elements() {
            let d = window_data(w).borrow();
            if d.open_from.is_none() {
                continue;
            }
            let p = launch_progress(d.opened_at, now).min(1.0);
            // Only a maximized app sits "over" the home screen; a floating
            // window leaves it alone.
            r = r.max(if is_expanded(w) { p } else { 0.0 });
        }
        crate::launch::CLOSING.with(|c| {
            for cl in c.borrow().iter() {
                let t = (now.saturating_duration_since(cl.at).as_secs_f32() / stretch(crate::launch::CLOSE_ANIMATION).as_secs_f32()).clamp(0.0, 1.0);
                let tf = (t / crate::launch::CLOSE_FOLD).min(1.0);
                let e = tf * tf * (3.0 - 2.0 * tf);
                r = r.max(if cl.expanded { 1.0 - e } else { 0.0 });
            }
        });
        r.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let centre: Point<i32, Physical> = (
        (output_geo.size.w as f64 * scale.x / 2.0).round() as i32,
        (output_geo.size.h as f64 * scale.y / 2.0).round() as i32,
    )
        .into();
    let layers = |renderer: &mut GlesRenderer, which: Layer, out: &mut Vec<SceneElement>| {
        let (zoom, layer_alpha) = if which == Layer::Bottom && react > 0.0 {
            (1.0 + 0.12 * react as f64, 1.0 - 0.45 * react)
        } else {
            (1.0, 1.0)
        };
        for layer in layer_map.layers_on(which).rev() {
            if hide_dock && layer.namespace() == "althyn-dock" {
                continue;
            }
            let Some(geo) = layer_map.layer_geometry(layer) else { continue };
            out.extend(
                layer
                    .render_elements::<WaylandSurfaceRenderElement<GlesRenderer>>(
                        renderer,
                        geo.loc.to_physical_precise_round(scale),
                        scale,
                        layer_alpha,
                    )
                    .into_iter()
                    .map(|el| {
                        if zoom != 1.0 {
                            SceneElement::ZoomedSurface(RescaleRenderElement::from_element(el, centre, zoom))
                        } else {
                            SceneElement::Surface(el)
                        }
                    }),
            );
        }
    };

    // Notification toasts sit above everything else.
    {
        let zone_rel = layer_map.non_exclusive_zone();
        let mut toasts = crate::notify::TOASTS.lock().unwrap();
        for (i, toast) in toasts.iter_mut().enumerate() {
            let p = open_progress(Some(toast.shown_at), now);
            let mut rect = crate::notify::toast_rect(zone_rel, i);
            rect.loc.x += ((1.0 - p) * 36.0) as i32;
            let key = crate::notify::TextKey {
                app: toast.n.app.clone(),
                summary: toast.n.summary.clone(),
                body: toast.n.body.clone(),
                icon: toast.n.icon.clone(),
                image: toast.n.image.clone(),
                scale: scale.x.ceil().max(1.0) as i32,
                dark,
            };
            if toast.buf.as_ref().is_none_or(|(k, _)| *k != key) {
                let bytes = crate::notify::rasterize(&key);
                let buf = MemoryRenderBuffer::from_slice(
                    &bytes,
                    Fourcc::Argb8888,
                    (crate::notify::TOAST_W * key.scale, crate::notify::TOAST_H * key.scale),
                    key.scale,
                    Transform::Normal,
                    None,
                );
                toast.buf = Some((key, buf));
            }
            if let Some((_, buf)) = toast.buf.as_ref()
                && let Ok(el) = MemoryRenderBufferRenderElement::from_buffer(
                    renderer,
                    rect.loc.to_f64().to_physical(scale),
                    buf,
                    Some(p),
                    None,
                    None,
                    Kind::Unspecified,
                )
            {
                out.push(SceneElement::Title(el));
            }
            if let Some(fp) = frame_prog.clone() {
                let tint = if dark { (0.15f32, 0.15f32, 0.17f32) } else { (1.0f32, 1.0f32, 1.0f32) };
                out.push(SceneElement::Frame(PixelShaderElement::new(
                    fp,
                    rect,
                    None,
                    p,
                    vec![Uniform::new("radius", 18.0 * scale.x as f32), Uniform::new("tint_rgb", tint)],
                    Kind::Unspecified,
                )));
            }
        }
    }

    layers(renderer, Layer::Overlay, &mut out);
    let top_insert = out.len();
    let mut front: Vec<Vec<SceneElement>> = Vec::new();
    layers(renderer, Layer::Top, &mut out);

    for window in space.elements().rev() {
        let Some(loc) = space.element_location(window) else { continue };
        let mut bbox = window.bbox();
        bbox.loc += loc - window.geometry().loc;
        if !output_geo.overlaps(bbox) {
            continue;
        }
        let render_loc: Point<i32, Logical> = loc - window.geometry().loc - output_geo.loc;
        let iter_start = out.len();

        let (opened_at, hint) = {
            let d = window_data(window).borrow();
            (d.opened_at, d.open_from.clone())
        };
        let progress = if !animations {
            1.0
        } else if hint.is_some() {
            launch_progress(opened_at, now)
        } else {
            open_progress(opened_at, now)
        };
        // Windows grown from an icon fade in quickly; the rest fade with the grow.
        let alpha = if hint.is_some() { 1.0 } else { progress };
        let ssd = titlebar::is_ssd(window);
        let maximized = titlebar::is_maximized(window);
        if hint.is_some() {
            let mut r = Rectangle::new(loc, window.geometry().size);
            if ssd {
                r.loc.y -= titlebar::HEIGHT;
                r.size.h += titlebar::HEIGHT;
            }
            // (a closing client unmaps first, leaving an empty size)
            if r.size.w > 40 && r.size.h > 40 {
                window_data(window).borrow_mut().last_rect = Some(r);
            }
        }
        let rounded = corner_radius > 0 && !is_expanded(window) && !is_self_decorated(&app_id(window));
        let outer_logical = corner_radius.min(MAX_CLIENT_RADIUS) as f32;
        let px = scale.x as f32;
        // Under a compositor titlebar the client is flat on top and concentric
        // with the frame at the bottom; otherwise it is rounded all around.
        let (radius, top_radius) = if ssd && !maximized {
            (if rounded { (outer_logical - FRAME_MARGIN as f32).max(0.0) * px } else { 0.0 }, 0.0)
        } else if ssd {
            (0.0, 0.0)
        } else if rounded {
            (outer_logical * px, outer_logical * px)
        } else {
            (0.0, 0.0)
        };

        let elements = window.render_elements::<WaylandSurfaceRenderElement<GlesRenderer>>(
            renderer,
            render_loc.to_physical_precise_round(scale),
            scale,
            alpha,
        );
        let origin: Point<i32, Physical> = (loc - output_geo.loc).to_physical_precise_round(scale);
        let size: smithay::utils::Size<i32, Physical> = window.geometry().size.to_physical_precise_round(scale);
        let center = Point::<i32, Physical>::from((origin.x + size.w / 2, origin.y + size.h / 2));
        // Where the grow is anchored, and how far along it is. Default: about
        // the window's centre. From an icon: scale and centre both travel from
        // the icon to the window, so the anchor is solved from
        // centre' = anchor + (centre - anchor) * s.
        let mut icon_radius: Option<f32> = None;
        let mut visual_tl: Option<(f64, f64)> = None;
        let mut launch_s0 = 0.0f64;
        let (anim_origin, s) = match hint.as_ref().map(|h| (h.rect, h.radius)) {
            Some((icon, ir)) if progress < 1.0 => {
                let p = progress as f64;
                let (sx, sy) = (scale.x, scale.y);
                let ic = (
                    ((icon.loc.x - output_geo.loc.x) as f64 + icon.size.w as f64 / 2.0) * sx,
                    ((icon.loc.y - output_geo.loc.y) as f64 + icon.size.h as f64 / 2.0) * sy,
                );
                let c = (center.x as f64, center.y as f64);
                let s0 = (icon.size.w as f64 * sx / size.w.max(1) as f64).clamp(0.03, 0.9);
                let s = s0 + (1.0 - s0) * p;
                let d = (ic.0 + (c.0 - ic.0) * p, ic.1 + (c.1 - ic.1) * p);
                let o = if 1.0 - s < 1e-3 { c } else { ((d.0 - c.0 * s) / (1.0 - s), (d.1 - c.1 * s) / (1.0 - s)) };
                icon_radius = Some(ir * px);
                visual_tl = Some((d.0 - size.w as f64 * s / 2.0, d.1 - size.h as f64 * s / 2.0));
                launch_s0 = s0;
                (Point::<i32, Physical>::from((o.0.round() as i32, o.1.round() as i32)), s)
            }
            _ => (center, OPEN_FROM_SCALE + (1.0 - OPEN_FROM_SCALE) * progress as f64),
        };
        // Corners go from the icon's radius to the window's. The mask radius is
        // scaled by the grow, so it is divided back out here.
        let lerp = |a: f32, b: f32| a + (b - a) * progress;
        let (radius, top_radius, frame_radius) = match icon_radius {
            Some(ir) if is_expanded(window) => {
                // Maximized: the corners keep growing with the window (like the
                // icon's, scaled up) up to a phone-like cap, then flatten at the end.
                // iOS keeps the radius near the icon's and only grows it gently
                // (about 1.8x by the end) while the card gets several times wider.
                let g = (progress / 0.85).clamp(0.0, 1.0);
                let g = g * g * (3.0 - 2.0 * g);
                let k = ((progress - 0.9) / 0.1).clamp(0.0, 1.0);
                let k = k * k * (3.0 - 2.0 * k);
                let _ = g;
                // The Vamify radius is a fraction of the icon's size; keep that
                // fraction for the card as it grows, so the corners grow smoothly
                // with it (to a phone-like cap) instead of jumping.
                let side0 = hint.as_ref().map_or(1.0, |h| h.rect.size.w.min(h.rect.size.h) as f32 * px).max(1.0);
                let q = (progress / 0.4).clamp(0.0, 1.0);
                let q = q * q * (3.0 - 2.0 * q);
                let vmin = size.w.min(size.h) as f32 * s as f32;
                let side_c = side0 + (vmin - side0) * q;
                let v = (ir / (side0 / 2.0) * side_c / 2.0).min(48.0 * px).max(ir) * (1.0 - k);
                (v / s as f32, v / s as f32, Some(v))
            }
            Some(ir) => (lerp(ir, radius) / s as f32, lerp(ir, top_radius) / s as f32, Some(lerp(ir, outer_logical * px))),
            None => (radius, top_radius, None),
        };
        // while the icon's colour covers the window, the titlebar and frame
        // (square corners) stay hidden and fade in with the content
        let reveal: f32 = if icon_radius.is_some() {
            let pr = (s - launch_s0) / (1.0 - launch_s0).max(1e-3);
            // a maximized app's titlebar belongs to the window: it only shows
            // once the rounded card is almost full size
            let (from, span) = if is_expanded(window) { (0.85, 0.15) } else { (0.3, 0.6) };
            ((pr - from) / span).clamp(0.0, 1.0) as f32
        } else {
            1.0
        };
        let window_start = out.len();
        for inner in elements {
            let element = RoundedSurfaceElement {
                inner,
                program: program.clone(),
                radius,
                top_radius,
                win: Rectangle::new(origin, size),
                anim: if progress < 1.0 { s as f32 } else { 1.0 },
                center: anim_origin,
            };
            if progress < 1.0 {
                out.push(SceneElement::Animated(RescaleRenderElement::from_element(element, anim_origin, s)));
            } else {
                out.push(SceneElement::Window(element));
            }
        }
        if ssd {
            let strip = titlebar::strip_rect(window, loc);
            let rel = strip.loc - output_geo.loc;
            // text + buttons
            let key = titlebar::Key {
                title: titlebar::title_of(window),
                width: strip.size.w,
                scale: scale.x.ceil().max(1.0) as i32,
                dark,
                active: titlebar::is_active(window),
                maximized,
            };
            {
                let mut data = window_data(window).borrow_mut();
                if data.title.as_ref().is_none_or(|(k, _)| *k != key) {
                    let bytes = titlebar::rasterize(&key);
                    let buf = MemoryRenderBuffer::from_slice(
                        &bytes,
                        Fourcc::Argb8888,
                        (key.width * key.scale, titlebar::HEIGHT * key.scale),
                        key.scale,
                        Transform::Normal,
                        None,
                    );
                    data.title = Some((key, buf));
                }
                if let Some((_, buf)) = data.title.as_ref()
                    && let Ok(el) = MemoryRenderBufferRenderElement::from_buffer(
                        renderer,
                        rel.to_f64().to_physical(scale),
                        buf,
                        Some(alpha * reveal),
                        None,
                        None,
                        Kind::Unspecified,
                    )
                {
                    if progress < 1.0 {
                        // inserted before this window's surfaces: front to back
                        out.insert(window_start, SceneElement::AnimatedTitle(RescaleRenderElement::from_element(el, anim_origin, s)));
                    } else {
                        out.insert(window_start, SceneElement::Title(el));
                    }
                }
            }
            // the colour behind it: titlebar, and the margin around the client
            if let Some(fp) = frame_prog.clone() {
                let gs = window.geometry().size;
                let (area, r): (Rectangle<i32, Logical>, f32) = if maximized {
                    (Rectangle::new(rel, (gs.w, titlebar::HEIGHT).into()), 0.0)
                } else {
                    (
                        Rectangle::new(rel, (gs.w + 2 * FRAME_MARGIN, gs.h + titlebar::HEIGHT + FRAME_MARGIN).into()),
                        if rounded { outer_logical } else { 0.0 },
                    )
                };
                let el = PixelShaderElement::new(
                    fp,
                    area,
                    None,
                    alpha * reveal,
                    vec![
                        Uniform::new("radius", frame_radius.map_or(r * px, |f| if maximized { 0.0 } else { f })),
                        Uniform::new("tint_rgb", if dark { (0.12f32, 0.12f32, 0.135f32) } else { (1.0f32, 1.0f32, 1.0f32) }),
                    ],
                    Kind::Unspecified,
                );
                if progress < 1.0 {
                    out.push(SceneElement::AnimatedFrame(RescaleRenderElement::from_element(el, anim_origin, s)));
                } else {
                    out.push(SceneElement::Frame(el));
                }
            }
        }
        if progress < 1.0
            && let Some(h) = hint.as_ref()
        {
            // The icon itself: stretched over the window and fading out as the
            // window's content takes over.
            // The window starts out as the icon's background colour (its
            // .desktop BGColor) and the app's content takes over from there.
            // the compositor titlebar grows with the window, above it
            let tb = if ssd { titlebar::HEIGHT as f64 * scale.y * s } else { 0.0 };
            let mut crop_area: Option<Rectangle<i32, Logical>> = None;
            if let (Some(fp), Some((tx, ty))) = (frame_prog.clone(), visual_tl.map(|(x, y)| (x, y - tb))) {
                let f = (((s - launch_s0) / (1.0 - launch_s0).max(1e-3) - 0.3) / 0.6).clamp(0.0, 1.0);
                let fill_alpha = (1.0 - f * f * (3.0 - 2.0 * f)) as f32;
                // the margin around the client is part of the window
                let m = if ssd && !maximized { FRAME_MARGIN as f64 * scale.x * s } else { 0.0 };
                let area = Rectangle::<i32, Logical>::new(
                    (((tx - m) / scale.x).round() as i32, (ty / scale.y).round() as i32).into(),
                    (
                        ((size.w as f64 * s + 2.0 * m) / scale.x).round().max(1.0) as i32,
                        ((size.h as f64 * s + tb + m) / scale.y).round().max(1.0) as i32,
                    )
                        .into(),
                );
                // iOS: the card starts as the icon's own square and only then
                // takes the window's shape; the window's content is cut to it.
                let q = (progress / 0.4).clamp(0.0, 1.0);
                let q = q * q * (3.0 - 2.0 * q);
                let ia = Rectangle::<i32, Logical>::new((h.rect.loc - output_geo.loc).into(), h.rect.size);
                let mix = |a: i32, b: i32| (a as f32 + (b - a) as f32 * q).round() as i32;
                let area = Rectangle::<i32, Logical>::new(
                    (mix(ia.loc.x, area.loc.x), mix(ia.loc.y, area.loc.y)).into(),
                    (mix(ia.size.w, area.size.w).max(1), mix(ia.size.h, area.size.h).max(1)).into(),
                );
                crop_area = Some(area);
                if fill_alpha > 0.0 {
                    out.insert(
                        iter_start,
                        SceneElement::Frame(PixelShaderElement::new(
                            fp,
                            area,
                            None,
                            fill_alpha,
                            vec![
                                Uniform::new("radius", frame_radius.unwrap_or(0.0)),
                                Uniform::new("tint_rgb", (h.bg[0], h.bg[1], h.bg[2])),
                            ],
                            Kind::Unspecified,
                        )),
                    );
                }
            }
            if let (Some(buf), Some((tx, ty))) = (h.icon.as_ref(), visual_tl.map(|(x, y)| (x, y - tb))) {
                // iOS keeps the icon square at the window's width, top-aligned,
                // and fades it as the window grows past a bit under half size.
                let f = ((s - launch_s0) / (1.0 - launch_s0).max(1e-3) / 0.4).clamp(0.0, 1.0);
                let icon_alpha = (1.0 - f * f * (3.0 - 2.0 * f)) as f32;
                let (tx, ty, vw, vh) = match crop_area {
                    Some(a) => (a.loc.x as f64 * scale.x, a.loc.y as f64 * scale.y, a.size.w as f64 * scale.x, a.size.h as f64 * scale.y),
                    None => (tx, ty, size.w as f64 * s, size.h as f64 * s + tb),
                };
                let side = vw.min(vh);
                let dst = smithay::utils::Size::<i32, Logical>::from((
                    (side / scale.x).round().max(1.0) as i32,
                    (side / scale.y).round().max(1.0) as i32,
                ));
                if icon_alpha > 0.0
                    && let Ok(el) = MemoryRenderBufferRenderElement::from_buffer(
                        renderer,
                        Point::<f64, Physical>::from((tx + (vw - side) / 2.0, ty)),
                        buf,
                        Some(icon_alpha),
                        Some(Rectangle::from_size(h.icon_px.into())),
                        Some(dst),
                        Kind::Unspecified,
                    )
                {
                    out.insert(iter_start, SceneElement::Title(el));
                }
            }
            let seg: Vec<SceneElement> = out.drain(iter_start..).collect();
            let seg: Vec<SceneElement> = if let Some(a) = crop_area {
                let cr = a.to_physical_precise_round(scale);
                seg.into_iter()
                    .filter_map(|e| match e {
                        SceneElement::Animated(_) if progress < 0.38 => None,
                        SceneElement::Animated(x) => CropRenderElement::from_element(x, scale, cr).map(SceneElement::CropWindow),
                        SceneElement::AnimatedTitle(x) => CropRenderElement::from_element(x, scale, cr).map(SceneElement::CropTitle),
                        SceneElement::AnimatedFrame(x) => CropRenderElement::from_element(x, scale, cr).map(SceneElement::CropFrame),
                        other => Some(other),
                    })
                    .collect()
            } else {
                seg
            };
            front.push(seg);
        }
    }

    // Windows that just closed fold back into their icon.
    crate::launch::CLOSING.with(|c| {
        let mut list = c.borrow_mut();
        if !animations {
            list.clear();
        }
        list.retain(|x| now.saturating_duration_since(x.at) < stretch(crate::launch::CLOSE_ANIMATION));
        for cl in list.iter() {
            let t = now.saturating_duration_since(cl.at).as_secs_f32() / stretch(crate::launch::CLOSE_ANIMATION).as_secs_f32();
            let tf = (t / crate::launch::CLOSE_FOLD).min(1.0);
            let e = tf * tf * (3.0 - 2.0 * tf);
            let hold = if cl.hint.fade { 1.0 - tf } else if t > 0.8 { 1.0 - (t - 0.8) / 0.2 } else { 1.0 };
            let lerp = |a: f32, b: f32| a + (b - a) * e;
            let from = cl.rect;
            let to = cl.hint.rect;
            let rect = Rectangle::<i32, Logical>::new(
                (
                    lerp(from.loc.x as f32, to.loc.x as f32).round() as i32 - output_geo.loc.x,
                    lerp(from.loc.y as f32, to.loc.y as f32).round() as i32 - output_geo.loc.y,
                )
                    .into(),
                (
                    lerp(from.size.w as f32, to.size.w as f32).round().max(1.0) as i32,
                    lerp(from.size.h as f32, to.size.h as f32).round().max(1.0) as i32,
                )
                    .into(),
            );
            let mut seg: Vec<SceneElement> = Vec::new();
            let icon_alpha = ((e - 0.25) / 0.6).clamp(0.0, 1.0) * hold.clamp(0.0, 1.0);
            if let Some(buf) = cl.hint.icon.as_ref()
                && icon_alpha > 0.0
                && let Ok(el) = MemoryRenderBufferRenderElement::from_buffer(
                    renderer,
                    (rect.loc.to_f64() + smithay::utils::Point::<f64, Logical>::from(((rect.size.w - rect.size.w.min(rect.size.h)) as f64 / 2.0, 0.0))).to_physical(scale),
                    buf,
                    Some(icon_alpha),
                    Some(Rectangle::from_size(cl.hint.icon_px.into())),
                    Some((rect.size.w.min(rect.size.h), rect.size.w.min(rect.size.h)).into()),
                    Kind::Unspecified,
                )
            {
                seg.push(SceneElement::Title(el));
            }
            if let Some(fp) = frame_prog.clone() {
                let tint = (cl.hint.bg[0], cl.hint.bg[1], cl.hint.bg[2]);
                let radius = if cl.expanded {
                    let ir = cl.hint.radius * scale.x as f32;
                    let a = (e / 0.15).clamp(0.0, 1.0);
                    let ir_side = (cl.hint.rect.size.w.min(cl.hint.rect.size.h) as f32 * scale.x as f32).max(1.0);
                    let side = rect.size.w.min(rect.size.h) as f32;
                    (ir / (ir_side / 2.0) * side / 2.0).min(48.0 * scale.x as f32).max(ir) * a * a * (3.0 - 2.0 * a)
                } else {
                    lerp(cl.corner, cl.hint.radius) * scale.x as f32
                };
                seg.push(SceneElement::Frame(PixelShaderElement::new(
                    fp,
                    rect,
                    None,
                    (1.0 - (e - 0.75) / 0.25).clamp(0.0, 1.0) * hold.clamp(0.0, 1.0),
                    vec![Uniform::new("radius", radius), Uniform::new("tint_rgb", tint)],
                    Kind::Unspecified,
                )));
            }
            front.insert(0, seg);
        }
    });

    // Windows growing out of an icon are drawn above the dock and home screen
    // so they cover the icon they came from.
    let mut insert = top_insert;
    for seg in front {
        let n = seg.len();
        out.splice(insert..insert, seg);
        insert += n;
    }

    if react > 0.0
        && let Some(fp) = frame_prog.clone()
    {
        out.push(SceneElement::Frame(PixelShaderElement::new(
            fp,
            Rectangle::new((0, 0).into(), output_geo.size),
            None,
            0.28 * react,
            vec![Uniform::new("radius", 0.0f32), Uniform::new("tint_rgb", (0.0f32, 0.0f32, 0.0f32))],
            Kind::Unspecified,
        )));
    }
    layers(renderer, Layer::Bottom, &mut out);
    layers(renderer, Layer::Background, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_apps_are_self_decorated() {
        assert!(is_self_decorated("vamora-settings"));
        assert!(is_self_decorated("Althyn-Setup"));
        assert!(is_self_decorated("app.vamora.music"));
        assert!(!is_self_decorated("org.gnome.Calculator"));
        assert!(!is_self_decorated(""));
    }

    #[test]
    fn open_animation_runs_from_0_to_1() {
        let t0 = Instant::now();
        assert_eq!(open_progress(None, t0), 1.0);
        assert!(open_progress(Some(t0), t0) < 0.01);
        let mid = open_progress(Some(t0), t0 + OPEN_ANIMATION / 2);
        assert!(mid > 0.5 && mid < 1.0); // ease-out: more than half done at half time
        assert_eq!(open_progress(Some(t0), t0 + OPEN_ANIMATION * 2), 1.0);
    }
}
