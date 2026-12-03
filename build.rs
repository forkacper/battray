//! Embeds the application icon, manifest and version information into `battray.exe`.

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=res/battray.rc");
    println!("cargo:rerun-if-changed=res/battray.ico");
    println!("cargo:rerun-if-changed=res/battray.manifest");

    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    let res = PathBuf::from(&manifest_dir).join("res");
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let numbers = ["MAJOR", "MINOR", "PATCH"]
        .map(|part| env::var(format!("CARGO_PKG_VERSION_{part}")).unwrap())
        .join(",");

    let template = fs::read_to_string(res.join("battray.rc")).unwrap();
    let rc = template
        .replace("@RES@", &res.to_string_lossy().replace('\\', "/"))
        .replace("@VERSION_NUMBERS@", &format!("{numbers},0"))
        .replace("@VERSION@", &version);
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("battray.rc");
    fs::write(&out, rc).unwrap();

    embed_resource::compile(&out, embed_resource::NONE)
        .manifest_optional()
        .unwrap();
}
