//! Line protocol on `$XDG_RUNTIME_DIR/althyn-wp.sock`. The shell (homescreen,
//! lockscreen, AOD, sensors, hinge) tells the wallpaper what is happening:
//!
//!   state <name>          home | lock | aod | anything a scene understands
//!   mode dark|light|auto  accent #rrggbb|auto
//!   touch <x> <y>         x,y normalised 0..1
//!   event <name> [x y]    app-click, folder-open, folder-close, ...   (eventpx: x y in pixels)
//!   page <n>              homescreen page changed
//!   tilt <x> <y>          gyro / parallax, -1..1
//!   hinge <degrees>       fold angle, 180 = flat
//!   fit <mode>            fill | fit | stretch | center | tile
//!   shade <0..1> [<0..1>] accent shade over images, + black shade in dark mode; `shade off`
//!   live on|off           render dynamic wallpapers in real time instead of baked stills
//!   param <id> <value>    wallpaper parameter (palette, blur, speed ...)
//!   set <path>            swap wallpaper        quit    ping

use crate::{auto, backend::{self, qobject::WpBackend}, config, library, params};
use core::pin::Pin;
use cxx_qt::CxxQtThread;
use cxx_qt_lib::QString;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::{fs, thread};

pub fn socket_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(|| "/tmp".into());
    dir.join("althyn-wp.sock")
}

/// One command to a running instance; returns its reply ("ok" or "err: ...").
pub fn send(line: &str) -> std::io::Result<String> {
    let mut s = UnixStream::connect(socket_path())?;
    writeln!(s, "{line}")?;
    s.shutdown(Shutdown::Write)?;
    let mut reply = String::new();
    s.read_to_string(&mut reply)?;
    Ok(reply)
}

pub fn spawn(qt: CxxQtThread<WpBackend>) {
    let path = socket_path();
    if UnixStream::connect(&path).is_ok() {
        eprintln!("althyn-wp: another instance is already running");
        return;
    }
    let _ = fs::remove_file(&path);
    let Ok(listener) = UnixListener::bind(&path) else {
        eprintln!("althyn-wp: cannot bind {}", path.display());
        return;
    };
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let qt = qt.clone();
            thread::spawn(move || serve(stream, qt));
        }
    });
}

fn serve(stream: UnixStream, qt: CxxQtThread<WpBackend>) {
    let Ok(mut out) = stream.try_clone() else { return };
    for line in BufReader::new(stream).lines().map_while(Result::ok) {
        let reply = handle(line.trim(), &qt);
        if writeln!(out, "{reply}").is_err() {
            break;
        }
    }
}

fn num(it: &mut std::str::SplitWhitespace, default: f64) -> f64 {
    it.next().and_then(|s| s.parse().ok()).unwrap_or(default)
}

fn queue(qt: &CxxQtThread<WpBackend>, f: impl FnOnce(Pin<&mut WpBackend>) + Send + 'static) -> String {
    match qt.queue(f) {
        Ok(()) => "ok".into(),
        Err(_) => "err: wallpaper is shutting down".into(),
    }
}

pub(crate) fn handle(line: &str, qt: &CxxQtThread<WpBackend>) -> String {
    let mut it = line.split_whitespace();
    let Some(cmd) = it.next() else { return "err: empty".into() };
    match cmd {
        "ping" => "ok".into(),
        "quit" => {
            let _ = fs::remove_file(socket_path());
            std::process::exit(0);
        }
        "state" => match it.next() {
            Some(v) => {
                let v = v.to_string();
                queue(qt, move |mut q| {
                    // "home" is what a plain desktop shows anyway; lock/aod/notif mean a shell is driving the wallpaper
                    if v != "home" {
                        q.as_mut().set_shell_mode(true);
                    }
                    q.as_mut().set_state(QString::from(v.as_str()))
                })
            }
            None => "err: state <name>".into(),
        },
        "mode" => match it.next() {
            Some(m @ ("dark" | "light")) => {
                let d = m == "dark";
                auto::set_mode(Some(d));
                queue(qt, move |mut q| q.as_mut().set_dark(d))
            }
            Some("auto") => {
                auto::set_mode(None);
                "ok".into()
            }
            _ => "err: mode dark|light|auto".into(),
        },
        "accent" => match it.next() {
            Some("auto") => {
                auto::set_accent(None);
                "ok".into()
            }
            Some(a) if config::parse_hex(a).is_some() => {
                let a = a.to_string();
                auto::set_accent(Some(a.clone()));
                queue(qt, move |mut q| q.as_mut().set_accent(QString::from(a.as_str())))
            }
            _ => "err: accent #rrggbb|auto".into(),
        },
        "touch" | "event" => {
            let name = if cmd == "touch" { "touch".to_string() } else { it.next().unwrap_or("event").to_string() };
            let (x, y) = (num(&mut it, 0.5), num(&mut it, 0.5));
            queue(qt, move |mut q| q.as_mut().wp_event(QString::from(name.as_str()), x, y))
        }
        "eventpx" => {
            // like `event`, but x y are screen pixels
            let name = it.next().unwrap_or("event").to_string();
            let (x, y) = (num(&mut it, 0.0), num(&mut it, 0.0));
            let (w, h) = *backend::SCREEN.lock().unwrap();
            let (nx, ny) = if w > 0.0 && h > 0.0 { ((x / w).clamp(0.0, 1.0), (y / h).clamp(0.0, 1.0)) } else { (0.5, 0.5) };
            queue(qt, move |mut q| q.as_mut().wp_event(QString::from(name.as_str()), nx, ny))
        }
        "page" => {
            let n = num(&mut it, 0.0) as i32;
            queue(qt, move |mut q| {
                q.as_mut().set_page(n);
                q.as_mut().wp_event(QString::from("page-change"), n as f64, 0.0);
            })
        }
        "tilt" => {
            let (x, y) = (num(&mut it, 0.0).clamp(-1.0, 1.0), num(&mut it, 0.0).clamp(-1.0, 1.0));
            queue(qt, move |mut q| {
                q.as_mut().set_tilt_x(x);
                q.as_mut().set_tilt_y(y);
            })
        }
        "hinge" => {
            let d = num(&mut it, 180.0).clamp(0.0, 360.0);
            queue(qt, move |mut q| q.as_mut().set_hinge(d))
        }
        "fit" => match it.next() {
            Some(f) if config::FITS.contains(&f) => {
                let f = f.to_string();
                *config::FIT_OVERRIDE.lock().unwrap() = Some(f.clone());
                queue(qt, move |mut q| q.as_mut().set_fit(QString::from(f.as_str())))
            }
            _ => "err: fit fill|fit|stretch|center|tile".into(),
        },
        "shade" => {
            let (s, d) = match it.next() {
                Some("off") => (0.0, 0.0),
                Some(v) => match v.parse::<f64>() {
                    Ok(s) => {
                        let s = s.clamp(0.0, 1.0);
                        (s, it.next().and_then(|x| x.parse::<f64>().ok()).map(|x| x.clamp(0.0, 1.0)).unwrap_or(if s > 0.0 { 0.3 } else { 0.0 }))
                    }
                    Err(_) => return "err: shade <0..1> [<0..1>] | off".into(),
                },
                None => return "err: shade <0..1> [<0..1>] | off".into(),
            };
            *backend::SHADE_OVERRIDE.lock().unwrap() = Some((s, d));
            queue(qt, move |mut q| {
                q.as_mut().set_shade(s);
                q.as_mut().set_dark_shade(d);
            })
        }
        "live" => match it.next() {
            Some(v @ ("on" | "off")) => {
                let on = v == "on";
                backend::LIVE.store(on, std::sync::atomic::Ordering::Relaxed);
                queue(qt, move |mut q| q.as_mut().set_live(on))
            }
            _ => "err: live on|off".into(),
        },
        "param" => {
            let (Some(id), Some(value)) = (it.next(), it.next()) else { return "err: param <id> <value>".into() };
            match params::set(id, value) {
                Ok(json) => queue(qt, move |mut q| q.as_mut().set_params_json(QString::from(json.as_str()))),
                Err(e) => format!("err: {e}"),
            }
        }
        "set" => {
            let Some(path) = line.splitn(2, char::is_whitespace).nth(1).map(str::trim) else {
                return "err: set <path>".into();
            };
            match config::load(path) {
                Ok(cfg) => {
                    library::remember(&config::absolute(path));
                    crate::swaybg::OUTPUTS.lock().unwrap().clear();
                    queue(qt, move |q| backend::apply(q, cfg))
                }
                Err(e) => format!("err: {e}"),
            }
        }
        other => format!("err: unknown command {other}"),
    }
}
