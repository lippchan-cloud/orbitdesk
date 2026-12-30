use std::{env, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=native/watch.h");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "macos" {
        return;
    }
    let out = env::var("OUT_DIR").unwrap();
    for file in ["window", "watch"] {
        println!("cargo:rerun-if-changed=native/{file}.m");
        let object = format!("{out}/{file}.o");
        let ok = Command::new("xcrun")
            .args([
                "clang",
                "-fobjc-arc",
                "-fblocks",
                "-Wall",
                "-mmacosx-version-min=13.0",
                "-c",
                &format!("native/{file}.m"),
                "-o",
                &object,
            ])
            .status()
            .expect("Install Xcode Command Line Tools");
        assert!(ok.success());
        println!("cargo:rustc-link-arg-bin=orbitdesk={object}");
    }
    for name in ["CoreBluetooth", "Cocoa", "WebKit", "UniformTypeIdentifiers"] {
        println!("cargo:rustc-link-lib=framework={name}");
    }
    println!("cargo:rustc-link-lib=objc");
}
