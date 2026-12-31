use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};
use std::process::exit;

mod auto;
mod backend;
mod config;
mod bake;
mod dbus;
mod ipc;
mod session;
mod shell;
mod swaybg;
mod library;
mod params;
mod x11desktop;

const USAGE: &str = "\
althyn-wp: Vamora wallpaper service (Wayland layer-shell / X11 Openbox)

  althyn-wp <image | scene.qml | pack.awp | folder | installed-id | edgeon> [options]
  althyn-wp pack <folder> [out.awp]   build a .awp package from a folder with wallpaper.json
  althyn-wp install <file.awp|folder> [--system] [--force]   add a wallpaper or a pack
  althyn-wp uninstall <id>            remove an installed wallpaper/pack (defaults can't be removed)
  althyn-wp default                   print the wallpaper used when none was chosen
  althyn-wp list [--json]             installed wallpapers (id, type, source)
  althyn-wp showcase [wallpaper]      desktop demo window with a fake AOD / lockscreen / homescreen
  althyn-wp                           restore the last wallpaper (or the built-in one)
  althyn-wp ctl <command...>      talk to the running wallpaper (see README)

same as swaybg (stays in the foreground and replaces a running wallpaper):
  -i, --image <path>    image to show (a .awp, .qml, folder or `edgeon` works too)
  -m, --mode <mode>     stretch (default) | fit | fill | center | tile | solid_color
  -c, --color RRGGBB    background colour
  -o, --output <name>   apply what follows to this output only (* = all)
  -v, --version

options:
  --fit fill|fit|stretch|center|tile
  --shade <0..1>                  accent-colour shade over an image (default: off = exact image)
  --dark-shade <0..1>             black shade on top, dark mode only (default 0.3 when --shade is set)
  --mode dark|light|auto          (auto follows appearance.theme)
  --accent #rrggbb|auto           (auto follows appearance.accent_color)
  --stats                         print the real clip playback fps every 5 s
  --live                          render dynamic wallpapers in real time (default: play pre-rendered clips, rendered once per screen shape)
  --x11                           force X11 (e.g. under XWayland); otherwise Wayland if WAYLAND_DISPLAY is set
  --bypass-wm                     X11 only: unmanaged window, for window managers that ignore desktop-type windows

If a wallpaper is already running, the new path is handed to it and this exits.";

fn die(msg: &str) -> ! {
    eprintln!("althyn-wp: {msg}");
    exit(1)
}

/// Something `config::load` understands that is not a plain picture.
fn is_package(arg: &str) -> bool {
    let p = config::expand(arg);
    if !p.exists() {
        return arg == "edgeon" || library::resolve(arg).is_some();
    }
    p.is_dir() || p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["awp", "qml", "json"].contains(&e.to_lowercase().as_str()))
}

fn main() {
    // Must be first: sets the layer-shell integration before Qt starts.
    let is_x11 = session::init();
    let args: Vec<String> = std::env::args().skip(1).filter(|a| a != "--run-x11").collect();

    if args.first().map(String::as_str) == Some("pack") {
        let Some(folder) = args.get(1) else { die("pack <folder> [out.awp]") };
        match config::pack(folder, args.get(2).map(String::as_str)) {
            Ok(_) => exit(0),
            Err(e) => die(&e),
        }
    }

    // A swaybg command line: parse it first, the rest of the options go on below.
    let mut args = args;
    let mut outputs = Vec::new();
    let is_sub = matches!(args.first().map(String::as_str), Some("preview" | "install" | "uninstall" | "list" | "showcase" | "ctl"));
    let swaybg_cli = !is_sub && swaybg::wants(&args);
    if swaybg_cli {
        let mut warnings = Vec::new();
        (outputs, args) = swaybg::parse(&args, &mut warnings).unwrap_or_else(|e| die(&e));
        for w in warnings {
            eprintln!("althyn-wp: {w}");
        }
    }
    if args.iter().any(|a| a == "-v" || a == "--version") {
        println!("althyn-wp version {} (swaybg compatible)", env!("CARGO_PKG_VERSION"));
        exit(0);
    }

    match args.first().map(String::as_str) {
        Some("preview") => {
            // preview <id> <dark|light> <accent> <portrait 0|1>: image URL, then the tint (may be empty)
            let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
            let cfg = config::load(arg(1)).unwrap_or_else(|e| die(&e));
            let (dark, accent) = (arg(2) == "dark", arg(3));
            // url, tint, shade (dynamic wallpapers: their preview.png)
            if cfg.kind == "dynamic" {
                let p = library::resolve(arg(1)).map(|e| e.preview).filter(|p| !p.is_empty());
                println!("{}\n\n0", p.map(|p| format!("file://{p}")).unwrap_or_default());
            } else {
                let shade = if dark && cfg.shade > 0.0 { cfg.shade.max(cfg.dark_shade) } else { cfg.shade };
                println!("{}\n{}\n{shade}", cfg.pick(dark, accent, arg(4) == "1"), cfg.tint(accent).unwrap_or(""));
            }
            exit(0)
        }
        Some("install") => {
            let src = args.get(1).filter(|a| !a.starts_with('-')).unwrap_or_else(|| die("install <file.awp|folder> [--system] [--force]"));
            let system = args.iter().any(|a| a == "--system");
            let force = args.iter().any(|a| a == "--force");
            match library::install(src, system, force) {
                Ok(m) => {
                    println!("{m}");
                    exit(0)
                }
                Err(e) => die(&e),
            }
        }
        Some("uninstall") => {
            let id = args.get(1).unwrap_or_else(|| die("uninstall <id>"));
            match library::uninstall(id) {
                Ok(m) => {
                    println!("{m}");
                    exit(0)
                }
                Err(e) => die(&e),
            }
        }
        Some("default") => {
            println!("{}", library::default_id());
            exit(0);
        }
        Some("list") => {
            let all = library::all();
            if args.iter().any(|a| a == "--json") {
                println!("{}", serde_json::to_string_pretty(&all).unwrap_or_default());
            } else {
                for e in all {
                    println!("{:<28} {:<9} {:<7} {}", e.id, e.kind, e.source, e.name);
                }
            }
            exit(0);
        }
        _ => {}
    }
    let showcase = args.first().map(String::as_str) == Some("showcase");
    let args: Vec<String> = if showcase { args[1..].to_vec() } else { args };

    if args.first().map(String::as_str) == Some("ctl") {
        match ipc::send(&args[1..].join(" ")) {
            Ok(r) => {
                print!("{r}");
                exit(if r.starts_with("ok") { 0 } else { 1 });
            }
            Err(e) => {
                eprintln!("althyn-wp: not running ({e})");
                exit(2);
            }
        }
    }

    let (mut path, mut fit, mut mode, mut accent) = (None, None, None, None);
    let (mut shade, mut dark_shade): (Option<f64>, Option<f64>) = (None, None);
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                exit(0);
            }
            "set" if path.is_none() => {}
            "--x11" | "--bypass-wm" | "--stats" => {}     // read by session::init() / the QML window
            "--live" => backend::LIVE.store(true, std::sync::atomic::Ordering::Relaxed),
            "--baked" => backend::LIVE.store(false, std::sync::atomic::Ordering::Relaxed),
            "--fit" => fit = it.next(),
            "--mode" => mode = it.next(),
            "--accent" => accent = it.next(),
            "--shade" => shade = it.next().and_then(|v| v.parse().ok()),
            "--dark-shade" => dark_shade = it.next().and_then(|v| v.parse().ok()),
            s if s.starts_with('-') => die(&format!("unknown option {s}\n\n{USAGE}")),
            _ => path = Some(a.clone()),
        }
    }
    if let Some(f) = &fit {
        if !config::FITS.contains(&f.as_str()) {
            die("--fit needs fill|fit|stretch|center|tile");
        }
    }
    if let Some(m) = &mode {
        if !matches!(m.as_str(), "dark" | "light" | "auto") {
            die("--mode needs dark|light|auto");
        }
    }
    if let Some(a) = &accent {
        if a != "auto" && config::parse_hex(a).is_none() {
            die("--accent needs #rrggbb or auto");
        }
    }
    // `-i edgeon.awp` (one entry, not an image): an ordinary althyn-wp wallpaper.
    if let [o] = outputs.as_slice() {
        if o.output == "*" && !o.image.is_empty() && o.mode != "solid_color" && is_package(&o.image) {
            path = Some(o.image.clone());
            fit = Some(o.mode.clone());
            outputs.clear();
        }
    }
    if swaybg_cli && outputs.is_empty() && path.is_none() {
        die(&format!("nothing to show: give -i <image> or -c <color>\n\n{USAGE}"));
    }
    for o in &mut outputs {
        if o.mode == "solid_color" || o.image.is_empty() {
            o.image.clear();
        } else {
            let p = config::expand(&o.image);
            match p.canonicalize() {
                Ok(p) if p.is_file() => o.image = config::file_url(&p),
                _ => {
                    eprintln!("althyn-wp: failed to load image: {}", o.image);
                    o.image.clear();
                }
            }
        }
    }
    let per_output = !outputs.is_empty();
    *swaybg::OUTPUTS.lock().unwrap() = outputs;
    let explicit = path.is_some();
    let target = path.or_else(|| if showcase { None } else { library::recall() }).unwrap_or_else(library::default_id);

    // swaybg behaviour: the new process takes over, so `kill $!` and `pkill` work as scripts expect.
    if swaybg_cli && ipc::send("ping").is_ok() {
        let _ = ipc::send("quit");
        for _ in 0..40 {
            if ipc::send("ping").is_err() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    // Already running? Hand the request over and leave.
    if !showcase && !swaybg_cli && ipc::send("ping").is_ok() {
        let mut lines = Vec::new();
        if let Some(f) = &fit { lines.push(format!("fit {f}")); }
        if let Some(m) = &mode { lines.push(format!("mode {m}")); }
        if let Some(a) = &accent { lines.push(format!("accent {a}")); }
        if shade.is_some() || dark_shade.is_some() {
            let s = shade.unwrap_or(0.0);
            lines.push(format!("shade {s} {}", dark_shade.unwrap_or(if s > 0.0 { 0.3 } else { 0.0 })));
        }
        lines.push(format!("set {}", config::absolute(&target)));
        for l in lines {
            match ipc::send(&l) {
                Ok(r) if r.starts_with("ok") => {}
                Ok(r) => die(r.trim()),
                Err(e) => die(&e.to_string()),
            }
        }
        return;
    }

    let cfg = match if per_output { Ok(config::Config::default()) } else { config::load(&target) } {
        Ok(c) => c,
        Err(e) if !explicit => {
            eprintln!("althyn-wp: could not restore {target}: {e}; using the default wallpaper");
            config::load(&library::default_id()).or_else(|_| config::load("edgeon")).unwrap_or_else(|e| die(&e))
        }
        Err(e) => die(&e),
    };
    if showcase {
        backend::SHOWCASE.store(true, std::sync::atomic::Ordering::Relaxed);
    } else if explicit && !swaybg_cli {
        library::remember(&config::absolute(&target));
    }
    *config::FIT_OVERRIDE.lock().unwrap() = fit;
    if shade.is_some() || dark_shade.is_some() {
        let s = shade.unwrap_or(0.0).clamp(0.0, 1.0);
        let d = dark_shade.unwrap_or(if s > 0.0 { 0.3 } else { 0.0 }).clamp(0.0, 1.0);
        *backend::SHADE_OVERRIDE.lock().unwrap() = Some((s, d));
    }
    auto::set_mode(match mode.as_deref() {
        Some("dark") => Some(true),
        Some("light") => Some(false),
        _ => None,
    });
    auto::set_accent(accent.filter(|a| a != "auto"));
    *backend::INITIAL.lock().unwrap() = Some(cfg);

    if !is_x11 && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        die("no display: neither WAYLAND_DISPLAY nor DISPLAY is set");
    }
    if is_x11 && !showcase {
        x11desktop::pin_desktop("Vamora Wallpaper", std::env::args().any(|a| a == "--bypass-wm"));
    }

    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from(if showcase { "qrc:/wp/Showcase.qml" } else { "qrc:/wp/Wallpaper.qml" }));
    }
    if let Some(app) = app.as_mut() {
        app.exec();
    }
    if !showcase {
        let _ = std::fs::remove_file(ipc::socket_path());
    }
}
