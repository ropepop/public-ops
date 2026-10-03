use minijinja::{AutoEscape, Environment, context};
use serde_json::Value;

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

pub struct Templates(Environment<'static>);
impl Templates {
    pub fn new() -> Result<Self, String> {
        let mut env = Environment::new();
        env.set_auto_escape_callback(|_| AutoEscape::Html);
        for file in [
            "static/index.html.tmpl",
            "static/admin.html.tmpl",
            "diagnostic/hdr-diagnostic.html.tmpl",
            "welcome/index.html.tmpl",
        ] {
            if let Some(bytes) = asset(file) {
                env.add_template_owned(
                    file.to_owned(),
                    translate(std::str::from_utf8(bytes).map_err(|e| e.to_string())?)?,
                )
                .map_err(|e| e.to_string())?;
            }
        }
        Ok(Self(env))
    }
    pub fn render(&self, name: &str, value: Value) -> Result<String, String> {
        self.0
            .get_template(name)
            .and_then(|template| template.render(context!(this=>&value,root=>&value)))
            .map_err(|e| e.to_string())
    }
}

// Keep the existing browser templates as the only source. Only the small set of
// Go template instructions they already use is translated; unknown instructions
// stop startup. HTML values remain escaped by the established template engine.
fn translate(source: &str) -> Result<String, String> {
    let mut remaining = source;
    let mut output = String::new();
    let mut ends = Vec::new();
    while let Some(start) = remaining.find("{{") {
        output.push_str(&remaining[..start]);
        remaining = &remaining[start + 2..];
        let end = remaining.find("}}").ok_or("unclosed template expression")?;
        let expression = remaining[..end].trim();
        remaining = &remaining[end + 2..];
        if let Some(condition) = expression.strip_prefix("if ") {
            output.push_str(&format!("{{% if {} %}}", condition_expr(condition)?));
            ends.push("{% endif %}");
        } else if let Some(field) = expression.strip_prefix("range ") {
            output.push_str(&format!(
                "{{% for item in {} %}}{{% with this=item %}}",
                field_expr(field)?
            ));
            ends.push("{% endwith %}{% endfor %}");
        } else if let Some(field) = expression.strip_prefix("with ") {
            let field = field_expr(field)?;
            output.push_str(&format!("{{% if {field} %}}{{% with this={field} %}}"));
            ends.push("{% endwith %}{% endif %}");
        } else if expression == "else" {
            output.push_str("{% else %}");
        } else if expression == "end" {
            output.push_str(ends.pop().ok_or("unexpected template end")?);
        } else if let Some(field) = expression.strip_prefix("len ") {
            output.push_str(&format!("{{{{ {}|length }}}}", field_expr(field)?));
        } else {
            let field = field_expr(expression)?;
            // The Go templates mark only these already-serialized JSON values as
            // template.JS. Callers supply script_json, which escapes HTML tokens.
            let safe = matches!(
                expression,
                ".ConfigJSON" | ".AdminConfigJSON" | ".StatisticsJSON" | ".InvitationJSON"
            );
            output.push_str(&format!(
                "{{{{ {field}{} }}}}",
                if safe {
                    "|default('null')|safe"
                } else if expression == ".InvitationEntry" {
                    "|default(false)"
                } else {
                    ""
                }
            ));
        }
    }
    if !ends.is_empty() {
        return Err("unclosed template condition".into());
    }
    output.push_str(remaining);
    Ok(output)
}
fn field_expr(field: &str) -> Result<String, String> {
    if let Some(field) = field.strip_prefix("$.") {
        return Ok(format!("root.{field}"));
    }
    if let Some(field) = field.strip_prefix('.') {
        return Ok(format!("this.{field}"));
    }
    Err(format!("unsupported template field {field}"))
}
fn condition_expr(value: &str) -> Result<String, String> {
    let value = value.trim();
    if value.starts_with('(') && value.ends_with(')') {
        return condition_expr(&value[1..value.len() - 1]);
    }
    if let Some(value) = value.strip_prefix("not ") {
        return Ok(format!("not ({})", condition_expr(value)?));
    }
    if let Some(value) = value.strip_prefix("eq ") {
        let (left, right) = value
            .split_once(' ')
            .ok_or("malformed template comparison")?;
        let right = if right.starts_with('"') {
            right.into()
        } else {
            field_expr(right)?
        };
        return Ok(format!("{} == {right}", field_expr(left)?));
    }
    for operator in ["and", "or"] {
        if let Some(rest) = value.strip_prefix(&format!("{operator} ")) {
            let mut parts = Vec::new();
            let mut depth = 0;
            let mut start = 0;
            for (i, c) in rest.char_indices() {
                if c == '(' {
                    depth += 1;
                } else if c == ')' {
                    depth -= 1;
                } else if c == ' ' && depth == 0 {
                    parts.push(&rest[start..i]);
                    start = i + 1;
                }
            }
            parts.push(&rest[start..]);
            return parts
                .into_iter()
                .map(condition_expr)
                .collect::<Result<Vec<_>, _>>()
                .map(|parts| format!("({})", parts.join(&format!(" {operator} "))));
        }
    }
    field_expr(value)
}
pub fn script_json(value: &Value) -> String {
    value
        .to_string()
        .replace('&', "\\u0026")
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn actual_templates_preserve_untrusted_text_and_script_boundaries() {
        let templates = Templates::new().unwrap();
        let attack = "</script><script>alert('test')</script>";
        let html=templates.render("static/admin.html.tmpl",json!({"Tab":"members","IsOwner":true,"Email":attack,"Members":[{"Email":attack,"Role":"member","CanRemove":true}],"Nonce":"fixture","AssetVersion":"fixture"})).unwrap();
        assert!(!html.contains(attack));
        assert!(html.contains("&lt;"));
        let viewer=templates.render("static/index.html.tmpl",json!({"ConfigJSON":script_json(&json!({"email":attack})),"Nonce":"fixture","AssetVersion":"fixture"})).unwrap();
        assert!(!viewer.contains(attack));
        assert!(viewer.contains("\\u003c/script\\u003e"));
    }
}
