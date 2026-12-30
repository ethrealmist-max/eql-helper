//! Windows: put the app icon (assets/icon.ico) into the .exe, as icon resource 1 -
//! Explorer, the taskbar and the tray icon all use it.
use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=assets_private");
    println!("cargo:rerun-if-changed=build.rs");
    // Pictures: assets_private/ (personal artwork, not in the public repository) when it's there,
    // else the app's own assets/. Copied into OUT_DIR so the code includes whichever was picked.
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let pick = |name: &str| -> PathBuf {
        let p = root.join("assets_private").join(name);
        if p.exists() {
            p
        } else {
            root.join("assets").join(name)
        }
    };
    for name in ["header_figure.png", "icon_256.png"] {
        std::fs::copy(pick(name), out_dir.join(name)).expect("copy picture");
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc = out.join("icon.rc");
    let ico = pick("icon.ico");
    std::fs::write(
        &rc,
        format!(
            "1 ICON \"{}\"\n",
            ico.display().to_string().replace('\\', "/")
        ),
    )
    .unwrap();
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let res = out.join("icon.res");
        if Command::new("rc.exe")
            .arg("/nologo")
            .arg("/fo")
            .arg(&res)
            .arg(&rc)
            .status()
            .is_ok_and(|s| s.success())
        {
            println!("cargo:rustc-link-arg-bins={}", res.display());
        } else {
            println!("cargo:warning=rc.exe unavailable, using window icon only");
        }
        return;
    }
    let obj = out.join("icon.o");
    let windres = ["x86_64-w64-mingw32-windres", "windres"]
        .into_iter()
        .find(|w| Command::new(w).arg("--version").output().is_ok());
    let Some(windres) = windres else {
        println!("cargo:warning=windres not found - the .exe gets no icon");
        return;
    };
    let ok = Command::new(windres)
        .arg(&rc)
        .arg("-O")
        .arg("coff")
        .arg("-o")
        .arg(&obj)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        println!("cargo:rustc-link-arg-bins={}", obj.display());
    } else {
        println!("cargo:warning=windres failed - the .exe gets no icon");
    }
}
