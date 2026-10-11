fn main() -> train_scrape::Result<()> {
    train_scrape::runtime::probe_main(train_scrape::config::Config {
        commit: Some(env!("TRAIN_COMMIT")),
        build_time: Some(env!("TRAIN_BUILD_TIME")),
        dirty: Some(env!("TRAIN_DIRTY")),
        release_id: Some(env!("TRAIN_RELEASE_ID")),
        source_sha256: Some(env!("TRAIN_SOURCE_SHA256")),
        ..train_scrape::config::Config::default()
    })
}
