use anyhow::{Context, Result, bail, ensure};
use reqwest::{Client, Method, Response, StatusCode, Url};
use serde::Deserialize;
use std::time::Duration;

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Torrent {
    pub hash: String,
    pub size: i64,
    pub completed: i64,
    pub amount_left: i64,
    pub progress: f64,
    pub ratio: f64,
    pub state: String,
    pub tags: String,
    pub save_path: String,
    pub download_path: String,
    pub added_on: i64,
    pub completion_on: i64,
}

pub struct Api {
    http: Client,
    base: Url,
    username: String,
    password: String,
}

impl Api {
    pub fn new(url: &str, username: String, password: String, timeout: Duration) -> Result<Self> {
        let base = Url::parse(url.trim().trim_end_matches('/')).context("parse qBittorrent URL")?;
        ensure!(
            ["http", "https"].contains(&base.scheme()) && base.host_str().is_some(),
            "qBittorrent URL must use http or https and include a host"
        );
        let http = Client::builder()
            .cookie_store(true)
            .timeout(timeout)
            .retry(reqwest::retry::never())
            .build()?;
        Ok(Self {
            http,
            base,
            username,
            password,
        })
    }

    async fn send(&self, method: Method, path: &str, form: &[(&str, &str)]) -> Result<Response> {
        let mut target = self.base.clone();
        target.set_path(&format!("{}{path}", self.base.path().trim_end_matches('/')));
        let mut request = self
            .http
            .request(method, target)
            .header("Referer", self.base.as_str())
            .header("Origin", self.base.origin().ascii_serialization());
        if !form.is_empty() {
            request = request.form(form);
        }
        request
            .send()
            .await
            .with_context(|| format!("qBittorrent {path} request"))
    }

    async fn login(&self) -> Result<()> {
        let response = self
            .send(
                Method::POST,
                "/api/v2/auth/login",
                &[("username", &self.username), ("password", &self.password)],
            )
            .await?;
        let status = response.status();
        let body = bounded_body(response, 513).await?;
        ensure!(
            status == StatusCode::OK && body.trim() == "Ok.",
            "qBittorrent login failed with status {}",
            status.as_u16()
        );
        Ok(())
    }

    async fn request(&self, method: Method, path: &str, form: &[(&str, &str)]) -> Result<Response> {
        let mut response = self.send(method.clone(), path, form).await?;
        if !self.username.is_empty()
            && matches!(
                response.status(),
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
            )
        {
            drop(response);
            self.login().await?;
            response = self.send(method, path, form).await?;
        }
        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = bounded_body(response, 512).await.unwrap_or_default();
            bail!("qBittorrent API returned status {status}: {}", body.trim());
        }
        Ok(response)
    }

    pub async fn list(&self) -> Result<Vec<Torrent>> {
        let response = self
            .request(Method::GET, "/api/v2/torrents/info", &[])
            .await?;
        Ok(response
            .json::<Option<Vec<Torrent>>>()
            .await
            .context("decode qBittorrent torrent response")?
            .unwrap_or_default())
    }

    pub async fn mutate(
        &self,
        operation: &str,
        hash: &str,
        argument: Option<(&str, &str)>,
    ) -> Result<()> {
        let mut form = vec![("hashes", hash)];
        if let Some(argument) = argument {
            form.push(argument);
        }
        let mut response = self
            .request(
                Method::POST,
                &format!("/api/v2/torrents/{operation}"),
                &form,
            )
            .await?;
        while response.chunk().await?.is_some() {}
        Ok(())
    }
}

async fn bounded_body(mut response: Response, limit: usize) -> Result<String> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        body.extend_from_slice(&chunk[..chunk.len().min(limit - body.len())]);
        if body.len() == limit {
            break;
        }
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}
