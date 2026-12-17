//! Compile-time registry of management actions (the anti-escalation root).
//!
//! The management-action set is **code, not editable data**: there is no
//! runtime registration API, no interior mutability and no database table
//! behind this table. A management write that is not listed here does not
//! exist, so no amount of data-plane manipulation can create a new privileged
//! verb. Later slices wire these definitions to the execution pipeline; this
//! module only names them, their typed permission, resource kind and the
//! skeleton of their parameter shape.

use ontoforge_schema::ir::ManagementPermission;

/// One management action: its wire name, the typed permission it requires,
/// the control-plane resource kind it acts on and the declared shape of its
/// parameters. Everything is `&'static`: definitions live in the binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ManagementActionDef {
    /// The dotted wire name, e.g. `"access.scope.apply"`.
    pub name: &'static str,
    /// The typed management permission the actor must hold.
    pub permission: ManagementPermission,
    /// The control-plane resource kind, e.g. `"access"`.
    pub resource_kind: &'static str,
    /// Declared parameter skeleton. Execution typing lands in later slices.
    pub params: &'static [ParamSpec],
    /// Optional host-side rate limit shape; enforcement lands in later slices.
    pub rate_limit: Option<RateLimit>,
}

/// The declared skeleton of one action parameter: a name, whether it is
/// required and a short type tag. Carries data only — no validation behavior
/// exists in this slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParamSpec {
    /// The parameter name as it appears in the request.
    pub name: &'static str,
    /// Whether a request without this parameter is rejected at admission.
    pub required: bool,
    /// A short type tag, e.g. `"string"`, `"object"`, `"array"`.
    pub type_tag: &'static str,
}

/// The data-carrying shape of a host-side rate limit. No enforcement exists
/// in this slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimit {
    /// Maximum invocations within `per_seconds`.
    pub max_invocations: u32,
    /// The window length in seconds.
    pub per_seconds: u32,
}

/// A permission deliberately not backed by any registered action, with the
/// documented reason. The drift guard in `tests/management_registry.rs`
/// requires every `ManagementPermission` variant to be either used by a
/// registered action or listed here, so the enum and the registry can never
/// silently diverge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnmanagedPermission {
    /// The permission no action uses.
    pub permission: ManagementPermission,
    /// Why no action may carry it.
    pub reason: &'static str,
}

/// The compile-time management-action registry. Registration is compile-time
/// only: there is deliberately no `register`/mutating entrypoint in this
/// module.
pub const MANAGEMENT_ACTIONS: &[ManagementActionDef] = &[
    ManagementActionDef {
        name: "access.scope.plan",
        permission: ManagementPermission::AccessScope,
        resource_kind: "access",
        params: &[
            ParamSpec {
                name: "scope",
                required: true,
                type_tag: "object",
            },
            ParamSpec {
                name: "baseRevision",
                required: false,
                type_tag: "string",
            },
        ],
        rate_limit: None,
    },
    ManagementActionDef {
        name: "access.scope.apply",
        permission: ManagementPermission::AccessScope,
        resource_kind: "access",
        params: &[
            ParamSpec {
                name: "planId",
                required: true,
                type_tag: "string",
            },
            ParamSpec {
                name: "authzEpoch",
                required: true,
                type_tag: "string",
            },
        ],
        rate_limit: None,
    },
    ManagementActionDef {
        name: "ops.outbox.retry",
        permission: ManagementPermission::OpsRetry,
        resource_kind: "ops",
        params: &[ParamSpec {
            name: "eventIds",
            required: true,
            type_tag: "array",
        }],
        rate_limit: None,
    },
    ManagementActionDef {
        name: "session.revoke",
        permission: ManagementPermission::SessionRevoke,
        resource_kind: "session",
        params: &[
            ParamSpec {
                name: "sessionId",
                required: true,
                type_tag: "string",
            },
            ParamSpec {
                name: "reason",
                required: false,
                type_tag: "string",
            },
        ],
        rate_limit: None,
    },
];

/// Permissions no management action may carry, each with its documented
/// reason. Read permissions are domain-level grants evaluated on the read
/// path, not per-action verbs; write/import/test verbs without a registered
/// action yet are listed until their slice lands.
pub const UNMANAGED_PERMISSIONS: &[UnmanagedPermission] = &[
    UnmanagedPermission {
        permission: ManagementPermission::OntologyRead,
        reason: "read permission: domain-level grant evaluated on the read path, not an action verb",
    },
    UnmanagedPermission {
        permission: ManagementPermission::OntologyWrite,
        reason: "no registered action yet: wired when the ontology write slice lands",
    },
    UnmanagedPermission {
        permission: ManagementPermission::SourceRead,
        reason: "read permission: domain-level grant evaluated on the read path, not an action verb",
    },
    UnmanagedPermission {
        permission: ManagementPermission::SourceWrite,
        reason: "no registered action yet: wired when the source write slice lands",
    },
    UnmanagedPermission {
        permission: ManagementPermission::SourceTest,
        reason: "no registered action yet: wired when the source test slice lands",
    },
    UnmanagedPermission {
        permission: ManagementPermission::SourceImport,
        reason: "no registered action yet: wired when the source import slice lands",
    },
    UnmanagedPermission {
        permission: ManagementPermission::BindingRead,
        reason: "read permission: domain-level grant evaluated on the read path, not an action verb",
    },
    UnmanagedPermission {
        permission: ManagementPermission::BindingWrite,
        reason: "no registered action yet: wired when the binding write slice lands",
    },
    UnmanagedPermission {
        permission: ManagementPermission::WebhookRead,
        reason: "read permission: domain-level grant evaluated on the read path, not an action verb",
    },
    UnmanagedPermission {
        permission: ManagementPermission::WebhookWrite,
        reason: "no registered action yet: wired when the webhook write slice lands",
    },
    UnmanagedPermission {
        permission: ManagementPermission::WebhookTest,
        reason: "no registered action yet: wired when the webhook test slice lands",
    },
    UnmanagedPermission {
        permission: ManagementPermission::CredentialRead,
        reason: "read permission: domain-level grant evaluated on the read path, not an action verb",
    },
    UnmanagedPermission {
        permission: ManagementPermission::CredentialUse,
        reason: "use grant evaluated jointly at the credential consumption point, not an action verb",
    },
    UnmanagedPermission {
        permission: ManagementPermission::AuditRead,
        reason: "read permission: domain-level grant evaluated on the read path, not an action verb",
    },
    UnmanagedPermission {
        permission: ManagementPermission::OpsRead,
        reason: "read permission: domain-level grant evaluated on the read path, not an action verb",
    },
    UnmanagedPermission {
        permission: ManagementPermission::AccessRead,
        reason: "read permission: domain-level grant evaluated on the read path, not an action verb",
    },
    UnmanagedPermission {
        permission: ManagementPermission::OwnershipManage,
        reason: "no registered action yet: wired when the ownership management slice lands",
    },
];

/// Exact-match lookup of a registered management action by wire name.
/// Unknown names and near-misses (trailing dot, different case) return `None`.
#[must_use]
pub fn management_action(name: &str) -> Option<&'static ManagementActionDef> {
    MANAGEMENT_ACTIONS.iter().find(|def| def.name == name)
}
