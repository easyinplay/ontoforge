use jsonwebtoken::{Algorithm, AlgorithmFamily};
use serde_json::Value;

use super::SigningAlgorithms;

pub(super) fn algorithm(entry: &Value, algorithms: &SigningAlgorithms) -> Option<Algorithm> {
    if ["d", "p", "q", "dp", "dq", "qi", "oth", "k"]
        .iter()
        .any(|name| entry.get(name).is_some())
    {
        return None;
    }
    if entry
        .get("use")
        .is_some_and(|usage| usage.as_str() != Some("sig"))
    {
        return None;
    }
    if let Some(ops) = entry.get("key_ops") {
        let ops = ops.as_array()?;
        if ops.len() != 1 || ops[0].as_str() != Some("verify") {
            return None;
        }
    }
    let compatible = |alg: Algorithm| match entry.get("kty").and_then(Value::as_str) {
        Some("RSA") => alg.family() == AlgorithmFamily::Rsa,
        Some("EC") => matches!(
            (entry.get("crv").and_then(Value::as_str), alg),
            (Some("P-256"), Algorithm::ES256) | (Some("P-384"), Algorithm::ES384)
        ),
        Some("OKP") => {
            entry.get("crv").and_then(Value::as_str) == Some("Ed25519") && alg == Algorithm::EdDSA
        }
        _ => false,
    };
    if let Some(declared) = entry.get("alg") {
        let alg = declared.as_str()?.parse().ok()?;
        return (algorithms.algorithms.contains(&alg) && compatible(alg)).then_some(alg);
    }
    let mut candidates = algorithms
        .algorithms
        .iter()
        .copied()
        .filter(|alg| compatible(*alg));
    let alg = candidates.next()?;
    candidates.next().is_none().then_some(alg)
}
