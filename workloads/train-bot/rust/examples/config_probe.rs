fn main() {
    let result = match train_scrape::config::Config::load() {
        Ok(config) => serde_json::json!({"config": config}),
        Err(error) => serde_json::json!({"error": error.to_string()}),
    };
    println!("{result}");
}
