//! Staged vocabulary only: the closed `ManagementPermission` enum, its serde wire
//! ids and its exported JSON schema. Grants/authorization are deliberately NOT
//! integrated yet — `Role` has no `management` field in this slice.

use ontoforge_schema::ir::{ActionTypeName, ManagementPermission};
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
fn staged_vocabulary_does_not_touch_business_roles() {
    // Minimal role still loads with no management member anywhere.
    let out = load(&[("roles.yaml", "kind: Role\napiName: viewer\n")]);
    assert!(out.diagnostics.is_empty(), "{:#?}", out.diagnostics);
    let role = &out.scope.expect("role loads").roles["viewer"];
    let shape = serde_json::to_value(role).unwrap();
    assert!(
        shape.get("management").is_none(),
        "no management field exists in this slice: {shape}"
    );
    assert!(role.actions.is_empty(), "business actions empty by default");

    // A dotted name in business `actions` is rejected by the existing V07 path.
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

    // Unknown `management` member stays rejected (fail closed) until integration.
    let unknown = load(&[(
        "roles.yaml",
        "kind: Role\napiName: viewer\nmanagement: [{permission: source.write, resources: [\"*\"]}]\n",
    )]);
    assert!(unknown.scope.is_none(), "unknown field must fail closed");
    assert!(!unknown.diagnostics.is_empty());
}
