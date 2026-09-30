//! Admission only; Git reads and release effects remain with the deploy caller.
pub fn run(args: &[String]) -> Result<(), String> {
    let [profile, source, allow_dirty] = args else {
        return Err("release-source-admission requires PROFILE SOURCE_DIRTY ALLOW_DIRTY".into());
    };
    if source == "clean" {
        return Ok(());
    }
    if profile == "fast" {
        if allow_dirty != "1" {
            return Err(format!(
                "Refusing fast deployment from {source} source. Commit the release inputs or explicitly set ARBUZAS_ALLOW_DIRTY_FAST_RELEASE=1 for a temporary iteration release."
            ));
        }
        println!(
            "Explicit temporary dirty fast release allowed; replace it with a clean standard or full release before close-out"
        );
        return Ok(());
    }
    Err(format!(
        "Refusing {profile} deployment from {source} source. Commit the release inputs or use an explicitly targeted fast iteration deploy first."
    ))
}
