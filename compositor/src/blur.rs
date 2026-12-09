//! Background blur for surfaces: the client API and the renderer.
//!
//! A client asks for "blur what is behind this part of my surface" with either
//!
//! * `org_kde_kwin_blur` (KDE's protocol, what Qt/KDE apps and KWindowEffects
//!   speak), or
//! * `ext-background-effect-v1` (the standard one).
//!
//! Both end up as a [`Region`] stored on the surface. While drawing, every
//! surface with a region gets a [`BlurElement`] right behind it that shows the
//! blurred picture of everything below. This replaces the old trick of blurring
//! a copy of the wallpaper, which was wrong as soon as a window was open.
//!
//! Rendering: all elements behind the deepest blurred surface are drawn once
//! into an offscreen texture, blurred with a dual-Kawase down/up chain at 1/2,
//! 1/4 and 1/8 resolution, and cached until something behind changes. Every
//! blurred surface then just samples that texture inside its region.
//!
//! Privacy: when `ALTHYN_NO_BLUR=1` (or the compositor decides the screen must
//! not be sampled) no region is rendered and clients draw their own fallback.

use std::{
    cell::RefCell,
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    sync::Mutex,
};

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            Bind, Color32F, Frame, Offscreen, Renderer, Texture,
            element::{Element, Id, Kind, RenderElement, UnderlyingStorage},
            gles::{GlesError, GlesFrame, GlesRenderer, GlesTexProgram, GlesTexture, Uniform, UniformName, UniformType},
            utils::{CommitCounter, DamageSet, OpaqueRegions, draw_render_elements},
        },
    },
    reexports::wayland_server::{
        Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New,
        protocol::{wl_region::WlRegion, wl_surface::WlSurface},
    },
    utils::{Buffer as BufferCoords, Logical, Physical, Point, Rectangle, Scale, Size, Transform},
    wayland::compositor::{RectangleKind, get_region_attributes, with_states},
};
use wayland_protocols::ext::background_effect::v1::server::{
    ext_background_effect_manager_v1::{self, Capability, ExtBackgroundEffectManagerV1},
    ext_background_effect_surface_v1::{self, ExtBackgroundEffectSurfaceV1},
};
use wayland_protocols_plasma::blur::server::{
    org_kde_kwin_blur::{self, OrgKdeKwinBlur},
    org_kde_kwin_blur_manager::{self, OrgKdeKwinBlurManager},
};

use crate::{render::SceneElement, state::State};

// ───────────────────────────── client API ─────────────────────────────

/// Which part of a surface has its background blurred (surface-local, logical).
#[derive(Clone, Debug, PartialEq)]
pub enum Region {
    /// The whole surface (a KDE blur with no region).
    Whole,
    Rects(Vec<Rectangle<i32, Logical>>),
}

#[derive(Default)]
struct BlurData(Mutex<Option<Region>>);

fn set_region(surface: &WlSurface, region: Option<Region>) {
    with_states(surface, |states| {
        states.data_map.insert_if_missing_threadsafe(BlurData::default);
        if let Some(data) = states.data_map.get::<BlurData>() {
            *data.0.lock().unwrap() = region;
        }
    });
}

/// The blur a surface asked for, if any.
pub fn region_of(surface: &WlSurface) -> Option<Region> {
    with_states(surface, |states| {
        states.data_map.get::<BlurData>().and_then(|d| d.0.lock().unwrap().clone())
    })
}

/// A client region as a list of rectangles (adds minus subtracts).
fn convert(region: Option<WlRegion>) -> Region {
    let Some(region) = region else { return Region::Whole };
    let attrs = get_region_attributes(&region);
    let mut rects: Vec<Rectangle<i32, Logical>> = Vec::new();
    for (kind, rect) in attrs.rects {
        match kind {
            RectangleKind::Add => rects.push(rect),
            RectangleKind::Subtract => {
                rects = rects.into_iter().flat_map(|r| r.subtract_rect(rect)).collect();
            }
        }
    }
    Region::Rects(rects)
}

pub struct BlurState;

impl BlurState {
    pub fn new(dh: &DisplayHandle) -> Self {
        dh.create_global::<State, OrgKdeKwinBlurManager, ()>(1, ());
        dh.create_global::<State, ExtBackgroundEffectManagerV1, ()>(1, ());
        BlurState
    }
}

// KDE: org_kde_kwin_blur

pub struct KdeBlur {
    surface: WlSurface,
    pending: Mutex<Region>,
}

impl GlobalDispatch<OrgKdeKwinBlurManager, (), State> for State {
    fn bind(_: &mut State, _: &DisplayHandle, _: &Client, resource: New<OrgKdeKwinBlurManager>, _: &(), init: &mut DataInit<'_, State>) {
        init.init(resource, ());
    }
}

impl Dispatch<OrgKdeKwinBlurManager, (), State> for State {
    fn request(
        _: &mut State,
        _: &Client,
        _: &OrgKdeKwinBlurManager,
        request: org_kde_kwin_blur_manager::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, State>,
    ) {
        match request {
            org_kde_kwin_blur_manager::Request::Create { id, surface } => {
                init.init(id, KdeBlur { surface, pending: Mutex::new(Region::Whole) });
            }
            org_kde_kwin_blur_manager::Request::Unset { surface } => set_region(&surface, None),
            _ => {}
        }
    }
}

impl Dispatch<OrgKdeKwinBlur, KdeBlur, State> for State {
    fn request(
        _: &mut State,
        _: &Client,
        _: &OrgKdeKwinBlur,
        request: org_kde_kwin_blur::Request,
        data: &KdeBlur,
        _: &DisplayHandle,
        _: &mut DataInit<'_, State>,
    ) {
        match request {
            org_kde_kwin_blur::Request::SetRegion { region } => *data.pending.lock().unwrap() = convert(region),
            org_kde_kwin_blur::Request::Commit => {
                set_region(&data.surface, Some(data.pending.lock().unwrap().clone()));
            }
            _ => {}
        }
    }
}

// Standard: ext_background_effect_v1

pub struct ExtBlur {
    surface: WlSurface,
}

impl GlobalDispatch<ExtBackgroundEffectManagerV1, (), State> for State {
    fn bind(_: &mut State, _: &DisplayHandle, _: &Client, resource: New<ExtBackgroundEffectManagerV1>, _: &(), init: &mut DataInit<'_, State>) {
        let manager = init.init(resource, ());
        manager.capabilities(Capability::Blur);
    }
}

impl Dispatch<ExtBackgroundEffectManagerV1, (), State> for State {
    fn request(
        _: &mut State,
        _: &Client,
        _: &ExtBackgroundEffectManagerV1,
        request: ext_background_effect_manager_v1::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, State>,
    ) {
        if let ext_background_effect_manager_v1::Request::GetBackgroundEffect { id, surface } = request {
            init.init(id, ExtBlur { surface });
        }
    }
}

impl Dispatch<ExtBackgroundEffectSurfaceV1, ExtBlur, State> for State {
    fn request(
        _: &mut State,
        _: &Client,
        _: &ExtBackgroundEffectSurfaceV1,
        request: ext_background_effect_surface_v1::Request,
        data: &ExtBlur,
        _: &DisplayHandle,
        _: &mut DataInit<'_, State>,
    ) {
        match request {
            // (applied right away; the spec says "on the next commit", which only matters for tearing)
            ext_background_effect_surface_v1::Request::SetBlurRegion { region } => {
                set_region(&data.surface, region.map(|r| convert(Some(r))));
            }
            ext_background_effect_surface_v1::Request::Destroy => set_region(&data.surface, None),
            _ => {}
        }
    }
}

// ───────────────────────────── renderer ─────────────────────────────

/// Blur strength: the Kawase sample offset. 1.0 is a soft blur, 2.0 is strong.
fn strength() -> f32 {
    std::env::var("ALTHYN_BLUR_STRENGTH")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
        .map_or(1.6, |v| v.clamp(0.2, 6.0))
}

pub fn disabled() -> bool {
    std::env::var("ALTHYN_NO_BLUR").is_ok_and(|v| v == "1")
}

const DOWN: &str = r#"#version 100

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
uniform vec2 halfpixel;
uniform float offset;
varying vec2 v_coords;

#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

void main() {
    vec2 hp = halfpixel * offset;
    vec4 sum = texture2D(tex, v_coords) * 4.0;
    sum += texture2D(tex, v_coords - hp);
    sum += texture2D(tex, v_coords + hp);
    sum += texture2D(tex, v_coords + vec2(hp.x, -hp.y));
    sum += texture2D(tex, v_coords - vec2(hp.x, -hp.y));
    gl_FragColor = vec4((sum / 8.0).rgb, 1.0) * alpha;
}
"#;

const UP: &str = r#"#version 100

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
uniform vec2 halfpixel;
uniform float offset;
varying vec2 v_coords;

#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

void main() {
    vec2 hp = halfpixel * offset;
    vec4 sum = texture2D(tex, v_coords + vec2(-hp.x * 2.0, 0.0));
    sum += texture2D(tex, v_coords + vec2(-hp.x, hp.y)) * 2.0;
    sum += texture2D(tex, v_coords + vec2(0.0, hp.y * 2.0));
    sum += texture2D(tex, v_coords + vec2(hp.x, hp.y)) * 2.0;
    sum += texture2D(tex, v_coords + vec2(hp.x * 2.0, 0.0));
    sum += texture2D(tex, v_coords + vec2(hp.x, -hp.y)) * 2.0;
    sum += texture2D(tex, v_coords + vec2(0.0, -hp.y * 2.0));
    sum += texture2D(tex, v_coords + vec2(-hp.x, -hp.y)) * 2.0;
    gl_FragColor = vec4((sum / 12.0).rgb, 1.0) * alpha;
}
"#;

struct Programs {
    down: GlesTexProgram,
    up: GlesTexProgram,
}

struct ProgramCell(Option<(GlesTexProgram, GlesTexProgram)>);

fn programs(renderer: &mut GlesRenderer) -> Option<Programs> {
    if let Some(cell) = renderer.egl_context().user_data().get::<ProgramCell>() {
        return cell.0.clone().map(|(down, up)| Programs { down, up });
    }
    let uniforms = [UniformName::new("halfpixel", UniformType::_2f), UniformName::new("offset", UniformType::_1f)];
    let built = (|| {
        let down = renderer.compile_custom_texture_shader(DOWN, &uniforms).ok()?;
        let up = renderer.compile_custom_texture_shader(UP, &uniforms).ok()?;
        Some((down, up))
    })();
    if built.is_none() {
        tracing::warn!("blur shaders failed to compile; background blur is off");
    }
    renderer.egl_context().user_data().insert_if_missing(|| ProgramCell(built.clone()));
    built.map(|(down, up)| Programs { down, up })
}

fn texture(renderer: &mut GlesRenderer, size: Size<i32, Physical>) -> Option<GlesTexture> {
    let size: Size<i32, BufferCoords> = (size.w.max(1), size.h.max(1)).into();
    renderer.create_buffer(Fourcc::Abgr8888, size).ok()
}

/// Draw `src` (whole texture) into a new texture of `size` through `program`.
fn pass(
    renderer: &mut GlesRenderer,
    src: &GlesTexture,
    size: Size<i32, Physical>,
    program: &GlesTexProgram,
    halfpixel: (f32, f32),
    offset: f32,
) -> Option<GlesTexture> {
    let mut dst = texture(renderer, size)?;
    let src_size = src.size();
    {
        let mut fb = renderer.bind(&mut dst).ok()?;
        let mut frame = renderer.render(&mut fb, size, Transform::Normal).ok()?;
        let full = Rectangle::from_size(size);
        frame.clear(Color32F::new(0.0, 0.0, 0.0, 1.0), &[full]).ok()?;
        frame
            .render_texture_from_to(
                src,
                Rectangle::from_size((src_size.w as f64, src_size.h as f64).into()),
                full,
                &[full],
                &[],
                Transform::Normal,
                1.0,
                Some(program),
                &[Uniform::new("halfpixel", halfpixel), Uniform::new("offset", offset)],
            )
            .ok()?;
        let _ = frame.finish().ok()?;
    }
    Some(dst)
}

fn half(size: Size<i32, Physical>) -> Size<i32, Physical> {
    ((size.w / 2).max(1), (size.h / 2).max(1)).into()
}

/// Draw `below` into a texture and blur it. Result is half the output size.
fn blurred_backdrop(
    renderer: &mut GlesRenderer,
    below: &[SceneElement],
    out_size: Size<i32, Physical>,
    scale: Scale<f64>,
) -> Option<GlesTexture> {
    let progs = programs(renderer)?;
    let mut full = texture(renderer, out_size)?;
    {
        let mut fb = renderer.bind(&mut full).ok()?;
        let mut frame = renderer.render(&mut fb, out_size, Transform::Normal).ok()?;
        let rect = Rectangle::from_size(out_size);
        frame.clear(Color32F::new(0.0, 0.0, 0.0, 1.0), &[rect]).ok()?;
        draw_render_elements::<GlesRenderer, _, SceneElement>(&mut frame, scale, below, &[rect]).ok()?;
        let _ = frame.finish().ok()?;
    }
    let off = strength();
    // down: 1/2, 1/4, 1/8
    let s1 = half(out_size);
    let s2 = half(s1);
    let s3 = half(s2);
    let hp = |s: Size<i32, Physical>| (0.5 / s.w as f32, 0.5 / s.h as f32);
    let d1 = pass(renderer, &full, s1, &progs.down, hp(s1), off)?;
    let d2 = pass(renderer, &d1, s2, &progs.down, hp(s2), off)?;
    let d3 = pass(renderer, &d2, s3, &progs.down, hp(s3), off)?;
    // up: 1/4, 1/2
    let u2 = pass(renderer, &d3, s2, &progs.up, hp(s3), off)?;
    pass(renderer, &u2, s1, &progs.up, hp(s2), off)
}

struct Cache {
    signature: u64,
    texture: Option<GlesTexture>,
    commit: CommitCounter,
}

thread_local! {
    static CACHE: RefCell<Option<Cache>> = const { RefCell::new(None) };
}

/// A blurred picture of what is behind a surface, drawn inside its region.
pub struct BlurElement {
    id: Id,
    /// The region in output pixels (one rectangle per strip).
    rects: Vec<Rectangle<i32, Physical>>,
    bbox: Rectangle<i32, Physical>,
    out_size: Size<i32, Physical>,
    texture: Option<GlesTexture>,
    commit: CommitCounter,
    alpha: f32,
}

impl BlurElement {
    /// A request for blur behind these output-pixel rectangles; filled in by [`apply`].
    pub fn request(rects: Vec<Rectangle<i32, Physical>>, alpha: f32) -> Option<Self> {
        let mut it = rects.iter().copied().filter(|r| r.size.w > 0 && r.size.h > 0);
        let first = it.next()?;
        let bbox = it.fold(first, |a, b| a.merge(b));
        Some(Self {
            id: Id::new(),
            rects,
            bbox,
            out_size: (0, 0).into(),
            texture: None,
            commit: CommitCounter::default(),
            alpha,
        })
    }
}

impl Element for BlurElement {
    fn id(&self) -> &Id {
        &self.id
    }
    fn current_commit(&self) -> CommitCounter {
        self.commit
    }
    fn location(&self, _: Scale<f64>) -> Point<i32, Physical> {
        self.bbox.loc
    }
    fn src(&self) -> Rectangle<f64, BufferCoords> {
        Rectangle::from_size((self.bbox.size.w as f64, self.bbox.size.h as f64).into())
    }
    fn transform(&self) -> Transform {
        Transform::Normal
    }
    fn geometry(&self, _: Scale<f64>) -> Rectangle<i32, Physical> {
        self.bbox
    }
    fn damage_since(&self, _: Scale<f64>, commit: Option<CommitCounter>) -> DamageSet<i32, Physical> {
        if commit == Some(self.commit) {
            DamageSet::default()
        } else {
            DamageSet::from_slice(&[Rectangle::from_size(self.bbox.size)])
        }
    }
    fn opaque_regions(&self, _: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        OpaqueRegions::default()
    }
    fn alpha(&self) -> f32 {
        self.alpha
    }
    fn kind(&self) -> Kind {
        Kind::Unspecified
    }
}

impl RenderElement<GlesRenderer> for BlurElement {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        _src: Rectangle<f64, BufferCoords>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        _opaque: &[Rectangle<i32, Physical>],
        _cache: Option<&smithay::utils::user_data::UserDataMap>,
    ) -> Result<(), GlesError> {
        let Some(tex) = self.texture.as_ref() else { return Ok(()) };
        let ts = tex.size();
        let (kx, ky) = (ts.w as f64 / self.out_size.w.max(1) as f64, ts.h as f64 / self.out_size.h.max(1) as f64);
        // `damage` is relative to `dst`
        for rect in &self.rects {
            for d in damage {
                let abs = Rectangle::new(d.loc + dst.loc, d.size);
                let Some(piece) = abs.intersection(*rect) else { continue };
                let src = Rectangle::new(
                    (piece.loc.x as f64 * kx, piece.loc.y as f64 * ky).into(),
                    (piece.size.w as f64 * kx, piece.size.h as f64 * ky).into(),
                );
                // damage is relative to `dest` in render_texture_from_to
                let local = Rectangle::from_size(piece.size);
                frame.render_texture_from_to(tex, src, piece, &[local], &[], Transform::Normal, self.alpha, None, &[])?;
            }
        }
        Ok(())
    }

    fn underlying_storage(&self, _: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        None
    }
}

/// Fill in every blur request in `out` (front to back): one backdrop, drawn from
/// everything behind the deepest blurred surface. Requests that cannot be
/// served (shader failure, blur disabled) are dropped, so clients fall back to
/// their own look.
pub fn apply(renderer: &mut GlesRenderer, out: &mut Vec<SceneElement>, out_size: Size<i32, Physical>, scale: Scale<f64>) {
    let last = out.iter().rposition(|e| matches!(e, SceneElement::Blur(_)));
    let Some(last) = last else { return };
    if disabled() || out_size.w < 8 || out_size.h < 8 {
        out.retain(|e| !matches!(e, SceneElement::Blur(_)));
        return;
    }
    // what changes the picture behind: elements and where they are
    let mut hasher = DefaultHasher::new();
    out_size.w.hash(&mut hasher);
    out_size.h.hash(&mut hasher);
    for el in &out[last + 1..] {
        el.id().hash(&mut hasher);
        format!("{:?}", el.current_commit()).hash(&mut hasher);
        let g = el.geometry(scale);
        (g.loc.x, g.loc.y, g.size.w, g.size.h, el.alpha().to_bits()).hash(&mut hasher);
    }
    let signature = hasher.finish();
    let cached = CACHE.with(|c| {
        c.borrow().as_ref().filter(|c| c.signature == signature).map(|c| (c.texture.clone(), c.commit))
    });
    let (texture, commit) = match cached {
        Some(hit) => hit,
        None => {
            let texture = blurred_backdrop(renderer, &out[last + 1..], out_size, scale);
            let mut commit = CommitCounter::default();
            CACHE.with(|c| {
                if let Some(old) = c.borrow().as_ref() {
                    commit = old.commit;
                }
                commit.increment();
                *c.borrow_mut() = Some(Cache { signature, texture: texture.clone(), commit });
            });
            (texture, commit)
        }
    };
    let Some(texture) = texture else {
        out.retain(|e| !matches!(e, SceneElement::Blur(_)));
        return;
    };
    for el in out.iter_mut() {
        if let SceneElement::Blur(b) = el {
            b.texture = Some(texture.clone());
            b.out_size = out_size;
            b.commit = commit;
        }
    }
}
