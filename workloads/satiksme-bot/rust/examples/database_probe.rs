use satiksme_catalog::{Result, config::Config, spacetime::Database, time::Time};
use serde_json::{Value, json};
use std::io::{self, Read};
use tokio_util::sync::CancellationToken;
#[tokio::main(flavor = "current_thread")]
async fn main() {
    let out = match run().await {
        Ok(value) => json!({"value":value}),
        Err(error) => json!({"error":error.to_string()}),
    };
    println!("{out}");
}
async fn run() -> Result<Value> {
    let mut raw = String::new();
    io::stdin().read_to_string(&mut raw)?;
    let q: Value = serde_json::from_str(&raw)?;
    let stop = CancellationToken::new();
    let delay = q["cancelMs"].as_u64().unwrap_or_default();
    if delay > 0 {
        let token = stop.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
            token.cancel();
        });
    }
    let db = std::sync::Arc::new(Database::new(&Config::load()?, stop)?);
    let reports = satiksme_catalog::reports::Reports::new(
        db.clone(),
        chrono::Duration::seconds(90),
        chrono::Duration::minutes(30),
    );
    let now = q["now"]
        .as_str()
        .unwrap_or("2026-09-29T01:02:03Z")
        .parse::<Time>()?;
    let user = q["user"].as_i64().unwrap_or_default();
    match q["operation"].as_str().unwrap_or_default() {
        "repairVehicle" => Ok(serde_json::to_value(
            reports
                .repair_vehicle_privacy(satiksme_catalog::reports::epoch())
                .await?,
        )?),
        "repairArea" => Ok(serde_json::to_value(
            reports
                .repair_area_privacy(satiksme_catalog::reports::epoch())
                .await?,
        )?),
        "procedure" => {
            db.procedure(q["name"].as_str().unwrap_or_default(), q["args"].clone())
                .await
        }
        "sql" => db.sql(q["query"].as_str().unwrap_or_default()).await,
        "token" => Ok(json!(
            db.token(
                q["now"]
                    .as_str()
                    .unwrap_or("0001-01-01T00:00:00Z")
                    .parse::<Time>()?,
                q["subject"].as_str().unwrap_or_default(),
                &serde_json::from_value::<Option<Vec<String>>>(q["roles"].clone())?
                    .unwrap_or_default(),
                q["claims"].as_object()
            )?
        )),
        "publish" => {
            db.publish_catalog(
                q["version"].as_str().unwrap_or_default(),
                q["generatedAt"].as_str().unwrap_or_default(),
                q["stops"].as_array().map(Vec::as_slice).unwrap_or_default(),
                q["routes"]
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default(),
            )
            .await?;
            Ok(Value::Null)
        }
        "publicIncidents" => Ok(serde_json::to_value(
            db.public_incidents(
                q["user"].as_i64().unwrap_or_default(),
                q["limit"].as_i64().unwrap_or_default(),
            )
            .await?,
        )?),
        "publicSightings" => Ok(serde_json::to_value(
            db.public_sightings(
                q["stop"].as_str().unwrap_or_default(),
                q["limit"].as_i64().unwrap_or_default(),
            )
            .await?,
        )?),
        "submitStop" => {
            let (result, item) = reports
                .submit_stop(user, q["stop"].as_str().unwrap_or_default(), now)
                .await?;
            Ok(json!({"result":result,"item":item}))
        }
        "submitVehicle" => {
            let input = serde_json::from_value(q["input"].clone())?;
            let (result, item) = reports.submit_vehicle(user, &input, now).await?;
            Ok(json!({"result":result,"item":item}))
        }
        "submitArea" => {
            let input = serde_json::from_value(q["input"].clone())?;
            let (result, item) = reports.submit_area(user, &input, now).await?;
            Ok(json!({"result":result,"item":item}))
        }
        "visible" => Ok(serde_json::to_value(
            reports
                .visible(
                    q["stop"].as_str().unwrap_or_default(),
                    q["limit"].as_i64().unwrap_or_default(),
                )
                .await?,
        )?),
        "mine" => Ok(serde_json::to_value(
            reports
                .mine(
                    &serde_json::from_value(q["catalog"].clone())?,
                    user,
                    q["stop"].as_str().unwrap_or_default(),
                    now,
                    q["limit"].as_i64().unwrap_or_default(),
                )
                .await?,
        )?),
        "incidents" => Ok(serde_json::to_value(
            reports
                .incidents(user, q["limit"].as_i64().unwrap_or_default())
                .await?,
        )?),
        "mapIncidents" => Ok(serde_json::to_value(reports.map_incidents(user).await?)?),
        "detail" => Ok(serde_json::to_value(
            reports
                .detail(q["incident"].as_str().unwrap_or_default(), user, now)
                .await?,
        )?),
        "vote" => Ok(serde_json::to_value(
            reports
                .vote(
                    q["incident"].as_str().unwrap_or_default(),
                    user,
                    q["value"].as_str().unwrap_or_default(),
                    now,
                )
                .await?,
        )?),
        "comment" => Ok(serde_json::to_value(
            reports
                .comment(
                    q["incident"].as_str().unwrap_or_default(),
                    user,
                    q["body"].as_str().unwrap_or_default(),
                    now,
                )
                .await?,
        )?),
        _ => Err("unknown operation".into()),
    }
}
