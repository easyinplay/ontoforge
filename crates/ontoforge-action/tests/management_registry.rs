//! Compile-time management-action registry contract (B1-2).
//!
//! The registry is the anti-escalation root: the management-action set is
//! code, not editable data. These tests pin the registry shape, the
//! exhaustive permission mapping (drift guard) and the absence of any
//! runtime registration API.

use ontoforge_action::management::{MANAGEMENT_ACTIONS, UNMANAGED_PERMISSIONS, management_action};
use ontoforge_schema::ir::ManagementPermission;

/// Exhaustive match over every `ManagementPermission` variant. When a new
/// variant is added to the enum this match stops compiling, forcing the
/// author to either register an action for it or allowlist it with a reason:
/// enum and registry can never silently diverge.
fn all_permissions() -> Vec<ManagementPermission> {
    use ManagementPermission::*;
    fn pin(permission: ManagementPermission) -> ManagementPermission {
        match permission {
            OntologyRead | OntologyWrite | SourceRead | SourceWrite | SourceTest | SourceImport
            | BindingRead | BindingWrite | WebhookRead | WebhookWrite | WebhookTest
            | CredentialRead | CredentialUse | AuditRead | OpsRead | OpsRetry | AccessRead
            | AccessScope | SessionRevoke | OwnershipManage => permission,
        }
    }
    [
        OntologyRead,
        OntologyWrite,
        SourceRead,
        SourceWrite,
        SourceTest,
        SourceImport,
        BindingRead,
        BindingWrite,
        WebhookRead,
        WebhookWrite,
        WebhookTest,
        CredentialRead,
        CredentialUse,
        AuditRead,
        OpsRead,
        OpsRetry,
        AccessRead,
        AccessScope,
        SessionRevoke,
        OwnershipManage,
    ]
    .into_iter()
    .map(pin)
    .collect()
}

#[test]
fn every_registered_action_maps_to_a_valid_typed_permission() {
    assert!(
        !MANAGEMENT_ACTIONS.is_empty(),
        "the registry must not be empty"
    );
    let known = all_permissions();
    for def in MANAGEMENT_ACTIONS {
        assert!(
            known.contains(&def.permission),
            "{} maps to an unknown permission",
            def.name
        );
        assert!(!def.name.is_empty(), "action names must be non-empty");
        assert!(
            !def.resource_kind.is_empty(),
            "{} must declare a resource kind",
            def.name
        );
        for param in def.params {
            assert!(
                !param.name.is_empty(),
                "{} carries a nameless param",
                def.name
            );
            assert!(
                !param.type_tag.is_empty(),
                "{}.{} carries an empty type tag",
                def.name,
                param.name
            );
        }
    }
}

#[test]
fn every_permission_is_registered_or_explicitly_unmanaged() {
    let registered: Vec<_> = MANAGEMENT_ACTIONS
        .iter()
        .map(|def| def.permission)
        .collect();
    let allowlisted: Vec<_> = UNMANAGED_PERMISSIONS
        .iter()
        .map(|entry| entry.permission)
        .collect();
    for permission in all_permissions() {
        let used = registered.contains(&permission);
        let unmanaged = allowlisted.contains(&permission);
        assert!(
            used || unmanaged,
            "{permission:?} is neither used by a registered action nor in UNMANAGED_PERMISSIONS"
        );
        assert!(
            !(used && unmanaged),
            "{permission:?} is both registered and allowlisted: pick one"
        );
    }
    // The drift guard is only meaningful if the allowlist itself is honest:
    // no entry may name a permission a registered action actually uses, and
    // every entry must carry a documented reason.
    for entry in UNMANAGED_PERMISSIONS {
        assert!(
            !entry.reason.is_empty(),
            "{:?} is allowlisted without a documented reason",
            entry.permission
        );
    }
}

#[test]
fn read_permissions_are_domain_grants_not_action_verbs() {
    use ManagementPermission::*;
    for read in [
        OntologyRead,
        SourceRead,
        BindingRead,
        WebhookRead,
        CredentialRead,
        AuditRead,
        OpsRead,
        AccessRead,
    ] {
        assert!(
            UNMANAGED_PERMISSIONS
                .iter()
                .any(|entry| entry.permission == read),
            "{read:?} is a read permission: it belongs in UNMANAGED_PERMISSIONS \
             because reads are domain-level grants, not per-action verbs"
        );
    }
}

#[test]
fn action_names_are_unique() {
    let mut names: Vec<_> = MANAGEMENT_ACTIONS.iter().map(|def| def.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(
        names.len(),
        MANAGEMENT_ACTIONS.len(),
        "two registered actions share a name"
    );
}

#[test]
fn the_initial_action_set_is_exactly_the_locked_skeleton() {
    let mut names: Vec<_> = MANAGEMENT_ACTIONS.iter().map(|def| def.name).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "access.scope.apply",
            "access.scope.plan",
            "ops.outbox.retry",
            "session.revoke"
        ]
    );
}

#[test]
fn actions_map_to_their_locked_permissions_and_resource_kinds() {
    use ManagementPermission::*;
    let expected = [
        ("access.scope.plan", AccessScope, "access"),
        ("access.scope.apply", AccessScope, "access"),
        ("ops.outbox.retry", OpsRetry, "ops"),
        ("session.revoke", SessionRevoke, "session"),
    ];
    for (name, permission, resource_kind) in expected {
        let def = management_action(name).unwrap_or_else(|| panic!("{name} must be registered"));
        assert_eq!(def.permission, permission, "{name} permission");
        assert_eq!(def.resource_kind, resource_kind, "{name} resource kind");
    }
}

#[test]
fn lookup_resolves_every_registered_name_exactly() {
    for def in MANAGEMENT_ACTIONS {
        let resolved =
            management_action(def.name).unwrap_or_else(|| panic!("{} must resolve", def.name));
        assert_eq!(
            resolved, def,
            "lookup must return the registered definition itself"
        );
    }
}

#[test]
fn lookup_rejects_unknown_and_near_miss_names() {
    assert!(management_action("no.such.action").is_none());
    assert!(management_action("").is_none());
    for def in MANAGEMENT_ACTIONS {
        let trailing_dot = format!("{}.", def.name);
        assert!(
            management_action(&trailing_dot).is_none(),
            "{trailing_dot} must not resolve"
        );
        let upper = def.name.to_uppercase();
        assert!(
            management_action(&upper).is_none(),
            "{upper} must not resolve: lookup is exact-match, case sensitive"
        );
    }
}

/// Anti-escalation shape: the registry is a compile-time static table usable
/// in a const context, and the module exposes no runtime registration API.
#[test]
fn registry_is_compile_time_static_with_no_runtime_registration() {
    // Usable in const context: a static table behind no interior mutability.
    const fn registry_len() -> usize {
        MANAGEMENT_ACTIONS.len()
    }
    static STATIC_REFERENCE: &[ontoforge_action::management::ManagementActionDef] =
        MANAGEMENT_ACTIONS;
    const LEN: usize = registry_len();
    assert_eq!(LEN, MANAGEMENT_ACTIONS.len());
    assert_eq!(STATIC_REFERENCE, MANAGEMENT_ACTIONS);

    // Negative invariant: the module source must not grow a runtime
    // registration or mutation entrypoint. Scanned textually because Rust has
    // no reflection over item absence.
    let source = include_str!("../src/management.rs");
    for forbidden in [
        "pub fn register",
        "pub fn add",
        "pub fn insert",
        "pub fn push",
        "pub static mut",
        "Mutex",
        "RwLock",
        "OnceLock",
        "lazy_static",
    ] {
        assert!(
            !source.contains(forbidden),
            "management.rs must not contain `{forbidden}`: \
             registration is compile-time only, the action set is code not data"
        );
    }
}
