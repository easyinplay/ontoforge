use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;

pub(super) fn check(entry: &Value) -> Option<()> {
    match entry.get("kty")?.as_str()? {
        "RSA" => {
            let modulus = unsigned(entry, "n")?;
            unsigned(entry, "e")?;
            let bits = modulus.len() * 8 - modulus[0].leading_zeros() as usize;
            if !(2048..=8192).contains(&bits) {
                return None;
            }
        }
        "EC" => {
            let length = match entry.get("crv")?.as_str()? {
                "P-256" => 32,
                "P-384" => 48,
                _ => return None,
            };
            exact(entry, "x", length)?;
            exact(entry, "y", length)?;
        }
        "OKP" => exact(entry, "x", 32)?,
        _ => return None,
    }
    Some(())
}

fn exact(entry: &Value, name: &str, length: usize) -> Option<()> {
    (parameter(entry, name)?.len() == length).then_some(())
}

fn parameter(entry: &Value, name: &str) -> Option<Vec<u8>> {
    let encoded = entry.get(name)?.as_str()?;
    let bytes = URL_SAFE_NO_PAD.decode(encoded).ok()?;
    (URL_SAFE_NO_PAD.encode(&bytes) == encoded).then_some(bytes)
}

fn unsigned(entry: &Value, name: &str) -> Option<Vec<u8>> {
    let bytes = parameter(entry, name)?;
    (*bytes.first()? != 0).then_some(bytes)
}
