//! B1-1: management grants compile with the scope (contract scenarios S-02 / S-03
//! plus the `All`/`Exact` coverage lattice). Pure function of the compiled scope
//! and the principal — no I/O, no caching.

use std::collections::BTreeMap;

use camino::Utf8Path;
use ontoforge_auth::Principal;
use ontoforge_auth::authn::PrincipalId;
use ontoforge_auth::scope::{CompiledScope, ScopeInputs, compile_scope};
use ontoforge_expr::Attrs;
use ontoforge_schema::ir::{AttrType, ManagementPermission, Ontology};
use ontoforge_schema::{load_dir, load_scope_from_memory};

const AVIATION: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/ontologies/aviation"
);

fn aviation() -> Ontology {
    let out = load_dir(Utf8Path::new(AVIATION));
    assert!(out.diagnostics.is_empty(), "{:#?}", out.diagnostics);
    out.ontology.expect("aviation ontology")
}

fn compile_roles(yaml: &str) -> CompiledScope {
    let out = load_scope_from_memory(&[("roles.yaml", yaml)]);
    assert!(out.diagnostics.is_empty(), "{:#?}", out.diagnostics);
    let scope = out.scope.expect("scope loads");
    let attrs: BTreeMap<String, AttrType> = BTreeMap::new();
    compile_scope(&ScopeInputs {
        ontology: &aviation(),
        profile: None,
        attrs: &attrs,
        scope: &scope,
        sources: None,
    })
    .unwrap_or_else(|d| panic!("{d:#?}"))
}

fn principal(id: &str, groups: &[&str]) -> Principal {
    let (issuer, subject) = id.split_once('|').expect("issuer|subject");
    Principal {
        id: PrincipalId::new(issuer, subject),
        issuer: issuer.to_owned(),
        subject: subject.to_owned(),
        groups: groups.iter().map(|g| (*g).to_owned()).collect(),
        attrs: Attrs::new(),
    }
}

/// One role with `management` body plus one binding to `subjects` YAML.
fn scoped(role_name: &str, management: &str, subjects: &str) -> String {
    format!(
        "kind: Role\napiName: {role_name}\n{management}---\nkind: RoleBinding\nrole: {role_name}\nsubjects:\n{subjects}"
    )
}

#[test]
fn s02_role_without_management_confers_no_grants() {
    let yaml = scoped("viewer", "", "  - user: dev|alice\n");
    let compiled = compile_roles(&yaml);
    let grants = compiled.management_for_principal(&principal("dev|alice", &[]));
    assert!(grants.is_empty(), "no implicit admin (S-02)");
    for permission in [
        ManagementPermission::SourceWrite,
        ManagementPermission::AccessScope,
        ManagementPermission::OwnershipManage,
    ] {
        assert!(
            !grants.management_allows(permission, "anything"),
            "{permission:?} must not be granted"
        );
    }
}

#[test]
fn s03_business_only_role_never_confers_management() {
    // A viewer-equivalent business grant: object types, actions, l2 and toolsets —
    // everything except management.
    let yaml = "\
kind: Role
apiName: viewer
objectTypes:
  Flight:
    properties: [flightId, status]
actions: [delayFlight]
sqlLevels: [raw]
l2:
  catalogs: [demo]
toolsets: [full, sql:raw]
---
kind: RoleBinding
role: viewer
subjects:
  - user: dev|alice
";
    let compiled = compile_roles(yaml);
    let who = principal("dev|alice", &[]);

    // The business grants are there (sanity: the role is not empty).
    let scope = compiled.for_principal(&who);
    assert!(scope.types.contains_key("Flight"));
    assert!(!scope.actions.is_empty());

    // But no management grant exists for any permission.
    let grants = compiled.management_for_principal(&who);
    assert!(
        grants.is_empty(),
        "business-only role confers nothing (S-03)"
    );
    for permission in [
        ManagementPermission::OntologyRead,
        ManagementPermission::OntologyWrite,
        ManagementPermission::SourceRead,
        ManagementPermission::SourceWrite,
        ManagementPermission::SourceTest,
        ManagementPermission::SourceImport,
        ManagementPermission::BindingRead,
        ManagementPermission::BindingWrite,
        ManagementPermission::WebhookRead,
        ManagementPermission::WebhookWrite,
        ManagementPermission::WebhookTest,
        ManagementPermission::CredentialRead,
        ManagementPermission::CredentialUse,
        ManagementPermission::AuditRead,
        ManagementPermission::OpsRead,
        ManagementPermission::OpsRetry,
        ManagementPermission::AccessRead,
        ManagementPermission::AccessScope,
        ManagementPermission::SessionRevoke,
        ManagementPermission::OwnershipManage,
    ] {
        assert!(
            !grants.management_allows(permission, "any-key"),
            "{permission:?} must not be granted (S-03)"
        );
    }
}

#[test]
fn all_selector_covers_every_resource_key() {
    let yaml = scoped(
        "sourceAdmin",
        "management:\n  - permission: source.write\n    resources: [\"*\"]\n",
        "  - user: dev|alice\n",
    );
    let compiled = compile_roles(&yaml);
    let grants = compiled.management_for_principal(&principal("dev|alice", &[]));
    for key in ["source:erp", "anything", "", "*"] {
        assert!(
            grants.management_allows(ManagementPermission::SourceWrite, key),
            "All must cover {key:?}"
        );
    }
    // All covers every key of this permission only, not other permissions.
    assert!(!grants.management_allows(ManagementPermission::SourceRead, "source:erp"));
}

#[test]
fn exact_selector_covers_exactly_its_key() {
    let yaml = scoped(
        "erpAdmin",
        "management:\n  - permission: source.write\n    resources: [\"source:erp\"]\n",
        "  - user: dev|alice\n",
    );
    let compiled = compile_roles(&yaml);
    let grants = compiled.management_for_principal(&principal("dev|alice", &[]));
    assert!(grants.management_allows(ManagementPermission::SourceWrite, "source:erp"));
    assert!(!grants.management_allows(ManagementPermission::SourceWrite, "source:erp2"));
    assert!(!grants.management_allows(ManagementPermission::SourceWrite, "source:"));
    assert!(!grants.management_allows(ManagementPermission::SourceWrite, ""));
    // No prefix magic: a glob-shaped exact key covers only itself.
    let yaml = scoped(
        "globAdmin",
        "management:\n  - permission: source.write\n    resources: [\"source.*\"]\n",
        "  - user: dev|alice\n",
    );
    let grants = compile_roles(&yaml).management_for_principal(&principal("dev|alice", &[]));
    assert!(grants.management_allows(ManagementPermission::SourceWrite, "source.*"));
    assert!(!grants.management_allows(ManagementPermission::SourceWrite, "source.erp"));
}

#[test]
fn principal_without_binding_has_no_grants() {
    let yaml = scoped(
        "sourceAdmin",
        "management:\n  - permission: source.write\n    resources: [\"*\"]\n",
        "  - user: dev|alice\n",
    );
    let compiled = compile_roles(&yaml);
    let nobody = compiled.management_for_principal(&principal("dev|mallory", &[]));
    assert!(nobody.is_empty());
    assert!(!nobody.management_allows(ManagementPermission::SourceWrite, "source:erp"));
    // A principal with no bindings at all, in an empty scope.
    let empty = compile_roles("kind: Role\napiName: unused\n");
    assert!(
        empty
            .management_for_principal(&principal("dev|mallory", &[]))
            .is_empty()
    );
}

#[test]
fn group_bound_role_confers_grants_when_principal_carries_the_group() {
    let yaml = scoped(
        "sourceAdmin",
        "management:\n  - permission: source.write\n    resources: [\"*\"]\n",
        "  - group: source-admins\n",
    );
    let compiled = compile_roles(&yaml);
    let member = compiled.management_for_principal(&principal("dev|alice", &["source-admins"]));
    assert!(member.management_allows(ManagementPermission::SourceWrite, "source:erp"));
    let outsider = compiled.management_for_principal(&principal("dev|bob", &["other-group"]));
    assert!(!outsider.management_allows(ManagementPermission::SourceWrite, "source:erp"));
    assert!(outsider.is_empty());
}

#[test]
fn grants_union_over_all_bound_roles() {
    let yaml = "\
kind: Role
apiName: erpAdmin
management:
  - permission: source.write
    resources: [\"source:erp\"]
---
kind: RoleBinding
role: erpAdmin
subjects:
  - user: dev|alice
---
kind: Role
apiName: auditor
management:
  - permission: audit.read
    resources: [audit]
---
kind: RoleBinding
role: auditor
subjects:
  - group: auditors
";
    let compiled = compile_roles(yaml);
    let grants = compiled.management_for_principal(&principal("dev|alice", &["auditors"]));
    assert!(grants.management_allows(ManagementPermission::SourceWrite, "source:erp"));
    assert!(grants.management_allows(ManagementPermission::AuditRead, "audit"));
    assert!(!grants.management_allows(ManagementPermission::SourceWrite, "source:crm"));
    // A principal holding only one of the roles gets only that role's grants.
    let partial = compiled.management_for_principal(&principal("dev|alice", &[]));
    assert!(partial.management_allows(ManagementPermission::SourceWrite, "source:erp"));
    assert!(!partial.management_allows(ManagementPermission::AuditRead, "audit"));
}

#[test]
fn broad_and_narrow_selectors_merge_per_permission() {
    // Two roles grant the same permission with different selectors; the union covers both.
    let yaml = "\
kind: Role
apiName: narrow
management:
  - permission: source.write
    resources: [\"source:erp\"]
---
kind: RoleBinding
role: narrow
subjects:
  - user: dev|alice
---
kind: Role
apiName: broad
management:
  - permission: source.write
    resources: [\"*\"]
---
kind: RoleBinding
role: broad
subjects:
  - user: dev|alice
";
    let compiled = compile_roles(yaml);
    let grants = compiled.management_for_principal(&principal("dev|alice", &[]));
    assert!(grants.management_allows(ManagementPermission::SourceWrite, "source:anything"));
}
