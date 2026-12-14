//! Management-plane permission identifiers.
//!
//! Staged vocabulary only: this is a closed set of dotted permission ids for the
//! admin console control plane. It defines no grants, no `Role` integration and
//! no authorization behavior — the resource-selector/grant shape is not frozen.
//! Wildcards and prefix inference are deliberately absent: anything not listed
//! here is rejected by deserialization.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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
