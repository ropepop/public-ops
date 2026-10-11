use std::env;
fn main() {
    for (name, default) in [
        ("COMMIT", "dev"),
        ("BUILD_TIME", "unknown"),
        ("DIRTY", "unknown"),
        ("RELEASE_ID", "unknown"),
        ("SOURCE_SHA256", "unknown"),
    ] {
        let variable = format!("SATIKSME_{name}");
        println!("cargo:rerun-if-env-changed={variable}");
        println!(
            "cargo:rustc-env={variable}={}",
            env::var(&variable).unwrap_or(default.into())
        );
    }
}
