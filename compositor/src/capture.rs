//! Screen capture: `wlr-screencopy-unstable-v1` and `ext-image-copy-capture-v1`,
//! plus the compositor-drawn "allow this application to capture your screen?"
//! prompt.
//!
//! Both protocols end in the same place: a client hands us a buffer and asks
//! for the next frame. The request is queued here and fulfilled by the render
//! loop (which owns the only `GlesRenderer`): it draws the current scene into
//! an offscreen texture and copies the requested area into the client buffer.
//! That keeps capture pixel-identical with what is on screen, including
//! Althyn's own window decorations and the dock.
//!
//! Nothing is captured before the person at the screen says yes: the first
//! request from an application shows a card in the middle of the screen with
//! Allow / Deny. The answer is remembered for the rest of the session.

use std::{
    collections::HashSet,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use smithay::{
    backend::{
        allocator::{Buffer as _, Fourcc, dmabuf::Dmabuf},
        renderer::{
            Bind, ExportMem, Frame as RenderFrame, Offscreen, Renderer, Texture,
            element::{
                Kind,
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                utils::{Relocate, RelocateRenderElement},
            },
            gles::{
                GlesPixelProgram, GlesRenderer, GlesTexture,
                element::PixelShaderElement,
            },
            utils::draw_render_elements,
        },
    },
    desktop::{Space, Window},
    output::{Output, WeakOutput},
    reexports::wayland_server::{
        Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
        backend::{ClientId, GlobalId},
        protocol::{wl_buffer::WlBuffer, wl_output::WlOutput, wl_shm},
    },
    utils::{
        Buffer as BufferCoords, IsAlive, Logical, Physical, Point, Rectangle, Scale, Size, Transform,
    },
    wayland::{
        image_capture_source::{
            ImageCaptureSource, ImageCaptureSourceHandler, ImageCaptureSourceState,
            OutputCaptureSourceHandler, OutputCaptureSourceState,
        },
        image_copy_capture::{
            BufferConstraints, CaptureFailureReason as FailureReason, Frame, FrameRef,
            ImageCopyCaptureHandler, ImageCopyCaptureState, Session, SessionRef,
        },
        dmabuf::get_dmabuf,
        shm::{shm_format_to_fourcc, with_buffer_contents, with_buffer_contents_mut},
    },
};
use tracing::{debug, warn};
use wayland_protocols_wlr::screencopy::v1::server::{
    zwlr_screencopy_frame_v1::{self, ZwlrScreencopyFrameV1},
    zwlr_screencopy_manager_v1::{self, ZwlrScreencopyManagerV1},
};

use crate::{
    render::{SceneElement, WmLook, frame_uniforms_full},
    state::State,
    titlebar::{Canvas, draw_text, text_width},
};

/// Buffer formats offered to `wlr-screencopy` clients (and to
/// `ext-image-copy-capture` sessions). Both are 32-bit RGB; every capture
/// client in the wild understands them.
const SHM_FORMATS: [wl_shm::Format; 2] = [wl_shm::Format::Xrgb8888, wl_shm::Format::Argb8888];

// ---------------------------------------------------------------------------
// Queued work
// ---------------------------------------------------------------------------

/// What a queued capture will be written into when the render loop gets to it.
enum Target {
    Wlr {
        frame: ZwlrScreencopyFrameV1,
        buffer: WlBuffer,
        /// `copy_with_damage`: report the damaged area before `ready`.
        with_damage: bool,
    },
    Ext {
        frame: Frame,
    },
}

/// One capture waiting for a frame. `src` is in output-buffer pixels.
pub struct Job {
    /// Application name shown in the permission card and remembered after it.
    app: String,
    icon: Option<std::path::PathBuf>,
    /// One of Althyn's own captures: no card.
    trusted: bool,
    output: Output,
    src: Rectangle<i32, BufferCoords>,
    target: Target,
}

impl Job {
    fn fail(self, why: &str) {
        debug!("capture for {} failed: {why}", self.app);
        match self.target {
            Target::Wlr { frame, .. } => {
                if frame.is_alive() {
                    frame.failed();
                }
            }
            Target::Ext { frame } => frame.fail(FailureReason::Unknown),
        }
    }
}

pub struct CaptureState {
    /// Ready to render on the next paint.
    jobs: Vec<Job>,
    /// Waiting for a yes/no from the permission card.
    waiting: Vec<Job>,
    /// Applications that said yes (remembered for this session).
    allowed: HashSet<String>,
    /// Applications that said no: further requests fail without asking again.
    denied: HashSet<String>,
    /// `ext-image-copy-capture` sessions must outlive the protocol call: dropping
    /// one sends `stopped` to the client.
    sessions: Vec<Session>,
    _global: GlobalId,
}

impl CaptureState {
    pub fn new(dh: &DisplayHandle) -> Self {
        crate::appid::watch_portal();
        let global = dh.create_global::<State, ZwlrScreencopyManagerV1, ()>(3, ());
        Self {
            jobs: Vec::new(),
            waiting: Vec::new(),
            allowed: HashSet::new(),
            denied: HashSet::new(),
            sessions: Vec::new(),
            _global: global,
        }
    }
}

/// Per-frame state for `zwlr_screencopy_frame_v1`.
pub struct FrameData {
    output: Option<Output>,
    src: Rectangle<i32, BufferCoords>,
    /// `copy` may only be sent once.
    used: AtomicBool,
}

// ---------------------------------------------------------------------------
// Permission
// ---------------------------------------------------------------------------

/// Althyn's own two uses of grim never ask: the Print Screen key (grim run by
/// althyn-screenshot, which this compositor spawned) and the power menu's
/// blurred backdrop. Decided from the process tree, not from a name the client
/// picks for itself.
fn trusted(client: Option<&Client>, dh: &DisplayHandle) -> bool {
    let parent_of = |pid: i32| -> Option<i32> {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()
    };
    let exe = |pid: i32| std::fs::read_link(format!("/proc/{pid}/exe")).ok();
    let Some(pid) = client.and_then(|c| c.get_credentials(dh).ok()).map(|c| c.pid) else {
        return false;
    };
    if !matches!(exe(pid), Some(p) if p == std::path::Path::new("/usr/bin/grim")) {
        return false;
    }
    let Some(parent) = parent_of(pid) else { return false };
    if matches!(exe(parent), Some(p) if p == std::path::Path::new("/usr/local/bin/althyn-power")) {
        return true;
    }
    let cmdline = std::fs::read(format!("/proc/{parent}/cmdline")).unwrap_or_default();
    cmdline.split(|b| *b == 0).nth(1) == Some(b"/usr/local/bin/althyn-screenshot".as_slice())
        && parent_of(parent) == Some(std::process::id() as i32)
}

/// Turns a `comm` value into something worth reading in a sentence.
pub(crate) fn pretty_app(comm: &str) -> String {
    match comm {
        "" => return "An application".into(),
        "xdg-desktop-portal-wlr" | "xdg-desktop-portal" | "xdg-desktop-portal-gnome" => {
            return "Screen sharing".into();
        }
        "grim" | "gnome-screenshot" | "althyn-screenshot" | "spectacle" | "flameshot" => {
            return "Screenshot".into();
        }
        "obs" | "obs-studio" => return "OBS Studio".into(),
        _ => {}
    }
    // "org.gnome.Calculator" -> "Calculator"; "google-chrome-stable" -> "Google Chrome Stable".
    let tail = comm.rsplit(['.', '/']).next().unwrap_or(comm);
    let mut out = String::new();
    for word in tail.split(['-', '_', ' ']).filter(|w| !w.is_empty()) {
        if !out.is_empty() {
            out.push(' ');
        }
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            out.extend(first.to_uppercase());
            out.push_str(chars.as_str());
        }
    }
    if out.is_empty() { comm.to_string() } else { out }
}

/// The permission card sits in the middle of the usable area.
pub const PROMPT_W: i32 = 340;
pub const PROMPT_H: i32 = 280;

/// Where the card and its buttons are. Pure so the renderer and the input code
/// can never disagree about it.
pub struct PromptLayout {
    pub card: Rectangle<i32, Logical>,
    pub allow: Rectangle<i32, Logical>,
    pub deny: Rectangle<i32, Logical>,
}

pub fn prompt_layout(zone: Rectangle<i32, Logical>) -> PromptLayout {
    const PAD: i32 = 20;
    const GAP: i32 = 10;
    const BUTTON_H: i32 = 42;

    let w = PROMPT_W.min(zone.size.w);
    let h = PROMPT_H.min(zone.size.h);
    let x = zone.loc.x + (zone.size.w - w) / 2;
    let y = zone.loc.y + (zone.size.h - h) / 2;
    let card = Rectangle::new((x, y).into(), (w, h).into());
    let bw = (w - 2 * PAD - GAP) / 2;
    let by = y + h - PAD - BUTTON_H;
    let deny = Rectangle::new((x + PAD, by).into(), (bw, BUTTON_H).into());
    let allow = Rectangle::new((x + PAD + bw + GAP, by).into(), (bw, BUTTON_H).into());
    PromptLayout { card, allow, deny }
}

struct Prompt {
    app: String,
    icon: Option<std::path::PathBuf>,
    /// `(scale, dark)`: the raster is only rebuilt when one of these changes.
    key: Option<(i32, bool)>,
    buf: Option<MemoryRenderBuffer>,
}

static PROMPT: Mutex<Option<Prompt>> = Mutex::new(None);

/// Shows the card for `app`, unless one is already up.
fn show_prompt(app: &str, icon: Option<std::path::PathBuf>) {
    let mut guard = PROMPT.lock().unwrap();
    if guard.is_some() {
        return;
    }
    *guard = Some(Prompt { app: app.to_string(), icon, key: None, buf: None });
}

fn close_prompt() {
    *PROMPT.lock().unwrap() = None;
}

/// The application the card is asking about, if a card is up.
pub fn prompt_app() -> Option<String> {
    PROMPT.lock().unwrap().as_ref().map(|p| p.app.clone())
}

pub fn prompt_open() -> bool {
    PROMPT.lock().unwrap().is_some()
}

/// Which button (if any) is under `pos`. `true` is Allow, `false` is Deny.
pub fn prompt_hit(zone: Rectangle<i32, Logical>, pos: Point<f64, Logical>) -> Option<bool> {
    if !prompt_open() {
        return None;
    }
    let layout = prompt_layout(zone);
    if layout.allow.to_f64().contains(pos) {
        Some(true)
    } else if layout.deny.to_f64().contains(pos) {
        Some(false)
    } else {
        None
    }
}

/// The card's pixels. Drawn in logical-pixel coordinates, scaled by `sc`.
/// VamoraUI: zinc surfaces, pill buttons, the primary button stays neutral.
fn rasterize_prompt(app: &str, icon: Option<&std::path::Path>, sc: i32, dark: bool) -> Vec<u8> {
    let f = sc as f32;
    let mut c = Canvas::new(PROMPT_W * sc, PROMPT_H * sc);
    let zinc = |v: u32| [((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0];
    let (fg, muted, quiet, primary, on_primary) = if dark {
        (zinc(0xf4f4f5), zinc(0xa1a1aa), zinc(0x27272a), zinc(0xf4f4f5), zinc(0x18181b))
    } else {
        (zinc(0x18181b), zinc(0x71717a), zinc(0xf4f4f5), zinc(0x18181b), zinc(0xfafafa))
    };

    let size = 64 * sc;
    let ix = (PROMPT_W * sc - size) / 2;
    match icon.and_then(|p| crate::notify_icons::load_square(p, size as u32)) {
        Some(img) => c.blit(&img, ix, 28 * sc, 16.0 * f),
        None => c.avatar(app, ix, 28 * sc, size, dark),
    }

    let (w, side) = (PROMPT_W as f32 * f, 24.0 * f);
    let centred = |c: &mut Canvas, text: &str, baseline: f32, px: f32, color: [f32; 3]| {
        let x = ((w - text_width(text, px * f)) / 2.0).max(side);
        draw_text(c, text, x, baseline * f, px * f, color, 1.0, w - side);
    };
    centred(&mut c, app, 126.0, 19.0, fg);
    centred(&mut c, "wants to see your screen", 151.0, 14.0, fg);
    centred(&mut c, "Everything on it will be visible, including", 178.0, 12.0, muted);
    centred(&mut c, "messages and notifications.", 194.0, 12.0, muted);

    let layout = prompt_layout(Rectangle::new((0, 0).into(), (PROMPT_W, PROMPT_H).into()));
    let button = |c: &mut Canvas, r: Rectangle<i32, Logical>, text: &str, fill: [f32; 3], color: [f32; 3]| {
        let (x, y, bw, bh) = (r.loc.x * sc, r.loc.y * sc, r.size.w * sc, r.size.h * sc);
        c.rounded_rect(x, y, bw, bh, bh as f32 / 2.0, fill, 1.0);
        let px = 13.5 * f;
        let tx = x as f32 + (bw as f32 - text_width(text, px)) / 2.0;
        draw_text(c, text, tx, y as f32 + bh as f32 / 2.0 + px * 0.36, px, color, 1.0, (x + bw) as f32);
    };
    button(&mut c, layout.deny, "Don\u{2019}t allow", quiet, fg);
    button(&mut c, layout.allow, "Allow", primary, on_primary);

    c.into_argb()
}

/// The card, frontmost, in the render scene. Called from `render::scene_elements`.
pub fn prompt_layers(
    renderer: &mut GlesRenderer,
    zone: Rectangle<i32, Logical>,
    scale: Scale<f64>,
    dark: bool,
    frame_prog: Option<GlesPixelProgram>,
) -> Vec<SceneElement> {
    let mut out = Vec::new();
    let mut guard = PROMPT.lock().unwrap();
    let Some(prompt) = guard.as_mut() else {
        return out;
    };

    let sc = scale.x.ceil().max(1.0) as i32;
    if prompt.key != Some((sc, dark)) || prompt.buf.is_none() {
        let bytes = rasterize_prompt(&prompt.app, prompt.icon.as_deref(), sc, dark);
        let buf = MemoryRenderBuffer::from_slice(
            &bytes,
            Fourcc::Argb8888,
            (PROMPT_W * sc, PROMPT_H * sc),
            sc,
            Transform::Normal,
            None,
        );
        prompt.key = Some((sc, dark));
        prompt.buf = Some(buf);
    }

    let layout = prompt_layout(zone);
    if let Some(buf) = prompt.buf.as_ref()
        && let Ok(el) = MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            layout.card.loc.to_f64().to_physical(scale),
            buf,
            Some(1.0),
            None,
            None,
            Kind::Unspecified,
        )
    {
        out.push(SceneElement::Title(el));
    }

    if let Some(fp) = frame_prog {
        let (tint, border) = if dark {
            ((0.094f32, 0.094f32, 0.106f32), [1.0f32, 1.0, 1.0, 0.10])
        } else {
            ((1.0f32, 1.0f32, 1.0f32), [0.0f32, 0.0, 0.0, 0.09])
        };
        out.push(SceneElement::Frame(PixelShaderElement::new(
            fp,
            layout.card,
            None,
            1.0,
            frame_uniforms_full(
                28.0 * scale.x as f32,
                tint,
                [0.0; 4],
                scale.x as f32,
                border,
            ),
            Kind::Unspecified,
        )));
    }
    out
}

// ---------------------------------------------------------------------------
// Queueing
// ---------------------------------------------------------------------------

impl State {
    /// Queues a capture: straight to the render loop if this application may
    /// capture, otherwise it waits behind the permission card.
    fn request_capture(&mut self, job: Job) {
        if job.trusted || self.capture.allowed.contains(&job.app) {
            self.capture.jobs.push(job);
        } else if self.capture.denied.contains(&job.app) {
            job.fail("the application was not allowed to capture");
        } else {
            let (app, icon) = (job.app.clone(), job.icon.clone());
            self.capture.waiting.push(job);
            show_prompt(&app, icon);
        }
    }

    /// Drops the card if nothing is waiting behind it any more (the client quit).
    fn refresh_prompt(&mut self) {
        let Some(app) = prompt_app() else { return };
        if self.capture.waiting.iter().any(|job| job.app == app) {
            return;
        }
        close_prompt();
        if let Some(next) = self.capture.waiting.first() {
            show_prompt(&next.app.clone(), next.icon.clone());
        }
    }

    /// Allow or Deny was clicked (or Escape was pressed, which denies).
    pub fn capture_answer(&mut self, allow: bool) {
        let Some(app) = prompt_app() else {
            return;
        };
        close_prompt();
        if allow {
            self.capture.allowed.insert(app.clone());
        } else {
            self.capture.denied.insert(app.clone());
        }

        let waiting = std::mem::take(&mut self.capture.waiting);
        for job in waiting {
            if job.app == app {
                if allow {
                    self.capture.jobs.push(job);
                } else {
                    job.fail("the application was not allowed to capture");
                }
            } else {
                self.capture.waiting.push(job);
            }
        }

        if let Some(next) = self.capture.waiting.first() {
            show_prompt(&next.app.clone(), next.icon.clone());
        }
    }
}

// ---------------------------------------------------------------------------
// Rendering a frame
// ---------------------------------------------------------------------------

/// Draws the whole output into an offscreen texture, exactly as the screen
/// looks right now.
fn render_snapshot(
    renderer: &mut GlesRenderer,
    space: &Space<Window>,
    output: &Output,
    look: &WmLook,
) -> Option<GlesTexture> {
    let mode = output.current_mode()?;
    if mode.size.w <= 0 || mode.size.h <= 0 {
        return None;
    }
    let size: Size<i32, BufferCoords> = (mode.size.w, mode.size.h).into();
    let scale = Scale::from(output.current_scale().fractional_scale());
    let elements = crate::render::scene_elements(renderer, space, output, look);
    let damage = [Rectangle::from_size(mode.size)];
    let mut tex = renderer.create_buffer(Fourcc::Abgr8888, size).ok()?;
    {
        let mut target = renderer.bind(&mut tex).ok()?;
        let mut frame = renderer
            .render(&mut target, mode.size, output.current_transform())
            .ok()?;
        frame
            .clear(smithay::backend::renderer::Color32F::BLACK, &damage)
            .ok()?;
        draw_render_elements(&mut frame, scale, &elements, &damage).ok()?;
        frame.finish().ok()?;
    }
    Some(tex)
}

/// Copies `src` out of the snapshot and into the client's shared-memory buffer.
fn write_shm(
    renderer: &mut GlesRenderer,
    snapshot: &GlesTexture,
    src: Rectangle<i32, BufferCoords>,
    buffer: &WlBuffer,
) -> Result<(), String> {
    let (format, stride, offset) =
        with_buffer_contents(buffer, |_, _, data| (data.format, data.stride, data.offset))
            .map_err(|err| format!("unreadable buffer: {err:?}"))?;
    let fourcc = shm_format_to_fourcc(format).ok_or_else(|| format!("unsupported format {format:?}"))?;
    match fourcc {
        Fourcc::Xrgb8888 | Fourcc::Argb8888 => {}
        other => return Err(format!("unsupported format {other:?}")),
    }

    let mapping = renderer
        .copy_texture(snapshot, src, fourcc)
        .map_err(|err| format!("read back failed: {err}"))?;
    // No row flip: an offscreen texture already reads back in buffer order.
    // (`GlesMapping::flipped` describes framebuffer read-backs.)
    let size = mapping.size();
    let bytes = renderer
        .map_texture(&mapping)
        .map_err(|err| format!("could not map the read-back: {err}"))?;

    let (w, h) = (size.w as usize, size.h as usize);
    let needed = if h == 0 {
        0
    } else {
        offset as usize + (h - 1) * stride as usize + w * 4
    };

    with_buffer_contents_mut(buffer, |dst, len, data| {
        if needed > len {
            return Err("buffer is too small");
        }
        let stride = data.stride as usize;
        for row in 0..h {
            let from = row * w * 4;
            let to = data.offset as usize + row * stride;
            // Safety: `needed` was checked against the pool length above.
            unsafe {
                std::ptr::copy_nonoverlapping(bytes.as_ptr().add(from), dst.add(to), w * 4);
            }
        }
        Ok(())
    })
    .map_err(|err| format!("unwritable buffer: {err:?}"))?
    .map_err(|err| err.to_string())
}

/// Draws the screen straight into a client's GPU buffer (screen sharing
/// through the portal on real hardware).
fn write_dmabuf(
    renderer: &mut GlesRenderer,
    space: &Space<Window>,
    output: &Output,
    look: &WmLook,
    src: Rectangle<i32, BufferCoords>,
    mut dmabuf: Dmabuf,
) -> Result<(), String> {
    let mode = output.current_mode().ok_or("output has no mode")?;
    let scale = Scale::from(output.current_scale().fractional_scale());
    let elements: Vec<_> = crate::render::scene_elements(renderer, space, output, look)
        .into_iter()
        .map(|el| {
            // a region capture is the same scene shifted so `src` starts at 0,0
            RelocateRenderElement::from_element(el, (-src.loc.x, -src.loc.y), Relocate::Relative)
        })
        .collect();
    let size: Size<i32, Physical> = (src.size.w, src.size.h).into();
    let damage = [Rectangle::from_size(mode.size)];
    let mut target = renderer.bind(&mut dmabuf).map_err(|e| format!("bind failed: {e}"))?;
    let mut frame = renderer
        .render(&mut target, size, output.current_transform())
        .map_err(|e| format!("render failed: {e}"))?;
    frame
        .clear(smithay::backend::renderer::Color32F::BLACK, &damage)
        .map_err(|e| format!("clear failed: {e}"))?;
    draw_render_elements(&mut frame, scale, &elements, &damage)
        .map_err(|e| format!("draw failed: {e}"))?;
    let sync = frame.finish().map_err(|e| format!("finish failed: {e}"))?;
    // the client reads the buffer as soon as it hears `ready`
    sync.wait().map_err(|e| format!("gpu wait failed: {e}"))?;
    Ok(())
}

/// Fulfils every queued capture for `output`. Called by both backends right
/// after a frame was drawn, while the renderer is at hand.
pub fn process(
    renderer: &mut GlesRenderer,
    space: &Space<Window>,
    output: &Output,
    look: &WmLook,
    state: &mut CaptureState,
    presented: Duration,
) {
    if state.jobs.is_empty() {
        return;
    }

    let jobs = std::mem::take(&mut state.jobs);
    // One scene render serves every pending capture of this output.
    let mut snapshot: Option<Option<GlesTexture>> = None;

    for job in jobs {
        if !space.outputs().any(|o| o == &job.output) {
            job.fail("the output went away");
            continue;
        }
        if &job.output != output {
            state.jobs.push(job);
            continue;
        }
        let dmabuf = match &job.target {
            Target::Wlr { buffer, .. } => get_dmabuf(buffer).ok().cloned(),
            Target::Ext { .. } => None,
        };
        let written = match (dmabuf, &job.target) {
            (Some(dmabuf), _) => write_dmabuf(renderer, space, output, look, job.src, dmabuf),
            (None, target) => {
                let snap = snapshot
                    .get_or_insert_with(|| render_snapshot(renderer, space, output, look));
                match (snap.as_ref(), target) {
                    (None, _) => Err("could not render the screen".to_string()),
                    (Some(snap), Target::Wlr { buffer, .. }) => write_shm(renderer, snap, job.src, buffer),
                    (Some(snap), Target::Ext { frame }) => write_shm(renderer, snap, job.src, &frame.buffer()),
                }
            }
        };

        match job.target {
            Target::Wlr { frame, with_damage, .. } => match written {
                Ok(()) => {
                    if frame.is_alive() {
                        frame.flags(zwlr_screencopy_frame_v1::Flags::empty());
                        if with_damage {
                            frame.damage(
                                0,
                                0,
                                job.src.size.w.max(0) as u32,
                                job.src.size.h.max(0) as u32,
                            );
                        }
                        let secs = presented.as_secs();
                        frame.ready(
                            (secs >> 32) as u32,
                            (secs & 0xffff_ffff) as u32,
                            presented.subsec_nanos(),
                        );
                    }
                }
                Err(err) => {
                    warn!("screencopy failed: {err}");
                    if frame.is_alive() {
                        frame.failed();
                    }
                }
            },
            Target::Ext { frame } => {
                if frame.has_failed() {
                    continue;
                }
                match written {
                    Ok(()) => frame.success(Transform::Normal, None, presented),
                    Err(err) => {
                        warn!("image copy capture failed: {err}");
                        frame.fail(FailureReason::Unknown);
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// wlr-screencopy
// ---------------------------------------------------------------------------

impl GlobalDispatch<ZwlrScreencopyManagerV1, ()> for State {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<ZwlrScreencopyManagerV1>,
        _: &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(resource, ());
    }
}

impl Dispatch<ZwlrScreencopyManagerV1, (), State> for State {
    fn request(
        _state: &mut Self,
        _client: &Client,
        _: &ZwlrScreencopyManagerV1,
        request: zwlr_screencopy_manager_v1::Request,
        _: &(),
        _dh: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        use zwlr_screencopy_manager_v1::Request as R;
        match request {
            R::CaptureOutput { frame, overlay_cursor, output } => {
                make_frame(init, frame, overlay_cursor != 0, &output, None);
            }
            R::CaptureOutputRegion { frame, overlay_cursor, output, x, y, width, height } => {
                let region = Rectangle::new((x, y).into(), (width.max(0), height.max(0)).into());
                make_frame(init, frame, overlay_cursor != 0, &output, Some(region));
            }
            R::Destroy => {}
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn make_frame(
    init: &mut DataInit<'_, State>,
    frame: New<ZwlrScreencopyFrameV1>,
    overlay_cursor: bool,
    wl_output: &WlOutput,
    region: Option<Rectangle<i32, Logical>>,
) {
    let output = Output::from_resource(wl_output);
    let Some(output) = output else {
        let frame = init.init(frame, FrameData {
            output: None,
            src: Rectangle::from_size((0, 0).into()),
            used: AtomicBool::new(false),
        });
        frame.failed();
        return;
    };

    let Some(mode) = output.current_mode() else {
        let frame = init.init(frame, FrameData {
            output: None,
            src: Rectangle::from_size((0, 0).into()),
            used: AtomicBool::new(false),
        });
        frame.failed();
        return;
    };

    let scale = output.current_scale().fractional_scale();
    let logical: Rectangle<i32, Logical> = Rectangle::from_size((
        (mode.size.w as f64 / scale).round() as i32,
        (mode.size.h as f64 / scale).round() as i32,
    ).into());

    // The region is in output-logical coordinates and clipped to the output.
    let region = region
        .and_then(|r| r.intersection(logical))
        .unwrap_or(logical);
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let src = Rectangle::<i32, BufferCoords>::new(
        (px(region.loc.x), px(region.loc.y)).into(),
        (px(region.size.w).max(0), px(region.size.h).max(0)).into(),
    );

    let obj = init.init(
        frame,
        FrameData { output: Some(output), src, used: AtomicBool::new(false) },
    );

    // Exactly one shm `buffer` event, like wlroots: clients bound below v3
    // (grim 1.4) call `copy` on every one they receive. Version 3 also wants
    // `buffer_done` after it.
    let (w, h) = (src.size.w.max(0) as u32, src.size.h.max(0) as u32);
    obj.buffer(SHM_FORMATS[0], w, h, w * 4);
    if obj.version() >= 3 {
        // xdg-desktop-portal-wlr 0.7 refuses to start a cast without this event,
        // and on real GPUs it then hands us dmabufs (see `write_dmabuf`).
        obj.linux_dmabuf(Fourcc::Xrgb8888 as u32, w, h);
        obj.buffer_done();
    }
    let _ = overlay_cursor;
}

impl Dispatch<ZwlrScreencopyFrameV1, FrameData, State> for State {
    fn request(
        state: &mut Self,
        client: &Client,
        resource: &ZwlrScreencopyFrameV1,
        request: zwlr_screencopy_frame_v1::Request,
        data: &FrameData,
        dh: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        use zwlr_screencopy_frame_v1::Request as R;
        let (buffer, with_damage) = match request {
            R::Copy { buffer } => (buffer, false),
            R::CopyWithDamage { buffer } => (buffer, true),
            R::Destroy => return,
            _ => return,
        };

        // One buffer per frame object, once.
        if data.used.swap(true, Ordering::SeqCst) {
            resource.post_error(
                zwlr_screencopy_frame_v1::Error::AlreadyUsed,
                "this frame was already used for a copy",
            );
            return;
        }

        let Some(output) = data.output.clone() else {
            resource.failed();
            return;
        };

        // The buffer has to be one of the sizes and formats we announced.
        let dimensions = smithay::backend::renderer::buffer_dimensions(&buffer);
        if dimensions != Some(data.src.size) {
            resource.post_error(
                zwlr_screencopy_frame_v1::Error::InvalidBuffer,
                "buffer size does not match the frame",
            );
            return;
        }
        let format_ok = match get_dmabuf(&buffer) {
            Ok(dmabuf) => matches!(dmabuf.format().code, Fourcc::Xrgb8888 | Fourcc::Argb8888),
            Err(_) => matches!(
                with_buffer_contents(&buffer, |_, _, data| data.format),
                Ok(f) if SHM_FORMATS.contains(&f)
            ),
        };
        if !format_ok {
            resource.post_error(
                zwlr_screencopy_frame_v1::Error::InvalidBuffer,
                "buffer format does not match the frame",
            );
            return;
        }

        let who = crate::appid::of_client(Some(client), dh);
        let job = Job {
            app: who.name,
            icon: who.icon,
            trusted: trusted(Some(client), dh),
            output,
            src: data.src,
            target: Target::Wlr { frame: resource.clone(), buffer, with_damage },
        };
        state.request_capture(job);
    }

    fn destroyed(state: &mut Self, _: ClientId, resource: &ZwlrScreencopyFrameV1, _: &FrameData) {
        // A client that gives up while its capture waits behind the card.
        state.capture.waiting.retain(|job| match &job.target {
            Target::Wlr { frame, .. } => frame != resource,
            Target::Ext { .. } => true,
        });
        state.refresh_prompt();
    }
}

// ---------------------------------------------------------------------------
// ext-image-copy-capture
// ---------------------------------------------------------------------------

impl ImageCaptureSourceHandler for State {}

impl OutputCaptureSourceHandler for State {
    fn output_capture_source_state(&mut self) -> &mut OutputCaptureSourceState {
        &mut self.output_capture_source
    }

    fn output_source_created(&mut self, source: ImageCaptureSource, output: &Output) {
        source.user_data().insert_if_missing(|| output.downgrade());
    }
}

fn source_output(source: &ImageCaptureSource) -> Option<Output> {
    source
        .user_data()
        .get::<WeakOutput>()
        .and_then(|weak| weak.upgrade())
}

fn constraints_for(output: &Output) -> Option<BufferConstraints> {
    let mode = output.current_mode()?;
    Some(BufferConstraints {
        size: (mode.size.w, mode.size.h).into(),
        shm: SHM_FORMATS.to_vec(),
        dma: None,
    })
}

impl ImageCopyCaptureHandler for State {
    fn image_copy_capture_state(&mut self) -> &mut ImageCopyCaptureState {
        &mut self.image_copy_capture
    }

    fn capture_constraints(&mut self, source: &ImageCaptureSource) -> Option<BufferConstraints> {
        let output = source_output(source)?;
        constraints_for(&output)
    }

    fn new_session(&mut self, session: Session) {
        self.capture.sessions.retain(|s| s.alive());
        self.capture.sessions.push(session);
    }

    fn frame(&mut self, session: &SessionRef, frame: Frame) {
        let Some(output) = source_output(&session.source()) else {
            frame.fail(FailureReason::Unknown);
            return;
        };
        let buffer = frame.buffer();
        let Some(dimensions) = smithay::backend::renderer::buffer_dimensions(&buffer) else {
            frame.fail(FailureReason::BufferConstraints);
            return;
        };
        let Some(constraints) = constraints_for(&output) else {
            frame.fail(FailureReason::Unknown);
            return;
        };
        if dimensions != constraints.size {
            frame.fail(FailureReason::BufferConstraints);
            return;
        }

        let who = crate::appid::of_client(session.client().as_ref(), &self.display_handle);
        let job = Job {
            app: who.name,
            icon: who.icon,
            trusted: trusted(session.client().as_ref(), &self.display_handle),
            output,
            src: Rectangle::from_size(dimensions),
            target: Target::Ext { frame },
        };
        self.request_capture(job);
    }

    fn frame_aborted(&mut self, aborted: FrameRef) {
        let same = |frame: &Frame| *frame == aborted;
        self.capture.waiting.retain(|job| match &job.target {
            Target::Ext { frame } => !same(frame),
            Target::Wlr { .. } => true,
        });
        self.refresh_prompt();
        self.capture.jobs.retain(|job| match &job.target {
            Target::Ext { frame } => !same(frame),
            Target::Wlr { .. } => true,
        });
    }

    fn session_destroyed(&mut self, _session: SessionRef) {
        self.capture.sessions.retain(|s| s.alive());
    }
}

/// Registers the ext-image-capture-source / ext-image-copy-capture globals.
pub fn install(
    dh: &DisplayHandle,
) -> (ImageCaptureSourceState, OutputCaptureSourceState, ImageCopyCaptureState) {
    (
        ImageCaptureSourceState::new(),
        OutputCaptureSourceState::new::<State>(dh),
        ImageCopyCaptureState::new::<State>(dh),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_sit_inside_the_card_and_do_not_overlap() {
        let layout = prompt_layout(Rectangle::new((0, 0).into(), (1280, 800).into()));
        assert!(layout.card.contains_rect(layout.allow));
        assert!(layout.card.contains_rect(layout.deny));
        assert!(!layout.allow.overlaps(layout.deny));
        // Allow is the right-hand button, like every other dialog.
        assert!(layout.allow.loc.x > layout.deny.loc.x);
    }

    #[test]
    fn card_is_centred() {
        let zone = Rectangle::<i32, Logical>::new((0, 0).into(), (1280, 800).into());
        let layout = prompt_layout(zone);
        assert_eq!(layout.card.loc.x, (1280 - PROMPT_W) / 2);
        assert_eq!(layout.card.loc.y, (800 - PROMPT_H) / 2);
    }

    #[test]
    fn app_names_read_like_names() {
        assert_eq!(pretty_app("grim"), "Screenshot");
        assert_eq!(pretty_app("org.gnome.Calculator"), "Calculator");
        assert_eq!(pretty_app("google-chrome-stable"), "Google Chrome Stable");
        assert_eq!(pretty_app("xdg-desktop-portal-wlr"), "Screen sharing");
        assert_eq!(pretty_app(""), "An application");
    }
}
