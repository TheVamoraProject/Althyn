//! Input handling shared by every backend (winit and libinput).
//!
//! Adapted from Smithay's smallvil and anvil examples (MIT).

use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, GestureBeginEvent, GestureEndEvent, GesturePinchUpdateEvent as _, GestureSwipeUpdateEvent as _, AxisSource, ButtonState, Event, InputBackend, InputEvent,
        InputTime, KeyState, KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent,
        PointerMotionEvent, TouchEvent,
    },
    desktop::layer_map_for_output,
    input::{
        keyboard::{FilterResult, xkb::keysyms},
        pointer::{
            AxisFrame, ButtonEvent, GestureHoldBeginEvent, GestureHoldEndEvent, GesturePinchBeginEvent,
            GesturePinchEndEvent, GesturePinchUpdateEvent, GestureSwipeBeginEvent,
            GestureSwipeEndEvent, GestureSwipeUpdateEvent, MotionEvent, RelativeMotionEvent,
        },
        touch::{DownEvent, MotionEvent as TouchMotionEvent, UpEvent},
    },
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point, SERIAL_COUNTER},
    wayland::shell::wlr_layer::Layer,
};

use crate::{config::FocusMode, state::State};

/// Filter results of the desktop-switch shortcuts (plain / with Shift), +-1 for the direction.
const WS_PLAIN: u32 = 0x7000_0000;
const WS_CARRY: u32 = 0x7100_0000;
/// Filter results of Super+Y / Super+Shift+Y (window mode forwards / backwards).
const MODE_NEXT: u32 = 0x7200_0000;
const MODE_PREV: u32 = 0x7200_0001;

/// Pinch zoom speed: 1.0 is the raw touchpad, higher zooms faster.
/// Override with `ALTHYN_PINCH_SPEED`.
fn pinch_speed() -> f64 {
    static SPEED: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *SPEED.get_or_init(|| {
        std::env::var("ALTHYN_PINCH_SPEED")
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| (0.1..=5.0).contains(v))
            .unwrap_or(1.7)
    })
}

impl State {
    pub fn process_input_event<I: InputBackend>(&mut self, event: InputEvent<I>) {
        // Power key (evdev 116, xkb 124): lock + screen off, or wake.
        if let InputEvent::Keyboard { event: key } = &event
            && key.key_code().raw() == 124
        {
            if key.state() == KeyState::Pressed {
                self.power_key();
            }
            return;
        }
        let user_input = !matches!(event, InputEvent::DeviceAdded { .. } | InputEvent::DeviceRemoved { .. });
        // Touches never wake the screen (think pockets): use the power key.
        if self.lock.screen_off
            && matches!(
                event,
                InputEvent::TouchDown { .. }
                    | InputEvent::TouchMotion { .. }
                    | InputEvent::TouchUp { .. }
                    | InputEvent::TouchCancel { .. }
                    | InputEvent::TouchFrame { .. }
            )
        {
            return;
        }
        // the press that wakes the screen is not passed on
        if user_input && self.lock_activity() {
            return;
        }
        match event {
            InputEvent::Keyboard { event } => {
                self.restore_seat_keymap();
                self.on_keyboard::<I>(event)
            }
            InputEvent::PointerMotion { event } => self.on_pointer_motion::<I>(event),
            InputEvent::PointerMotionAbsolute { event } => {
                self.on_pointer_motion_absolute::<I>(event)
            }
            InputEvent::PointerButton { event } => self.on_pointer_button::<I>(event),
            InputEvent::PointerAxis { event } => self.on_pointer_axis::<I>(event),
            InputEvent::TouchDown { event } => self.on_touch_down::<I>(event),
            InputEvent::TouchMotion { event } => self.on_touch_motion::<I>(event),
            InputEvent::TouchUp { event } => self.on_touch_up::<I>(event),
            // Touchpad gestures: 4-finger swipes switch desktops, a 3-finger swipe down
            // minimizes, everything else (pinch to zoom, other swipes, holds) goes to
            // the app under the pointer.
            InputEvent::GestureSwipeBegin { event } => {
                if event.fingers() == 4 && !self.lock.locked {
                    self.swipe = Some(0.0);
                } else if event.fingers() == 3 && !self.lock.locked {
                    self.swipe3 = Some((0.0, 0.0));
                } else if let Some(pointer) = self.seat.get_pointer() {
                    let e = GestureSwipeBeginEvent {
                        serial: SERIAL_COUNTER.next_serial(),
                        time: Event::<I>::time(&event),
                        fingers: event.fingers(),
                    };
                    pointer.gesture_swipe_begin(self, &e);
                }
            }
            InputEvent::GestureSwipeUpdate { event } => {
                if let Some(dx) = self.swipe.as_mut() {
                    *dx += event.delta_x();
                    let total = *dx;
                    self.ws_swipe_update(total);
                } else if let Some((x, y)) = self.swipe3.as_mut() {
                    *x += event.delta_x();
                    *y += event.delta_y();
                } else if let Some(pointer) = self.seat.get_pointer() {
                    let e = GestureSwipeUpdateEvent { time: Event::<I>::time(&event), delta: event.delta() };
                    pointer.gesture_swipe_update(self, &e);
                }
            }
            InputEvent::GestureSwipeEnd { event } => {
                if let Some(dx) = self.swipe.take() {
                    self.ws_swipe_end(dx, event.cancelled());
                } else if let Some((x, y)) = self.swipe3.take() {
                    if !event.cancelled() && !self.lock.locked && swiped_down(x, y) {
                        self.minimize_focused();
                    }
                } else if let Some(pointer) = self.seat.get_pointer() {
                    let e = GestureSwipeEndEvent {
                        serial: SERIAL_COUNTER.next_serial(),
                        time: Event::<I>::time(&event),
                        cancelled: event.cancelled(),
                    };
                    pointer.gesture_swipe_end(self, &e);
                }
            }
            InputEvent::GesturePinchBegin { event } => {
                if let Some(pointer) = self.seat.get_pointer() {
                    let e = GesturePinchBeginEvent {
                        serial: SERIAL_COUNTER.next_serial(),
                        time: Event::<I>::time(&event),
                        fingers: event.fingers(),
                    };
                    pointer.gesture_pinch_begin(self, &e);
                }
            }
            InputEvent::GesturePinchUpdate { event } => {
                if let Some(pointer) = self.seat.get_pointer() {
                    let e = GesturePinchUpdateEvent {
                        time: Event::<I>::time(&event),
                        delta: event.delta(),
                        // scale is relative to the gesture's start (1.0), so a
                        // power speeds zoom in and out equally
                        scale: event.scale().powf(pinch_speed()),
                        rotation: event.rotation(),
                    };
                    pointer.gesture_pinch_update(self, &e);
                }
            }
            InputEvent::GesturePinchEnd { event } => {
                if let Some(pointer) = self.seat.get_pointer() {
                    let e = GesturePinchEndEvent {
                        serial: SERIAL_COUNTER.next_serial(),
                        time: Event::<I>::time(&event),
                        cancelled: event.cancelled(),
                    };
                    pointer.gesture_pinch_end(self, &e);
                }
            }
            InputEvent::GestureHoldBegin { event } => {
                if let Some(pointer) = self.seat.get_pointer() {
                    let e = GestureHoldBeginEvent {
                        serial: SERIAL_COUNTER.next_serial(),
                        time: Event::<I>::time(&event),
                        fingers: event.fingers(),
                    };
                    pointer.gesture_hold_begin(self, &e);
                }
            }
            InputEvent::GestureHoldEnd { event } => {
                if let Some(pointer) = self.seat.get_pointer() {
                    let e = GestureHoldEndEvent {
                        serial: SERIAL_COUNTER.next_serial(),
                        time: Event::<I>::time(&event),
                        cancelled: event.cancelled(),
                    };
                    pointer.gesture_hold_end(self, &e);
                }
            }
            InputEvent::TouchFrame { .. } => {
                if let Some(touch) = self.seat.get_touch() {
                    touch.frame(self);
                }
            }
            InputEvent::TouchCancel { .. } => {
                if let Some(touch) = self.seat.get_touch() {
                    touch.cancel(self);
                }
            }
            _ => {}
        }
    }

    //
    // Keyboard
    //

    pub(crate) fn on_keyboard<I: InputBackend>(&mut self, event: I::KeyboardKeyEvent) {
        let serial = SERIAL_COUNTER.next_serial();
        let time = Event::<I>::time(&event);
        let key_state = event.state();
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };

        // Compositor-level shortcuts: the start-menu key (shortcut.rs) and the
        // kernel-style VT switches (Ctrl+Alt+F1..F12), meaningless on a nested
        // window but essential on real hardware. Everything else goes to the
        // focused client.
        if self.lock.locked {
            // Everything goes to the lock screen; only VT switching stays.
            self.lock_focus();
            let key = keyboard.input_intercept(
                smithay::input::keyboard::KeyboardSource::MAIN,
                self,
                event.key_code(),
                key_state,
                |_, _, handle| {
                    let sym = handle.modified_sym().raw();
                    if key_state == KeyState::Pressed
                        && (keysyms::KEY_XF86Switch_VT_1..=keysyms::KEY_XF86Switch_VT_12).contains(&sym)
                    {
                        FilterResult::Intercept(sym - keysyms::KEY_XF86Switch_VT_1 + 1)
                    } else {
                        FilterResult::Forward
                    }
                },
            );
            match key {
                Some((FilterResult::Intercept(vt), _)) => self.backend.switch_vt(vt as i32),
                // Passwords never pass through an input method's grab.
                Some((FilterResult::Forward, mods)) => {
                    keyboard.input_forward_bypassing_grab(self, event.key_code(), key_state, serial, time, mods)
                }
                None => {}
            }
            return;
        }
        let mut lock_shortcut = false;
        let overview_open = self.overview.open;
        let prompt_open = crate::capture::prompt_open();
        let vt = keyboard.input::<u32, _>(
            self,
            event.key_code(),
            key_state,
            serial,
            time,
            |_, modifiers, handle| {
                let sym = handle.modified_sym().raw();
                if sym == keysyms::KEY_Escape && key_state == KeyState::Pressed && prompt_open {
                    return FilterResult::Intercept(u32::MAX - 1);
                }
                if sym == keysyms::KEY_Escape && key_state == KeyState::Pressed && overview_open {
                    return FilterResult::Intercept(u32::MAX);
                }
                if key_state == KeyState::Pressed
                    && crate::shortcut::desktop_modifiers().is_some_and(|(c, a, l)| modifiers.ctrl == c && modifiers.alt == a && modifiers.logo == l)
                {
                    // <modifiers>+Right / > : next desktop, Left / < : previous; Shift carries the window
                    let step = match sym {
                        keysyms::KEY_Right | keysyms::KEY_period | keysyms::KEY_greater => Some(1),
                        keysyms::KEY_Left | keysyms::KEY_comma | keysyms::KEY_less => Some(-1),
                        _ => None,
                    };
                    if let Some(step) = step {
                        crate::shortcut::cancel_tap();
                        return FilterResult::Intercept(if modifiers.shift { WS_CARRY } else { WS_PLAIN } .wrapping_add_signed(step));
                    }
                }
                if key_state == KeyState::Pressed
                    && modifiers.logo && !modifiers.ctrl && !modifiers.alt
                    && matches!(sym, keysyms::KEY_l | keysyms::KEY_L)
                {
                    crate::shortcut::cancel_tap();
                    lock_shortcut = true;
                    return FilterResult::Intercept(0);
                }
                if key_state == KeyState::Pressed
                    && modifiers.logo && !modifiers.ctrl && !modifiers.alt
                    && sym == keysyms::KEY_space
                {
                    crate::shortcut::cancel_tap();
                    crate::shortcut::toggle_launcher();
                    return FilterResult::Intercept(0);
                }
                if key_state == KeyState::Pressed
                    && modifiers.logo && !modifiers.ctrl && !modifiers.alt
                    && matches!(sym, keysyms::KEY_y | keysyms::KEY_Y)
                {
                    crate::shortcut::cancel_tap();
                    return FilterResult::Intercept(if modifiers.shift { MODE_PREV } else { MODE_NEXT });
                }
                if crate::hotkeys::on_key(sym, handle.raw_code().raw(), key_state == KeyState::Pressed, modifiers.ctrl, modifiers.alt, modifiers.logo) {
                    return FilterResult::Intercept(0);
                }
                if crate::shortcut::on_key(sym, handle.raw_code().raw(), key_state == KeyState::Pressed, modifiers.ctrl, modifiers.alt) {
                    return FilterResult::Intercept(0);
                }
                if key_state == KeyState::Pressed
                    && (keysyms::KEY_XF86Switch_VT_1..=keysyms::KEY_XF86Switch_VT_12).contains(&sym)
                {
                    FilterResult::Intercept(sym - keysyms::KEY_XF86Switch_VT_1 + 1)
                } else {
                    FilterResult::Forward
                }
            },
        );
        if lock_shortcut {
            self.lock_screen();
            return;
        }
        if let Some(code @ (MODE_NEXT | MODE_PREV)) = vt {
            self.cycle_wm_mode(code == MODE_PREV);
            return;
        }
        if vt == Some(u32::MAX - 1) {
            self.capture_answer(false);
            return;
        }
        if let Some(code) = vt.filter(|c| (WS_PLAIN - 1..=WS_CARRY + 1).contains(c)) {
            let (carry, delta) = if code >= WS_CARRY - 1 { (true, code as i64 - WS_CARRY as i64) } else { (false, code as i64 - WS_PLAIN as i64) };
            self.step_workspace(delta as isize, carry);
        } else if vt == Some(u32::MAX) {
            self.close_overview(None);
        } else if let Some(vt) = vt.filter(|vt| *vt > 0) {
            self.backend.switch_vt(vt as i32);
        }
    }

    //
    // Pointer
    //

    /// Keeps a pointer position inside the union of all outputs.
    pub fn clamp_to_outputs(&self, pos: Point<f64, Logical>) -> Point<f64, Logical> {
        let mut best: Option<Point<f64, Logical>> = None;
        let mut best_dist = f64::MAX;
        for output in self.space.outputs() {
            let Some(geo) = self.space.output_geometry(output) else {
                continue;
            };
            let (x0, y0) = (geo.loc.x as f64, geo.loc.y as f64);
            // Stay strictly inside so the pointer can never sit on a seam.
            let (x1, y1) = (
                (geo.loc.x + geo.size.w) as f64 - 1.0,
                (geo.loc.y + geo.size.h) as f64 - 1.0,
            );
            let clamped = Point::from((pos.x.clamp(x0, x1.max(x0)), pos.y.clamp(y0, y1.max(y0))));
            let dist = (clamped.x - pos.x).powi(2) + (clamped.y - pos.y).powi(2);
            if dist < best_dist {
                best_dist = dist;
                best = Some(clamped);
            }
        }
        best.unwrap_or(pos)
    }

    /// Windows changed under a resting pointer (an app was picked, a window raised): its focus
    /// has to follow, or its next click still lands on the window that was there before.
    pub fn refresh_pointer_focus(&mut self) {
        let Some(pointer) = self.seat.get_pointer() else { return };
        let pos = pointer.current_location();
        let under = self.surface_under(pos);
        let serial = SERIAL_COUNTER.next_serial();
        let time = InputTime::now();
        pointer.motion(self, under, &MotionEvent { location: pos, serial, time });
        pointer.frame(self);
    }

    /// Moves the pointer to `pos` and handles focus-follows-mouse.
    fn pointer_moved_to(&mut self, pos: Point<f64, Logical>, time: InputTime) {
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        if self.lock.locked {
            self.lock_pointer_motion(pos, time);
            return;
        }
        self.nav_motion(pos, None);
        let serial = SERIAL_COUNTER.next_serial();
        let under = self.surface_under(pos);
        // Over no app surface (frame, titlebar, desktop) the shape is ours to pick;
        // otherwise the app under the pointer sets it.
        if under.is_none() && !pointer.is_grabbed() {
            self.cursor_status = smithay::input::pointer::CursorImageStatus::Named(self.frame_cursor(pos));
        }

        pointer.motion(
            self,
            under.clone(),
            &MotionEvent {
                location: pos,
                serial,
                time,
            },
        );
        pointer.frame(self);

        if self.config.focus_mode == FocusMode::Hover && !pointer.is_grabbed() {
            if let Some((surface, _)) = under {
                self.hover_focus(&surface);
            }
        }
    }

    /// The shape for a spot that belongs to no app: resize arrows on window edges.
    fn frame_cursor(&self, pos: Point<f64, Logical>) -> smithay::input::pointer::CursorIcon {
        use crate::grabs::resize_grab::ResizeEdge as Edge;
        use smithay::input::pointer::CursorIcon as Icon;
        let crate::shell::WindowHit::Edge(_, edge) = self.window_hit(pos) else {
            return Icon::Default;
        };
        let (left, right) = (edge.contains(Edge::LEFT), edge.contains(Edge::RIGHT));
        let (top, bottom) = (edge.contains(Edge::TOP), edge.contains(Edge::BOTTOM));
        if (top && left) || (bottom && right) {
            Icon::NwseResize
        } else if (top && right) || (bottom && left) {
            Icon::NeswResize
        } else if left || right {
            Icon::EwResize
        } else {
            Icon::NsResize
        }
    }

    /// Focus follows the pointer, without raising. Layer surfaces and popups
    /// never take focus this way.
    fn hover_focus(&mut self, surface: &WlSurface) {
        let mut root = surface.clone();
        while let Some(parent) = smithay::wayland::compositor::get_parent(&root) {
            root = parent;
        }
        let Some(window) = self.window_for_surface(&root) else {
            return;
        };
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };
        if keyboard.current_focus().as_ref() == Some(&root) {
            return;
        }
        // Do not pull focus away from an exclusive layer (e.g. the launcher).
        if self.focus_exclusive_layer() {
            return;
        }
        let serial = SERIAL_COUNTER.next_serial();
        for w in self.space.elements() {
            w.set_activated(*w == window);
        }
        keyboard.set_focus(self, Some(root), serial);
        self.x11_focus(&window);
        for w in self.space.elements() {
            crate::xwin::flush(w);
        }
    }

    fn on_pointer_motion<I: InputBackend>(&mut self, event: I::PointerMotionEvent) {
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        let location = pointer.current_location();
        let new = self.clamp_to_outputs(location + event.delta());
        let time = Event::<I>::time(&event);

        let under = self.surface_under(new);
        pointer.relative_motion(
            self,
            under,
            &RelativeMotionEvent {
                delta: event.delta(),
                delta_unaccel: event.delta_unaccel(),
                time: Event::<I>::time(&event),
            },
        );
        self.pointer_moved_to(new, time);
    }

    fn on_pointer_motion_absolute<I: InputBackend>(
        &mut self,
        event: I::PointerMotionAbsoluteEvent,
    ) {
        let Some(output) = self.space.outputs().next().cloned() else {
            return;
        };
        let Some(geo) = self.space.output_geometry(&output) else {
            return;
        };
        let pos = event.position_transformed(geo.size) + geo.loc.to_f64();
        self.pointer_moved_to(pos, Event::<I>::time(&event));
    }

    fn on_pointer_button<I: InputBackend>(&mut self, event: I::PointerButtonEvent) {
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        let serial = SERIAL_COUNTER.next_serial();
        let button_state = event.state();

        if self.lock.locked {
            let event = ButtonEvent {
                button: event.button_code(),
                state: button_state,
                serial,
                time: Event::<I>::time(&event),
            };
            pointer.button(self, &event);
            pointer.frame(self);
            return;
        }

        // Screen-capture permission card: modal, only its two buttons do anything.
        if button_state == ButtonState::Pressed && crate::capture::prompt_open() {
            if event.button_code() == 0x110 {
                self.capture_prompt_press(pointer.current_location());
            }
            return;
        }

        // Navigation bar (monocle): a press on it starts a swipe, release ends it.
        if button_state == ButtonState::Pressed {
            let pos = pointer.current_location();
            if self.nav_press(pos, None) {
                return;
            }
        } else if self.nav_release(None) {
            return;
        }

        // Master-stack: a click on a preview promotes that window to the main area.
        if !self.overview.open && button_state == ButtonState::Pressed {
            let pos = pointer.current_location();
            if !self.over_stage_main(pos)
                && let Some((window, _)) = self.stage_previews().into_iter().find(|(_, v)| v.to_f64().contains(pos)) {
                self.focus_window(Some(&window));
                return;
            }
        }

        // Overview: a click picks the thumbnail under the pointer (or just leaves the overview).
        if self.overview.open {
            if button_state == ButtonState::Pressed {
                let pos = pointer.current_location();
                let pick = self
                    .overview_cells()
                    .into_iter()
                    .find(|(_, cell)| cell.to_f64().contains(pos))
                    .map(|(w, _)| w);
                self.close_overview(pick);
            }
            return;
        }

        // A click on a notification toast opens what sent it; right click dismisses.
        if button_state == ButtonState::Pressed
            && !pointer.is_grabbed()
            && !self.lock.locked
            && matches!(event.button_code(), 0x110 | 0x111)
        {
            if let Some(zone) = self.active_output().and_then(|o| self.usable_zone(&o))
                && let Some(id) = crate::notify::toast_at(zone, pointer.current_location())
            {
                if event.button_code() == 0x110 {
                    self.open_notification(id);
                } else {
                    crate::notify::close(id, crate::notify::REASON_DISMISSED);
                }
                return;
            }
        }

        // Compositor titlebar: buttons, drag to move.
        if button_state == ButtonState::Pressed
            && !pointer.is_grabbed()
            && event.button_code() == 0x110
            && !self.focus_exclusive_layer()
        {
            let pos = pointer.current_location();
            match self.window_hit(pos) {
                crate::shell::WindowHit::Titlebar(window, part) if self.surface_under(pos).is_none() => {
                    self.titlebar_press(window, part, pos, serial);
                    return;
                }
                crate::shell::WindowHit::Edge(window, edge) if self.surface_under(pos).is_none() => {
                    self.edge_press(window, edge, pos, serial);
                    return;
                }
                _ => {}
            }
        }

        // Click to focus. While a grab is active (popup menu, drag, move or
        // resize) the grab decides what happens.
        if button_state == ButtonState::Pressed && !pointer.is_grabbed() {
            self.focus_under(pointer.current_location());
        }

        pointer.button(
            self,
            &ButtonEvent {
                button: event.button_code(),
                state: button_state,
                serial,
                time: Event::<I>::time(&event),
            },
        );
        pointer.frame(self);
    }

    fn on_pointer_axis<I: InputBackend>(&mut self, event: I::PointerAxisEvent) {
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        let source = event.source();

        let amount = |axis| {
            event
                .amount(axis)
                .unwrap_or_else(|| event.amount_v120(axis).unwrap_or(0.0) * 15.0 / 120.)
        };
        let (h, v) = (amount(Axis::Horizontal), amount(Axis::Vertical));

        let mut frame = AxisFrame::new(Event::<I>::time(&event)).source(source);
        if h != 0.0 {
            frame = frame.value(Axis::Horizontal, h);
            if let Some(discrete) = event.amount_v120(Axis::Horizontal) {
                frame = frame.v120(Axis::Horizontal, discrete as i32);
            }
        }
        if v != 0.0 {
            frame = frame.value(Axis::Vertical, v);
            if let Some(discrete) = event.amount_v120(Axis::Vertical) {
                frame = frame.v120(Axis::Vertical, discrete as i32);
            }
        }
        if source == AxisSource::Finger {
            if event.amount(Axis::Horizontal) == Some(0.0) {
                frame = frame.stop(Axis::Horizontal);
            }
            if event.amount(Axis::Vertical) == Some(0.0) {
                frame = frame.stop(Axis::Vertical);
            }
        }

        pointer.axis(self, frame);
        pointer.frame(self);
    }

    //
    // Touch
    //

    fn touch_location<E: AbsolutePositionEvent<I>, I: InputBackend>(
        &self,
        event: &E,
    ) -> Option<Point<f64, Logical>> {
        let output = self.space.outputs().next()?;
        let geo = self.space.output_geometry(output)?;
        Some(event.position_transformed(geo.size) + geo.loc.to_f64())
    }

    fn on_touch_down<I: InputBackend>(&mut self, event: I::TouchDownEvent) {
        let Some(touch) = self.seat.get_touch() else {
            return;
        };
        let Some(location) = self.touch_location::<_, I>(&event) else {
            return;
        };

        if !self.lock.locked && crate::capture::prompt_open() {
            self.capture_prompt_press(location);
            return;
        }
        if !self.lock.locked
            && let Some(zone) = self.active_output().and_then(|o| self.usable_zone(&o))
            && let Some(id) = crate::notify::toast_at(zone, location)
        {
            self.open_notification(id);
            return;
        }
        if !self.lock.locked && self.nav_press(location, Some(i32::from(event.slot()) as u32)) {
            return;
        }
        let serial = SERIAL_COUNTER.next_serial();
        if !self.lock.locked {
            self.focus_under(location);
        }
        let under = self.surface_under(location);
        touch.down(
            self,
            under,
            &DownEvent {
                slot: event.slot(),
                location,
                serial,
                time: Event::<I>::time(&event),
            },
        );
    }

    fn on_touch_motion<I: InputBackend>(&mut self, event: I::TouchMotionEvent) {
        let Some(touch) = self.seat.get_touch() else {
            return;
        };
        let Some(location) = self.touch_location::<_, I>(&event) else {
            return;
        };
        self.nav_motion(location, Some(i32::from(event.slot()) as u32));
        let under = self.surface_under(location);
        touch.motion(
            self,
            under,
            &TouchMotionEvent {
                slot: event.slot(),
                location,
                time: Event::<I>::time(&event),
            },
        );
    }

    fn on_touch_up<I: InputBackend>(&mut self, event: I::TouchUpEvent) {
        let Some(touch) = self.seat.get_touch() else {
            return;
        };
        if self.nav_release(Some(i32::from(event.slot()) as u32)) {
            return;
        }
        let serial = SERIAL_COUNTER.next_serial();
        touch.up(
            self,
            &UpEvent {
                slot: event.slot(),
                serial,
                time: Event::<I>::time(&event),
            },
        );
    }

    /// A click or tap while the screen-capture card is up.
    fn capture_prompt_press(&mut self, pos: Point<f64, Logical>) {
        // The card is drawn on every output, centred in that output's usable area.
        let Some(output) = self.space.output_under(pos).next().cloned() else {
            return;
        };
        let Some(geo) = self.space.output_geometry(&output) else {
            return;
        };
        let zone = layer_map_for_output(&output).non_exclusive_zone();
        if let Some(allow) = crate::capture::prompt_hit(zone, pos - geo.loc.to_f64()) {
            self.capture_answer(allow);
        }
    }

    //
    // Click / tap focus
    //

    /// Gives keyboard focus to whatever is at `pos`: overlay / top layer
    /// surfaces first, then windows (raised), then bottom / background layers.
    fn focus_under(&mut self, pos: Point<f64, Logical>) {
        // An exclusive layer surface (launcher, lock screen) keeps the keyboard.
        if self.focus_exclusive_layer() {
            return;
        }
        let Some(output) = self.space.output_under(pos).next().cloned() else {
            return;
        };
        let Some(geo) = self.space.output_geometry(&output) else {
            return;
        };
        let rel = pos - geo.loc.to_f64();
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };
        let serial = SERIAL_COUNTER.next_serial();

        let layer_focus = |layers: &[Layer]| -> Option<WlSurface> {
            let map = layer_map_for_output(&output);
            layers
                .iter()
                .find_map(|l| map.layer_under(*l, rel))
                .filter(|layer| layer.can_receive_keyboard_focus())
                .map(|layer| layer.wl_surface().clone())
        };

        if let Some(surface) = layer_focus(self.front_layers()) {
            keyboard.set_focus(self, Some(surface), serial);
            return;
        }

        // A click on a top-layer surface that takes no keyboard (the dock) must leave
        // focus alone: otherwise the window behind it is focused, or every window is
        // deactivated, and "click the icon of the focused app = minimize" never sees
        // an active window.
        {
            let map = layer_map_for_output(&output);
            if self.front_layers().iter().any(|l| map.layer_under(*l, rel).is_some()) {
                return;
            }
        }

        if let Some(window) = self.window_at(pos) {
            self.focus_window(Some(&window));
            return;
        }

        if let Some(surface) = layer_focus(&[Layer::Bottom, Layer::Background]) {
            // Clicking the home screen / desktop: windows lose focus.
            self.space.elements().for_each(|w| {
                w.set_activated(false);
            });
            keyboard.set_focus(self, Some(surface), serial);
            for w in self.space.elements() {
                crate::xwin::flush(w);
            }
            return;
        }

        self.focus_window(None);
    }
}

/// Far enough down, and more down than sideways (touchpad units).
fn swiped_down(x: f64, y: f64) -> bool {
    y > 60.0 && y > x.abs()
}

#[cfg(test)]
mod swipe_tests {
    #[test]
    fn only_a_clear_downward_swipe_minimizes() {
        assert!(super::swiped_down(10.0, 120.0));
        assert!(!super::swiped_down(0.0, 30.0));
        assert!(!super::swiped_down(0.0, -120.0));
        assert!(!super::swiped_down(200.0, 100.0));
    }
}
