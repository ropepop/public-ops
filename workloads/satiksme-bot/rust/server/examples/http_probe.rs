fn main() -> satiksme_catalog::Result<()> {
    satiksme_catalog::runtime::probe_main(satiksme_catalog::runtime::Runtime {
        commit: Some(env!("SATIKSME_COMMIT")),
        build_time: Some(env!("SATIKSME_BUILD_TIME")),
        dirty: Some(env!("SATIKSME_DIRTY")),
        release_id: Some(env!("SATIKSME_RELEASE_ID")),
        source_sha256: Some(env!("SATIKSME_SOURCE_SHA256")),
        ..Default::default()
    })
}
