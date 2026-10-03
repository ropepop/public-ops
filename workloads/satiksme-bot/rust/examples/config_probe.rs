fn main() {
    let private = std::env::args().any(|arg| arg == "--analyzer");
    let loaded = if private {
        satiksme_catalog::config::Config::load_analyzer()
    } else {
        satiksme_catalog::config::Config::load()
    };
    let out = match loaded {
        Ok(mut value) => {
            if private {
                let bits = format!("{:016x}", value.analyzer.min_confidence.to_bits());
                value.analyzer.min_confidence = 0.0;
                let mut analyzer = serde_json::to_value(&value.analyzer).unwrap();
                analyzer["min_confidence"] = serde_json::Value::String(bits);
                serde_json::json!({"config":value,"analyzer":analyzer})
            } else {
                serde_json::json!({"config": value})
            }
        }
        Err(error) => serde_json::json!({"error": error.to_string()}),
    };
    println!("{}", out);
}
