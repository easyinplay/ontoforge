use std::{collections::HashSet, fmt};

use secrecy::{ExposeSecret as _, SecretString};
use serde::{
    Deserialize, Deserializer,
    de::{Error as _, IgnoredAny, MapAccess, Visitor},
};

use super::TokenResponse;

/// Token response rejection, without provider data or parser diagnostics.
#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error("console token response rejected")]
pub struct TokenResponseError;

/// The sole retained value from a shape-admitted token response; not identity evidence.
pub struct UnverifiedIdToken(SecretString);

impl fmt::Debug for UnverifiedIdToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("UnverifiedIdToken([redacted])")
    }
}

impl UnverifiedIdToken {
    /// Borrows the secret for separate verification, without logging or copying it.
    pub fn expose_for_verification(&self) -> &str {
        self.0.expose_secret()
    }
}

impl TokenResponse {
    /// Consumes the bounded response and checks only its JSON success envelope.
    ///
    /// Does not check ID-token syntax, claims or signatures. The access token,
    /// optional fields and extensions are not returned or used.
    pub fn admit(self) -> Result<UnverifiedIdToken, TokenResponseError> {
        // IgnoredAny skips decoding unused values; validate wire UTF-8 even there.
        let json = std::str::from_utf8(self.0.expose_secret()).map_err(|_| TokenResponseError)?;
        serde_json::from_str::<Success>(json)
            .map(|success| success.0)
            .map_err(|_| TokenResponseError)
    }
}

struct Success(UnverifiedIdToken);

impl<'de> Deserialize<'de> for Success {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(SuccessVisitor)
    }
}

struct SuccessVisitor;

impl<'de> Visitor<'de> for SuccessVisitor {
    type Value = Success;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("one token response object")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
        let mut seen = HashSet::new();
        let mut id_token = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "error" => return Err(M::Error::custom("OAuth error member present")),
                "access_token" => {
                    let _: NonemptyToken = map.next_value()?;
                }
                "id_token" => id_token = Some(map.next_value::<NonemptyToken>()?.0),
                "token_type" => {
                    if !map.next_value::<String>()?.eq_ignore_ascii_case("Bearer") {
                        return Err(M::Error::custom("unsupported token type"));
                    }
                }
                _ => {
                    let _: IgnoredAny = map.next_value()?;
                }
            }
            if !seen.insert(key) {
                return Err(M::Error::custom("duplicate token response member"));
            }
        }
        match id_token {
            Some(token) if seen.contains("access_token") && seen.contains("token_type") => {
                Ok(Success(UnverifiedIdToken(token)))
            }
            _ => Err(M::Error::custom("missing required token response member")),
        }
    }
}

// Both wire tokens must be nonempty strings. The access token's temporary
// secret is dropped immediately; the ID token's allocation is moved out.
#[derive(Deserialize)]
#[serde(try_from = "String")]
struct NonemptyToken(SecretString);

impl TryFrom<String> for NonemptyToken {
    type Error = &'static str;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value.is_empty() {
            return Err("empty token");
        }
        Ok(Self(SecretString::from(value)))
    }
}
