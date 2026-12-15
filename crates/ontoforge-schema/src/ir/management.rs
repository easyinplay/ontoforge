//! Management-plane permission identifiers and grants.
//!
//! The closed set of dotted permission ids for the admin console control plane
//! plus the grant shape `Role.management` carries: a permission over a list of
//! resource selectors. Wildcards and prefix inference are deliberately absent:
//! anything not listed here is rejected by deserialization, and the only
//! non-exact selector is the literal `"*"`.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A registered management permission, identified on the wire by its dotted id.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub enum ManagementPermission {
    #[serde(rename = "ontology.read")]
    OntologyRead,
    #[serde(rename = "ontology.write")]
    OntologyWrite,
    #[serde(rename = "source.read")]
    SourceRead,
    #[serde(rename = "source.write")]
    SourceWrite,
    #[serde(rename = "source.test")]
    SourceTest,
    #[serde(rename = "source.import")]
    SourceImport,
    #[serde(rename = "binding.read")]
    BindingRead,
    #[serde(rename = "binding.write")]
    BindingWrite,
    #[serde(rename = "webhook.read")]
    WebhookRead,
    #[serde(rename = "webhook.write")]
    WebhookWrite,
    #[serde(rename = "webhook.test")]
    WebhookTest,
    #[serde(rename = "credential.read")]
    CredentialRead,
    #[serde(rename = "credential.use")]
    CredentialUse,
    #[serde(rename = "audit.read")]
    AuditRead,
    #[serde(rename = "ops.read")]
    OpsRead,
    #[serde(rename = "ops.retry")]
    OpsRetry,
    #[serde(rename = "access.read")]
    AccessRead,
    #[serde(rename = "access.scope")]
    AccessScope,
    #[serde(rename = "session.revoke")]
    SessionRevoke,
    #[serde(rename = "ownership.manage")]
    OwnershipManage,
}

/// Which control-plane resources one grant applies to.
///
/// Exactly two shapes: `All` (the literal string `"*"`) covers every resource key,
/// and `Exact(key)` covers exactly `key`. There is no prefix magic and no wildcard
/// beyond the exact `"*"`: a glob-looking string such as `source.*` is just an
/// exact key. Serde is the plain string either way.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ResourceSelector {
    /// The literal `"*"`: every resource key.
    All,
    /// Exactly this resource key, nothing else.
    Exact(String),
}

impl ResourceSelector {
    /// The wire string of the selector.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::All => "*",
            Self::Exact(key) => key,
        }
    }

    /// Whether the selector covers `resource_key` (flat lattice: `All` covers
    /// everything, `Exact(k)` covers exactly `k`).
    #[must_use]
    pub fn covers(&self, resource_key: &str) -> bool {
        match self {
            Self::All => true,
            Self::Exact(key) => key == resource_key,
        }
    }
}

impl Serialize for ResourceSelector {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for ResourceSelector {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Ok(if raw == "*" {
            Self::All
        } else {
            Self::Exact(raw)
        })
    }
}

impl JsonSchema for ResourceSelector {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("ResourceSelector")
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "description": "The literal `*` selects every resource; any other string selects exactly that resource key."
        })
    }
}

/// One management-plane grant of a role: a typed permission over resources.
///
/// Defined here, not in `scope.rs`: the management-plane grammar (permission
/// vocabulary, selector shape, grant shape) is one cohesive unit, and `scope.rs`
/// only references it from `Role.management`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ManagementGrant {
    /// The granted management permission.
    pub permission: ManagementPermission,
    /// The resource keys the permission applies to; empty grants nothing.
    pub resources: Vec<ResourceSelector>,
}
