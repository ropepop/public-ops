//! Provider JSON uses Go's established null, duplicate-field and int64 rules.
//! Unknown fields are skipped as raw JSON so IDs never pass through floats.
use super::types::*;
use serde::{
    Deserialize, Deserializer, Serialize,
    2001:db8::1{MapAccess, Visitor},
};
use serde_json::value::RawValue;
use std::fmt;

type DecodeResult = Result<(), ()>;
trait ReadField: Default {
    fn read(&mut self, raw: &str) -> DecodeResult;
}
macro_rules! scalar {($($t:ty),*)=>{$(impl ReadField for $t{
    fn read(&mut self,raw:&str)->DecodeResult{if raw.trim()!="null"{*self=serde_json::from_str(raw).map_err(|_|())?;}Ok(())}
})*}}
scalar!(String, i64, f64);
impl ReadField for Option<bool> {
    fn read(&mut self, raw: &str) -> DecodeResult {
        *self = serde_json::from_str(raw).map_err(|_| ())?;
        Ok(())
    }
}
impl<T: ReadField> ReadField for Option<Vec<T>> {
    fn read(&mut self, raw: &str) -> DecodeResult {
        if raw.trim() == "null" {
            *self = None;
            return Ok(());
        }
        let fields: Vec<Box<RawValue>> = serde_json::from_str(raw).map_err(|_| ())?;
        let mut values = Vec::with_capacity(fields.len());
        for field in fields {
            let mut value = T::default();
            value.read(field.get())?;
            values.push(value);
        }
        *self = Some(values);
        Ok(())
    }
}
struct Fields(Vec<(String, Box<RawValue>)>);
impl<'de> Deserialize<'de> for Fields {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, 2001:db8::1rror> {
        struct Object;
        impl<'de> Visitor<'de> for Object {
            type Value = Fields;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Fields, M::Error> {
                let mut fields = Vec::new();
                while let Some((key, value)) = map.next_entry::<String, Box<RawValue>>()? {
                    fields.push((key, value));
                }
                Ok(Fields(fields))
            }
        }
        d.deserialize_map(Object)
    }
}
fn folded(key: &str) -> String {
    key.chars()
        .map(|c| {
            if c == 'ſ' {
                's'
            } else {
                c.to_lowercase().next().unwrap_or(c)
            }
        })
        .collect()
}
macro_rules! object {($name:ty, {$($field:ident:$tag:literal),*$(,)?})=>{
    impl ReadField for $name{
        fn read(&mut self,raw:&str)->DecodeResult{
            if raw.trim()=="null"{return Ok(());}
            let fields:Fields=serde_json::from_str(raw).map_err(|_|())?;
            for (key,value) in fields.0{match folded(&key).as_str(){$($tag=>self.$field.read(value.get())?,)* _=>{}}}
            Ok(())
        }
    }
}}
object!(BatchDecision,{reports:"reports",votes:"votes",ignored:"ignored",model_meta:"modelmeta"});
object!(BatchReportDecision,{id:"id",action:"action",target_type:"targettype",target_id:"targetid",confidence:"confidence",reason:"reason",language:"language",source_message_i_ds:"sourcemessageids"});
object!(BatchVoteDecision,{action:"action",target_type:"targettype",target_id:"targetid",confidence:"confidence",reason:"reason",language:"language",source_message_i_ds:"sourcemessageids"});
object!(BatchIgnoredDecision,{message_id:"messageid",reason:"reason"});
object!(BatchModelMeta,{selected_model:"selectedmodel",provider:"provider"});

pub fn decode_batch(raw: &str) -> Result<BatchDecision, String> {
    let raw = crate::json_compat::go_json_text(raw.as_bytes());
    let mut clean = raw.trim();
    if clean.starts_with("```") {
        clean = clean.strip_prefix("```json").unwrap_or(clean);
        clean = clean.strip_prefix("```").unwrap_or(clean);
        clean = clean.strip_suffix("```").unwrap_or(clean).trim();
    }
    let content = match (clean.find('{'), clean.rfind('}')) {
        (Some(a), Some(b)) if b >= a => &clean[a..=b],
        _ => raw.trim(),
    };
    let mut decision = BatchDecision::default();
    decision
        .read(content)
        .map_err(|_| "invalid batch decision JSON: invalid JSON or field type".to_string())?;
    decision.reports.get_or_insert_default();
    decision.votes.get_or_insert_default();
    decision.ignored.get_or_insert_default();
    Ok(decision)
}
#[derive(Default)]
struct Response {
    model: String,
    usage: Usage,
    choices: Option<Vec<Choice>>,
}
#[derive(Default)]
struct Usage {
    completion_tokens: i64,
}
#[derive(Default)]
struct Choice {
    message: Message,
    finish_reason: String,
}
#[derive(Default)]
struct Message {
    role: String,
    content: String,
}
object!(Response,{model:"model",usage:"usage",choices:"choices"});
object!(Usage,{completion_tokens:"completion_tokens"});
object!(Choice,{message:"message",finish_reason:"finish_reason"});
object!(Message,{role:"role",content:"content"});
#[derive(Serialize)]
pub struct CompletionResult {
    pub decision: BatchDecision,
    /// Private provider text: never log this or expose it on the public surface.
    pub content: String,
    pub selected: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}
pub fn decode_completion(raw: &[u8], requested_model: &str) -> CompletionResult {
    let mut result = CompletionResult {
        decision: BatchDecision::default(),
        content: String::new(),
        selected: requested_model.into(),
        error: None,
    };
    let mut response = Response::default();
    if response
        .read(&crate::json_compat::go_json_text(raw))
        .is_err()
    {
        result.error = Some("decode model response: invalid JSON or field type".into());
        return result;
    }
    if !response.model.trim().is_empty() {
        result.selected = response.model.trim().into();
    }
    let Some(choice) = response.choices.as_ref().and_then(|v| v.first()) else {
        result.error = Some("model response had no choices".into());
        return result;
    };
    result.content = choice.message.content.trim().into();
    match decode_batch(&result.content) {
        Ok(mut value) => {
            value.model_meta.selected_model = result.selected.clone();
            result.decision = value;
        }
        Err(error) => {
            let reason = super::candidates::lower(choice.finish_reason.trim());
            let reason = match reason.as_str() {
                "" | "stop" | "length" | "max_tokens" | "content_filter" | "tool_calls"
                | "function_call" => reason.as_str(),
                _ => "other",
            };
            result.error = Some(format!(
                "{error} (finish_reason={reason:?} content_bytes={} completion_tokens={}){}",
                result.content.len(),
                response.usage.completion_tokens,
                if matches!(reason, "length" | "max_tokens") {
                    " (model output was truncated)"
                } else {
                    ""
                }
            ));
        }
    }
    result
}

#[derive(Default)]
struct ModelList {
    models: Option<Vec<super::GoogleModel>>,
    next_page_token: String,
}
object!(super::GoogleModel,{name:"name",version:"version",display_name:"displayname",description:"description",input_token_limit:"inputtokenlimit",output_token_limit:"outputtokenlimit",supported_generation_methods:"supportedgenerationmethods",free_tier_eligible:"freetiereligible"});
object!(ModelList,{models:"models",next_page_token:"nextpagetoken"});
pub(super) fn decode_models(raw: &[u8]) -> Result<(Vec<super::GoogleModel>, String), String> {
    let mut models = ModelList::default();
    models
        .read(&crate::json_compat::go_json_text(raw))
        .map_err(|_| "decode Google models response: invalid JSON or field type".to_string())?;
    Ok((models.models.unwrap_or_default(), models.next_page_token))
}
