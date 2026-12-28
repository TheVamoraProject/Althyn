//! Droidian phones: Android's hwcomposer through libhybris (no DRM/KMS), with
//! libinput and libseat for input. One built-in screen.
//!
//! EGL and the screen are set up in `hwc_shim.c`; this renders into the
//! hwcomposer native window, which presents each swapped buffer.

use std::{
    ffi::{c_int, c_void},
    sync::Arc,
    time::Duration,
};

use smithay::{
    backend::{
        egl::{
            EGLContext, EGLDisplay, EGLError, EGLSurface,
            context::{GlAttributes, PixelFormatRequirements},
            display::EGLDisplayHandle,
            ffi,
            native::EGLNativeSurface,
        },
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        renderer::{Bind, ImportEgl, ImportMemWl, damage::OutputDamageTracker, gles::GlesRenderer},
        session::{Event as SessionEvent, Session, libseat::LibSeatSession},
    },
    output::{Mode, Output, PhysicalProperties, Scale, Subpixel},
    reexports::{
        calloop::{
            EventLoop,
            timer::{TimeoutAction, Timer},
        },
        input::Libinput,
        wayland_server::Display,
    },
    utils::Transform,
};
use tracing::{error, info, warn};

use crate::{backend::Backend, render::scene_elements, state::State};

pub const OUTPUT_NAME: &str = "hwc";

#[repr(C)]
struct Screen {
    width: c_int,
    height: c_int,
    dpi: f32,
    vsync_ns: i64,
    egl_display: *const c_void,
    egl_config: *const c_void,
    window: *const c_void,
}

unsafe extern "C" {
    fn althyn_hwc_open(out: *mut Screen) -> c_int;
    fn althyn_hwc_power(on: c_int) -> c_int;
}

struct Window(*const c_void);
// SAFETY: only used on the compositor thread; the trait merely requires Send.
unsafe impl Send for Window {}

unsafe impl EGLNativeSurface for Window {
    unsafe fn create(
        &self,
        display: &Arc<EGLDisplayHandle>,
        config: ffi::egl::types::EGLConfig,
    ) -> Result<*const c_void, EGLError> {
        // SAFETY: the window lives as long as the process.
        let surface = unsafe { ffi::egl::CreateWindowSurface(***display, config, self.0 as _, std::ptr::null()) };
        if surface == ffi::egl::NO_SURFACE {
            return Err(EGLError::BadSurface);
        }
        Ok(surface)
    }
}

pub struct HwcData {
    pub renderer: GlesRenderer,
    surface: EGLSurface,
    pub output: Output,
    tracker: OutputDamageTracker,
    /// Only answers "did anything change since the last frame?".
    changes: OutputDamageTracker,
    powered: bool,
    active: bool,
    backlight: Option<Backlight>,
}

/// Powering the panel off through hwcomposer can leave the LCD's light on, so
/// it is also dimmed to zero, through logind (no root needed).
struct Backlight {
    subsystem: &'static str,
    name: String,
    /// Level to restore; set while the screen is dark.
    saved: Option<u32>,
}

impl Backlight {
    fn find() -> Option<Self> {
        let (subsystem, name) = std::fs::read_dir("/sys/class/backlight")
            .ok()
            .and_then(|mut dir| dir.find_map(|e| e.ok()))
            .map(|e| ("backlight", e.file_name().to_string_lossy().into_owned()))
            .or_else(|| {
                std::path::Path::new("/sys/class/leds/lcd-backlight")
                    .exists()
                    .then(|| ("leds", "lcd-backlight".to_string()))
            })?;
        let backlight = Self { subsystem, name, saved: None };
        // left dark by a crash while the screen was off
        if backlight.read("brightness") == Some(0) {
            backlight.write(backlight.read("max_brightness").unwrap_or(255) / 2);
        }
        Some(backlight)
    }

    fn read(&self, file: &str) -> Option<u32> {
        let path = format!("/sys/class/{}/{}/{file}", self.subsystem, self.name);
        std::fs::read_to_string(path).ok()?.trim().parse().ok()
    }

    fn write(&self, level: u32) {
        let done = std::process::Command::new("busctl")
            .args(["call", "org.freedesktop.login1", "/org/freedesktop/login1/session/auto"])
            .args(["org.freedesktop.login1.Session", "SetBrightness", "ssu", self.subsystem, &self.name])
            .arg(level.to_string())
            .status();
        if !done.is_ok_and(|s| s.success()) {
            warn!("could not set the backlight");
        }
    }

    fn set_dark(&mut self, dark: bool) {
        if dark && self.saved.is_none() {
            self.saved = self.read("brightness").filter(|v| *v > 0);
            self.write(0);
        } else if !dark && let Some(level) = self.saved.take() {
            self.write(level);
        }
    }
}

pub fn init(
    event_loop: &mut EventLoop<'static, State>,
    display: Display<State>,
) -> Result<State, Box<dyn std::error::Error>> {
    let (session, notifier) = LibSeatSession::new().map_err(|err| format!("no seat session: {err}"))?;
    let seat = session.seat();

    // SAFETY: the shim fills the whole struct when it returns non-zero.
    let screen = unsafe {
        let mut screen: Screen = std::mem::zeroed();
        if althyn_hwc_open(&mut screen) == 0 {
            return Err("hwcomposer did not start (see the `hwc:` lines above)".into());
        }
        screen
    };

    // SAFETY: an initialised display and a config of it, both never destroyed.
    let egl = unsafe { EGLDisplay::from_raw(screen.egl_display, screen.egl_config)? };
    let attributes = GlAttributes { version: (2, 0), profile: None, debug: false, vsync: false };
    let context = EGLContext::new_with_config(&egl, attributes, PixelFormatRequirements::_8_bit())?;
    let pixel_format = context.pixel_format().ok_or("no pixel format")?;
    let surface = unsafe {
        EGLSurface::new(&egl, pixel_format, context.config_id(), Window(screen.window))?
    };
    let mut renderer = unsafe { GlesRenderer::new(context)? };

    let size = (screen.width, screen.height);
    let refresh = if screen.vsync_ns > 0 { (1_000_000_000_000 / screen.vsync_ns) as i32 } else { 60_000 };
    let mode = Mode { size: size.into(), refresh };
    let scale = std::env::var("ALTHYN_SCALE")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .or_else(|| crate::config::get_setting("display.scale").and_then(|v| v.parse().ok()))
        .unwrap_or_else(|| if screen.dpi > 0.0 { (f64::from(screen.dpi) / 160.0 * 4.0).round() / 4.0 } else { 2.0 })
        .clamp(1.0, 4.0);
    let output = Output::new(
        OUTPUT_NAME.to_string(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "Android".into(),
            model: "hwcomposer".into(),
            serial_number: "Unknown".into(),
        },
    );
    output.change_current_state(Some(mode), Some(Transform::Flipped180), Some(Scale::Fractional(scale)), Some((0, 0).into()));
    output.set_preferred(mode);

    let shm_formats = renderer.shm_formats();
    // Clients draw with libhybris too: this creates the android_wlegl global.
    if let Err(err) = renderer.bind_wl_display(&display.handle()) {
        warn!("clients cannot use the GPU: {err}");
    }
    let data = HwcData {
        renderer,
        surface,
        tracker: OutputDamageTracker::from_output(&output),
        changes: OutputDamageTracker::from_output(&output),
        output: output.clone(),
        powered: true,
        active: true,
        backlight: Backlight::find(),
    };
    let mut state = State::new(event_loop, display, Backend::Hwc(Box::new(data)), &seat);
    output.create_global::<State>(&state.display_handle);
    state.space.map_output(&output, (0, 0));
    state.shm_state.update_formats(shm_formats);

    let handle = event_loop.handle();
    let mut libinput = Libinput::new_with_udev::<LibinputSessionInterface<LibSeatSession>>(session.into());
    libinput.udev_assign_seat(&seat).map_err(|_| format!("libinput could not use seat {seat}"))?;
    handle
        .insert_source(LibinputInputBackend::new(libinput.clone()), |event, _, state| {
            state.process_input_event(event);
        })
        .map_err(|err| format!("could not register libinput: {err}"))?;
    handle
        .insert_source(notifier, move |event, _, state| {
            let active = matches!(event, SessionEvent::ActivateSession);
            if active {
                if libinput.resume().is_err() {
                    error!("could not resume libinput");
                }
            } else {
                libinput.suspend();
            }
            if let Backend::Hwc(data) = &mut state.backend {
                data.active = active;
            }
        })
        .map_err(|err| format!("could not register the session: {err}"))?;

    handle
        .insert_source(Timer::immediate(), |_, _, state| TimeoutAction::ToDuration(state.hwc_frame()))
        .map_err(|err| format!("no render timer: {err}"))?;

    info!(?size, scale, "hwcomposer backend ready");
    Ok(state)
}

impl State {
    /// One turn of the render loop; returns the delay until the next.
    fn hwc_frame(&mut self) -> Duration {
        const FRAME: Duration = Duration::from_millis(8);
        const IDLE: Duration = Duration::from_millis(100);

        let mut look = crate::render::WmLook::new(&self.config, &self.overview, self.layout_mode);
        look.hidden = (self.lock.locked || self.lock.screen_off).then_some(self.lock.screen_off);
        let Backend::Hwc(data) = &mut self.backend else { return IDLE };
        if !data.active {
            return IDLE;
        }
        if let Some(backlight) = data.backlight.as_mut() {
            backlight.set_dark(self.lock.screen_off);
        }
        if self.lock.screen_off == data.powered {
            // SAFETY: the display was opened in `init`.
            if unsafe { althyn_hwc_power((!self.lock.screen_off) as c_int) } != 0 {
                data.powered = !self.lock.screen_off;
                data.changes = OutputDamageTracker::from_output(&data.output);
                data.tracker = OutputDamageTracker::from_output(&data.output);
            }
        }
        if !data.powered {
            return IDLE;
        }

        let output = data.output.clone();
        let elements = scene_elements(&mut data.renderer, &self.space, &output, &look);
        let changed = data.changes.damage_output(1, &elements).is_ok_and(|(damage, _)| damage.is_some());
        if changed {
            // Always repaint everything: libhybris' buffer ages cannot be trusted,
            // and a wrong one shows up as black flashes.
            let age = 0;
            let damage = match data.renderer.bind(&mut data.surface) {
                Ok(mut frame) => data
                    .tracker
                    .render_output(&mut data.renderer, &mut frame, age, &elements, [0.0, 0.0, 0.0, 1.0])
                    .map(|result| result.damage.cloned())
                    .map_err(|err| warn!("render error: {err}"))
                    .ok()
                    .flatten(),
                Err(err) => {
                    warn!("could not bind the screen: {err}");
                    None
                }
            };
            if damage.is_some()
                && let Err(err) = data.surface.swap_buffers(None)
            {
                warn!("swap failed: {err}");
            }
        }
        crate::capture::process(
            &mut data.renderer,
            &self.space,
            &output,
            &look,
            &mut self.capture,
            self.start_time.elapsed(),
        );

        self.send_frames(&output);
        self.space.refresh();
        self.popups.cleanup();
        let _ = self.display_handle.flush_clients();
        FRAME.max(Duration::from_millis(if changed { 8 } else { 16 }))
    }
}
