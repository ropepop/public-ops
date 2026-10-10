use super::{Reply, assets::Assets, header, no_index, no_store, response};
use crate::{Result, app::App, bundles::Store, config::Config, time::Time};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use telegramweb::signing::{go_json, go_serialize};

pub fn csp(cfg: &Config, nonce: &str, telegram: bool) -> String {
    let mut scripts = vec!["'self'".to_string()];
    let mut connect = vec!["'self'".to_string()];
    let mut add = |raw: &str| {
        if let Ok(url) = reqwest::Url::parse(raw.trim())
            && matches!(url.scheme(), "https" | "wss")
        {
            let authority = &url[url::Position::BeforeHost..url::Position::AfterPort];
            if !authority.is_empty() {
                let source = format!(
                    "{}://{}",
                    url.scheme().to_lowercase(),
                    authority.to_lowercase()
                );
                if !connect.contains(&source) {
                    connect.push(source)
                }
            }
        }
    };
    if cfg.external_train_map_enabled {
        add(&cfg.external_train_map_base_url);
        add(&cfg.external_train_map_ws_url)
    }
    add(&cfg.train_web_spacetime_host);
    if !nonce.trim().is_empty() {
        scripts.push(format!("'nonce-{}'", nonce.trim()))
    }
    if telegram {
        scripts.push("https://telegram.org".into())
    }
    let ancestors = if telegram {
        "https://web.telegram.org"
    } else {
        "'none'"
    };
    let frames = if telegram {
        "https://telegram.org"
    } else {
        "'none'"
    };
    format!(
        "default-src 'self'; base-uri 'self'; object-src 'none'; frame-ancestors {ancestors}; form-action 'self'; script-src {}; style-src 'self'; img-src 'self' data: https://tile.openstreetmap.org; connect-src {}; frame-src {frames}",
        scripts.join(" "),
        connect.join(" ")
    )
}
pub fn secure(reply: &mut Reply, cfg: &Config) {
    let h = reply.headers_mut();
    header(h, "strict-transport-security", "max-age=31536000");
    if !h.contains_key("content-security-policy") {
        header(h, "content-security-policy", &csp(cfg, "", false));
        header(h, "x-frame-options", "DENY");
        if !h.contains_key("referrer-policy") {
            header(h, "referrer-policy", "no-referrer");
        }
    }
    header(h, "x-content-type-options", "nosniff");
    header(
        h,
        "permissions-policy",
        "camera=(), microphone=(), payment=(), usb=(), geolocation=(self)",
    );
}
pub struct Page<'a> {
    pub cfg: &'a Config,
    pub app: &'a App,
    pub assets: &'a Assets,
    pub bundles: &'a Store,
}
impl Page<'_> {
    pub fn render(
        &self,
        base: &str,
        mode: &str,
        train: &str,
        now: Time,
        nonce: &str,
    ) -> Result<Reply> {
        let metadata = self.bundles.active().ok().flatten();
        let graph = self
            .bundles
            .manifest()
            .ok()
            .flatten()
            .map(|m| {
                format!(
                    "{}/assets/bundles/{}/{}",
                    base.trim_end_matches('/'),
                    m.version,
                    m.slices.train_graph
                )
            })
            .unwrap_or_default();
        let mut values: BTreeMap<&str, Value> = BTreeMap::from([
            ("BasePath", json!(base)),
            ("PublicBaseURL", json!(self.cfg.train_web_public_base_url)),
            ("Mode", json!(mode)),
            ("TrainID", json!(train)),
            ("MiniAppRefreshMs", json!(30000)),
            ("PublicRefreshMs", json!(60000)),
            (
                "ExternalTrainMapBaseURL",
                json!(self.cfg.external_train_map_base_url),
            ),
            (
                "ExternalTrainMapWsURL",
                json!(self.cfg.external_train_map_ws_url),
            ),
            ("ExternalTrainGraphURL", json!(graph)),
            ("SpacetimeHost", json!("")),
            ("SpacetimeDatabase", json!("")),
            ("BundleManifestURL", json!(self.bundles.asset_url(base))),
            (
                "BundleVersion",
                json!(
                    metadata
                        .as_ref()
                        .map(|m| m.version.as_str())
                        .unwrap_or_default()
                ),
            ),
            (
                "BundleServiceDate",
                json!(
                    metadata
                        .as_ref()
                        .map(|m| m.service_date.as_str())
                        .unwrap_or_default()
                ),
            ),
            (
                "BundleGeneratedAt",
                json!(
                    metadata
                        .as_ref()
                        .map(|m| m.generated_at.as_str())
                        .unwrap_or_default()
                ),
            ),
            (
                "BundleTransformVersion",
                json!(
                    metadata
                        .as_ref()
                        .map(|m| m.transform_version.as_str())
                        .unwrap_or_default()
                ),
            ),
        ]);
        let mut shell = include_str!("../../../internal/web/shell.html").to_string();
        for (field, on) in [
            ("StationCheckin", self.app.station_checkin_enabled),
            ("SSOEnabled", self.cfg.train_web_sso_enabled),
            (
                "ExternalTrainMapEnabled",
                self.cfg.external_train_map_enabled,
            ),
            (
                "PublicEdgeCacheEnabled",
                self.cfg.train_web_public_edge_cache_enabled,
            ),
        ] {
            shell = shell.replace(
                &["{{if .", field, "}}true{{else}}false{{end}}"].concat(),
                if on { "true" } else { "false" },
            );
        }
        let telegram = "{{if .TelegramWebAppScript}}<script data-cfasync=\"false\" src=\"https://telegram.org/js/telegram-web-app.js\"></script>{{end}}";
        shell=shell.replace(telegram,if mode=="mini-app"{"<script data-cfasync=\"false\" src=\"https://telegram.org/js/telegram-web-app.js\"></script>"}else{""});
        for (key, value) in &mut values {
            let encoded = go_json(value)?;
            let encoded = if value.is_number() {
                format!(" {encoded} ")
            } else {
                encoded
            };
            shell = shell.replace(&format!("{{{{.{key}}}}}"), &encoded);
        }
        for (key, file) in [
            ("TransitCSSURL", "transit.css"),
            ("TransitJSURL", "transit.js"),
            ("AppCSSURL", "app.css"),
            ("LeafletCSSURL", "vendor/leaflet.css"),
            ("LeafletJSURL", "vendor/leaflet.js"),
            ("ExternalFeedJSURL", "external-feed.js"),
            ("ArrowJSURL", "arrow-core.js"),
            ("AppJSURL", "app.js"),
        ] {
            shell = shell.replace(
                &format!("{{{{.{key}}}}}"),
                &html(&self.assets.url(base, file)),
            );
        }
        shell = shell
            .replace("{{.HTMLLang}}", "lv")
            .replace("{{.ScriptNonce}}", &html(nonce))
            .replace(
                "{{.ScheduleJSON}}",
                &go_serialize(&self.app.schedules.access(now))?,
            );
        let mut reply = response(200, "text/html; charset=utf-8", shell);
        no_store(reply.headers_mut());
        no_index(reply.headers_mut());
        header(reply.headers_mut(), "referrer-policy", "strict-origin");
        header(
            reply.headers_mut(),
            "content-security-policy",
            &csp(self.cfg, nonce, mode == "mini-app"),
        );
        if mode != "mini-app" {
            header(reply.headers_mut(), "x-frame-options", "DENY")
        }
        Ok(reply)
    }
}
fn html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('"', "&#34;")
        .replace('\'', "&#39;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('+', "&#43;")
}
