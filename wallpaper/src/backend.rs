//! The one QObject the QML side talks to. Holds the wallpaper state (kind,
//! dark mode, accent, shell state, tilt, hinge...) and emits `wpEvent` for
//! one-shot reactions (touch, app-click, folder-open...).

use crate::{auto, bake, config::{self, Config}, ipc, library, params};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// `--live` / `ctl live on`: render in real time. Default (false): play pre-rendered clips.
pub static LIVE: AtomicBool = AtomicBool::new(false);
/// `showcase` mode: no IPC socket, nothing is remembered.
pub static SHOWCASE: AtomicBool = AtomicBool::new(false);

/// `--shade` / `ctl shade`: (accent strength, dark-mode black strength). Wins over manifests.
pub static SHADE_OVERRIDE: Mutex<Option<(f64, f64)>> = Mutex::new(None);

pub fn shade_override() -> Option<(f64, f64)> {
    *SHADE_OVERRIDE.lock().unwrap()
}

/// Path of an image of what the wallpaper looks like right now (for `Snapshot()` over D-Bus).
static SNAPSHOT: Mutex<String> = Mutex::new(String::new());
pub fn snapshot() -> String {
    SNAPSHOT.lock().unwrap().clone()
}

/// Size in pixels of the (first) wallpaper window, to turn pixel coordinates into 0..1.
pub static SCREEN: Mutex<(f64, f64)> = Mutex::new((0.0, 0.0));

/// Handed over from `main()` to `start()`.
pub static INITIAL: Mutex<Option<Config>> = Mutex::new(None);

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, kind)]
        #[qproperty(QString, name)]
        #[qproperty(QString, scene)]
        #[qproperty(QString, fit)]
        #[qproperty(QString, state)]
        #[qproperty(QString, accent)]
        #[qproperty(bool, dark)]
        #[qproperty(bool, live)]
        #[qproperty(bool, shell_mode, cxx_name = "shellMode")]
        #[qproperty(f64, shade)]
        #[qproperty(f64, dark_shade, cxx_name = "darkShade")]
        #[qproperty(QString, params_json, cxx_name = "paramsJson")]
        #[qproperty(QString, param_defs, cxx_name = "paramDefs")]
        #[qproperty(f64, tilt_x, cxx_name = "tiltX")]
        #[qproperty(f64, tilt_y, cxx_name = "tiltY")]
        #[qproperty(f64, hinge)]
        #[qproperty(i32, page)]
        #[qproperty(i32, revision)]
        type WpBackend = super::WpBackendRust;

        #[qinvokable]
        #[cxx_name = "start"]
        fn start(self: Pin<&mut WpBackend>);

        /// Image URL for the given mode/accent. `rev` only makes QML re-evaluate on `set`.
        #[qinvokable]
        #[cxx_name = "pickImage"]
        fn pick_image(self: &WpBackend, dark: bool, accent: &QString, portrait: bool, rev: i32) -> QString;

        /// Custom colour to tint the art with, or "" when none.
        #[qinvokable]
        fn tint(self: &WpBackend, accent: &QString, rev: i32) -> QString;

        /// swaybg-style settings for one screen as JSON ("" = not used, "{}" = leave this screen alone).
        #[qinvokable]
        #[cxx_name = "outputConfig"]
        fn output_config(self: &WpBackend, screen: &QString, rev: i32) -> QString;

        /// Cache folder for this wallpaper at this reference size / mode / params (created on demand).
        #[qinvokable]
        #[cxx_name = "bakeDir"]
        fn bake_dir(self: &WpBackend, w: i32, h: i32, dark: bool, accent: &QString, rev: i32, params: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "fileExists"]
        fn file_exists(self: &WpBackend, path: &QString, tick: i32) -> bool;

        #[qinvokable]
        #[cxx_name = "beginClip"]
        fn begin_clip(self: &WpBackend, dir: &QString, clip: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "commitClip"]
        fn commit_clip(self: &WpBackend, dir: &QString, clip: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "setSnapshot"]
        fn set_snapshot(self: &WpBackend, path: &QString);

        #[qinvokable]
        #[cxx_name = "setScreenSize"]
        fn set_screen_size(self: &WpBackend, w: f64, h: f64);

        #[qinvokable]
        #[cxx_name = "emitEvent"]
        fn emit_event(self: Pin<&mut WpBackend>, name: &QString, x: f64, y: f64);

        /// Returns "" on success, else the error text.
        #[qinvokable]
        #[cxx_name = "setParamValue"]
        fn set_param_value(self: Pin<&mut WpBackend>, id: &QString, value: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "setModePref"]
        fn set_mode_pref(self: Pin<&mut WpBackend>, mode: &QString);

        #[qinvokable]
        #[cxx_name = "libraryJson"]
        fn library_json(self: &WpBackend) -> QString;

        /// Returns "" on success, else the error text.
        #[qinvokable]
        #[cxx_name = "applyId"]
        fn apply_id(self: Pin<&mut WpBackend>, id: &QString) -> QString;
    }

    unsafe extern "RustQt" {
        #[qsignal]
        #[cxx_name = "wpEvent"]
        fn wp_event(self: Pin<&mut WpBackend>, name: QString, x: f64, y: f64);
    }

    impl cxx_qt::Threading for WpBackend {}
}

pub struct WpBackendRust {
    kind: QString,
    name: QString,
    scene: QString,
    fit: QString,
    state: QString,
    accent: QString,
    dark: bool,
    live: bool,
    shell_mode: bool,
    shade: f64,
    dark_shade: f64,
    params_json: QString,
    param_defs: QString,
    tilt_x: f64,
    tilt_y: f64,
    hinge: f64,
    page: i32,
    revision: i32,
    cfg: Config,
    bake_id: String,
}

impl Default for WpBackendRust {
    fn default() -> Self {
        Self {
            kind: QString::from("static"),
            name: QString::default(),
            scene: QString::default(),
            fit: QString::from("fill"),
            state: QString::from("home"),
            accent: QString::from("#2563eb"),
            dark: false,
            live: LIVE.load(Ordering::Relaxed),
            shell_mode: false,
            shade: 0.0,
            dark_shade: 0.0,
            params_json: QString::from("{}"),
            param_defs: QString::from("[]"),
            tilt_x: 0.0,
            tilt_y: 0.0,
            hinge: 180.0,
            page: 0,
            revision: 0,
            cfg: Config::default(),
            bake_id: String::new(),
        }
    }
}

/// Swap in a new wallpaper. Bumps `revision` last so QML reloads once.
pub fn apply(mut q: Pin<&mut qobject::WpBackend>, cfg: Config) {
    let fit = config::FIT_OVERRIDE.lock().unwrap().clone().unwrap_or_else(|| cfg.fit.clone());
    q.as_mut().set_kind(QString::from(cfg.kind.as_str()));
    q.as_mut().set_name(QString::from(cfg.name.as_str()));
    q.as_mut().set_scene(QString::from(cfg.scene.as_str()));
    q.as_mut().set_fit(QString::from(fit.as_str()));
    // CLI/ctl shade wins over the manifest's.
    let (shade, dark_shade) = shade_override().unwrap_or((cfg.shade, cfg.dark_shade));
    q.as_mut().set_shade(shade);
    q.as_mut().set_dark_shade(dark_shade);
    params::set_current(&cfg.name, &cfg.params);
    q.as_mut().set_param_defs(QString::from(cfg.params.as_str()));
    q.as_mut().set_params_json(QString::from(params::values(&cfg.name, &cfg.params).as_str()));
    q.as_mut().rust_mut().bake_id = bake::fingerprint(&cfg);
    q.as_mut().rust_mut().cfg = cfg;
    let rev = q.revision + 1;
    q.as_mut().set_revision(rev);
}

impl qobject::WpBackend {
    pub fn start(mut self: Pin<&mut Self>) {
        if let Some(cfg) = INITIAL.lock().unwrap().take() {
            apply(self.as_mut(), cfg);
        }
        if let Some(d) = auto::mode_override() {
            self.as_mut().set_dark(d);
        }
        if let Some(a) = auto::accent_override() {
            self.as_mut().set_accent(QString::from(a.as_str()));
        }
        let thread = self.qt_thread();
        if !SHOWCASE.load(Ordering::Relaxed) {
            ipc::spawn(thread.clone());
            crate::dbus::spawn(thread.clone());
        }
        auto::spawn(thread);
    }

    pub fn tint(&self, accent: &QString, _rev: i32) -> QString {
        QString::from(self.cfg.tint(&accent.to_string()).unwrap_or(""))
    }

    pub fn pick_image(&self, dark: bool, accent: &QString, portrait: bool, _rev: i32) -> QString {
        QString::from(self.cfg.pick(dark, &accent.to_string(), portrait).as_str())
    }

    pub fn output_config(&self, screen: &QString, _rev: i32) -> QString {
        QString::from(crate::swaybg::json_for(&screen.to_string()).as_str())
    }

    pub fn bake_dir(&self, w: i32, h: i32, dark: bool, accent: &QString, _rev: i32, params: &QString) -> QString {
        let vals: serde_json::Value = serde_json::from_str(&params.to_string()).unwrap_or_default();
        let relevant = params::bake_relevant(&self.cfg.params, &vals);
        let accent_matters = match &self.cfg.accent_rule {
            Some((id, value)) => vals[id.as_str()] == value.as_str(),
            None => true,
        };
        let key = format!("{}|{w}x{h}|{dark}|{}|{relevant}", self.bake_id, if accent_matters { accent.to_string() } else { String::new() });
        QString::from(bake::dir_for(&self.cfg.name, &key).to_string_lossy().as_ref())
    }

    pub fn file_exists(&self, path: &QString, _tick: i32) -> bool {
        std::path::Path::new(&path.to_string()).is_file()
    }

    pub fn begin_clip(&self, dir: &QString, clip: &QString) -> bool {
        bake::begin_clip(std::path::Path::new(&dir.to_string()), &clip.to_string())
    }

    pub fn commit_clip(&self, dir: &QString, clip: &QString) -> bool {
        bake::commit_clip(std::path::Path::new(&dir.to_string()), &clip.to_string())
    }

    pub fn set_snapshot(&self, path: &QString) {
        *SNAPSHOT.lock().unwrap() = path.to_string();
    }

    pub fn set_screen_size(&self, w: f64, h: f64) {
        let mut s = SCREEN.lock().unwrap();
        if s.0 == 0.0 {
            *s = (w, h); // first window (primary output) wins
        }
    }

    pub fn emit_event(self: Pin<&mut Self>, name: &QString, x: f64, y: f64) {
        self.wp_event(name.clone(), x, y);
    }

    pub fn set_param_value(mut self: Pin<&mut Self>, id: &QString, value: &QString) -> QString {
        match params::set(&id.to_string(), &value.to_string()) {
            Ok(json) => {
                self.as_mut().set_params_json(QString::from(json.as_str()));
                QString::default()
            }
            Err(e) => QString::from(e.as_str()),
        }
    }

    pub fn set_mode_pref(mut self: Pin<&mut Self>, mode: &QString) {
        match mode.to_string().as_str() {
            "dark" => {
                auto::set_mode(Some(true));
                self.as_mut().set_dark(true);
            }
            "light" => {
                auto::set_mode(Some(false));
                self.as_mut().set_dark(false);
            }
            _ => auto::set_mode(None),
        }
    }

    pub fn library_json(&self) -> QString {
        QString::from(serde_json::to_string(&library::all()).unwrap_or_else(|_| "[]".into()).as_str())
    }

    pub fn apply_id(self: Pin<&mut Self>, id: &QString) -> QString {
        let id = id.to_string();
        match config::load(&id) {
            Ok(cfg) => {
                crate::swaybg::OUTPUTS.lock().unwrap().clear();
                if !SHOWCASE.load(Ordering::Relaxed) {
                    library::remember(&id);
                }
                apply(self, cfg);
                QString::default()
            }
            Err(e) => QString::from(e.as_str()),
        }
    }
}
