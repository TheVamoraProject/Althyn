use std::{ffi::OsString, sync::Arc, time::{Duration, Instant}};

use smithay::{
    desktop::{PopupManager, Space, Window},
    input::{Seat, SeatState, keyboard::XkbConfig, pointer::CursorImageStatus},
    utils::{Logical, Point},
    reexports::{
        calloop::{
            EventLoop, Interest, LoopHandle, LoopSignal, Mode, PostAction, channel,
            generic::Generic,
            timer::{TimeoutAction, Timer},
        },
        wayland_server::{
            Display, DisplayHandle,
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::wl_surface::WlSurface,
        },
    },
    wayland::{
        compositor::{CompositorClientState, CompositorState},
        cursor_shape::CursorShapeManagerState,
        pointer_gestures::PointerGesturesState,
        input_method::InputMethodManagerState,
        text_input::TextInputManagerState,
        virtual_keyboard::VirtualKeyboardManagerState,
        dmabuf::DmabufState,
        idle_inhibit::IdleInhibitManagerState,
        foreign_toplevel_list::ForeignToplevelListState,
        image_capture_source::{ImageCaptureSourceState, OutputCaptureSourceState},
        image_copy_capture::ImageCopyCaptureState,
        fractional_scale::FractionalScaleManagerState,
        output::OutputManagerState,
        selection::{
            data_device::DataDeviceState, primary_selection::PrimarySelectionState,
            wlr_data_control::DataControlState,
        },
        shell::{
            wlr_layer::WlrLayerShellState,
            xdg::{XdgShellState, decoration::XdgDecorationState},
        },
        shm::ShmState,
        socket::ListeningSocketSource,
        viewporter::ViewporterState,
        xdg_activation::XdgActivationState,
    },
};
use tracing::{info, warn};

use crate::{
    backend::Backend,
    config::{self, Config, KeyboardConfig},
};

/// Repeat delay (ms) and rate (keys/s) advertised to clients.
const KEY_REPEAT_DELAY: i32 = 200;
const KEY_REPEAT_RATE: i32 = 25;

/// Drag-and-drop icon surface plus where its origin sits relative to the pointer
/// (the client moves it with attach offsets).
#[derive(Debug)]
pub struct DndIcon {
    pub surface: WlSurface,
    pub offset: Point<i32, Logical>,
    /// True once the icon has been centred on the pointer (or the client gave its own hotspot).
    pub placed: bool,
}

impl DndIcon {
    /// Where the image sits relative to the pointer. Qt on Wayland sends no
    /// hotspot, so an image without one is centred on the pointer.
    pub fn effective_offset(&self) -> Point<i32, Logical> {
        if self.placed {
            return self.offset;
        }
        let size = smithay::desktop::utils::bbox_from_surface_tree(&self.surface, (0, 0)).size;
        (self.offset.x - size.w / 2, self.offset.y - size.h / 2).into()
    }
}

pub struct State {
    pub start_time: Instant,
    pub socket_name: OsString,
    pub display_handle: DisplayHandle,
    pub loop_handle: LoopHandle<'static, State>,
    pub loop_signal: LoopSignal,

    pub backend: Backend,
    pub config: Config,

    pub space: Space<Window>,
    pub popups: PopupManager,
    pub cursor_status: CursorImageStatus,
    /// The image a client wants drawn under the pointer while it drags something.
    pub dnd_icon: Option<DndIcon>,
    /// Counter used to cascade newly placed windows.
    pub cascade: i32,
    /// Arrangement in force (`wm.mode`; the mode before the overview while that is showing).
    pub layout_mode: config::WmMode,
    pub overview: crate::shell::Overview,
    /// Horizontal travel of a running 4-finger swipe (desktop switch).
    pub swipe: Option<f64>,
    /// Travel (x, y) of a running 3-finger swipe (down = minimize).
    pub swipe3: Option<(f64, f64)>,
    pub lock: crate::lock::Lock,
    pub next_seq: u64,
    /// Counts focus changes; the window with the highest `focus_seq` is the main one.
    pub focus_counter: u64,
    /// Usable zone the windows were last arranged for.
    pub layout_zone: Option<smithay::utils::Rectangle<i32, Logical>>,
    /// Last click on a compositor titlebar (double-click to maximize).
    pub last_title_click: Option<(std::time::Instant, smithay::desktop::Window)>,

    // Smithay protocol state
    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub xdg_decoration_state: XdgDecorationState,
    pub layer_shell_state: WlrLayerShellState,
    pub shm_state: ShmState,
    pub dmabuf_state: DmabufState,
    pub output_manager_state: OutputManagerState,
    pub seat_state: SeatState<State>,
    pub data_device_state: DataDeviceState,
    pub primary_selection_state: PrimarySelectionState,
    pub data_control_state: DataControlState,
    pub viewporter_state: ViewporterState,
    pub fractional_scale_state: FractionalScaleManagerState,
    pub cursor_shape_state: CursorShapeManagerState,
    pub pointer_gestures_state: PointerGesturesState,
    pub xdg_activation_state: XdgActivationState,
    pub foreign_toplevel_list: ForeignToplevelListState,
    /// wlr-foreign-toplevel-management (Dock / StatusBar window info).
    pub foreign_toplevel: crate::foreign_toplevel::ForeignToplevelState,
    pub navigation: crate::navigation::NavigationState,
    /// Screenshots and screen recording: wlr-screencopy, ext-image-copy-capture,
    /// and the queue of frames waiting for the render loop.
    pub capture: crate::capture::CaptureState,
    pub image_capture_source: ImageCaptureSourceState,
    pub output_capture_source: OutputCaptureSourceState,
    pub image_copy_capture: ImageCopyCaptureState,
    pub blur: crate::blur::BlurState,
    /// Layer surfaces that were already offered keyboard focus once.
    pub layer_focus_offered: Vec<WlSurface>,

    /// XWayland: association of X11 windows with their surfaces, the X11 window manager
    /// (set once the server is ready) and the display number apps should use.
    pub xwayland_shell_state: smithay::wayland::xwayland_shell::XWaylandShellState,
    pub xwm: Option<smithay::xwayland::X11Wm>,
    pub xdisplay: Option<u32>,
    /// Last position/size X reported for each override-redirect window (menus, tooltips), by
    /// X window id: it arrives before the window is mapped and `X11Surface::geometry` lags it.
    pub xwin_or_geometry: std::collections::HashMap<u32, smithay::utils::Rectangle<i32, Logical>>,

    /// libinput keyboards, kept alive so Caps/Num/Scroll Lock LEDs can be
    /// updated when the xkb state changes (udev backend only).
    #[cfg(feature = "udev")]
    pub keyboard_leds: Vec<smithay::reexports::input::Device>,

    pub seat: Seat<Self>,

    /// Set while a virtual keyboard's keymap is active: the layout to go back to.
    pub foreign_keymap: Option<smithay::input::keyboard::Layout>,
}

fn xkb_config(cfg: &KeyboardConfig) -> XkbConfig<'_> {
    XkbConfig {
        model: &cfg.model,
        layout: &cfg.layouts,
        variant: &cfg.variant,
        options: if cfg.options.is_empty() {
            None
        } else {
            Some(cfg.options.clone())
        },
        ..Default::default()
    }
}

#[cfg(feature = "udev")]
fn led_mask(state: smithay::input::keyboard::LedState) -> smithay::reexports::input::Led {
    use smithay::reexports::input::Led;

    let mut leds = Led::empty();
    if state.num.unwrap_or(false) {
        leds |= Led::NUMLOCK;
    }
    if state.caps.unwrap_or(false) {
        leds |= Led::CAPSLOCK;
    }
    if state.scroll.unwrap_or(false) {
        leds |= Led::SCROLLLOCK;
    }
    leds
}

impl State {
    pub fn new(
        event_loop: &mut EventLoop<'static, Self>,
        display: Display<Self>,
        backend: Backend,
        seat_name: &str,
    ) -> Self {
        let start_time = Instant::now();
        let dh = display.handle();
        let config = Config::load_initial();
        let [min, max, close] = config.buttons;
        crate::titlebar::set_buttons(min, max, close);
        crate::notify::set_position(config.toast_position);
        let config_mode = config.wm_mode;

        // Protocols needed for displaying windows.
        let compositor_state = CompositorState::new::<Self>(&dh);
        let xdg_shell_state = XdgShellState::new::<Self>(&dh);
        let xdg_decoration_state = XdgDecorationState::new::<Self>(&dh);
        let layer_shell_state = WlrLayerShellState::new::<Self>(&dh);
        let shm_state = ShmState::new::<Self>(&dh, vec![]);
        let output_manager_state = OutputManagerState::new_with_xdg_output::<Self>(&dh);
        let viewporter_state = ViewporterState::new::<Self>(&dh);
        let fractional_scale_state = FractionalScaleManagerState::new::<Self>(&dh);
        let cursor_shape_state = CursorShapeManagerState::new::<Self>(&dh);
        let pointer_gestures_state = PointerGesturesState::new::<Self>(&dh);
        // lets video players keep the screen on (the global outlives this handle)
        IdleInhibitManagerState::new::<Self>(&dh);
        let xdg_activation_state = XdgActivationState::new::<Self>(&dh);
        let foreign_toplevel_list = ForeignToplevelListState::new::<Self>(&dh);
        let xwayland_shell_state = smithay::wayland::xwayland_shell::XWaylandShellState::new::<Self>(&dh);
        let foreign_toplevel = crate::foreign_toplevel::ForeignToplevelState::new(&dh);
        let navigation = crate::navigation::NavigationState::new(&dh);
        let blur = crate::blur::BlurState::new(&dh);
        let capture = crate::capture::CaptureState::new(&dh);
        let (image_capture_source, output_capture_source, image_copy_capture) =
            crate::capture::install(&dh);
        let popups = PopupManager::default();

        // Typing through an input method or an on-screen keyboard (ime.rs).
        let may_type = |client: &smithay::reexports::wayland_server::Client| {
            client
                .get_data::<ClientState>()
                .is_some_and(|c| c.input_method.load(std::sync::atomic::Ordering::Relaxed))
        };
        TextInputManagerState::new::<Self>(&dh);
        InputMethodManagerState::new::<Self, _>(&dh, may_type);
        VirtualKeyboardManagerState::new::<Self, _>(&dh, may_type);

        // Clipboard + drag and drop, and the middle-click selection.
        let data_device_state = DataDeviceState::new::<Self>(&dh);
        let primary_selection_state = PrimarySelectionState::new::<Self>(&dh);
        // wlr-data-control lets a client set the clipboard without having a
        // window (Print Screen -> wl-copy). It can also read the clipboard, so
        // only wl-clipboard gets to see it.
        let data_control_state = DataControlState::new::<Self, _>(&dh, None, |client| {
            client
                .get_data::<ClientState>()
                .is_some_and(|c| c.data_control.load(std::sync::atomic::Ordering::Relaxed))
        });

        // One seat with a keyboard and a pointer. Hot-plugged devices are all
        // multiplexed onto this seat by the backends.
        let mut seat_state = SeatState::new();
        let mut seat: Seat<Self> = seat_state.new_wl_seat(&dh, seat_name);

        let keyboard = seat.add_keyboard(
            xkb_config(&config.keyboard),
            KEY_REPEAT_DELAY,
            KEY_REPEAT_RATE,
        );
        if let Err(err) = keyboard {
            warn!("keyboard layout from VamoraSys rejected ({err:?}), falling back to defaults");
            seat.add_keyboard(Default::default(), KEY_REPEAT_DELAY, KEY_REPEAT_RATE)
                .expect("default keymap must compile");
        }
        seat.add_pointer();
        seat.add_touch();

        let socket_name = Self::init_wayland_listener(display, event_loop);
        let loop_signal = event_loop.get_signal();
        let loop_handle = event_loop.handle();

        // Live settings: a watcher thread re-reads VamoraSys and sends us a new
        // Config whenever it changed.
        let (tx, rx) = channel::channel::<Config>();
        config::spawn_watcher(config.clone(), tx);
        loop_handle
            .insert_source(rx, |event, _, state| {
                if let channel::Event::Msg(new) = event {
                    state.apply_config(new);
                }
            })
            .expect("failed to register the settings channel");

        // Notifications: D-Bus service on its own thread, toasts expire on a timer.
        let (ntx, nrx) = channel::channel::<crate::notify::Msg>();
        crate::notify::spawn(ntx);
        loop_handle
            .insert_source(nrx, |event, _, state| {
                if let channel::Event::Msg(msg) = event {
                    match msg {
                        crate::notify::Msg::Notify(n) => crate::notify::show(n),
                        crate::notify::Msg::Open(id) => state.open_notification(id),
                        crate::notify::Msg::Close(id) => {
                            crate::notify::close(id, crate::notify::REASON_CLOSED)
                        }
                    }
                }
            })
            .expect("failed to register the notification channel");
        loop_handle
            .insert_source(
                smithay::reexports::calloop::timer::Timer::from_duration(std::time::Duration::from_millis(250)),
                |_, _, _| {
                    crate::notify::expire(std::time::Instant::now());
                    smithay::reexports::calloop::timer::TimeoutAction::ToDuration(std::time::Duration::from_millis(250))
                },
            )
            .expect("failed to register the notification timer");

        Self {
            start_time,
            socket_name,
            display_handle: dh,
            loop_handle,
            loop_signal,
            backend,
            config,
            space: Space::default(),
            popups,
            cursor_status: CursorImageStatus::default_named(),
            dnd_icon: None,
            cascade: 0,
            layout_mode: match config_mode {
                config::WmMode::Overview => config::WmMode::Stacking,
                config::WmMode::Recents => config::WmMode::Monocle,
                m => m,
            },
            swipe: None,
            swipe3: None,
            lock: {
                // clear what an earlier session may have left behind
                crate::lock::publish(false);
                crate::lock::Lock::new()
            },
            overview: crate::shell::Overview {
                // a stored "recents" is left over from last session: start on the home screen
                open: config_mode == config::WmMode::Overview,
                ..Default::default()
            },
            next_seq: 0,
            focus_counter: 0,
            layout_zone: None,
            last_title_click: None,
            compositor_state,
            xdg_shell_state,
            xdg_decoration_state,
            layer_shell_state,
            shm_state,
            dmabuf_state: DmabufState::new(),
            output_manager_state,
            seat_state,
            data_device_state,
            primary_selection_state,
            data_control_state,
            viewporter_state,
            fractional_scale_state,
            cursor_shape_state,
            pointer_gestures_state,
            xdg_activation_state,
            foreign_toplevel_list,
            foreign_toplevel,
            navigation,
            capture,
            image_capture_source,
            output_capture_source,
            image_copy_capture,
            blur,
            layer_focus_offered: Vec::new(),
            xwayland_shell_state,
            xwm: None,
            xdisplay: None,
            xwin_or_geometry: std::collections::HashMap::new(),
            #[cfg(feature = "udev")]
            keyboard_leds: Vec::new(),
            seat,
            foreign_keymap: None,
        }
    }

    /// Keeps a physical keyboard so its LEDs can follow the xkb state. The
    /// current state is applied immediately: a hot-plugged keyboard then shows
    /// the correct Caps/Num Lock lights without waiting for the next toggle.
    #[cfg(feature = "udev")]
    pub fn track_keyboard_leds(&mut self, mut device: smithay::reexports::input::Device) {
        use smithay::reexports::input::{DeviceCapability, Led};

        if !device.has_capability(DeviceCapability::Keyboard) {
            return;
        }
        let leds = self
            .seat
            .get_keyboard()
            .map(|keyboard| led_mask(keyboard.led_state()))
            .unwrap_or_else(Led::empty);
        device.led_update(leds);
        self.keyboard_leds.retain(|known| known != &device);
        self.keyboard_leds.push(device);
    }

    #[cfg(feature = "udev")]
    pub fn untrack_keyboard_leds(&mut self, device: &smithay::reexports::input::Device) {
        self.keyboard_leds.retain(|known| known != device);
    }

    /// Applies a new xkb LED state to every tracked keyboard. Smithay calls
    /// this whenever Caps/Num/Scroll Lock changes (and when the keymap does).
    #[cfg(feature = "udev")]
    pub fn apply_keyboard_leds(&mut self, state: smithay::input::keyboard::LedState) {
        let leds = led_mask(state);
        for device in &mut self.keyboard_leds {
            device.led_update(leds);
        }
    }

    /// Loads the keymap from the `keyboard.*` settings.
    pub fn apply_keyboard_config(&mut self, keyboard: &smithay::input::keyboard::KeyboardHandle<Self>) {
        let config = self.config.keyboard.clone();
        if let Err(err) = keyboard.set_xkb_config(self, xkb_config(&config)) {
            warn!("could not restore the keyboard layout: {err:?}");
        }
    }

    /// Applies freshly read VamoraSys settings.
    pub fn apply_config(&mut self, new: Config) {
        if new.keyboard != self.config.keyboard {
            if let Some(keyboard) = self.seat.get_keyboard() {
                match keyboard.set_xkb_config(self, xkb_config(&new.keyboard)) {
                    Ok(()) => info!(layouts = %new.keyboard.layouts, "keyboard layout updated"),
                    Err(err) => {
                        warn!("rejected new keyboard layout ({err:?}), keeping the old one")
                    }
                }
            }
        }
        if new.focus_mode != self.config.focus_mode {
            info!(mode = ?new.focus_mode, "focus mode updated");
        }
        let old_mode = self.config.wm_mode;
        let old_scale = self.config.display_scale_120;
        let [min, max, close] = new.buttons;
        crate::titlebar::set_buttons(min, max, close);
        crate::notify::set_position(new.toast_position);
        self.config = new;
        if self.config.display_scale_120 != old_scale {
            self.apply_display_scale();
        }
        if self.config.wm_mode != old_mode {
            info!(mode = ?self.config.wm_mode, "window mode updated");
            self.apply_wm_mode();
        }
    }

    /// The scale every output is drawn at (`display.scale`).
    pub fn display_scale(&self) -> f64 {
        self.config.display_scale_120 as f64 / 120.0
    }

    /// `display.scale` changed: rescale every output, tell the clients, re-arrange.
    fn apply_display_scale(&mut self) {
        use smithay::{
            desktop::layer_map_for_output,
            wayland::{compositor::with_states, fractional_scale::with_fractional_scale},
        };
        let scale = self.display_scale();
        info!(scale, "display scale updated");
        let outputs: Vec<_> = self.space.outputs().cloned().collect();
        for output in &outputs {
            output.change_current_state(None, None, Some(smithay::output::Scale::Fractional(scale)), None);
            let mut map = layer_map_for_output(output);
            map.arrange();
            for layer in map.layers() {
                with_states(layer.wl_surface(), |s| with_fractional_scale(s, |fs| fs.set_preferred_scale(scale)));
            }
        }
        for window in self.space.elements() {
            if let Some(surface) = crate::xwin::wl_surface(window) {
                with_states(&surface, |s| with_fractional_scale(s, |fs| fs.set_preferred_scale(scale)));
            }
        }
        self.relayout();
    }

    /// `wm.mode` changed: the overview opens or closes, any other mode re-arranges the windows.
    fn apply_wm_mode(&mut self) {
        use config::WmMode;
        if matches!(self.config.wm_mode, WmMode::Overview | WmMode::Recents) {
            self.overview.recents = self.config.wm_mode == WmMode::Recents;
            if !self.overview.open {
                self.overview.scroll = 0;
            }
            self.overview.set(true);
            return;
        }
        self.layout_mode = self.config.wm_mode;
        self.overview.set(false);
        self.relayout();
    }

    /// Super+Y: the next (or previous) window mode. Overview and recents are
    /// views, not modes, so they are left out.
    fn step_mode(current: config::WmMode, back: bool) -> config::WmMode {
        use config::WmMode::*;
        const MODES: [config::WmMode; 4] = [Stacking, Tiling, MasterStack, Monocle];
        let at = MODES.iter().position(|m| *m == current).unwrap_or(0);
        MODES[(at + if back { MODES.len() - 1 } else { 1 }) % MODES.len()]
    }

    pub fn cycle_wm_mode(&mut self, back: bool) {
        let mode = Self::step_mode(self.layout_mode, back);
        self.config.wm_mode = mode;
        self.apply_wm_mode();
        std::thread::spawn(move || {
            let _ = std::process::Command::new("vamorasys").args(["settings", "set", "wm.mode", mode.as_str()]).status();
        });
    }

    /// Leaves the overview (a window was picked, empty space was clicked, Escape).
    pub fn close_overview(&mut self, pick: Option<Window>) {
        if !self.overview.open {
            return;
        }
        self.overview.set(false);
        self.overview.pan = 0.0;
        self.overview.pan_anim = None;
        if pick.is_some() {
            self.overview.card = None;
        }
        if pick.is_none() && self.overview.recents && self.overview.from_home {
            self.nav_home();
        }
        // leaving the overview restores the mode it was opened from, in the stored setting too
        let mode = self.layout_mode.as_str();
        std::thread::spawn(move || {
            let _ = std::process::Command::new("vamorasys").args(["settings", "set", "wm.mode", mode]).output();
        });
        if let Some(window) = pick {
            self.unminimize_window(&window);
            self.focus_window(Some(&window));
        }
    }

    fn init_wayland_listener(
        display: Display<State>,
        event_loop: &mut EventLoop<'static, Self>,
    ) -> OsString {
        let listening_socket = ListeningSocketSource::new_auto().expect("no free wayland socket");
        let socket_name = listening_socket.socket_name().to_os_string();
        let loop_handle = event_loop.handle();

        loop_handle
            .insert_source(listening_socket, move |client_stream, _, state| {
                let data = Arc::new(ClientState::default());
                match state.display_handle.insert_client(client_stream, data.clone()) {
                    Ok(client) => {
                        let exe = crate::appid::exe_of(&client, &state.display_handle);
                        data.input_method.store(
                            exe.as_deref().is_some_and(crate::ime::is_input_program),
                            std::sync::atomic::Ordering::Relaxed,
                        );
                        data.data_control.store(
                            matches!(exe.as_deref(), Some("wl-copy" | "wl-paste")),
                            std::sync::atomic::Ordering::Relaxed,
                        );
                    }
                    Err(err) => warn!("failed to accept a client: {err}"),
                }
            })
            .expect("failed to init the wayland listener");

        // Keep the Dock / StatusBar's view of the windows current (see
        // foreign_toplevel.rs); a diff of a few windows is practically free.
        loop_handle
            .insert_source(Timer::from_duration(Duration::from_millis(50)), |_, _, state| {
                state.refresh_foreign_toplevels();
                TimeoutAction::ToDuration(Duration::from_millis(50))
            })
            .expect("failed to register the toplevel refresh timer");

        loop_handle
            .insert_source(
                Generic::new(display, Interest::READ, Mode::Level),
                |_, display, state| {
                    // Safety: the display is never dropped while the loop runs.
                    unsafe {
                        display.get_mut().dispatch_clients(state).unwrap();
                    }
                    Ok(PostAction::Continue)
                },
            )
            .expect("failed to register the wayland display");

        socket_name
    }
}

/// Data associated with each connected wayland client.
#[derive(Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
    /// This client may bind wlr-data-control.
    pub data_control: std::sync::atomic::AtomicBool,
    /// This client may bind the input method and virtual keyboard globals.
    pub input_method: std::sync::atomic::AtomicBool,
}

impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

#[cfg(test)]
mod mode_cycle_tests {
    use super::{State, config::WmMode::*};

    #[test]
    fn cycles_both_ways_without_views() {
        let mut mode = Stacking;
        for want in [Tiling, MasterStack, Monocle, Stacking] {
            mode = State::step_mode(mode, false);
            assert_eq!(mode, want);
        }
        assert_eq!(State::step_mode(Stacking, true), Monocle);
    }
}
