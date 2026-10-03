//! HTTP adapter for the shared native feed parser.
use crate::{
    Result,
    live::{self, Vehicle},
    time::Time,
};
use serde_json::Value;
pub const URL: &str = "https://www.saraksti.lv/gpsdata.ashx?gps";
pub async fn fetch(
    client: &reqwest::Client,
    source: &str,
    catalog: &Value,
    now: Time,
) -> Result<Vec<Vehicle>> {
    let source = if source.trim().is_empty() {
        URL
    } else {
        source
    };
    let mut request = client
        .get(source)
        .header("Connection", "close")
        .header("Cache-Control", "no-cache")
        .header("Pragma", "no-cache");
    if source.contains("saraksti.lv/gpsdata.ashx") {
        request = request.header("Origin-Custom", "saraksti.lv");
    }
    let mut response = request
        .send()
        .await
        .map_err(|e| format!("fetch live vehicles: {e}"))?;
    if response.status() != reqwest::StatusCode::OK {
        return Err(format!(
            "fetch live vehicles: upstream status {}",
            response.status().as_u16()
        )
        .into());
    }
    let mut bytes = Vec::new();
    while bytes.len() < 1 << 20 {
        let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| format!("read live vehicles: {e}"))?
        else {
            break;
        };
        let remain = (1 << 20) - bytes.len();
        bytes.extend_from_slice(&chunk[..chunk.len().min(remain)]);
    }
    Ok(
        live::parse(&crate::json_compat::go_lossy(&bytes), catalog, now.0)
            .map_err(|e| e.to_string())?,
    )
}
