use std::{collections::BTreeMap, sync::LazyLock};

static MESSAGES: LazyLock<BTreeMap<String, BTreeMap<String, String>>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("messages.json")).expect("embedded message catalog")
});
#[derive(Clone, Copy, Default)]
pub struct Catalog;
impl Catalog {
    pub fn messages(&self, lang: &str) -> &'static BTreeMap<String, String> {
        MESSAGES.get(lang).unwrap_or(&MESSAGES["LV"])
    }
    pub fn t(&self, lang: &str, key: &str, args: &[String]) -> String {
        let template = self
            .messages(lang)
            .get(key)
            .or_else(|| MESSAGES["EN"].get(key))
            .map(String::as_str)
            .unwrap_or_default();
        if args.is_empty() {
            return template.into();
        }
        // The existing catalog uses only %s/%d, with all formatting owned here.
        let mut out = String::new();
        let mut chars = template.chars();
        let mut index = 0;
        while let Some(ch) = chars.next() {
            if ch != '%' {
                out.push(ch);
                continue;
            }
            match chars.next() {
                Some('%') => out.push('%'),
                Some(kind @ ('s' | 'd')) => {
                    if let Some(value) = args.get(index) {
                        out.push_str(value);
                    } else {
                        out.push_str(&format!("%!{kind}(MISSING)"));
                    }
                    index += 1;
                }
                Some(kind) => {
                    out.push('%');
                    out.push(kind);
                }
                None => out.push_str("%!(NOVERB)"),
            }
        }
        if index < args.len() {
            out.push_str("%!(EXTRA ");
            out.push_str(
                &args[index..]
                    .iter()
                    .map(|value| format!("string={value}"))
                    .collect::<Vec<_>>()
                    .join(", "),
            );
            out.push(')');
        }
        out
    }
}
