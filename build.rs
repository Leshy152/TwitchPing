use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=TwitchPing.ico");
    println!("cargo:rerun-if-changed=app.rc");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let (obj, code) = if env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc" {
        let res = out.join("app.res");
        let status = Command::new("rc.exe")
            .args(["/nologo", "/fo"])
            .arg(&res)
            .arg("app.rc")
            .status();
        (res, status)
    } else {
        let obj = out.join("app.o");
        let status = Command::new("windres.exe")
            .args([
                "--preprocessor=more.com",
                "-i",
                "app.rc",
                "-O",
                "coff",
                "-o",
            ])
            .arg(&obj)
            .status();
        (obj, status)
    };
    assert!(
        code.expect("Install Windows SDK rc.exe or MinGW windres.exe")
            .success()
    );
    println!("cargo:rustc-link-arg={}", obj.display());
}
