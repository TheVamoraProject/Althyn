//! Lock screen, idle timeout and screen off.
//!
//! The compositor owns the lock. It starts `althyn-lock`, shows nothing but
//! that process's layer surfaces, and unlocks only when it exits with
//! [`UNLOCKED`]. If the lock app crashes the session stays locked and the app
//! is started again.
//!
//! Locks on: Super+L, the power key, `loginctl lock-session`, suspend and idle.
//! Settings (applied live): `lockscreen.idle_seconds` (300, 0 = never) and
//! `lockscreen.screen_off_seconds` (30).

use std::{
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

use smithay::{
    backend::input::InputTime,
    desktop::{LayerSurface, WindowSurfaceType, layer_map_for_output},
    reexports::{
        calloop::{
            LoopHandle, channel,
            timer::{TimeoutAction, Timer},
        },
        wayland_server::{Resource, protocol::wl_surface::WlSurface},
    },
    utils::{IsAlive, Logical, Point, SERIAL_COUNTER},
    wayland::idle_inhibit::IdleInhibitHandler,
};
use tracing::warn;

use crate::state::State;

/// Exit status of `althyn-lock` after the password was accepted.
const UNLOCKED: i32 = 42;

/// The lock screen falls in from the top over the desktop, once per lock.
#[derive(Clone, Copy)]
enum Drop {
    /// Waiting for the lock app's first frame.
    Waiting(Instant),
    Falling(Instant),
    Done,
}

thread_local!(static DROP: std::cell::Cell<Drop> = const { std::cell::Cell::new(Drop::Done) });

const FALL: Duration = Duration::from_millis(450);
/// The desktop is never left showing longer than this for a slow or crashed app.
const PATIENCE: Duration = Duration::from_secs(3);

/// How far the lock screen has come down (0 = above the screen), or `None`
/// once only the lock screen may be shown.
pub fn drop_progress(has_frame: bool) -> Option<f64> {
    DROP.with(|drop| match drop.get() {
        Drop::Waiting(since) if since.elapsed() < PATIENCE => {
            if has_frame {
                drop.set(Drop::Falling(Instant::now()));
            }
            Some(0.0)
        }
        Drop::Falling(start) if start.elapsed() < FALL => {
            let t = start.elapsed().as_secs_f64() / FALL.as_secs_f64();
            // ease out: fast from the top, soft landing
            Some(1.0 - (1.0 - t).powi(3))
        }
        _ => {
            drop.set(Drop::Done);
            None
        }
    })
}

/// Marks the layer surfaces that belong to the running lock app.
pub struct LockSurface;

pub fn is_lock_surface(layer: &LayerSurface) -> bool {
    layer.user_data().get::<LockSurface>().is_some()
}

pub struct Lock {
    pub locked: bool,
    pub screen_off: bool,
    /// A notification tapped on the lock screen.
    pub open_after: Option<u32>,
    child: Option<Child>,
    spawned_at: Instant,
    last_input: Instant,
    inhibitors: Vec<WlSurface>,
    /// Keeps logind from shutting down on the power key while we run.
    _power_key: Option<Child>,
}

impl Lock {
    pub fn new() -> Self {
        Self {
            locked: false,
            screen_off: false,
            open_after: None,
            child: None,
            spawned_at: Instant::now(),
            last_input: Instant::now(),
            inhibitors: Vec::new(),
            _power_key: None,
        }
    }
}

impl IdleInhibitHandler for State {
    fn inhibit(&mut self, surface: WlSurface) {
        self.lock.inhibitors.push(surface);
    }

    fn uninhibit(&mut self, surface: WlSurface) {
        if let Some(i) = self.lock.inhibitors.iter().position(|s| *s == surface) {
            self.lock.inhibitors.remove(i);
        }
    }
}

/// Starts the idle timer and the logind listener. `real_session` is false for
/// the nested (winit) backend, which must not react to the host's logind.
pub fn init(state: &mut State, handle: &LoopHandle<'static, State>, real_session: bool) {
    let tick = Duration::from_millis(250);
    if let Err(err) = handle.insert_source(Timer::from_duration(tick), move |_, _, state| {
        state.lock_tick();
        TimeoutAction::ToDuration(tick)
    }) {
        warn!("no idle timer: {err}");
    }
    if !real_session {
        return;
    }
    // elogind (postmarketOS, Alpine) ships the same tool under its own name
    state.lock._power_key = ["systemd-inhibit", "elogind-inhibit"].iter().find_map(|tool| {
        Command::new(tool)
            .args(["--what=handle-power-key", "--who=Althyn", "--why=Power key locks the screen", "--mode=block"])
            // ends with the compositor, even if it is killed
            .args(["tail", &format!("--pid={}", std::process::id()), "-f", "/dev/null"])
            .stdin(Stdio::null())
            .spawn()
            .ok()
    });

    let (tx, rx) = channel::channel::<()>();
    if handle
        .insert_source(rx, |event, _, state| {
            if let channel::Event::Msg(()) = event {
                state.lock_screen();
            }
        })
        .is_ok()
    {
        std::thread::spawn(move || {
            if let Err(err) = watch_logind(tx) {
                warn!("not listening to logind: {err}");
            }
        });
    }
}

/// `loginctl lock-session` (the power menu's Lock) and going to sleep.
fn watch_logind(tx: channel::Sender<()>) -> zbus::Result<()> {
    let conn = zbus::blocking::Connection::system()?;
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender("org.freedesktop.login1")?
        .build();
    for message in zbus::blocking::MessageIterator::for_match_rule(rule, &conn, None)? {
        let message = message?;
        let wanted = match message.header().member().map(|m| m.as_str()) {
            Some("Lock") => true,
            Some("PrepareForSleep") => message.body().deserialize::<bool>().unwrap_or(false),
            _ => false,
        };
        if wanted && tx.send(()).is_err() {
            break;
        }
    }
    Ok(())
}

/// Booted from live media, or waiting for the OEM first-boot setup.
fn passwordless_session() -> bool {
    let live_cmdline = std::fs::read_to_string("/proc/cmdline").is_ok_and(|c| {
        c.split_whitespace().any(|w| w == "boot=live" || w == "boot=casper" || w.starts_with("live-media"))
    });
    live_cmdline
        || ["/run/live/medium", "/usr/lib/live/mount/medium", "/etc/althyn/oem-pending"]
            .iter()
            .any(|p| std::path::Path::new(p).exists())
}

fn program() -> Option<std::path::PathBuf> {
    if let Some(path) = std::env::var_os("ALTHYN_LOCK") {
        return Some(path.into());
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join("althyn-lock"))
        .find(|p| p.is_file())
}

impl State {
    pub fn lock_screen(&mut self) {
        if self.lock.locked {
            return;
        }
        // Live session and OEM first boot have no password to unlock with.
        if passwordless_session() {
            self.lock.last_input = Instant::now();
            return;
        }
        // Never lock a session that has no way to unlock.
        if program().is_none() {
            crate::notify::toast("Lock screen", "althyn-lock is not installed");
            self.lock.last_input = Instant::now();
            return;
        }
        self.lock.locked = true;
        self.lock.open_after = None;
        publish(true);
        DROP.set(Drop::Waiting(Instant::now()));
        self.lock.last_input = Instant::now();
        self.swipe = None;

        // Drop every grab and focus, so no app keeps receiving input.
        let serial = SERIAL_COUNTER.next_serial();
        if let Some(keyboard) = self.seat.get_keyboard() {
            keyboard.unset_grab(self);
            keyboard.set_focus(self, None, serial);
        }
        if let Some(pointer) = self.seat.get_pointer() {
            pointer.unset_grab(self, serial, InputTime::now());
            self.lock_pointer_motion(pointer.current_location(), InputTime::now());
        }
        if let Some(touch) = self.seat.get_touch() {
            touch.cancel(self);
            touch.unset_grab(self);
        }
        self.lock_spawn();
    }

    fn lock_spawn(&mut self) {
        let Some(program) = program() else { return };
        self.lock.spawned_at = Instant::now();
        match Command::new(program).stdin(Stdio::null()).spawn() {
            Ok(child) => self.lock.child = Some(child),
            Err(err) => warn!("could not start the lock screen: {err}"),
        }
    }

    fn unlock(&mut self) {
        publish(false);
        self.lock.locked = false;
        self.lock.screen_off = false;
        self.lock.last_input = Instant::now();
        if !self.focus_exclusive_layer() {
            self.focus_top_window();
        }
        if let Some(id) = self.lock.open_after.take() {
            self.open_notification(id);
        }
    }

    fn lock_tick(&mut self) {
        if let Some(status) = self.lock.child.as_mut().and_then(|c| c.try_wait().ok().flatten()) {
            self.lock.child = None;
            if status.code() == Some(UNLOCKED) {
                self.unlock();
            } else if self.lock.locked {
                warn!("lock screen exited ({status}), restarting it");
            }
        }
        if self.lock.locked && self.lock.child.is_none() && self.lock.spawned_at.elapsed() > Duration::from_secs(1) {
            self.lock_spawn();
        }

        let idle = self.lock.last_input.elapsed();
        let lock_after = Duration::from_secs(self.config.lock_idle);
        let off_after = Duration::from_secs(self.config.lock_screen_off);
        if self.lock.locked {
            if !self.lock.screen_off && !off_after.is_zero() && idle >= off_after {
                self.screen_off();
            }
            return;
        }
        self.lock.inhibitors.retain(|s| s.alive());
        if !self.lock.inhibitors.is_empty() {
            self.lock.last_input = Instant::now();
        } else if !lock_after.is_zero() && idle >= lock_after {
            tracing::info!("idle for {}s, locking", lock_after.as_secs());
            self.lock_screen();
        }
    }

    /// Any user input. Returns true if it only woke the screen.
    pub fn lock_activity(&mut self) -> bool {
        self.lock.last_input = Instant::now();
        std::mem::take(&mut self.lock.screen_off)
    }

    /// Power key: screen off and locked, or back on.
    pub fn power_key(&mut self) {
        if !self.lock_activity() {
            self.lock_screen();
            if self.lock.locked {
                self.screen_off();
            }
        }
    }

    /// Also restarts the lock app, so it wakes on the clock page and nothing
    /// scans a face or finger while the screen is dark.
    fn screen_off(&mut self) {
        self.lock.screen_off = true;
        // waking up must never show the desktop
        DROP.set(Drop::Done);
        self.lock.open_after = None;
        if self.lock.spawned_at.elapsed() > Duration::from_secs(2)
            && let Some(child) = self.lock.child.as_mut()
        {
            let _ = child.kill();
        }
    }

    /// Flags a new layer surface if it belongs to the lock app.
    pub fn lock_claim(&self, layer: &LayerSurface) {
        let Some(child) = self.lock.child.as_ref() else { return };
        let pid = layer
            .wl_surface()
            .client()
            .and_then(|c| c.get_credentials(&self.display_handle).ok())
            .map(|c| c.pid);
        if pid == Some(child.id() as i32) {
            layer.user_data().insert_if_missing(|| LockSurface);
        }
    }

    pub fn lock_surface_under(&self, pos: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
        let output = self.space.output_under(pos).next()?;
        let geo = self.space.output_geometry(output)?;
        let rel = pos - geo.loc.to_f64();
        let map = layer_map_for_output(output);
        let layer = map.layers().rev().find(|l| is_lock_surface(l))?;
        let loc = map.layer_geometry(layer)?.loc;
        layer
            .surface_under(rel - loc.to_f64(), WindowSurfaceType::ALL)
            .map(|(s, p)| (s, (p + loc).to_f64() + geo.loc.to_f64()))
    }

    /// Keyboard focus belongs to the lock screen, whatever tried to take it.
    pub fn lock_focus(&mut self) {
        let surface = self
            .space
            .outputs()
            .find_map(|o| layer_map_for_output(o).layers().find(|l| is_lock_surface(l)).map(|l| l.wl_surface().clone()));
        if let Some(keyboard) = self.seat.get_keyboard()
            && keyboard.current_focus() != surface
        {
            keyboard.set_focus(self, surface, SERIAL_COUNTER.next_serial());
        }
    }

    pub fn lock_pointer_motion(&mut self, pos: Point<f64, Logical>, time: InputTime) {
        let Some(pointer) = self.seat.get_pointer() else { return };
        let under = self.lock_surface_under(pos);
        let event = smithay::input::pointer::MotionEvent {
            location: pos,
            serial: SERIAL_COUNTER.next_serial(),
            time,
        };
        pointer.motion(self, under, &event);
        pointer.frame(self);
    }
}

/// Tells the shell (home screen, dock) whether the screen is locked, so they can
/// play the unlock animation: `$XDG_RUNTIME_DIR/vamora-locked`, "1" or "0".
pub fn publish(locked: bool) {
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let _ = std::fs::write(std::path::Path::new(&dir).join("vamora-locked"), if locked { "1" } else { "0" });
}
