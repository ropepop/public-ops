use std::{env, fs, path::Path};

fn collect(directory: &Path, base: &Path, generated: &mut String) {
    println!("cargo:rerun-if-changed={}", directory.display());
    let mut files: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|x| x.unwrap().path())
        .collect();
    files.sort();
    for path in files {
        if path.is_dir() {
            collect(&path, base, generated);
        } else {
            let key = path.strip_prefix(base).unwrap().to_str().unwrap();
            generated.push_str(&format!("{key:?} => Some(include_bytes!({:?})),\n", path));
        }
    }
}
fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../internal/web");
    let mut generated =
        "pub fn asset(path: &str) -> Option<&'static [u8]> { match path {\n".to_owned();
    for directory in ["static", "diagnostic", "pwa", "welcome"] {
        collect(&root.join(directory), &root, &mut generated);
    }
    generated.push_str("_ => None } }\n");
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("assets.rs"),
        generated,
    )
    .unwrap();
    for key in [
        "ARBUZAS_RELEASE_BUILD_TIME",
        "ARBUZAS_RELEASE_ID",
        "ARBUZAS_RELEASE_SOURCE_COMMIT",
        "ARBUZAS_RELEASE_SOURCE_DIRTY",
        "ARBUZAS_RELEASE_SOURCE_SHA256",
    ] {
        println!("cargo:rerun-if-env-changed={key}");
        println!(
            "cargo:rustc-env={key}={}",
            env::var(key).unwrap_or_else(|_| "unknown".into())
        );
    }
}
