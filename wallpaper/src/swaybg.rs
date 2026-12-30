//! The swaybg command line: `-o <output> -i <image> -m <mode> -c <color>`, repeatable per output.
//! Same rules as swaybg's main.c: options before the first `-o` apply to every output, `-i` without
//! `-m` means stretch, `-c` alone means solid_color.

use serde::Serialize;
use std::sync::Mutex;

pub const MODES: [&str; 6] = ["stretch", "fit", "fill", "center", "tile", "solid_color"];

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Output {
    pub output: String,
    pub image: String,
    pub mode: String,
    pub color: String,
}

/// Per-output settings of this process. Empty = not started the swaybg way (or replaced by `set`).
pub static OUTPUTS: Mutex<Vec<Output>> = Mutex::new(Vec::new());

/// The entry for one screen (its own, else `*`) as JSON. "{}" = leave that screen alone, "" = not swaybg mode.
pub fn json_for(screen: &str) -> String {
    let all = OUTPUTS.lock().unwrap();
    if all.is_empty() {
        return String::new();
    }
    all.iter()
        .find(|o| o.output == screen)
        .or_else(|| all.iter().find(|o| o.output == "*"))
        .and_then(|o| serde_json::to_string(o).ok())
        .unwrap_or_else(|| "{}".into())
}

/// Did the person type a swaybg command line?
pub fn wants(args: &[String]) -> bool {
    args.iter().enumerate().any(|(i, a)| {
        let next = args.get(i + 1).map(String::as_str);
        let theme = matches!(next, Some("dark" | "light" | "auto"));
        ["--image", "--color", "--output", "--version"].iter().any(|l| a == l || a.starts_with(&format!("{l}=")))
            || (a.len() >= 2 && !a.starts_with("--") && ["-i", "-c", "-o", "-m", "-v"].iter().any(|s| a.starts_with(s)))
            || (a == "--mode" && !theme)
    })
}

fn color(v: &str) -> Option<String> {
    let h = v.strip_prefix('#').unwrap_or(v);
    (h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("#{h}"))
}

/// Parses a whole swaybg command line. Returns the outputs and the arguments that are not swaybg's.
/// Bad colours and modes are reported in `warnings` and skipped, as swaybg does.
pub fn parse(args: &[String], warnings: &mut Vec<String>) -> Result<(Vec<Output>, Vec<String>), String> {
    let mut done: Vec<Output> = Vec::new();
    let mut cur = Output { output: "*".into(), ..Default::default() };
    let mut rest = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let (flag, inline) = if let Some(long) = a.strip_prefix("--") {
            match long.split_once('=') {
                Some((f, v)) => (f.to_string(), Some(v.to_string())),
                None => (long.to_string(), None),
            }
        } else if a.len() >= 2 && a.starts_with('-') && a.is_char_boundary(2) {
            (a[1..2].to_string(), (a.len() > 2).then(|| a[2..].to_string()))
        } else {
            cur.image = a.clone(); // `althyn-wp picture.jpg -m fill`
            continue;
        };
        let flag = match flag.as_str() {
            "i" | "image" => "i",
            "m" | "mode" => "m",
            "c" | "color" => "c",
            "o" | "output" => "o",
            _ => {
                rest.push(a.clone());
                // our own options that take a value keep it
                if inline.is_none() && matches!(flag.as_str(), "fit" | "accent" | "shade" | "dark-shade") {
                    rest.extend(it.next().cloned());
                }
                continue;
            }
        };
        let value = match inline {
            Some(v) => v,
            None => it.next().cloned().ok_or_else(|| format!("{a} needs a value"))?,
        };
        match flag {
            "i" => cur.image = value,
            "m" if MODES.contains(&value.as_str()) => cur.mode = value,
            "m" if matches!(value.as_str(), "dark" | "light" | "auto") => rest.extend(["--mode".into(), value]),
            "m" => warnings.push(format!("invalid mode: {value}")),
            "c" => match color(&value) {
                Some(c) => cur.color = c,
                None => warnings.push(format!("{value} is not a valid color (rrggbb or #rrggbb)")),
            },
            _ => {
                store(&mut done, std::mem::take(&mut cur));
                cur.output = value;
            }
        }
    }
    store(&mut done, cur);
    for o in &mut done {
        if o.mode.is_empty() {
            o.mode = if o.image.is_empty() { "solid_color" } else { "stretch" }.into();
        }
        if o.color.is_empty() {
            o.color = "#000000".into();
        }
    }
    Ok((done, rest))
}

/// Entries without image or colour are dropped; the same output named twice is merged.
fn store(done: &mut Vec<Output>, new: Output) {
    if new.image.is_empty() && new.color.is_empty() {
        return;
    }
    match done.iter_mut().find(|o| o.output == new.output) {
        Some(old) => {
            for (to, from) in [(&mut old.image, new.image), (&mut old.mode, new.mode), (&mut old.color, new.color)] {
                if !from.is_empty() {
                    *to = from;
                }
            }
        }
        None => done.push(new),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &str) -> (Vec<Output>, Vec<String>) {
        let a: Vec<String> = s.split_whitespace().map(String::from).collect();
        parse(&a, &mut Vec::new()).unwrap()
    }

    #[test]
    fn defaults_like_swaybg() {
        assert_eq!(run("-i a.jpg").0[0].mode, "stretch");
        assert_eq!(run("-c 112233").0[0], Output { output: "*".into(), image: "".into(), mode: "solid_color".into(), color: "#112233".into() });
    }

    #[test]
    fn per_output_and_merge() {
        let (o, _) = run("-i all.jpg -m fill -o DP-1 --image=b.jpg -mfit -o DP-1 -c #ffffff");
        assert_eq!(o.len(), 2);
        assert_eq!((o[1].image.as_str(), o[1].mode.as_str(), o[1].color.as_str()), ("b.jpg", "fit", "#ffffff"));
    }

    #[test]
    fn theme_mode_and_own_flags_pass_through() {
        let (_, rest) = run("-i a.jpg --mode dark --shade 0.3 --stats");
        assert_eq!(rest, ["--mode", "dark", "--shade", "0.3", "--stats"]);
        assert!(!wants(&["--mode".into(), "dark".into()]));
        assert!(wants(&["--mode".into(), "fill".into()]));
    }

    #[test]
    fn errors() {
        assert!(parse(&["-i".into()], &mut Vec::new()).is_err());
        let mut w = Vec::new();
        parse(&["-c".into(), "red".into(), "-m".into(), "huge".into()], &mut w).unwrap();
        assert_eq!(w.len(), 2);
    }
}
