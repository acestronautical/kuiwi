//! Builds FBInk, which knows how to talk to the screen of each model. Only devices need it.

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/device");
    println!("cargo:rerun-if-changed=../../vendor/fbink");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }
    let fbink = Path::new("../../vendor/fbink");
    let kobo = std::env::var_os("CARGO_FEATURE_KOBO").is_some();
    let build = || {
        let mut build = cc::Build::new();
        build.include(fbink).include("src/device").define("_GNU_SOURCE", None).define("NDEBUG", None).std("gnu11").opt_level(2).warnings(false);
        for part in [if kobo { "FBINK_FOR_KOBO" } else { "FBINK_FOR_KINDLE" }, "FBINK_MINIMAL", "FBINK_WITH_DRAW", "FBINK_WITH_INPUT"] {
            build.define(part, None);
        }
        build
    };
    build().file("src/device/fbink.c").compile("kuiwi_screen");
    build().file(fbink.join("fbink.c")).define("ioctl", "kuiwi_ioctl").define("FBINK_VERSION", "\"for Kuiwi\"").compile("fbink");
}
