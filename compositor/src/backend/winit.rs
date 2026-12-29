//! Nested backend: a window inside another Wayland / X11 session.
//!
//! This is the development and CI backend; it needs no GPU access beyond what
//! the host session already gives the window. Based on Smithay's smallvil and
//! anvil winit backends (MIT).

use std::time::Duration;

use smithay::{
    backend::{
        egl::EGLDevice,
        renderer::{
            ImportDma, ImportMemWl, damage::OutputDamageTracker,
            element::{Kind, surface::{WaylandSurfaceRenderElement, render_elements_from_surface_tree}},
            gles::GlesRenderer,
        },
        winit::{self, WinitEvent, WinitGraphicsBackend},
    },
    desktop::layer_map_for_output,
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::{
        calloop::EventLoop,
        winit::{
            cursor::{Cursor, CursorIcon},
            dpi::LogicalSize,
            window::WindowAttributes,
        },
        wayland_server::Display,
    },
    utils::Transform,
    utils::IsAlive,
    wayland::dmabuf::DmabufFeedbackBuilder,
};
use tracing::{info, warn};

use crate::{backend::Backend, render::{SceneElement, scene_elements}, state::State};

pub const OUTPUT_NAME: &str = "winit";
/// Background shown behind everything (Althyn's `bgPrimary` in dark mode).
const CLEAR_COLOR: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

pub struct WinitData {
    pub backend: WinitGraphicsBackend<GlesRenderer>,
    pub damage_tracker: OutputDamageTracker,
    pub output: Output,
}

impl WinitData {
    pub fn import_dmabuf(&mut self, dmabuf: &smithay::backend::allocator::dmabuf::Dmabuf) -> bool {
        self.backend.renderer().import_dmabuf(dmabuf, None).is_ok()
    }
}

pub fn init(
    event_loop: &mut EventLoop<'static, State>,
    display: Display<State>,
    size: Option<(f64, f64)>,
) -> Result<State, Box<dyn std::error::Error>> {
    let (width, height) = size.unwrap_or((1280.0, 800.0));
    let attributes = WindowAttributes::default()
        .with_surface_size(LogicalSize::new(width, height))
        .with_title("Althyn")
        .with_visible(true);
    let (mut graphics, winit_source) = winit::init_from_attributes::<GlesRenderer>(attributes)
        .map_err(|err| format!("could not open a nested window: {err}"))?;
    // The compositor does not draw a cursor itself when nested; without this
    // the host shows its default root cursor (an X) over our window.
    graphics.window().set_cursor(Cursor::Icon(CursorIcon::Default));

    let mode = Mode {
        size: graphics.window_size(),
        refresh: 60_000,
    };
    let output = Output::new(
        OUTPUT_NAME.to_string(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "Vamora".into(),
            model: "Winit".into(),
            serial_number: "Unknown".into(),
        },
    );
    // Nested runs have no `display.scale` at startup (the DRM backend applies it); this lets a
    // nested session be tried at another scale: `ALTHYN_SCALE=2`.
    let scale = std::env::var("ALTHYN_SCALE")
        .ok()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .map(|v| smithay::output::Scale::Fractional(v.clamp(0.75, 3.0)));
    output.change_current_state(
        Some(mode),
        Some(Transform::Flipped180),
        scale,
        Some((0, 0).into()),
    );
    output.set_preferred(mode);

    // linux-dmabuf: lets GPU clients (Qt Quick, Mesa) hand over buffers
    // without a copy. v4 feedback needs the render node of the EGL device.
    let renderer = graphics.renderer();
    let render_node = EGLDevice::device_for_display(renderer.egl_context().display())
        .and_then(|device| device.try_get_render_node());
    let dmabuf_formats = renderer.dmabuf_formats();
    let shm_formats = renderer.shm_formats();
    let default_feedback = match render_node {
        Ok(Some(node)) => DmabufFeedbackBuilder::new(node.dev_id(), dmabuf_formats.clone())
            .build()
            .ok(),
        Ok(None) => {
            warn!("no render node for the EGL device, advertising linux-dmabuf v3");
            None
        }
        Err(err) => {
            warn!(
                ?err,
                "could not query the EGL device, advertising linux-dmabuf v3"
            );
            None
        }
    };

    let damage_tracker = OutputDamageTracker::from_output(&output);
    let data = WinitData {
        backend: graphics,
        damage_tracker,
        output: output.clone(),
    };
    let mut state = State::new(
        event_loop,
        display,
        Backend::Winit(Box::new(data)),
        OUTPUT_NAME,
    );

    let dh = state.display_handle.clone();
    output.create_global::<State>(&dh);
    state.space.map_output(&output, (0, 0));
    state.shm_state.update_formats(shm_formats);
    match default_feedback {
        Some(feedback) => {
            state
                .dmabuf_state
                .create_global_with_default_feedback::<State>(&dh, &feedback);
        }
        None => {
            state
                .dmabuf_state
                .create_global::<State>(&dh, dmabuf_formats);
        }
    }

    event_loop
        .handle()
        .insert_source(winit_source, move |event, _, state| match event {
            WinitEvent::Resized { size, .. } => {
                let mode = Mode {
                    size,
                    refresh: 60_000,
                };
                if let Some(output) = state.space.outputs().next().cloned() {
                    output.change_current_state(Some(mode), None, None, None);
                    output.set_preferred(mode);
                    layer_map_for_output(&output).arrange();
                }
            }
            WinitEvent::Input(event) => state.process_input_event(event),
            WinitEvent::Redraw => state.winit_redraw(),
            WinitEvent::CloseRequested => state.loop_signal.stop(),
            WinitEvent::Focus(_) => {}
        })
        .map_err(|err| format!("could not register the winit event source: {err}"))?;

    info!("nested backend ready");
    Ok(state)
}

impl State {
    fn winit_redraw(&mut self) {
        // The drag icon (if a client is dragging something) follows the pointer.
        let pointer_location = self
            .seat
            .get_pointer()
            .map(|pointer| pointer.current_location())
            .unwrap_or_default();
        let dnd_icon = self
            .dnd_icon
            .as_ref()
            .filter(|icon| icon.surface.alive())
            .map(|icon| (icon.surface.clone(), icon.effective_offset()));

        #[allow(irrefutable_let_patterns)]
        let Backend::Winit(data) = &mut self.backend else {
            return;
        };
        // nested: the host draws the pointer, in the shape apps ask for
        if let smithay::input::pointer::CursorImageStatus::Named(icon) = &self.cursor_status {
            data.backend.window().set_cursor(Cursor::Icon(*icon));
        }
        let output = data.output.clone();
        let mut look = crate::render::WmLook::new(&self.config, &self.overview, self.layout_mode);
        look.hidden = (self.lock.locked || self.lock.screen_off).then_some(self.lock.screen_off);
        let size = data.backend.window_size();
        if size.w == 0 || size.h == 0 {
            return;
        }

        let age = data.backend.buffer_age().unwrap_or(0);
        let damage = {
            let Ok((renderer, mut framebuffer)) = data.backend.bind() else {
                warn!("could not bind the nested framebuffer");
                return;
            };
            let mut elements: Vec<SceneElement> = match &dnd_icon {
                Some((surface, offset)) => render_elements_from_surface_tree::<_, WaylandSurfaceRenderElement<GlesRenderer>>(
                    renderer,
                    surface,
                    (pointer_location + offset.to_f64())
                        .to_physical(1.0)
                        .to_i32_round(),
                    1.0,
                    1.0,
                    Kind::Unspecified,
                )
                .into_iter()
                .map(SceneElement::Surface)
                .collect(),
                None => Vec::new(),
            };
            elements.extend(scene_elements(renderer, &self.space, &output, &look));
            match data.damage_tracker.render_output(
                renderer,
                &mut framebuffer,
                age,
                &elements,
                CLEAR_COLOR,
            ) {
                Ok(result) => {
                    let damaged = result.damage.cloned();
                    // ALTHYN_DUMP=<dir>: write every changed frame as a PNG (for
                    // recording animations with the virtual clock, ALTHYN_VCLOCK)
                    if damaged.is_some()
                        && let Some(dir) = std::env::var_os("ALTHYN_DUMP")
                    {
                        use smithay::backend::renderer::ExportMem;
                        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                        let region = smithay::utils::Rectangle::<i32, smithay::utils::Buffer>::from_size((size.w, size.h).into());
                        if let Ok(map) = renderer.copy_framebuffer(&framebuffer, region, smithay::backend::allocator::Fourcc::Abgr8888)
                        {
                            let flipped = smithay::backend::renderer::TextureMapping::flipped(&map);
                            if let Ok(bytes) = renderer.map_texture(&map) {
                                let (w, h) = (size.w as usize, size.h as usize);
                                let mut px = Vec::with_capacity(bytes.len());
                                for row in 0..h {
                                    let r = if flipped { h - 1 - row } else { row };
                                    px.extend_from_slice(&bytes[r * w * 4..(r + 1) * w * 4]);
                                }
                                if let Some(img) = image::RgbaImage::from_raw(w as u32, h as u32, px) {
                                    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                    let _ = img.save(std::path::Path::new(&dir).join(format!("f{n:05}.png")));
                                }
                            }
                        }
                    }
                    damaged
                }
                Err(err) => {
                    warn!("render error: {err}");
                    None
                }
            }
        };
        // Screenshots / recordings: fulfil queued copies while the renderer is held.
        crate::capture::process(
            data.backend.renderer(),
            &self.space,
            &output,
            &look,
            &mut self.capture,
            self.start_time.elapsed(),
        );
        if let Some(damage) = damage {
            if let Err(err) = data.backend.submit(Some(&damage)) {
                warn!("failed to submit the frame: {err}");
            }
        }

        self.send_frames(&output);
        self.space.refresh();
        self.popups.cleanup();
        let _ = self.display_handle.flush_clients();

        // Keep rendering: ask the host for the next frame.
        #[allow(irrefutable_let_patterns)]
        if let Backend::Winit(data) = &self.backend {
            data.backend.window().request_redraw();
        }
    }

    /// Tells every visible client that it may draw its next frame.
    pub fn send_frames(&self, output: &Output) {
        let time = self.start_time.elapsed();
        let throttle = Some(Duration::ZERO);

        for window in self.space.elements() {
            window.send_frame(output, time, throttle, |_, _| Some(output.clone()));
        }
        for layer in layer_map_for_output(output).layers() {
            layer.send_frame(output, time, throttle, |_, _| Some(output.clone()));
        }
    }
}
