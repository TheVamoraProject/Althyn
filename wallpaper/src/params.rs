//! Wallpaper parameters (palette, blur, speed ...): defined by the wallpaper's
//! `params` array, edited at runtime (`ctl param <id> <value>` or a settings
//! UI), saved per wallpaper in `$XDG_CONFIG_HOME/althyn-wp/params.json`.

use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::sync::Mutex;

/// (wallpaper name, defs JSON) of the wallpaper on screen, for the IPC thread.
static CURRENT: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));

fn store_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| "/tmp".into());
    base.join("althyn-wp").join("params.json")
}

fn load_store() -> Map<String, Value> {
    std::fs::read_to_string(store_path())
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

fn save_store(m: &Map<String, Value>) {
    let p = store_path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(p, serde_json::to_string_pretty(m).unwrap_or_default());
}

fn defs(json: &str) -> Vec<Value> {
    serde_json::from_str::<Value>(json).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default()
}

/// Defaults overlaid with saved values (only for ids/choices that still exist).
pub fn values(name: &str, defs_json: &str) -> String {
    let saved = load_store().get(name).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let mut out = Map::new();
    for d in defs(defs_json) {
        let Some(id) = d["id"].as_str() else { continue };
        let v = saved.get(id).filter(|v| valid(&d, v)).cloned().unwrap_or_else(|| d["default"].clone());
        out.insert(id.to_string(), v);
    }
    Value::Object(out).to_string()
}

fn valid(def: &Value, v: &Value) -> bool {
    match def["type"].as_str() {
        Some("range") => v.as_f64().is_some_and(|n| {
            n >= def["min"].as_f64().unwrap_or(f64::MIN) && n <= def["max"].as_f64().unwrap_or(f64::MAX)
        }),
        Some("choice") => v.as_str().is_some_and(|s| def["options"].as_array().is_some_and(|o| o.iter().any(|x| x["id"] == s))),
        Some("bool") => v.is_boolean(),
        Some("color") => v.as_str().is_some_and(|s| crate::config::parse_hex(s).is_some()),
        _ => false,
    }
}

/// Params that change what a baked still looks like (`"affects_bake": false` opts out, e.g. speed).
pub fn bake_relevant(defs_json: &str, values: &Value) -> String {
    let mut parts: Vec<String> = defs(defs_json)
        .iter()
        .filter(|d| d["affects_bake"] != false)
        .filter_map(|d| d["id"].as_str().map(|id| format!("{id}={}", values[id])))
        .collect();
    parts.sort();
    parts.join(",")
}

pub fn set_current(name: &str, defs_json: &str) {
    *CURRENT.lock().unwrap() = (name.to_string(), defs_json.to_string());
}

/// Validates and saves one parameter; returns the new full values JSON.
pub fn set(id: &str, raw: &str) -> Result<String, String> {
    let (name, defs_json) = CURRENT.lock().unwrap().clone();
    let def = defs(&defs_json).into_iter().find(|d| d["id"] == id).ok_or(format!("unknown parameter {id}"))?;
    let v = match def["type"].as_str() {
        Some("range") => json!(raw.parse::<f64>().map_err(|_| "expected a number")?),
        Some("bool") => json!(matches!(raw, "true" | "1" | "on")),
        _ => json!(raw),
    };
    if !valid(&def, &v) {
        return Err(format!("bad value for {id}: {raw}"));
    }
    let mut store = load_store();
    let entry = store.entry(name.clone()).or_insert_with(|| json!({}));
    entry[id] = v;
    save_store(&store);
    Ok(values(&name, &defs_json))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_validation() {
        let d = crate::config::BUILTIN_PARAMS;
        let v: Value = serde_json::from_str(&values("nope-nothing-saved", d)).unwrap();
        assert_eq!(v["palette"], "ocean");
        assert_eq!(v["speed"], "normal");
        let defs = defs(d);
        assert!(valid(&defs[1], &json!(0.3)));
        assert!(!valid(&defs[1], &json!(3)));
        assert!(!valid(&defs[0], &json!("nope")));
    }
}
