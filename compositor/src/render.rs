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
    utils::{Buffer as BufferCoords, Logical, Physical, Point, Rectangle, Scale, Transform},
    wayland::{
        compositor::with_states,
        shell::{wlr_layer::Layer, xdg::XdgToplevelSurfaceData},
    },
};

use crate::shell::{LAYOUT_ANIMATION, outer_rect, window_data};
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
uniform vec4 radii;        // corners: top-left, top-right, bottom-left, bottom-right (px)
uniform float stroke;      // outline width (px), 0 = none
uniform vec4 stroke_rgba;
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
    float r = p.y < 0.0 ? (p.x < 0.0 ? radii.x : radii.y) : (p.x < 0.0 ? radii.z : radii.w);
    vec2 q = abs(p) - (size * 0.5 - vec2(r));
    float d = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - r;
    float coverage = clamp(0.5 - d, 0.0, 1.0);

    // outline: the band just inside the edge
    float ring = stroke > 0.0 ? clamp(d + stroke + 0.5, 0.0, 1.0) * stroke_rgba.a : 0.0;
    color = vec4(mix(color.rgb, stroke_rgba.rgb * color.a, ring), max(color.a, ring * color.a));
    color = color * alpha * coverage;

#if defined(DEBUG_FLAGS)
    if (tint == 1.0)
        color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
#endif

    gl_FragColor = color;
}
"#;

const PILL_SHADER: &str = r#"
//_DEFINES_
#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif
uniform float alpha;
uniform vec4 uv;    // the sampled row: origin and size in texture coordinates
uniform vec2 size;  // pill size in px
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif
varying vec2 v_coords;
void main() {
    vec3 under = texture2D(tex, vec2(v_coords.x, uv.y + uv.w * 0.5)).rgb;
    float light = step(0.5, dot(under, vec3(0.299, 0.587, 0.114)));
    vec2 p = ((v_coords - uv.xy) / uv.zw - 0.5) * size;
    float r = size.y * 0.5;
    float d = length(vec2(max(abs(p.x) - (size.x * 0.5 - r), 0.0), p.y)) - r;
    float a = clamp(0.5 - d, 0.0, 1.0) * mix(0.75, 0.55, light) * alpha;
    gl_FragColor = vec4(vec3(1.0 - light) * a, a);
}
"#;

struct PillCell(Option<GlesTexProgram>);

fn pill_program(renderer: &mut GlesRenderer) -> Option<GlesTexProgram> {
    if let Some(cell) = renderer.egl_context().user_data().get::<PillCell>() {
        return cell.0.clone();
    }
    let program = renderer
        .compile_custom_texture_shader(PILL_SHADER, &[
            UniformName::new("uv", UniformType::_4f),
            UniformName::new("size", UniformType::_2f),
        ])
        .map_err(|err| tracing::warn!("pill shader failed to compile: {err}"))
        .ok();
    renderer.egl_context().user_data().insert_if_missing(|| PillCell(program.clone()));
    program
}

const FRAME_SHADER: &str = r#"
precision mediump float;
uniform float alpha;
uniform vec2 size;
uniform float radius;      // all corners
uniform vec4 radii;        // plus this much per corner: top-left, top-right, bottom-left, bottom-right
uniform float stroke;      // outline width (px), 0 = none
uniform vec4 stroke_rgba;
uniform vec3 tint_rgb;
uniform float blur;        // > 0: a soft shadow of the rounded box inset by `blur`, instead of a solid fill
uniform float hole;        // > 0: only an outline of this width OUTSIDE a rounded box inset by `hole`
varying vec2 v_coords;
void main() {
    vec2 p = (v_coords - vec2(0.5)) * size;
    if (hole > 0.0) {
        float ro = radius + (p.y < 0.0 ? (p.x < 0.0 ? radii.x : radii.y) : (p.x < 0.0 ? radii.z : radii.w));
        vec2 qo = abs(p) - ((size - vec2(2.0 * hole)) * 0.5 - vec2(ro));
        float dout = length(max(qo, vec2(0.0))) + min(max(qo.x, qo.y), 0.0) - ro;
        float band = clamp(dout + 0.5, 0.0, 1.0) * clamp(hole - dout + 0.5, 0.0, 1.0);
        gl_FragColor = vec4(stroke_rgba.rgb, 1.0) * stroke_rgba.a * alpha * band;
        return;
    }
    if (blur > 0.0) {
        vec2 q = abs(p) - (size * 0.5 - vec2(blur + radius));
        float d = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - radius;
        float a = 1.0 - smoothstep(-blur * 0.6, blur, d);
        gl_FragColor = vec4(tint_rgb, 1.0) * alpha * a * a;
        return;
    }
    float r = radius + (p.y < 0.0 ? (p.x < 0.0 ? radii.x : radii.y) : (p.x < 0.0 ? radii.z : radii.w));
    vec2 q = abs(p) - (size * 0.5 - vec2(r));
    float d = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - r;
    float coverage = clamp(0.5 - d, 0.0, 1.0);
    float ring = stroke > 0.0 ? clamp(d + stroke + 0.5, 0.0, 1.0) * stroke_rgba.a : 0.0;
    gl_FragColor = vec4(mix(tint_rgb, stroke_rgba.rgb, ring), 1.0) * alpha * coverage;
}
"#;

/// Every uniform of the frame shader, always all of them: GL keeps the last value of
/// a uniform that is not set, so one element's outline must not leak into the next.
fn frame_uniforms(radius: f32, tint: (f32, f32, f32)) -> Vec<Uniform<'static>> {
    frame_uniforms_full(radius, tint, [0.0; 4], 0.0, [0.0; 4])
}

pub(crate) fn frame_uniforms_full(radius: f32, tint: (f32, f32, f32), radii: [f32; 4], stroke: f32, rgba: [f32; 4]) -> Vec<Uniform<'static>> {
    frame_uniforms_blur(radius, tint, radii, stroke, rgba, 0.0)
}

fn frame_uniforms_blur(radius: f32, tint: (f32, f32, f32), radii: [f32; 4], stroke: f32, rgba: [f32; 4], blur: f32) -> Vec<Uniform<'static>> {
    vec![
        Uniform::new("blur", blur),
        Uniform::new("hole", 0.0f32),
        Uniform::new("radius", radius),
        Uniform::new("tint_rgb", tint),
        Uniform::new("radii", (radii[0], radii[1], radii[2], radii[3])),
        Uniform::new("stroke", stroke),
        Uniform::new("stroke_rgba", (rgba[0], rgba[1], rgba[2], rgba[3])),
    ]
}

/// Frame-shader uniforms for an outline drawn outside a box (see `hole` in the shader).
fn outline_uniforms(radius: f32, hole: f32, rgba: [f32; 4]) -> Vec<Uniform<'static>> {
    let mut u = frame_uniforms_blur(radius, (0.0, 0.0, 0.0), [0.0; 4], 0.0, rgba, 0.0);
    u[1] = Uniform::new("hole", hole);
    u
}

/// What the window manager settings ask of the picture (see `config.rs`).
pub struct WmLook {
    /// Corner radii, logical px: top-left, top-right, bottom-left, bottom-right.
    pub radii: [u32; 4],
    /// Outline: width (logical px) and RGBA.
    pub stroke: Option<(u32, [u8; 4])>,
    pub animations: bool,
    pub dark: bool,
    /// Monocle: only the top window is drawn.
    pub only_top: bool,
    pub monocle: bool,
    /// Free floating layout: windows get a resize handle.
    pub floating: bool,
    /// Master-stack and overview: windows cast a soft shadow.
    pub shadows: bool,
    /// 0 = windows where they are, 1 = overview thumbnails.
    pub overview_t: f32,
    /// Recents layout, its scroll, and a swipe-up in progress.
    pub view_state: (bool, usize, Option<(f64, f64)>),
    /// Recents: the row's sideways offset (px) and a card moved up (focus_seq, px).
    pub recents_pan: f64,
    pub recents_card: Option<(u64, f64)>,
    /// The navigation bar is up (monocle).
    pub nav: bool,
    pub icon_radius: u32,
    /// Locked or screen off (`Some(true)`): only the lock screen is drawn.
    pub hidden: Option<bool>,
}

impl WmLook {
    pub fn new(config: &crate::config::Config, overview: &crate::shell::Overview, layout_mode: crate::config::WmMode) -> Self {
        let overview_t = overview.progress(crate::launch::clock(), config.animations);
        Self {
            hidden: None,
            only_top: layout_mode == crate::config::WmMode::Monocle && overview_t == 0.0,
            monocle: layout_mode == crate::config::WmMode::Monocle,
            floating: layout_mode == crate::config::WmMode::Stacking,
            shadows: layout_mode == crate::config::WmMode::MasterStack || overview_t > 0.0,
            radii: config.corner_radii,
            icon_radius: config.icon_radius,
            stroke: (config.stroke && config.stroke_size > 0).then_some((config.stroke_size, config.stroke_color)),
            animations: config.animations,
            dark: config.dark_theme,
            nav: layout_mode == crate::config::WmMode::Monocle && (overview_t == 0.0 || overview.recents),
            overview_t,
            view_state: (overview.recents, overview.scroll, overview.lift),
            recents_pan: overview.pan_at(crate::launch::clock()),
            recents_card: overview.card.map(|c| (c.seq, c.dy(crate::launch::clock()))),
        }
    }
}

struct FrameCell(Option<GlesPixelProgram>);

/// The white frame program, compiled once per GL context.
fn frame_program(renderer: &mut GlesRenderer) -> Option<GlesPixelProgram> {
    if let Some(cell) = renderer.egl_context().user_data().get::<FrameCell>() {
        return cell.0.clone();
    }
    let program = renderer
        .compile_custom_pixel_shader(FRAME_SHADER, &[
            UniformName::new("radius", UniformType::_1f),
            UniformName::new("tint_rgb", UniformType::_3f),
            UniformName::new("radii", UniformType::_4f),
            UniformName::new("stroke", UniformType::_1f),
            UniformName::new("stroke_rgba", UniformType::_4f),
            UniformName::new("blur", UniformType::_1f),
            UniformName::new("hole", UniformType::_1f),
        ])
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
                UniformName::new("off", UniformType::_2f),
                UniformName::new("esize", UniformType::_2f),
                UniformName::new("radii", UniformType::_4f),
                UniformName::new("stroke", UniformType::_1f),
                UniformName::new("stroke_rgba", UniformType::_4f),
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
    /// Corner radii in physical pixels: top-left, top-right, bottom-left, bottom-right.
    radii: [f32; 4],
    /// Outline width in physical pixels (0 = none) and its RGBA.
    stroke: f32,
    stroke_rgba: [f32; 4],
    /// The whole window (its geometry, unscaled), so every surface of it
    /// (CSD titlebar, subsurfaces) is cut by the same rounded outline.
    win: Rectangle<i32, Physical>,
    /// Open-animation scale about `center`; 1.0 when idle.
    anim: f32,
    center: Point<i32, Physical>,
}

impl RoundedSurfaceElement {
    /// Rounded corners or an outline: drawn through the shader.
    fn shaped(&self) -> bool {
        self.stroke > 0.0 || self.radii.iter().any(|r| *r > 0.0)
    }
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
        if self.shaped() {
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
        let Some(program) = self.program.clone().filter(|_| self.shaped()) else {
            return RenderElement::<GlesRenderer>::draw(&self.inner, frame, src, dst, damage, opaque_regions, cache);
        };
        let a = self.anim;
        let (cx, cy) = (self.center.x as f32, self.center.y as f32);
        let wx = cx + (self.win.loc.x as f32 - cx) * a;
        let wy = cy + (self.win.loc.y as f32 - cy) * a;
        let (ww, wh) = (self.win.size.w as f32 * a, self.win.size.h as f32 * a);
        let cap = ww.min(wh) / 2.0;
        let radii = self.radii.map(|r| (r * a).min(cap));
        let c = self.stroke_rgba;
        frame.override_default_tex_program(
            program,
            vec![
                Uniform::new("size", (ww, wh)),
                Uniform::new("off", (dst.loc.x as f32 - wx, dst.loc.y as f32 - wy)),
                Uniform::new("esize", (dst.size.w as f32, dst.size.h as f32)),
                Uniform::new("radii", (radii[0], radii[1], radii[2], radii[3])),
                Uniform::new("stroke", self.stroke * a),
                Uniform::new("stroke_rgba", (c[0], c[1], c[2], c[3])),
            ],
        );
        let result =
            RenderElement::<GlesRenderer>::draw(&self.inner, frame, src, dst, damage, opaque_regions, cache);
        frame.clear_tex_program_override();
        result
    }

    fn underlying_storage(&self, _renderer: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        // Never scan a rounded window out directly: the corners need the shader.
        if self.shaped() { None } else { self.inner.underlying_storage(_renderer) }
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
    Solid=smithay::backend::renderer::element::solid::SolidColorRenderElement,
    CropFrame=CropRenderElement<RescaleRenderElement<PixelShaderElement>>,
    Blur=crate::blur::BlurElement,
    Strip=crate::navigation::StripElement,
}

/// Apps that draw their own rounded frame (Althyn's own, e.g. Settings): the
/// compositor leaves their corners alone.
pub fn is_self_decorated(app_id: &str) -> bool {
    let id = app_id.to_ascii_lowercase();
    id.starts_with("vamora-") || id.starts_with("althyn-") || id.starts_with("service.vamora.")
        || id.starts_with("app.vamora.")
}

/// Only Althyn's own full-screen shell popups sit "over" the dock. Regular
/// apps (calculator, settings, terminal, ...) must leave it auto-hideable so
/// the bottom edge can always summon it back.
pub fn hides_dock(app_id: &str) -> bool {
    let id = app_id.to_ascii_lowercase();
    matches!(
        id.as_str(),
        "althyn-power" | "althyn-error" | "althyn-launcher" | "althyn-setup"
    ) || id.starts_with("service.vamora.althyn")
}

pub const OPEN_ANIMATION: Duration = Duration::from_millis(220);

/// The toast raster cut into (icon, text), each with where it goes inside the
/// animating card `rect`. The icon keeps its shape and sits in the middle of the
/// pill; the text stretches with the card and fades in as there is room.
fn toast_parts(
    rect: Rectangle<i32, Logical>,
    picture: bool,
) -> [(Rectangle<f64, Logical>, Rectangle<f64, Logical>, f32); 2] {
    let (w, h) = (f64::from(crate::notify::TOAST_W), f64::from(crate::notify::TOAST_H));
    let (sx, sy) = (f64::from(rect.size.w) / w, f64::from(rect.size.h) / h);
    let (x, y) = (f64::from(rect.loc.x), f64::from(rect.loc.y));
    // matches the layout in notify::rasterize
    let (ix, iy, side, split) = if picture { (14.0, 18.0, 56.0, 73.0) } else { (16.0, 22.0, 40.0, 64.0) };
    let icon = Rectangle::<f64, Logical>::new((ix, iy).into(), (side, side).into());
    let open = ((sx - 0.16) / 0.5).clamp(0.0, 1.0);
    let s = sx.min(sy).max(0.5);
    let cx = w * sx * 0.5 * (1.0 - open) + (ix + side * 0.5) * sx * open;
    let cy = (iy + side * 0.5) * sy;
    let icon_dst = Rectangle::new((x + cx - side * s * 0.5, y + cy - side * s * 0.5).into(), (side * s, side * s).into());
    let text = Rectangle::new((split, 0.0).into(), (w - split, h).into());
    let text_dst = Rectangle::new((x + split * sx, y).into(), ((w - split) * sx, h * sy).into());
    let text_alpha = ((sx - 0.3) / 0.7).clamp(0.0, 1.0) as f32;
    [(icon, icon_dst, 1.0), (text, text_dst, text_alpha)]
}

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
/// Corner radius of shrunken window previews, in on-screen logical px.
const PREVIEW_RADIUS: f32 = 10.0;
/// Largest on-screen corner radius of a recents card / a lifted app, logical px.
const CARD_RADIUS: f32 = 22.0;
/// Soft shadow under windows in master-stack and overview: spread (on-screen logical px).
const SHADOW_SPREAD: f32 = 26.0;

const OPEN_FROM_SCALE: f64 = 0.94;

pub(crate) fn app_id(window: &Window) -> String {
    if window.x11_surface().is_some() {
        return crate::xwin::app_id(window);
    }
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

/// The window on top of the stack is fullscreen: the status bar and dock get out of the way.
pub fn fullscreen_on_top(space: &Space<Window>) -> bool {
    space
        .elements()
        .rev()
        .find(|w| crate::xwin::is_managed(w) && !crate::shell::is_minimized(w))
        .is_some_and(crate::xwin::is_fullscreen)
}

pub fn is_fullscreen(window: &Window) -> bool {
    crate::xwin::is_fullscreen(window)
}

pub fn is_expanded(window: &Window) -> bool {
    crate::xwin::is_maximized(window) || crate::xwin::is_fullscreen(window)
}

/// Origin and scale that draw a window whose outer rectangle is `natural` inside `view`
/// (global logical coordinates): uniformly scaled, centred in `view`. The origin is the
/// point the scale is taken about (physical, output-relative).
fn view_transform(
    natural: Rectangle<i32, Logical>,
    view: Rectangle<i32, Logical>,
    output_loc: Point<i32, Logical>,
    scale: Scale<f64>,
) -> (Point<i32, Physical>, f64) {
    let mut s = (view.size.w as f64 / natural.size.w.max(1) as f64)
        .min(view.size.h as f64 / natural.size.h.max(1) as f64)
        .clamp(0.02, 4.0);
    // a scale of exactly 1 has no fixed point; 0.999 keeps a pure move expressible
    if (s - 1.0).abs() < 1e-3 {
        s = 0.999;
    }
    let (tx, ty) = (
        view.loc.x as f64 + (view.size.w as f64 - natural.size.w as f64 * s) / 2.0,
        view.loc.y as f64 + (view.size.h as f64 - natural.size.h as f64 * s) / 2.0,
    );
    let t = ((tx - output_loc.x as f64) * scale.x, (ty - output_loc.y as f64) * scale.y);
    let n = (
        (natural.loc.x - output_loc.x) as f64 * scale.x,
        (natural.loc.y - output_loc.y) as f64 * scale.y,
    );
    let o = ((t.0 - n.0 * s) / (1.0 - s), (t.1 - n.1 * s) / (1.0 - s));
    (Point::from((o.0.round() as i32, o.1.round() as i32)), s)
}

/// Everything on one output, front to back. Locked or screen off, that is only
/// the lock app's surfaces over black, except while they fall into place.
pub fn scene_elements(
    renderer: &mut GlesRenderer,
    space: &Space<Window>,
    output: &Output,
    look: &WmLook,
) -> Vec<SceneElement> {
    use smithay::backend::renderer::element::{Id, solid::SolidColorRenderElement, surface::render_elements_from_surface_tree};
    use smithay::backend::renderer::utils::CommitCounter;
    static BLACK: std::sync::OnceLock<Id> = std::sync::OnceLock::new();

    let Some(screen_off) = look.hidden else {
        return desktop_elements(renderer, space, output, look);
    };
    let Some(size) = space.output_geometry(output).map(|g| g.size) else {
        return Vec::new();
    };
    let scale = Scale::from(output.current_scale().fractional_scale());

    let mut surfaces = Vec::new();
    if !screen_off {
        let map = layer_map_for_output(output);
        for layer in map.layers().rev().filter(|l| crate::lock::is_lock_surface(l)) {
            let Some(geo) = map.layer_geometry(layer) else { continue };
            surfaces.push((layer.wl_surface().clone(), geo.loc));
        }
    }
    let draw = |renderer: &mut GlesRenderer, lift: i32| {
        let mut out: Vec<SceneElement> = Vec::new();
        for (surface, loc) in &surfaces {
            out.extend(
                render_elements_from_surface_tree::<_, WaylandSurfaceRenderElement<GlesRenderer>>(
                    renderer,
                    surface,
                    (*loc - Point::from((0, lift))).to_f64().to_physical(scale).to_i32_round(),
                    scale,
                    1.0,
                    Kind::Unspecified,
                )
                .into_iter()
                .map(SceneElement::Surface),
            );
        }
        out
    };
    let has_frame = !draw(renderer, 0).is_empty();

    if !screen_off && let Some(fallen) = crate::lock::drop_progress(has_frame) {
        let lift = (f64::from(size.h) * (1.0 - fallen)).round() as i32;
        let mut out = draw(renderer, lift);
        out.extend(desktop_elements(renderer, space, output, look));
        return out;
    }
    let mut out = draw(renderer, 0);
    out.push(SceneElement::Solid(SolidColorRenderElement::new(
        BLACK.get_or_init(Id::new).clone(),
        Rectangle::from_size(size.to_f64().to_physical(scale).to_i32_round()),
        CommitCounter::default(),
        [0.0, 0.0, 0.0, 1.0],
        Kind::Unspecified,
    )));
    out
}

/// Layer surfaces and windows of one output, front to back.
fn desktop_elements(
    renderer: &mut GlesRenderer,
    space: &Space<Window>,
    output: &Output,
    look: &WmLook,
) -> Vec<SceneElement> {
    let (animations, dark) = (look.animations, look.dark);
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
    // The dock hides itself (auto-hide) and is re-summoned from the bottom edge, so a
    // maximized app must not hide it here. Only Althyn's own full-screen popups
    // (power menu, ...) never sit under the dock.
    let hide_dock = space.elements().next_back().is_some_and(|w| hides_dock(&app_id(w)));
    // The screen behind an app that is opening or closing reacts: the home
    // screen zooms towards you, fades and dims, like iOS. 1.0 = fully "under"
    // an app; a floating window only pulses it.
    // Monocle only, and only for apps that are on screen: a minimized one (or one
    // on another desktop) gives the home screen back just like a closed one.
    let react = if animations && look.monocle {
        let mut r = 0.0f32;
        for w in space.elements() {
            if crate::shell::is_minimized(w) {
                continue;
            }
            let d = window_data(w).borrow();
            if d.open_from.is_none() {
                continue;
            }
            let p = launch_progress(d.opened_at, now).min(1.0);
            r = r.max(if d.monocle || is_expanded(w) { p } else { 0.0 });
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
            // the lock screen is drawn by `scene_elements`, never as a normal layer
            if crate::lock::is_lock_surface(layer) {
                continue;
            }
            if hide_dock && layer.namespace() == "althyn-dock" {
                continue;
            }
            let Some(geo) = layer_map.layer_geometry(layer) else { continue };
            let blur_rects = crate::blur::region_of(layer.wl_surface()).map(|r| match r {
                crate::blur::Region::Whole => vec![Rectangle::from_size(geo.size)],
                crate::blur::Region::Rects(v) => v,
            });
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
            // The blurred backdrop goes right behind the layer's own pixels.
            if zoom == 1.0
                && let Some(rects) = blur_rects
            {
                let phys: Vec<Rectangle<i32, Physical>> = rects
                    .into_iter()
                    .filter_map(|r| r.intersection(Rectangle::from_size(geo.size)))
                    .map(|r| Rectangle::new(r.loc + geo.loc, r.size).to_physical_precise_round(scale))
                    .collect();
                if let Some(el) = crate::blur::BlurElement::request(phys, layer_alpha as f32) {
                    out.push(SceneElement::Blur(el));
                }
            }
        }
    };

    // The screen-capture permission card is the one thing above toasts.
    let zone_rel = layer_map.non_exclusive_zone();
    out.extend(crate::capture::prompt_layers(
        renderer,
        zone_rel,
        scale,
        dark,
        frame_prog.clone(),
    ));

    // Notification toasts sit above everything else.
    {
        let mut toasts = crate::notify::TOASTS.lock().unwrap();
        // newest first: front-most elements come first
        for toast in toasts.iter_mut().rev() {
            let (rect, p) = crate::notify::toast_frame(zone_rel, toast, now);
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
            if let Some((_, buf)) = toast.buf.as_ref() {
                for (src, dst, alpha) in toast_parts(rect, toast.n.image.is_some()) {
                    if let Ok(el) = MemoryRenderBufferRenderElement::from_buffer(
                        renderer,
                        dst.loc.to_physical(scale.x),
                        buf,
                        Some(alpha * p),
                        Some(src),
                        Some(dst.size.to_i32_round()),
                        Kind::Unspecified,
                    ) {
                        out.push(SceneElement::Title(el));
                    }
                }
            }
            if let Some(fp) = frame_prog.clone() {
                let (tint, border) = if dark {
                    ((0.15f32, 0.15f32, 0.17f32), [1.0f32, 1.0, 1.0, 0.09])
                } else {
                    ((1.0f32, 1.0f32, 1.0f32), [0.0f32, 0.0, 0.0, 0.08])
                };
                out.push(SceneElement::Frame(PixelShaderElement::new(
                    fp,
                    rect,
                    None,
                    p,
                    frame_uniforms_full(
                        // small card: a pill
                        (rect.size.h as f32 * 0.5).min(18.0 + 14.0 * (1.0 - rect.size.w as f32 / crate::notify::TOAST_W as f32).max(0.0)) * scale.x as f32,
                        tint,
                        [0.0; 4],
                        scale.x as f32,
                        border,
                    ),
                    Kind::Unspecified,
                )));
            }
        }
    }

    let (recents, scroll, lift) = look.view_state;
    let overview_state = crate::shell::Overview { recents, scroll, pan: look.recents_pan, ..Default::default() };
    let overview: Vec<(Window, Rectangle<i32, Logical>)> = if look.overview_t > 0.0 {
        let wins = crate::shell::layout_windows(space);
        let zone = layer_map.non_exclusive_zone();
        let zone = Rectangle::new(output_geo.loc + zone.loc, zone.size);
        let cells = overview_state.cells(zone, &wins);
        wins.into_iter().zip(cells).collect()
    } else {
        Vec::new()
    };

    layers(renderer, Layer::Overlay, &mut out);
    if look.nav && !fullscreen_on_top(space) {
        nav_bar_elements(renderer, space, output_geo, scale, frame_prog.clone(), look.view_state.2.is_some() || (look.view_state.0 && look.overview_t > 0.0), &mut out);
    }
    let top_insert = out.len();
    let mut front: Vec<Vec<SceneElement>> = Vec::new();
    if !fullscreen_on_top(space) {
        layers(renderer, Layer::Top, &mut out);
    }

    // monocle shows one window; the others stay open behind it
    let top = look
        .only_top
        .then(|| crate::shell::layout_windows(space).into_iter().max_by_key(|w| window_data(w).borrow().focus_seq))
        .flatten();

    // desktop switch in progress: both desktops' windows slide
    let ws_frame = crate::shell::ws_swipe_frame();
    for window in space.elements().rev() {
        let Some(mut loc) = space.element_location(window) else { continue };
        if let Some(dx) = crate::shell::ws_shift(window, &ws_frame) {
            if loc.x < -20000 {
                // parked on another desktop: it is drawn where it will come back
                if let Some(base) = window_data(window).borrow().ws_loc {
                    loc = base;
                }
            }
            loc.x += dx;
        }
        if look.only_top && top.as_ref().is_some_and(|t| t != window && !is_expanded(window)) && crate::xwin::is_managed(window) {
            continue;
        }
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
        // a recents card carried up fades as it goes
        let alpha = alpha
            * look
                .recents_card
                .filter(|(seq, _)| look.overview_t > 0.0 && window_data(window).borrow().focus_seq == *seq)
                .map_or(1.0, |(_, dy)| (1.0 - dy / (output_geo.size.h.max(1) as f64 * 0.5)).clamp(0.0, 1.0) as f32);
        let ssd = titlebar::is_ssd(window);
        let maximized = titlebar::is_maximized(window);
        if window.toplevel().is_some() && !crate::shell::is_minimized(window) {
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
        let px = scale.x as f32;
        let mut capped: [f32; 4] = look.radii.map(|r| r.min(MAX_CLIENT_RADIUS) as f32);
        let self_decorated = is_self_decorated(&app_id(window));
        // monocle windows are the screen: square, no stroke, no shadow
        let monocle = crate::shell::window_data(window).borrow().monocle || look.monocle;
        // recents cards (and an app being swiped up) take the Vamora icon shape
        let card = (look.view_state.0 && look.overview_t > 0.0) || look.view_state.2.is_some();
        let rounded = card || (!monocle && capped.iter().any(|r| *r > 0.0) && !is_expanded(window) && !self_decorated);
        let (mut stroke_px, stroke_rgba) = match look.stroke {
            Some((size, c)) if !monocle && !is_expanded(window) && !self_decorated => (
                size as f32 * px,
                [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, c[3] as f32 / 255.0],
            ),
            _ => (0.0, [0.0; 4]),
        };
        // The outline is drawn as its own element OUTSIDE the window (it must never
        // cover content), so the in-window stroke of the shaders stays off.
        let mut outline_px = stroke_px;
        stroke_px = 0.0;
        let m = FRAME_MARGIN as f32;
        // Under a compositor titlebar the client is flat on top and concentric
        // with the frame at the bottom; otherwise it is rounded all around.
        let mut corner_px: [f32; 4] = if ssd && !maximized {
            if rounded { [0.0, 0.0, (capped[2] - m).max(0.0) * px, (capped[3] - m).max(0.0) * px] } else { [0.0; 4] }
        } else if ssd || !rounded {
            [0.0; 4]
        } else {
            capped.map(|r| r * px)
        };
        // the compositor frame carries the outline of a decorated window
        let mut client_stroke = if ssd { 0.0 } else { stroke_px };
        let mut frame_corner_px: [f32; 4] = if rounded && !maximized { capped.map(|r| r * px) } else { [0.0; 4] };
        let mut outer_max = capped.iter().cloned().fold(0.0f32, f32::max);

        let elements = window.render_elements::<WaylandSurfaceRenderElement<GlesRenderer>>(
            renderer,
            render_loc.to_physical_precise_round(scale),
            scale,
            alpha,
        );
        // Layout glide / overview: the window is drawn scaled and shifted so that it
        // appears inside `view`; it is already at its final place and size.
        let natural = outer_rect(window, loc);
        let mut view: Option<Rectangle<i32, Logical>> = None;
        if progress >= 1.0 {
            let mut d = window_data(window).borrow_mut();
            // master-stack previews rest at their cell, other windows at their own place
            let settled = if d.preview { d.view.unwrap_or(natural) } else { natural };
            if settled != natural {
                view = Some(settled);
            }
            if let Some((from, t0)) = d.move_from {
                let p = progress_over(Some(t0), now, LAYOUT_ANIMATION, 3);
                if p >= 1.0 || !animations {
                    d.move_from = None;
                } else {
                    view = Some(crate::layout::lerp_rect(from, settled, p));
                }
            }
        }
        if look.overview_t > 0.0
            && progress >= 1.0
            && let Some((_, cell)) = overview.iter().find(|(w, _)| w == window)
        {
            let (fitted, _) = crate::layout::fit(natural, *cell);
            view = Some(crate::layout::lerp_rect(view.unwrap_or(natural), fitted, look.overview_t));
        }
        // recents: a card the finger (or its fly-off) carries up
        if let Some((seq, dy)) = look.recents_card
            && look.overview_t > 0.0
            && window_data(window).borrow().focus_seq == seq
            && let Some(v) = view
        {
            let up = dy.max(0.0) as i32;
            view = Some(Rectangle::new((v.loc.x, v.loc.y - up).into(), v.size));
        }
        // swipe up: the app shrinks and follows the finger
        if let Some((dx, up)) = lift
            && crate::shell::layout_windows(space).iter().max_by_key(|w| window_data(w).borrow().focus_seq) == Some(window)
        {
            view = Some(crate::navigation::lifted(natural, dx, up));
        }
        let origin: Point<i32, Physical> = (loc - output_geo.loc).to_physical_precise_round(scale);
        let size: smithay::utils::Size<i32, Physical> = window.geometry().size.to_physical_precise_round(scale);
        let center = Point::<i32, Physical>::from((origin.x + size.w / 2, origin.y + size.h / 2));
        // Where the grow is anchored, and how far along it is. Default: about
        // the window's centre. From an icon: scale and centre both travel from
        // the icon to the window, so the anchor is solved from
        // centre' = anchor + (centre - anchor) * s.
        let transformed = view.map(|v| view_transform(natural, v, output_geo.loc, scale));
        let animating = progress < 1.0 || transformed.is_some();
        // Shrunken previews (master-stack, overview) keep a constant on-screen corner
        // radius whatever their scale, and no outline: the radius is divided by the
        // scale because the whole window is scaled afterwards.
        let preview_scale = transformed.map(|(_, ps)| ps).filter(|ps| progress >= 1.0 && *ps < 0.95);
        if let Some(ps) = preview_scale {
            let side = window.geometry().size.w.min(window.geometry().size.h) as f32;
            // recents cards: the Vamify icon shape, but never rounder than a card should be
            // (the cap is on screen, so it is divided by the scale like the others)
            let r = if card { (look.icon_radius as f32 / 100.0 * side / 2.0).min(CARD_RADIUS / ps as f32) } else { PREVIEW_RADIUS / ps as f32 };
            capped = [r; 4];
            corner_px = if ssd && !maximized {
                [0.0, 0.0, (r - m).max(0.0) * px, (r - m).max(0.0) * px]
            } else if ssd {
                [0.0; 4]
            } else {
                [r * px; 4]
            };
            frame_corner_px = [r * px; 4];
            client_stroke = 0.0;
            stroke_px = 0.0;
            outline_px = 0.0;
            outer_max = r;
        }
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
            _ => transformed.unwrap_or((center, OPEN_FROM_SCALE + (1.0 - OPEN_FROM_SCALE) * progress as f64)),
        };
        // Corners go from the icon's radius to the window's. The mask radius is
        // scaled by the grow, so it is divided back out here.
        let lerp = |a: f32, b: f32| a + (b - a) * progress;
        let (radii, frame_radius): ([f32; 4], Option<f32>) = match icon_radius {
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
                ([v / s as f32; 4], Some(v))
            }
            Some(ir) => (corner_px.map(|r| lerp(ir, r) / s as f32), Some(lerp(ir, outer_max * px))),
            None => (corner_px, None),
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
        let blur_region = (!animating && window.toplevel().is_some())
            .then(|| window.toplevel().and_then(|t| crate::blur::region_of(t.wl_surface())))
            .flatten();
        for inner in elements {
            let element = RoundedSurfaceElement {
                inner,
                program: program.clone(),
                radii,
                stroke: client_stroke,
                stroke_rgba,
                win: Rectangle::new(origin, size),
                anim: if animating { s as f32 } else { 1.0 },
                center: anim_origin,
            };
            if animating {
                out.push(SceneElement::Animated(RescaleRenderElement::from_element(element, anim_origin, s)));
            } else {
                out.push(SceneElement::Window(element));
            }
        }
        if let Some(region) = blur_region {
            // client blur request: surface-local rects, cut to the visible window
            let geo = window.geometry();
            let visible = Rectangle::<i32, Logical>::new(render_loc + geo.loc, geo.size);
            let rects: Vec<Rectangle<i32, Physical>> = match region {
                crate::blur::Region::Whole => vec![visible],
                crate::blur::Region::Rects(v) => v
                    .into_iter()
                    .filter_map(|r| Rectangle::new(r.loc + render_loc, r.size).intersection(visible))
                    .collect(),
            }
            .into_iter()
            .map(|r| r.to_physical_precise_round(scale))
            .collect();
            if let Some(el) = crate::blur::BlurElement::request(rects, alpha) {
                out.push(SceneElement::Blur(el));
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
                buttons: titlebar::buttons(),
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
                    if animating {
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
                let area: Rectangle<i32, Logical> = if maximized {
                    Rectangle::new(rel, (gs.w, titlebar::HEIGHT).into())
                } else {
                    Rectangle::new(rel, (gs.w + 2 * FRAME_MARGIN, gs.h + titlebar::HEIGHT + FRAME_MARGIN).into())
                };
                let idle = frame_radius.is_none() && !maximized;
                let el = PixelShaderElement::new(
                    fp,
                    area,
                    None,
                    alpha * reveal,
                    frame_uniforms_full(
                        frame_radius.map_or(0.0, |f| if maximized { 0.0 } else { f }),
                        if dark { (0.12f32, 0.12f32, 0.135f32) } else { (1.0f32, 1.0f32, 1.0f32) },
                        if idle { frame_corner_px } else { [0.0; 4] },
                        if idle { stroke_px } else { 0.0 },
                        stroke_rgba,
                    ),
                    Kind::Unspecified,
                );
                if animating {
                    out.push(SceneElement::AnimatedFrame(RescaleRenderElement::from_element(el, anim_origin, s)));
                } else {
                    out.push(SceneElement::Frame(el));
                }
            }
        }
        // VamoraUI handle outside the bottom-right corner of every floating window (with the
        // compositor's titlebar or without it), not maximized
        if look.floating && !maximized && !is_expanded(window) && !window_data(window).borrow().preview {
            let hk = titlebar::HandleKey {
                // concentric with the window's outer corner, and outside its outline
                radius: look.radii[3].min(MAX_CLIENT_RADIUS) as i32 + look.stroke.map_or(0, |(size, _)| size as i32),
                scale: scale.x.ceil().max(1.0) as i32,
                dark,
            };
            let (hs, ho) = titlebar::handle_geometry(hk.radius);
            let outer = crate::shell::outer_rect(window, loc);
            let at = Point::<i32, Logical>::from((outer.loc.x + outer.size.w + ho.x, outer.loc.y + outer.size.h + ho.y)) - output_geo.loc;
            let mut data = window_data(window).borrow_mut();
            if data.handle.as_ref().is_none_or(|(k, _)| *k != hk) {
                let bytes = titlebar::rasterize_handle(&hk);
                let px = (hs * hk.scale) as i32;
                let buf = MemoryRenderBuffer::from_slice(&bytes, Fourcc::Argb8888, (px, px), hk.scale, Transform::Normal, None);
                data.handle = Some((hk, buf));
            }
            if let Some((_, buf)) = data.handle.as_ref()
                && let Ok(el) = MemoryRenderBufferRenderElement::from_buffer(
                    renderer,
                    at.to_f64().to_physical(scale),
                    buf,
                    Some(alpha * reveal),
                    None,
                    None,
                    Kind::Unspecified,
                )
            {
                if animating {
                    out.insert(window_start, SceneElement::AnimatedTitle(RescaleRenderElement::from_element(el, anim_origin, s)));
                } else {
                    out.insert(window_start, SceneElement::Title(el));
                }
            }
        }
        if outline_px > 0.0
            && progress >= 1.0
            && let Some(fp) = frame_prog.clone()
        {
            let o = (outline_px / px).ceil() as i32;
            let area = Rectangle::<i32, Logical>::new(
                (natural.loc.x - output_geo.loc.x - o, natural.loc.y - output_geo.loc.y - o).into(),
                (natural.size.w + 2 * o, natural.size.h + 2 * o).into(),
            );
            let el = PixelShaderElement::new(
                fp,
                area,
                None,
                alpha,
                outline_uniforms(outer_max * px, (o as f32) * px, stroke_rgba),
                Kind::Unspecified,
            );
            if animating {
                out.push(SceneElement::AnimatedFrame(RescaleRenderElement::from_element(el, anim_origin, s)));
            } else {
                out.push(SceneElement::Frame(el));
            }
        }
        if look.shadows
            && !monocle
            && progress >= 1.0
            && !is_expanded(window)
            && let Some(fp) = frame_prog.clone()
        {
            // spread is chosen on screen, so it is divided by the preview scale
            let ps = transformed.map_or(1.0, |(_, ps)| ps).clamp(0.1, 1.5) as f32;
            let spread = if preview_scale.is_some() { 14.0 / ps } else { SHADOW_SPREAD };
            let sp = spread.round() as i32;
            let area = Rectangle::<i32, Logical>::new(
                (natural.loc.x - output_geo.loc.x - sp, natural.loc.y - output_geo.loc.y - sp + sp / 3).into(),
                (natural.size.w + 2 * sp, natural.size.h + 2 * sp).into(),
            );
            let corner = if preview_scale.is_some() { PREVIEW_RADIUS / ps } else { outer_max.max(12.0) };
            let el = PixelShaderElement::new(
                fp,
                area,
                None,
                0.42,
                frame_uniforms_blur(corner * px, (0.0, 0.0, 0.0), [0.0; 4], 0.0, [0.0; 4], spread * px),
                Kind::Unspecified,
            );
            if animating {
                out.push(SceneElement::AnimatedFrame(RescaleRenderElement::from_element(el, anim_origin, s)));
            } else {
                out.push(SceneElement::Frame(el));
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
                            frame_uniforms(frame_radius.unwrap_or(0.0), (h.bg[0], h.bg[1], h.bg[2])),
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
                    frame_uniforms(radius, tint),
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

    if (react > 0.0 || look.overview_t > 0.0)
        && let Some(fp) = frame_prog.clone()
    {
        out.push(SceneElement::Frame(PixelShaderElement::new(
            fp,
            Rectangle::new((0, 0).into(), output_geo.size),
            None,
            (0.28 * react + 0.35 * look.overview_t).min(0.6),
            frame_uniforms(0.0, (0.0, 0.0, 0.0)),
            Kind::Unspecified,
        )));
    }
    layers(renderer, Layer::Bottom, &mut out);
    layers(renderer, Layer::Background, &mut out);
    let out_size: smithay::utils::Size<i32, Physical> = output_geo.size.to_physical_precise_round(scale);
    crate::blur::apply(renderer, &mut out, out_size, scale);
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
    fn only_fullscreen_shell_popups_hide_the_dock() {
        assert!(hides_dock("althyn-power"));
        assert!(hides_dock("Althyn-Error"));
        assert!(hides_dock("althyn-launcher"));
        assert!(hides_dock("althyn-setup"));
        assert!(hides_dock("service.vamora.althyn.statusbar"));
        // Normal apps leave the dock to its own auto-hide / bottom-edge reveal.
        assert!(!hides_dock("althyn-calc"));
        assert!(!hides_dock("vamora-settings"));
        assert!(!hides_dock("org.gnome.Nautilus"));
        assert!(!hides_dock(""));
    }

    #[test]
    fn view_transform_maps_natural_onto_view() {
        let natural = Rectangle::<i32, Logical>::new((100, 80).into(), (800, 400).into());
        let view = Rectangle::<i32, Logical>::new((0, 0).into(), (200, 200).into());
        let (o, s) = view_transform(natural, view, (0, 0).into(), Scale::from(1.0));
        assert!((s - 0.25).abs() < 1e-9);
        // top-left of the natural rectangle lands on the centred, scaled one: (0, 50)
        let x = o.x as f64 + (100.0 - o.x as f64) * s;
        let y = o.y as f64 + (80.0 - o.y as f64) * s;
        assert!((x - 0.0).abs() < 1.5 && (y - 50.0).abs() < 1.5, "{x} {y}");
        // a pure move is still expressible
        let (o, s) = view_transform(natural, Rectangle::new((300, 80).into(), natural.size), (0, 0).into(), Scale::from(1.0));
        assert!((s - 0.999).abs() < 1e-9);
        let x = o.x as f64 + (100.0 - o.x as f64) * s;
        assert!((x - 300.4).abs() < 1.5, "{x}");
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

/// The navigation bar: the top window's last row stretched under a handle (the handle alone
/// when the window draws under the bar). Pushed in front of everything but overlay surfaces.
fn nav_bar_elements(
    renderer: &mut GlesRenderer,
    space: &Space<Window>,
    output_geo: Rectangle<i32, Logical>,
    scale: Scale<f64>,
    frame_prog: Option<GlesPixelProgram>,
    lifting: bool,
    out: &mut Vec<SceneElement>,
) {
    use crate::navigation::{BAR_H, handle_rect};
    let bar = Rectangle::new((output_geo.loc.x, output_geo.loc.y + output_geo.size.h - BAR_H).into(), (output_geo.size.w, BAR_H).into());
    let top = crate::shell::layout_windows(space).into_iter().max_by_key(|w| window_data(w).borrow().focus_seq);
    let mut gray = Vec::new();
    if let Some(fp) = frame_prog {
        let h = handle_rect(bar);
        gray.push(SceneElement::Frame(PixelShaderElement::new(
            fp,
            h,
            None,
            0.85,
            frame_uniforms(h.size.h as f32 / 2.0 * scale.y as f32, (0.5, 0.5, 0.5)),
            Kind::Unspecified,
        )));
    }
    let Some(window) = top else {
        out.extend(gray);
        return;
    };
    let Some(loc) = space.element_location(&window) else { return };
    // an app that draws under the bar has no strip of its own
    if loc.y + window.geometry().size.h >= bar.loc.y + BAR_H || lifting {
        out.extend(gray);
        return;
    }
    let render_loc: Point<i32, Logical> = loc - window.geometry().loc - output_geo.loc;
    let mut elements = window.render_elements::<WaylandSurfaceRenderElement<GlesRenderer>>(renderer, render_loc.to_physical_precise_round(scale), scale, 1.0);
    let Some(root) = elements.pop() else { return };
    // side to side: the whole width of the output, coloured by the app's last row
    let strip: Rectangle<i32, Logical> = Rectangle::new((output_geo.loc.x, bar.loc.y).into(), (output_geo.size.w, BAR_H).into());
    // front to back: the handle, then the strip behind it
    let pill = pill_program(renderer);
    let mut again = window.render_elements::<WaylandSurfaceRenderElement<GlesRenderer>>(renderer, render_loc.to_physical_precise_round(scale), scale, 1.0);
    match (pill, again.pop()) {
        (Some(program), Some(surface)) => {
            let h = handle_rect(bar);
            let under: Rectangle<i32, Logical> = Rectangle::new((h.loc.x, loc.y).into(), (h.size.w, window.geometry().size.h).into());
            let dst = Rectangle::new(h.loc - output_geo.loc, h.size);
            out.push(SceneElement::Strip(
                crate::navigation::StripElement::new(
                    surface,
                    dst.to_physical_precise_round(scale),
                    Rectangle::new(under.loc - output_geo.loc, under.size).to_physical_precise_round(scale),
                    scale,
                )
                .pill(program),
            ));
        }
        _ => out.extend(gray),
    }
    let visible = Rectangle::new(loc - output_geo.loc, window.geometry().size);
    out.push(SceneElement::Strip(crate::navigation::StripElement::new(
        root,
        Rectangle::new((strip.loc - output_geo.loc).to_physical_precise_round(scale), strip.size.to_physical_precise_round(scale)),
        visible.to_physical_precise_round(scale),
        scale,
    ).flat()));
}
