use ontoforge_engine::config::parse_server_config;

#[test]
fn accepts_snapshot_key_references_without_reading_files() {
    let text = r#"
[browser_session_keys]
active_key_id = "current"
[[browser_session_keys.files]]
id = "current"
file = "keys/not-provisioned.key"
"#;
    assert!(parse_server_config(text).is_ok());
}

#[test]
fn debug_redacts_every_id_and_path_in_both_dtos() {
    let config = parse_server_config(
        r#"
[browser_session_keys]
active_key_id = "ACTIVE_CANARY"
[[browser_session_keys.files]]
id = "ENTRY_CANARY"
file = "PATH_CANARY"
"#,
    )
    .unwrap_or_else(|_| panic!("valid reference metadata"))
    .browser_session_keys
    .unwrap();
    for debug in [format!("{config:?}"), format!("{:?}", config.files[0])] {
        for canary in ["ACTIVE_CANARY", "ENTRY_CANARY", "PATH_CANARY"] {
            assert!(!debug.contains(canary));
        }
    }
}

#[test]
fn omission_and_empty_section_preserve_optional_defaults() {
    assert!(
        parse_server_config("")
            .unwrap()
            .browser_session_keys
            .is_none()
    );
    let config = parse_server_config("[browser_session_keys]")
        .unwrap_or_else(|_| panic!("empty reference metadata"))
        .browser_session_keys
        .unwrap();
    assert!(config.active_key_id.is_none());
    assert!(config.files.is_empty());
}

#[test]
fn rejects_unknown_inline_and_non_string_fields() {
    for text in [
        "[browser_session_keys]\nunknown = true",
        "[browser_session_keys]\nsecret = 'INLINE_CANARY'",
        "[browser_session_keys]\nactive_key_id = 7",
        "[[browser_session_keys.files]]\nid = 'x'\nfile = 'x'\nextra = true",
        "[[browser_session_keys.files]]\nid = 'x'\nbytes = 'INLINE_CANARY'",
        "[[browser_session_keys.files]]\nfile = 'x'",
        "[[browser_session_keys.files]]\nid = 'x'",
        "[[browser_session_keys.files]]\nid = 7\nfile = 'x'",
        "[[browser_session_keys.files]]\nid = 'x'\nfile = 7",
    ] {
        assert!(parse_server_config(text).is_err());
    }
}

#[test]
fn parsing_preserves_metadata_for_auth_semantic_validation() {
    let config = parse_server_config(
        r#"
[browser_session_keys]
active_key_id = "not present"
[[browser_session_keys.files]]
id = "invalid/id"
file = ""
[[browser_session_keys.files]]
id = "invalid/id"
file = "   "
"#,
    )
    .unwrap_or_else(|_| panic!("passive reference metadata"))
    .browser_session_keys
    .unwrap();
    assert!(
        config.active_key_id.as_deref() == Some("not present"),
        "verbatim active"
    );
    assert!(config.files.len() == 2, "both entries");
    assert!(config.files[0].id == "invalid/id", "verbatim entry ID");
    assert!(config.files[0].file.is_empty());
    assert!(config.files[1].file == "   ", "verbatim file reference");
}
