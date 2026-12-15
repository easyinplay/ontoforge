//! Staged vocabulary only: the closed `ManagementPermission` enum, its serde wire
//! ids and its exported JSON schema. Grants/authorization are deliberately NOT
//! integrated yet — `Role` has no `management` field in this slice.

use ontoforge_schema::ir::{
    ActionTypeName, ManagementGrant, ManagementPermission, ResourceSelector,
};
use ontoforge_schema::{ScopeLoadOutput, load_scope_from_memory};
use serde_json::{Value, json};

#[test]
fn source_write_roundtrips_through_serde() {
    let p: ManagementPermission =
        serde_json::from_str(r#""source.write""#).expect("registered id parses");
    assert_eq!(p, ManagementPermission::SourceWrite);
    assert_eq!(serde_json::to_string(&p).unwrap(), r#""source.write""#);
}

/// Independent table — literals are written out by hand, never generated from the
/// implementation under test.
const TABLE: &[(ManagementPermission, &str)] = &[
    (ManagementPermission::OntologyRead, "ontology.read"),
    (ManagementPermission::OntologyWrite, "ontology.write"),
    (ManagementPermission::SourceRead, "source.read"),
    (ManagementPermission::SourceWrite, "source.write"),
    (ManagementPermission::SourceTest, "source.test"),
    (ManagementPermission::SourceImport, "source.import"),
    (ManagementPermission::BindingRead, "binding.read"),
    (ManagementPermission::BindingWrite, "binding.write"),
    (ManagementPermission::WebhookRead, "webhook.read"),
    (ManagementPermission::WebhookWrite, "webhook.write"),
    (ManagementPermission::WebhookTest, "webhook.test"),
    (ManagementPermission::CredentialRead, "credential.read"),
    (ManagementPermission::CredentialUse, "credential.use"),
    (ManagementPermission::AuditRead, "audit.read"),
    (ManagementPermission::OpsRead, "ops.read"),
    (ManagementPermission::OpsRetry, "ops.retry"),
    (ManagementPermission::AccessRead, "access.read"),
    (ManagementPermission::AccessScope, "access.scope"),
    (ManagementPermission::SessionRevoke, "session.revoke"),
    (ManagementPermission::OwnershipManage, "ownership.manage"),
];

#[test]
fn all_registered_ids_roundtrip() {
    assert_eq!(TABLE.len(), 20, "the registered set is closed at 20");
    for (variant, id) in TABLE {
        let parsed: ManagementPermission =
            serde_json::from_str(&format!("\"{id}\"")).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert_eq!(&parsed, variant, "{id}");
        assert_eq!(serde_json::to_string(&parsed).unwrap(), format!("\"{id}\""));
    }
}

#[test]
fn malformed_and_unregistered_ids_are_rejected() {
    for bad in [
        r#""source.delete""#,
        r#""source.*""#,
        r#""*""#,
        r#""Source.write""#,
        r#"" source.write""#,
        r#""source.write ""#,
        r#"""""#,
        r#""admin.source.write""#,
    ] {
        assert!(
            serde_json::from_str::<ManagementPermission>(bad).is_err(),
            "must reject {bad}"
        );
    }
    for non_string in [
        "null",
        "0",
        "1",
        "true",
        "[\"source.write\"]",
        "{\"id\":\"source.write\"}",
    ] {
        assert!(
            serde_json::from_str::<ManagementPermission>(non_string).is_err(),
            "must reject {non_string}"
        );
    }
}

#[test]
fn exported_json_schema_admits_exactly_the_registered_ids() {
    let schema = serde_json::to_value(schemars::schema_for!(ManagementPermission)).unwrap();
    // The schema's literal set must equal the independent TABLE, not a superset.
    let mut schema_ids: Vec<String> = schema["enum"]
        .as_array()
        .expect("closed enum emits a JSON `enum`")
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    schema_ids.sort_unstable();
    let mut table_ids: Vec<&str> = TABLE.iter().map(|(_, id)| *id).collect();
    table_ids.sort_unstable();
    assert_eq!(
        schema_ids, table_ids,
        "schema literal set != registered ids"
    );

    let validator = jsonschema::validator_for(&schema).expect("schema is itself valid");
    for (_, id) in TABLE {
        assert!(validator.is_valid(&json!(id)), "schema must accept {id}");
    }
    for bad in [&json!("source.delete"), &json!("*"), &Value::Null] {
        assert!(!validator.is_valid(bad), "schema must reject {bad}");
    }
}

#[test]
fn business_action_names_are_unchanged() {
    assert!(ActionTypeName::try_from("source.write".to_owned()).is_err());
    assert!(
        serde_json::from_str::<ActionTypeName>(r#""source.write""#).is_err(),
        "ActionTypeName stays ASCII-alphanumeric only"
    );
    assert!(ActionTypeName::try_from("updateSource".to_owned()).is_ok());
}

fn load(files: &[(&str, &str)]) -> ScopeLoadOutput {
    load_scope_from_memory(files)
}

#[test]
fn staged_vocabulary_does_not_touch_business_actions() {
    // Minimal role still loads with no management member anywhere (S-02, backward compat).
    let out = load(&[("roles.yaml", "kind: Role\napiName: viewer\n")]);
    assert!(out.diagnostics.is_empty(), "{:#?}", out.diagnostics);
    let role = &out.scope.expect("role loads").roles["viewer"];
    assert!(
        role.management.is_empty(),
        "management defaults to empty (S-02)"
    );
    assert!(role.actions.is_empty(), "business actions empty by default");

    // A dotted name in business `actions` is rejected by the existing V07 path (S-01).
    let bad = load(&[(
        "roles.yaml",
        "kind: Role\napiName: viewer\nactions: [source.write]\n",
    )]);
    assert!(bad.scope.is_none(), "dotted business action must not load");
    assert!(
        bad.diagnostics.iter().any(|d| d.code == "ONT-V07"),
        "expected ONT-V07, got {:#?}",
        bad.diagnostics
    );
}

// ---------------------------------------------------------------------------
// B1-1: typed `Role.management` grants (contract scenarios S-01 / S-02).
// ---------------------------------------------------------------------------

#[test]
fn s01_dotted_permission_is_accepted_in_management_but_not_in_actions() {
    // First half: the typed management field accepts the dotted permission id.
    let out = load(&[(
        "roles.yaml",
        "kind: Role\napiName: sourceAdmin\nmanagement:\n  - permission: source.write\n    resources: [\"*\"]\n",
    )]);
    assert!(out.diagnostics.is_empty(), "{:#?}", out.diagnostics);
    let role = &out.scope.expect("role loads").roles["sourceAdmin"];
    assert_eq!(
        role.management,
        [ManagementGrant {
            permission: ManagementPermission::SourceWrite,
            resources: vec![ResourceSelector::All],
        }]
    );

    // Second half: the same dotted string inside business `actions` is rejected
    // by `names.rs` well-formedness (ASCII alphanumeric only, a dot is not).
    assert!(ActionTypeName::try_from("source.write".to_owned()).is_err());
    let bad = load(&[(
        "roles.yaml",
        "kind: Role\napiName: sourceAdmin\nactions: [source.write]\n",
    )]);
    assert!(bad.scope.is_none(), "dotted business action must not load");
    assert!(
        bad.diagnostics.iter().any(|d| d.code == "ONT-V07"),
        "expected ONT-V07, got {:#?}",
        bad.diagnostics
    );
}

#[test]
fn s02_role_without_management_parses_with_empty_grants() {
    let out = load(&[("roles.yaml", "kind: Role\napiName: viewer\n")]);
    assert!(out.diagnostics.is_empty(), "{:#?}", out.diagnostics);
    assert!(
        out.scope.expect("role loads").roles["viewer"]
            .management
            .is_empty()
    );

    // Explicitly empty is the same as absent.
    let out = load(&[(
        "roles.yaml",
        "kind: Role\napiName: viewer\nmanagement: []\n",
    )]);
    assert!(out.diagnostics.is_empty(), "{:#?}", out.diagnostics);
    assert!(
        out.scope.expect("role loads").roles["viewer"]
            .management
            .is_empty()
    );
}

#[test]
fn resource_selector_shapes() {
    // `"*"` is the All selector, nothing else is.
    let all: ResourceSelector = serde_json::from_str(r#""*""#).expect("`\"*\"` parses");
    assert_eq!(all, ResourceSelector::All);
    assert_eq!(serde_json::to_string(&all).unwrap(), r#""*""#);

    let exact: ResourceSelector = serde_json::from_str(r#""source:erp""#).expect("exact parses");
    assert_eq!(exact, ResourceSelector::Exact("source:erp".to_owned()));
    assert_eq!(serde_json::to_string(&exact).unwrap(), r#""source:erp""#);

    // No prefix magic: a glob-like string is just an exact key, never a pattern.
    let glob_like: ResourceSelector = serde_json::from_str(r#""source.*""#).expect("parses");
    assert_eq!(glob_like, ResourceSelector::Exact("source.*".to_owned()));

    // Non-string shapes are not selectors at all.
    for bad in ["null", "0", "true", "[\"*\"]", "{\"all\":true}"] {
        assert!(
            serde_json::from_str::<ResourceSelector>(bad).is_err(),
            "must reject {bad}"
        );
    }
}

#[test]
fn management_grant_roundtrips_through_role_yaml() {
    let out = load(&[(
        "roles.yaml",
        "kind: Role\napiName: ops\nmanagement:\n  - permission: access.scope\n    resources: [\"*\"]\n  - permission: audit.read\n    resources: [audit, \"source:erp\"]\n",
    )]);
    assert!(out.diagnostics.is_empty(), "{:#?}", out.diagnostics);
    let role = &out.scope.expect("role loads").roles["ops"];
    assert_eq!(
        role.management,
        [
            ManagementGrant {
                permission: ManagementPermission::AccessScope,
                resources: vec![ResourceSelector::All],
            },
            ManagementGrant {
                permission: ManagementPermission::AuditRead,
                resources: vec![
                    ResourceSelector::Exact("audit".to_owned()),
                    ResourceSelector::Exact("source:erp".to_owned()),
                ],
            },
        ]
    );

    // An unregistered permission id is rejected by deserialization.
    let bad = load(&[(
        "roles.yaml",
        "kind: Role\napiName: ops\nmanagement:\n  - permission: source.delete\n    resources: [\"*\"]\n",
    )]);
    assert!(bad.scope.is_none(), "unregistered permission must not load");
    assert!(!bad.diagnostics.is_empty());

    // Unknown fields inside a grant fail closed.
    let bad = load(&[(
        "roles.yaml",
        "kind: Role\napiName: ops\nmanagement:\n  - permission: audit.read\n    resources: [audit]\n    extra: nope\n",
    )]);
    assert!(bad.scope.is_none(), "unknown grant field must not load");
    assert!(!bad.diagnostics.is_empty());
}

#[test]
fn resource_selector_json_schema_is_a_plain_string() {
    let schema = serde_json::to_value(schemars::schema_for!(ResourceSelector)).unwrap();
    assert_eq!(schema["type"], json!("string"), "{schema}");
}
