// The exe's icon and version details: icon/app.rc compiled with the Windows SDK's rc.exe and linked in.
// No Windows SDK: the exe builds without them (a warning says so).
use std::path::PathBuf;

fn rc_exe() -> Option<PathBuf> {
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut found: Vec<PathBuf> = std::fs::read_dir(&kits).ok()?.flatten().map(|e| e.path().join("x64").join("rc.exe")).filter(|p| p.exists()).collect();
    found.sort();
    found.pop()
}

fn main() {
    println!("cargo:rerun-if-changed=icon/app.rc");
    println!("cargo:rerun-if-changed=icon/nbt-carplay.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let Some(rc) = rc_exe() else {
        println!("cargo:warning=rc.exe not found: built without the icon and version details");
        return;
    };
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let res = out.join("app.res");
    // the version from Cargo.toml, and the icon by its full path (the filled-in copy lives in OUT_DIR)
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let ico = std::fs::canonicalize("icon/nbt-carplay.ico").unwrap().display().to_string().replace(r"\\?\", "").replace('\\', r"\\");
    let text = std::fs::read_to_string("icon/app.rc").unwrap()
        .replace("@VERSION_COMMAS@", &format!("{},0", version.replace('.', ",")))
        .replace("@VERSION@", &version)
        .replace("\"nbt-carplay.ico\"", &format!("\"{ico}\""));
    let filled = out.join("app.rc");
    std::fs::write(&filled, text).unwrap();
    let ok = std::process::Command::new(rc).args(["/nologo", "/fo"]).arg(&res).arg(&filled).status().map(|s| s.success()).unwrap_or(false);
    if !ok {
        panic!("rc.exe could not compile icon/app.rc");
    }
    println!("cargo:rustc-link-arg-bins={}", res.display());
}
