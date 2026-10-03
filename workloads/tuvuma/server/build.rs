use std::{env, fs, path::PathBuf};

fn main() {
    // Reuse Sharp's pinned libvips bundle for identical codecs on both runtimes.
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        "x86_64" => "x64",
        _ => panic!("unsupported libvips architecture"),
    };
    let platform = match target_os.as_str() {
        "macos" => "darwin",
        "linux" => "linux",
        _ => panic!("unsupported libvips platform"),
    };
    let dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join(format!(
        "node_modules/@img/sharp-libvips-{platform}-{arch}/lib"
    ));
    let library = fs::read_dir(&dir)
        .expect("Run npm ci to install the pinned native libvips bundle")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("libvips-cpp.")
        })
        .expect("libvips shared library");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let ext = if target_os == "macos" { "dylib" } else { "so" };
    for name in ["vips", "glib-2.0", "gobject-2.0"] {
        let link = out.join(format!("lib{name}.{ext}"));
        if fs::symlink_metadata(&link).is_ok() {
            fs::remove_file(&link).unwrap();
        }
        std::os::unix::fs::symlink(&library, &link).unwrap();
    }
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-arg=-Wl,-rpath,{}", dir.display());
    if target_os == "linux" {
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/local/lib");
    }
    println!("cargo:rerun-if-changed=package-lock.json");
}
