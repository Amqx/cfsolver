//! Tells tests which browser profiles are present. `profiles/` is not in the repository, so tests
//! that read a profile are ignored without it.

use std::path::Path;

/// The profiles tests read, and the `cfg` set when each is present.
const PROFILES: [(&str, &str); 2] = [
    ("chrome_profile", "profiles/chrome-159-windows.json"),
    ("safari_profile", "profiles/safari-26-ios.json"),
];

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    // Cargo rebuilds the crate every time if a watched path is missing.
    if Path::new("profiles").is_dir() {
        println!("cargo::rerun-if-changed=profiles");
    }
    for (name, path) in PROFILES {
        println!("cargo::rustc-check-cfg=cfg({name})");
        if Path::new(path).is_file() {
            println!("cargo::rustc-cfg={name}");
        }
    }
}
