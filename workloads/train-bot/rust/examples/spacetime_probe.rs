use serde_json::json;
use train_scrape::{
    Result, config::Config, schedule::load_snapshot, spacetime::Database, time::Time,
};
#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        println!("{}", json!({"error":error.to_string()}));
        std::process::exit(1);
    }
}
async fn run() -> Result<()> {
    let cfg = Config::load()?;
    let db = Database::new(&cfg)?;
    let a: Vec<_> = std::env::args().skip(1).collect();
    match a[0].as_str() {
        "token" => {
            let now: Time = a[1].parse()?;
            println!(
                "{}",
                json!({"token":db.token(now,"",&[],None)?,"jwks":db.key.jwks()})
            );
        }
        "call" => {
            let args = serde_json::from_str(&a[3])?;
            let value = if a[1] == "reducer" {
                db.reducer(&a[2], args).await?
            } else {
                db.procedure(&a[2], args).await?
            };
            println!("{}", json!({"result":value}));
        }
        "import" => {
            let (source, trains, stops) = load_snapshot(std::path::Path::new(&a[1]), &a[2])?;
            db.import_schedule(&a[2], &source, &[], &trains, &stops)
                .await?;
            println!("{}", json!({"ok":true}));
        }
        _ => return Err("unknown mode".into()),
    }
    Ok(())
}
