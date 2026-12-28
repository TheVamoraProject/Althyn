use std::{env, path::PathBuf, process::Command};

fn pkg_config(args: &[&str]) -> Vec<String> {
    let out = Command::new("pkg-config").args(args).output().expect("pkg-config is not installed");
    assert!(
        out.status.success(),
        "libhybris development files are missing (feature `hwc` is for Droidian):\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).split_whitespace().map(String::from).collect()
}

/// Feature `hwc`: compile the libhybris shim.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/backend/hwc_shim.c");
    if env::var_os("CARGO_FEATURE_HWC").is_none() {
        return;
    }
    const PACKAGES: [&str; 3] = ["android-headers", "hwcomposer-egl", "libhwc2"];
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let object = out.join("hwc_shim.o");
    let cflags = pkg_config(&[&["--cflags"], &PACKAGES[..]].concat());
    let ok = Command::new("cc")
        .args(["-c", "-fPIC", "-O2", "-Wall", "src/backend/hwc_shim.c", "-o"])
        .arg(&object)
        .args(cflags)
        .status()
        .is_ok_and(|s| s.success());
    assert!(ok, "could not compile hwc_shim.c");
    let ok = Command::new("ar").arg("crs").arg(out.join("libhwc_shim.a")).arg(&object).status().is_ok_and(|s| s.success());
    assert!(ok, "could not archive hwc_shim.o");

    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=hwc_shim");
    for flag in pkg_config(&[&["--libs"], &PACKAGES[1..]].concat()) {
        if let Some(dir) = flag.strip_prefix("-L") {
            println!("cargo:rustc-link-search=native={dir}");
        } else if let Some(lib) = flag.strip_prefix("-l") {
            println!("cargo:rustc-link-lib={lib}");
        }
    }
    println!("cargo:rustc-link-lib=EGL");
}
