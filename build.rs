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
    println!("cargo:rerun-if-changed=icon/esys-max.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let Some(rc) = rc_exe() else {
        println!("cargo:warning=rc.exe not found: built without the icon and version details");
        return;
    };
    let res = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("app.res");
    let ok = std::process::Command::new(rc).args(["/nologo", "/fo"]).arg(&res).arg("icon/app.rc").status().map(|s| s.success()).unwrap_or(false);
    if !ok {
        panic!("rc.exe could not compile icon/app.rc");
    }
    println!("cargo:rustc-link-arg-bins={}", res.display());
}
