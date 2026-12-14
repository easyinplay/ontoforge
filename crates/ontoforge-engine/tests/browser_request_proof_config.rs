use ontoforge_engine::config::parse_server_config;

#[test]
fn accepts_passive_request_proof_references() {
    assert!(
        parse_server_config(
            "[browser_request_proof]\norigin = 'https://console.example'\ncsrf_key_file = 'keys/browser-csrf.raw'"
        )
        .is_ok()
    );
}

#[test]
fn debug_hides_both_references() {
    let server = parse_server_config(
        "[browser_request_proof]\norigin = 'ORIGIN_CANARY'\ncsrf_key_file = 'PATH_CANARY'",
    )
    .unwrap_or_else(|_| panic!("passive references"));
    let config = server.browser_request_proof.as_ref().unwrap();
    for debug in [
        format!("{config:?}"),
        format!("{config:#?}"),
        format!("{server:?}"),
    ] {
        for canary in ["ORIGIN_CANARY", "PATH_CANARY"] {
            assert!(!debug.contains(canary), "redacted references");
        }
    }
}

#[test]
fn omitted_section_is_none() {
    assert!(
        parse_server_config("")
            .unwrap()
            .browser_request_proof
            .is_none()
    );
}

#[test]
fn requires_both_strings_and_rejects_unknown_or_inline_fields() {
    for fields in [
        "",
        "origin = 'https://console.example'",
        "csrf_key_file = 'key.raw'",
        "origin = 7\ncsrf_key_file = 'key.raw'",
        "origin = 'https://console.example'\ncsrf_key_file = 7",
        "origin = 'https://console.example'\ncsrf_key_file = 'key.raw'\nextra = true",
        "origin = 'https://console.example'\ncsrf_key_file = 'key.raw'\ncsrf_key = 'INLINE_CANARY'",
        "origin = 'https://console.example'\ncsrf_key_env = 'ENV_CANARY'",
    ] {
        assert!(parse_server_config(&format!("[browser_request_proof]\n{fields}")).is_err());
    }
}

#[test]
fn semantic_validation_is_deferred_and_references_are_verbatim() {
    for file in ["", "   ", " absent.raw "] {
        let config = parse_server_config(&format!(
            "[browser_request_proof]\norigin = 'invalid origin'\ncsrf_key_file = '{file}'"
        ))
        .unwrap_or_else(|_| panic!("passive metadata"))
        .browser_request_proof
        .unwrap();
        assert!(config.origin == "invalid origin", "verbatim origin");
        assert!(config.csrf_key_file == file, "verbatim file");
        assert!(config.clone() == config, "DTO equality");
    }
}
