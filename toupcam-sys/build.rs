use std::env;
use std::path::{Path, PathBuf};

fn main() {
    // Emit these before any early return: without them cargo caches the
    // DOCS_RS "skip linking" output and never re-runs this script when the
    // environment changes back.
    println!("cargo:rerun-if-env-changed=TOUPCAM_SDK_PATH");
    println!("cargo:rerun-if-env-changed=DOCS_RS");
    println!("cargo:rerun-if-changed=build.rs");

    // On docs.rs there is no SDK and no network; skip linking entirely so the
    // API docs still build. (docs.rs sets DOCS_RS=1.)
    if env::var_os("DOCS_RS").is_some() {
        println!("cargo:warning=toupcam-sys: DOCS_RS detected, skipping link to libtoupcam");
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());

    // Resolve the SDK root: explicit env var wins, otherwise auto-discover a
    // sibling `toupcamsdk/` checkout. See `download-sdk.sh` to fetch one.
    let sdk_path = match env::var_os("TOUPCAM_SDK_PATH") {
        Some(p) => {
            let p = PathBuf::from(p);
            if !p.exists() {
                panic!(
                    "TOUPCAM_SDK_PATH points to non-existent directory: {}",
                    p.display()
                );
            }
            p
        }
        None => discover_sdk(&manifest_dir).unwrap_or_else(|| {
            panic!(
                "toupcam SDK not found. Set TOUPCAM_SDK_PATH to the SDK root \
                 directory, or place it at one of the auto-discovered locations \
                 (e.g. a sibling `toupcamsdk/`). Run `./download-sdk.sh` to fetch it."
            )
        }),
    };

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    // The SDK ships one library per platform/arch. On macOS it is a single fat
    // (x86_64 + arm64) dylib under `mac/`; on Linux each arch has its own dir.
    let lib_subdir = match target_os.as_str() {
        "macos" => "mac".to_string(),
        "linux" => match (target_arch.as_str(), target_env.as_str()) {
            ("x86_64", _) => "linux/x64".to_string(),
            ("x86", _) => "linux/x86".to_string(),
            ("aarch64", "musl") => "linux/arm64/musl".to_string(),
            ("aarch64", _) => "linux/arm64/glibc".to_string(),
            ("arm", _) => "linux/armhf".to_string(),
            _ => panic!("Unsupported Linux target arch: {target_arch}"),
        },
        "windows" => match target_arch.as_str() {
            "x86_64" => "win/x64".to_string(),
            "x86" => "win/x86".to_string(),
            "aarch64" => "win/arm64".to_string(),
            _ => panic!("Unsupported Windows target arch: {target_arch}"),
        },
        other => panic!("Unsupported target OS: {other}"),
    };

    let lib_dir = sdk_path.join(&lib_subdir);
    if !lib_dir.exists() {
        panic!("SDK library directory not found: {}", lib_dir.display());
    }

    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    // The toupcam library is dynamic on every platform (`libtoupcam.dylib`,
    // `libtoupcam.so`, or `toupcam.dll` + `toupcam.lib` import lib).
    println!("cargo:rustc-link-lib=dylib=toupcam");

    // The shared library's install name / SONAME is `@rpath/libtoupcam.*` and
    // does not encode an absolute path. A `rustc-link-arg` rpath emitted here
    // would *not* propagate to the final binary of a dependent crate (cargo only
    // propagates link-search / link-lib across `links` crates), so instead copy
    // the shared library into the profile output dir and its `deps/` — both of
    // which cargo already puts on the runtime dylib search path. This makes
    // `cargo test` / `cargo run` work with no DYLD/LD_LIBRARY_PATH fiddling.
    let lib_filename = match target_os.as_str() {
        "macos" => "libtoupcam.dylib",
        "linux" => "libtoupcam.so",
        "windows" => "toupcam.dll",
        _ => "",
    };
    if !lib_filename.is_empty() {
        copy_shared_lib(&lib_dir, lib_filename);
    }

    // Expose the resolved lib dir to dependent crates via DEP_TOUPCAM_LIB_DIR.
    println!("cargo:lib_dir={}", lib_dir.display());
}

/// Copies `<lib_dir>/<filename>` into the profile output directory and its
/// `deps/` subdirectory so the dynamic loader finds it next to test/example/bin
/// executables at runtime.
fn copy_shared_lib(lib_dir: &Path, filename: &str) {
    let src = lib_dir.join(filename);
    if !src.exists() {
        println!(
            "cargo:warning=toupcam-sys: shared library not found at {}",
            src.display()
        );
        return;
    }

    // OUT_DIR = <target>/<profile>/build/<pkg>-<hash>/out — the profile dir is
    // three levels up.
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let Some(profile_dir) = out_dir.ancestors().nth(3) else {
        return;
    };

    for dst_dir in [profile_dir.to_path_buf(), profile_dir.join("deps")] {
        let dst = dst_dir.join(filename);
        if let Err(e) = std::fs::create_dir_all(&dst_dir).and_then(|_| std::fs::copy(&src, &dst)) {
            println!(
                "cargo:warning=toupcam-sys: could not copy {} -> {}: {e}",
                src.display(),
                dst.display()
            );
            continue;
        }
        // The vendor dylib is typically extracted from a downloaded zip and so
        // carries a `com.apple.quarantine` xattr; combined with its ad-hoc
        // signature, macOS refuses to load it ("library load disallowed by
        // system policy"). Strip quarantine from our own copy so no manual
        // authorization is needed. Best-effort; ignore failures.
        if cfg!(target_os = "macos") {
            let _ = std::process::Command::new("xattr")
                .args(["-d", "com.apple.quarantine"])
                .arg(&dst)
                .status();
        }
    }
}

/// Looks for a locally-checked-out SDK next to the crate/workspace when
/// `TOUPCAM_SDK_PATH` is not set. Returns the first candidate that looks like a
/// real SDK root (has an `inc/toupcam.h`).
fn discover_sdk(manifest_dir: &Path) -> Option<PathBuf> {
    // Candidate roots to probe, in priority order. `../toupcamsdk` relative to
    // the crate covers the common `Projects/toupcam` + `Projects/toupcamsdk`
    // layout; the workspace-relative variants cover nested checkouts.
    let mut candidates: Vec<PathBuf> = vec![
        manifest_dir.join("../toupcamsdk"),
        manifest_dir.join("../../toupcamsdk"),
        manifest_dir.join("toupcamsdk"),
        manifest_dir.join("../toupcam/toupcamsdk"),
    ];
    // Also honour a workspace-root sibling if cargo exposes it.
    if let Some(ws) = env::var_os("CARGO_WORKSPACE_DIR") {
        candidates.insert(0, PathBuf::from(ws).join("../toupcamsdk"));
    }

    candidates
        .into_iter()
        .map(|p| p.canonicalize().unwrap_or(p))
        .find(|p| p.join("inc/toupcam.h").exists())
}
