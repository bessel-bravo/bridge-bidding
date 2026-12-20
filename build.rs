//! Fingerprint the library's source for the disk cache of compiled systems
//! (see `src/cache.rs`).
//!
//! A system is mostly code (availability tests, bindings, discriminators are
//! closures), so no data hash of it sees every change: the library's source
//! does.  The CLI (`main.rs`, `practice.rs`, `double_dummy.rs`) and the tests are left out, so
//! editing them keeps the cache.

use std::hash::{DefaultHasher, Hasher};
use std::path::{Path, PathBuf};

/// Files the cache doesn't depend on
const LEFT_OUT: [&str; 3] = ["src/main.rs", "src/practice.rs", "src/double_dummy.rs"];

fn files(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

fn main() {
    let mut found = Vec::new();
    files(Path::new("src"), &mut found);
    found.retain(|path| !LEFT_OUT.iter().any(|left| path == Path::new(left)));
    found.sort();

    let mut hasher = DefaultHasher::new();
    for path in found.iter().chain([&PathBuf::from("Cargo.lock")]) {
        hasher.write(path.to_string_lossy().as_bytes());
        hasher.write(&std::fs::read(path).unwrap_or_default());
    }
    println!("cargo:rustc-env=BRIDGE_SOURCE_HASH={:016x}", hasher.finish());
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=Cargo.lock");
}
