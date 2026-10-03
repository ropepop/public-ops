use crate::Result;
use aws_lc_rs::{
    rand::{SecureRandom, SystemRandom},
    signature::{KeyPair, RSA_PKCS1_SHA256, RsaKeyPair},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

pub struct SigningKey {
    key: RsaKeyPair,
    pub id: String,
}
impl SigningKey {
    pub fn load(path: &Path, label: &str) -> Result<Self> {
        let raw = std::fs::read(path).map_err(|e| format!("read {label}: {e}"))?;
        let block = pem::parse(raw).map_err(|_| format!("decode {label}: invalid PEM"))?;
        let key = match block.tag() {
            "RSA PRIVATE KEY" => RsaKeyPair::from_der(block.contents())
                .map_err(|e| format!("parse PKCS#1 {label}: {e}"))?,
            "PRIVATE KEY" => RsaKeyPair::from_pkcs8(block.contents())
                .map_err(|e| format!("parse PKCS#8 {label}: {e}"))?,
            kind => return Err(format!("unsupported {label} type {kind:?}").into()),
        };
        let id = hex::encode(&Sha256::digest(key.public_key().as_ref())[..8]);
        Ok(Self { key, id })
    }
    pub fn sign(&self, claims: &Value) -> Result<String> {
        let header = json!({"alg":"RS256","kid":self.id,"typ":"JWT"});
        let signed = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(go_json(&header)?),
            URL_SAFE_NO_PAD.encode(go_json(claims)?)
        );
        let mut signature = vec![0; self.key.public_modulus_len()];
        self.key
            .sign(
                &RSA_PKCS1_SHA256,
                &SystemRandom::new(),
                signed.as_bytes(),
                &mut signature,
            )
            .map_err(|e| format!("sign OIDC token: {e}"))?;
        Ok(format!("{signed}.{}", URL_SAFE_NO_PAD.encode(signature)))
    }
    pub fn jwks(&self) -> Value {
        json!({"keys":[{"kty":"RSA","use":"sig","alg":"RS256","kid":self.id,
            "n":URL_SAFE_NO_PAD.encode(self.key.public_key().modulus().big_endian_without_leading_zero()),
            "e":URL_SAFE_NO_PAD.encode(self.key.public_key().exponent().big_endian_without_leading_zero())}]})
    }
}

pub fn random_id(prefix: &str) -> String {
    random_hex::<16>(prefix)
}

pub fn random_bytes<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| "secure random source failed")?;
    Ok(bytes)
}

pub fn random_hex<const N: usize>(prefix: &str) -> String {
    let mut bytes = [0; N];
    if SystemRandom::new().fill(&mut bytes).is_ok() {
        hex::encode(bytes)
    } else {
        format!(
            "{prefix}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        )
    }
}

// encoding/json's escaping is part of existing HMAC and JWT wire contracts.
pub fn go_json(value: &Value) -> Result<String> {
    go_serialize(value)
}

/// Preserve struct field order and encoding/json's spelling of finite JSON numbers.
pub fn go_serialize<T: serde::Serialize + ?Sized>(value: &T) -> Result<String> {
    let mut output = Vec::new();
    value.serialize(&mut serde_json::Serializer::with_formatter(
        &mut output,
        GoFormatter,
    ))?;
    Ok(String::from_utf8(output)?)
}

pub struct GoFormatter;
impl serde_json::ser::Formatter for GoFormatter {
    fn write_f64<W: ?Sized + std::io::Write>(
        &mut self,
        writer: &mut W,
        value: f64,
    ) -> std::io::Result<()> {
        let scientific = value != 0.0 && (value.abs() < 1e-6 || value.abs() >= 1e21);
        writer.write_all(float_text(ryu::Buffer::new().format_finite(value), scientific).as_bytes())
    }
    fn write_f32<W: ?Sized + std::io::Write>(
        &mut self,
        writer: &mut W,
        value: f32,
    ) -> std::io::Result<()> {
        let scientific = value != 0.0 && (value.abs() < 1e-6 || value.abs() >= 1e21);
        writer.write_all(float_text(ryu::Buffer::new().format_finite(value), scientific).as_bytes())
    }
    fn write_string_fragment<W: ?Sized + std::io::Write>(
        &mut self,
        writer: &mut W,
        fragment: &str,
    ) -> std::io::Result<()> {
        if !fragment
            .chars()
            .any(|ch| matches!(ch, '&' | '<' | '>' | '\u{2028}' | '\u{2029}'))
        {
            return writer.write_all(fragment.as_bytes());
        }
        writer.write_all(
            fragment
                .replace('&', "\\u0026")
                .replace('<', "\\u003c")
                .replace('>', "\\u003e")
                .replace('\u{2028}', "\\u2028")
                .replace('\u{2029}', "\\u2029")
                .as_bytes(),
        )
    }
}

fn float_text(raw: &str, scientific: bool) -> String {
    let (sign, raw) = if let Some(raw) = raw.strip_prefix('-') {
        ("-", raw)
    } else {
        ("", raw)
    };
    let (mantissa, exponent) = raw
        .split_once('e')
        .map(|(m, e)| (m, e.parse::<i32>().unwrap()))
        .unwrap_or((raw, 0));
    let mut decimal = mantissa.find('.').unwrap_or(mantissa.len()) as i32 + exponent;
    let mut digits = mantissa.replace('.', "");
    let leading = digits.bytes().take_while(|b| *b == b'0').count();
    if leading == digits.len() {
        return format!("{sign}0");
    }
    digits.drain(..leading);
    decimal -= leading as i32;
    digits.truncate(digits.trim_end_matches('0').len());
    if scientific {
        let exponent = decimal - 1;
        let fraction = if digits.len() > 1 {
            format!(".{}", &digits[1..])
        } else {
            String::new()
        };
        format!(
            "{sign}{}{fraction}e{}{exponent}",
            &digits[..1],
            if exponent >= 0 { "+" } else { "" }
        )
    } else if decimal <= 0 {
        format!("{sign}0.{}{digits}", "0".repeat((-decimal) as usize))
    } else if decimal as usize >= digits.len() {
        format!(
            "{sign}{digits}{}",
            "0".repeat(decimal as usize - digits.len())
        )
    } else {
        format!(
            "{sign}{}.{}",
            &digits[..decimal as usize],
            &digits[decimal as usize..]
        )
    }
}
