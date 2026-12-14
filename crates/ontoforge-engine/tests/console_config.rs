use ontoforge_engine::config::parse_server_config;

const CONSOLE: &str = "[console]
issuer = 'https://issuer.example/realm'
client_id = 'client-canary'
";

#[test]
fn console_is_optional_and_reference_only() {
    assert!(parse_server_config("").unwrap().console.is_none());
    let server = parse_server_config(&format!("{CONSOLE}client_secret_env = '_CANARY_42'"))
        .expect("passive console config");
    let console = server.console.as_ref().unwrap();
    assert_eq!(console.issuer, "https://issuer.example/realm");
    assert_eq!(console.client_id, "client-canary");
    assert_eq!(console.client_secret_env.as_deref(), Some("_CANARY_42"));
    assert!(console.client_secret_file.is_none());
    assert!(console.extra_endpoint_origins.is_empty());
    assert!(!console.attest_unadvertised_s256);

    let server_file = parse_server_config(&format!(
        "{CONSOLE}client_secret_file = ' absent-canary.raw '\n\
         client_auth_method = 'client_secret_basic'"
    ))
    .expect("file path is not resolved");
    let console_file = server_file.console.as_ref().unwrap();
    assert_eq!(
        console_file.client_secret_file.as_deref(),
        Some(" absent-canary.raw ")
    );
    assert!(console_file.client_secret_env.is_none());
    for diagnostic in [
        format!("{console:?}"),
        format!("{console_file:#?}"),
        format!("{server:?} {server_file:#?}"),
    ] {
        for canary in [
            "issuer.example",
            "client-canary",
            "_CANARY_42",
            "absent-canary",
        ] {
            assert!(!diagnostic.contains(canary));
        }
    }
}

#[test]
fn invalid_reference_shapes_have_safe_diagnostics() {
    let oversized = "ref-canary".repeat(410);
    for fields in [
        "",
        "client_secret_env = 'ENV_CANARY'\nclient_secret_file = 'file-canary'",
        "client_secret_env = ''",
        "client_secret_env = '7env-canary'",
        "client_secret_env = 'env-canary'",
        "client_secret_env = 'env_canaryé'",
        "client_secret_file = ''",
        "client_secret_file = ' \u{2003} '",
        r#"client_secret_file = "control-canary\u0085.path""#,
        &format!("client_secret_file = '{oversized}'"),
    ] {
        let errors = parse_server_config(&format!("{CONSOLE}{fields}")).unwrap_err();
        assert_eq!(errors.len(), 1);
        assert!(errors[0].message.contains("client_secret_"));
        assert!(!format!("{errors:?}").to_lowercase().contains("canary"));
    }
    let max = "é".repeat(2048);
    assert!(parse_server_config(&format!("{CONSOLE}client_secret_file = '{max}'")).is_ok());
}

#[test]
fn malformed_console_fields_have_static_diagnostics() {
    for text in [
        "console = 'canary'",
        "console = ['canary', 'canary', 'EXAMPLE']",
        "[[console]]\nclient_secret_file = 'canary'",
        "[console]\nclient_id = 'canary'\nclient_secret_file = 'canary'",
        "[console]\nissuer = 'canary'\nclient_secret_file = 'canary'",
        &format!("{CONSOLE}client_secret_env = ['canary']"),
        &format!("{CONSOLE}client_secret_file = {{ canary = 'canary' }}"),
        &format!("{CONSOLE}client_secret_env = 'A'\n'unknown-canary' = 'canary'"),
        &format!("{CONSOLE}client_secret_env = 'A'\nclient_secret = 'canary'"),
        &format!("{CONSOLE}client_secret_env = 'A'\njwks_uri = 'canary'"),
        &format!("{CONSOLE}client_secret_env = 'A'\nclient_auth_method = 'canary'"),
        &format!(
            "{CONSOLE}client_secret_env = 'A'\nclient_auth_method = {{ client_secret_post = {{}} }}"
        ),
        &format!("{CONSOLE}client_secret_env = 'A'\nattest_unadvertised_s256 = 'canary'"),
        &format!("{CONSOLE}client_secret_env = 'A'\nextra_endpoint_origins = [2026-01-01]"),
    ] {
        let errors = parse_server_config(text).unwrap_err();
        assert_eq!(errors.len(), 1);
        assert!(errors[0].message.contains("console"));
        assert!(!format!("{errors:?}").contains("canary"));
    }
}

#[test]
fn discovery_approvals_accept_literal_ips_and_at_most_64_entries() {
    let console = format!("{CONSOLE}client_secret_env = 'EXAMPLE'\n");
    let omitted = parse_server_config(&console).unwrap();
    let empty = parse_server_config(&format!("{console}discovery_allowed_ips = []")).unwrap();
    assert_eq!(omitted, empty);

    let values = "'10.19.21.43', 'fd55::ac1d',".repeat(32);
    let at_limit =
        parse_server_config(&format!("{console}discovery_allowed_ips = [{values}]")).unwrap();
    assert_ne!(at_limit, omitted);
    let diagnostic = format!("{at_limit:#?}");
    assert!(!diagnostic.contains("10.19.21.43"));
    assert!(!diagnostic.contains("fd55::ac1d"));

    let oversized = format!("[{values}'10.19.21.43']");
    for invalid in [
        "'10.19.21.43'",
        "['10.19.21.43', 'discovery-canary.example']",
        "['10.19.21.43/24']",
        "['10.19.21.43:443']",
        "['[fd55::ac1d]:443']",
        "['fd55::ac1d%canary']",
        "[' fd55::ac1d']",
        "[2026-01-01]",
        "[42]",
        "{ canary = '10.19.21.43' }",
        &oversized,
    ] {
        let errors = parse_server_config(&format!("{console}discovery_allowed_ips = {invalid}"))
            .unwrap_err();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].message, "invalid [console] configuration");
        let diagnostic = format!("{errors:?}");
        for value in ["10.19.21.43", "fd55::ac1d", "canary", "2026-01-01"] {
            assert!(!diagnostic.contains(value));
        }
    }
}

#[test]
fn valid_console_does_not_intercept_unrelated_diagnostics() {
    let unrelated = "[query]\nunrelated_canary = 'value'\n";
    let before = parse_server_config(unrelated).unwrap_err();
    let after = parse_server_config(&format!(
        "{unrelated}{CONSOLE}client_secret_env = 'EXAMPLE'"
    ))
    .unwrap_err();
    assert!(before[0].message.contains("unrelated_canary"));
    assert_eq!(before, after);
}

#[test]
fn discovery_ca_is_optional_passive_and_redacted() {
    let console = format!("{CONSOLE}client_secret_env = 'EXAMPLE'\n");
    let omitted = parse_server_config(&console).unwrap();
    let configured = parse_server_config(&format!(
        "{console}discovery_ca_file = 'not-present/ca-canary.pem'"
    ))
    .unwrap();
    assert_ne!(omitted, configured);
    assert!(!format!("{configured:#?}").contains("ca-canary"));

    let at_limit = "é".repeat(2048);
    assert!(parse_server_config(&format!("{console}discovery_ca_file = '{at_limit}'")).is_ok());
    let over_limit = format!("'{at_limit}a'");
    for value in [
        "''",
        "' \u{2003} '",
        r#""ca-canary\u0085.pem""#,
        "['ca-canary.pem']",
        "{ canary = 'ca-canary.pem' }",
        "2026-01-01",
        &over_limit,
    ] {
        let errors =
            parse_server_config(&format!("{console}discovery_ca_file = {value}")).unwrap_err();
        assert_eq!(errors.len(), 1);
        assert!(errors[0].to_string().contains("console"));
        assert!(!format!("{errors:?}").contains("canary"));
    }
}
