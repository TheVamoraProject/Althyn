//! Text input and input methods: on-screen keyboards, and typing Chinese,
//! Japanese and other languages through fcitx5 or IBus.
//!
//! * `text-input-v3`: apps say where text is being typed.
//! * `input-method-v2`: one input method composes it and draws the candidates.
//! * `virtual-keyboard-v1`: on-screen keyboards, and input methods handing back
//!   the keys they did not use.
//!
//! The last two can read or type anything, so only known programs see them (see
//! [`is_input_program`]). On the lock screen the input method gets no keys and
//! virtual keyboards are ignored.

use smithay::{
    backend::input::{Event, InputEvent, KeyboardKeyEvent},
    desktop::{PopupKind, PopupManager, WindowSurfaceType, layer_map_for_output},
    input::keyboard::{KeymapFile, Layout},
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point, Rectangle, SERIAL_COUNTER},
    wayland::{
        input_method::{InputMethodHandler, InputMethodSeat, PopupSurface},
        virtual_keyboard::{
            VirtualKeyboardBackend, VirtualKeyboardDevice, VirtualKeyboardHandler,
            VirtualKeyboardSpecialEvent,
        },
    },
};
use tracing::warn;

use crate::state::State;

/// Programs allowed to be an input method or a virtual keyboard. More can be
/// added with `ALTHYN_INPUT_METHODS=name,name`.
const INPUT_PROGRAMS: &[&str] = &[
    "fcitx5",
    "ibus-wayland",
    "ibus-ui-gtk3",
    "maliit-server",
    "squeekboard",
    "phosh-osk-stevia",
    "wvkbd-mobintl",
    "wvkbd-deskintl",
    "wtype",
];

pub fn is_input_program(exe: &str) -> bool {
    INPUT_PROGRAMS.contains(&exe)
        || std::env::var("ALTHYN_INPUT_METHODS").is_ok_and(|list| list.split(',').any(|n| n.trim() == exe))
}

/// Where the candidate window goes: under the text cursor, above it when there
/// is no room below, and never past the sides of the screen.
fn candidate_position(
    cursor: Rectangle<i32, Logical>,
    size: (i32, i32),
    screen: Rectangle<i32, Logical>,
) -> Point<i32, Logical> {
    let x = cursor.loc.x.min(screen.loc.x + screen.size.w - size.0).max(screen.loc.x);
    let below = cursor.loc.y + cursor.size.h;
    let above = cursor.loc.y - size.1;
    let y = if below + size.1 > screen.loc.y + screen.size.h && above >= screen.loc.y { above } else { below };
    (x, y).into()
}

impl State {
    /// Global position of the top-left corner of a surface's buffer, for windows
    /// and layer surfaces.
    fn surface_origin(&self, surface: &WlSurface) -> Option<Point<i32, Logical>> {
        if let Some(window) = self.window_for_surface(surface) {
            return Some(self.space.element_location(&window)? - window.geometry().loc);
        }
        self.space.outputs().find_map(|output| {
            let map = layer_map_for_output(output);
            let layer = map.layer_for_surface(surface, WindowSurfaceType::TOPLEVEL)?;
            Some(self.space.output_geometry(output)?.loc + map.layer_geometry(layer)?.loc)
        })
    }

    /// Moves the candidate window next to the text cursor.
    pub fn place_input_popup(&self, popup: &PopupSurface) {
        let Some(parent) = popup.get_parent().map(|p| p.surface.clone()) else { return };
        let Some(origin) = self.surface_origin(&parent) else { return };
        let cursor = popup.text_input_rectangle();
        let point = origin + cursor.loc;
        let Some(mut screen) = self
            .space
            .outputs()
            .filter_map(|o| self.space.output_geometry(o))
            .find(|geo| geo.contains(point))
        else {
            return;
        };
        screen.loc -= origin;
        let size = smithay::desktop::utils::bbox_from_surface_tree(popup.wl_surface(), (0, 0)).size;
        popup.set_location(candidate_position(cursor, (size.w, size.h), screen));
    }

    /// A commit from the candidate window: its size is now known.
    pub fn input_popup_commit(&mut self, surface: &WlSurface) {
        if let Some(PopupKind::InputMethod(popup)) = self.popups.find_popup(surface) {
            self.place_input_popup(&popup);
        }
    }

    /// Puts the seat's own keymap back after a virtual keyboard brought another.
    pub fn restore_seat_keymap(&mut self) {
        let Some(layout) = self.foreign_keymap.take() else { return };
        let Some(keyboard) = self.seat.get_keyboard() else { return };
        self.apply_keyboard_config(&keyboard);
        keyboard.with_xkb_state(self, |mut xkb| xkb.set_layout(layout));
    }

    /// Keycodes from a virtual keyboard only mean something in its own keymap.
    fn use_keymap_of(&mut self, keymap: Option<KeymapFile>) {
        let Some(keymap) = keymap else {
            self.restore_seat_keymap();
            return;
        };
        let Some(keyboard) = self.seat.get_keyboard() else { return };
        if keyboard.keymap_file().id() == keymap.id() {
            return;
        }
        let layout: Layout = keyboard.with_xkb_state(self, |xkb| xkb.xkb().lock().unwrap().active_layout());
        match keyboard.set_keymap_from_keymap_file(self, keymap) {
            Ok(()) => {
                self.foreign_keymap.get_or_insert(layout);
            }
            Err(err) => warn!("rejected a virtual keyboard keymap: {err:?}"),
        }
    }

    /// Whether the keys come from the input method that holds the keyboard.
    fn is_input_method(&self, device: &VirtualKeyboardDevice) -> bool {
        let grab = self.seat.input_method().keyboard_grab_client();
        grab.is_some_and(|c| device.client().is_some_and(|d| d.id() == c.id()))
    }
}

impl InputMethodHandler for State {
    fn new_popup(&mut self, surface: PopupSurface) {
        self.place_input_popup(&surface);
        if let Err(err) = self.popups.track_popup(PopupKind::from(surface)) {
            warn!("could not show the input method popup: {err}");
        }
    }

    fn popup_repositioned(&mut self, surface: PopupSurface) {
        self.place_input_popup(&surface);
    }

    fn dismiss_popup(&mut self, surface: PopupSurface) {
        if let Some(parent) = surface.get_parent().map(|parent| parent.surface.clone()) {
            let _ = PopupManager::dismiss_popup(&parent, &PopupKind::from(surface));
        }
    }

    /// Smithay takes this offset back off when it draws the popup: windows need
    /// their geometry here, layer surfaces nothing.
    fn parent_geometry(&self, parent: &WlSurface) -> Rectangle<i32, Logical> {
        self.window_for_surface(parent).map(|w| w.geometry()).unwrap_or_default()
    }
}

impl VirtualKeyboardHandler for State {
    fn process_virtual_keyboard_event(&mut self, event: InputEvent<VirtualKeyboardBackend>) {
        match event {
            InputEvent::Keyboard { event } => {
                if self.lock.locked {
                    return;
                }
                let device = event.device();
                self.use_keymap_of(device.keymap());
                if !self.is_input_method(&device) {
                    self.lock_activity();
                    self.on_keyboard::<VirtualKeyboardBackend>(event);
                    return;
                }
                // Already went through the shortcuts and the xkb state on the way
                // in, so only deliver it. Tracking it as a second key press would
                // swallow it while the real key is still down.
                let Some(keyboard) = self.seat.get_keyboard() else { return };
                let time = Event::<VirtualKeyboardBackend>::time(&event);
                let serial = SERIAL_COUNTER.next_serial();
                keyboard.input_forward_bypassing_grab(self, event.key_code(), event.state(), serial, time, true);
            }
            InputEvent::Special(VirtualKeyboardSpecialEvent::Modifiers {
                device,
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
            }) => {
                if self.lock.locked {
                    return;
                }
                self.use_keymap_of(device.keymap());
                let Some(keyboard) = self.seat.get_keyboard() else { return };
                keyboard.with_xkb_state(self, |mut xkb| {
                    xkb.set_modifier_mask(mods_depressed, mods_latched, mods_locked, group)
                });
            }
            InputEvent::DeviceRemoved { .. } => self.restore_seat_keymap(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, Logical> {
        Rectangle::new((x, y).into(), (w, h).into())
    }

    #[test]
    fn candidates_stay_on_screen() {
        let screen = rect(0, 0, 800, 600);
        assert_eq!(candidate_position(rect(10, 10, 2, 20), (200, 100), screen), (10, 30).into());
        assert_eq!(candidate_position(rect(700, 550, 2, 20), (200, 100), screen), (600, 450).into());
    }

    #[test]
    fn only_known_programs_may_type() {
        assert!(is_input_program("fcitx5"));
        assert!(!is_input_program("firefox"));
    }
}
