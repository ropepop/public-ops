//! Test-only executable around the real native auth/config APIs.
use axum::http::{HeaderMap, HeaderName, HeaderValue};
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use ticket_remote::{
    auth::{AccessConfig, Identity, Validator},
    config::Config,
};
#[tokio::main]
async fn main() {
    let mut previous = Value::Null;
    let mut validator = Validator::new(AccessConfig::default());
    for line in io::stdin().lock().lines() {
        let r: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if r["access"] != previous {
            validator =
                Validator::new(serde_json::from_value(r["access"].clone()).unwrap_or_default());
            previous = r["access"].clone();
        }
        let now = r["now"]
            .as_str()
            .map(|v| DateTime::parse_from_rfc3339(v).unwrap().with_timezone(&Utc))
            .unwrap_or_else(Utc::now);
        let result:Result<Value,String>=match r["command"].as_str().unwrap(){
   "config"=>Config::load().map(|cfg|{let ttl=cfg.cookie_ttl.num_nanoseconds().unwrap();let mut v=serde_json::to_value(cfg).unwrap();v["cookie_ttl"]=json!(ttl);v}),
   "write_backend"=>ticket_remote::config::write_active_phone_backend_id(r["path"].as_str().unwrap(),r["backendId"].as_str().unwrap()).map(|_|json!(true)),
   "issue_server"=>validator.issue_server_session(&serde_json::from_value::<Identity>(r["identity"].clone()).unwrap(),Duration::nanoseconds(r["ttl"].as_i64().unwrap()),now).map(|(token,exp)|json!({"token":token,"expiresAt":exp.to_rfc3339_opts(SecondsFormat::AutoSi,true)})),
   "server"=>validator.validate_server_session_with_info(r["token"].as_str().unwrap(),now).map(|(id,info)|json!({"identity":id,"info":info})),
   "issue_guest"=>validator.issue_guest_session(r["invitationId"].as_str().unwrap(),r["sessionId"].as_str().unwrap(),now).map(Value::String),
   "guest"=>validator.validate_guest_session(r["token"].as_str().unwrap(),now).map(|v|serde_json::to_value(v).unwrap()),
   "identity"|"oidc"=>{
    let result=if r["command"]=="oidc"{validator.validate_oidc_jwt(r["token"].as_str().unwrap()).await}else{
     let mut headers=HeaderMap::new();for (k,v) in r["headers"].as_object().unwrap(){for value in v.as_array().unwrap(){headers.append(HeaderName::from_bytes(k.as_bytes()).unwrap(),HeaderValue::from_str(value.as_str().unwrap()).unwrap());}}
     validator.identity_from_headers(&headers).await
    };
    match result {Ok(id)=>{println!("{}",json!({"value":id,"claims":if id.claims.is_empty(){Value::Null}else{json!(id.claims)}}));io::stdout().flush().unwrap();continue},Err(e)=>Err(e)}
   },
   _=>Err("unknown operation".into()),
  };
        println!(
            "{}",
            match result {
                Ok(v) => json!({"value":v}),
                Err(e) => json!({"error":e}),
            }
        );
        io::stdout().flush().unwrap();
    }
}
