use ontoforge_engine::config::parse_server_config;

const CONSOLE: &str = "\
[console]
issuer = 'https://issuer.example/realm'
client_id = 'client-canary'
client_secret_file = 'absent/credential-canary'
discovery_allowed_ips = ['192.0.2.44']
discovery_ca_file = 'absent/discovery-ca-canary.pem'
";
const TABLE: &str = "[console.token_transport]\n";
const ORIGIN: &str = "origin = 'https://origin-canary.example:8443/'\n";
const IPS: &str = "allowed_ips = ['192.0.2.19', '2001:db8::19']\n";

fn reject(fields: &str) {
    let errors = parse_server_config(&format!("{CONSOLE}{fields}")).unwrap_err();
    assert_eq!(errors.len(), 1);
    assert!(errors[0].message.contains("console"));
    let diagnostic = format!("{errors:?} {}", errors[0]);
    for canary in ["canary", "192.0.2.19", "2001:db8::19", "2026-01-01"] {
        assert!(!diagnostic.contains(canary));
    }
}

#[test]
fn token_table_is_optional_independent_passive_and_redacted() {
    let absent = parse_server_config(CONSOLE).unwrap().console.unwrap();
    assert!(absent.token_transport.is_none());
    let server = parse_server_config(&format!(
        "{CONSOLE}{TABLE}{ORIGIN}{IPS}ca_file = 'absent/token-ca-canary.pem'"
    ))
    .unwrap();
    let transport = server
        .console
        .as_ref()
        .unwrap()
        .token_transport
        .as_ref()
        .unwrap();
    assert_eq!(transport.origin, "https://origin-canary.example:8443/");
    assert_eq!(
        transport.allowed_ips,
        ["192.0.2.19", "2001:db8::19"].map(|ip| ip.parse::<std::net::IpAddr>().unwrap())
    );
    assert_eq!(
        transport.ca_file.as_deref(),
        Some("absent/token-ca-canary.pem")
    );
    assert_eq!(
        format!("{transport:#?}"),
        "ConsoleTokenTransportConfig([redacted])"
    );
    let diagnostic = format!("{server:#?}");
    for canary in ["canary", "192.0.2.19", "2001:db8::19", "192.0.2.44"] {
        assert!(!diagnostic.contains(canary));
    }
}

#[test]
fn token_ip_approvals_are_exact_literals_in_a_nonempty_bounded_list() {
    let values = "'192.0.2.19', '2001:db8::19',".repeat(32);
    let boundary =
        parse_server_config(&format!("{CONSOLE}{TABLE}{ORIGIN}allowed_ips = [{values}]"))
            .unwrap()
            .console
            .unwrap()
            .token_transport
            .unwrap();
    assert_eq!(boundary.allowed_ips.len(), 64);
    assert!(boundary.ca_file.is_none());
    for invalid in [
        "[]",
        &format!("[{values}'192.0.2.19']"),
        "'192.0.2.19'",
        "['192.0.2.19', 'ip-canary.example']",
        "['192.0.2.19/24']",
        "['192.0.2.19:443']",
        "['[2001:db8::19]']",
        "['2001:db8::19%canary']",
        "[' 2001:db8::19']",
        "[2026-01-01]",
        "[42]",
        "{ canary = '192.0.2.19' }",
    ] {
        reject(&format!("{TABLE}{ORIGIN}allowed_ips = {invalid}"));
    }
}

#[test]
fn invalid_token_table_fields_have_static_diagnostics() {
    for fields in [
        "token_transport = 'canary'",
        "token_transport = ['canary']",
        "[[console.token_transport]]\ncanary = 'canary'",
        TABLE,
        &format!("{TABLE}{ORIGIN}"),
        &format!("{TABLE}{IPS}"),
        &format!("{TABLE}{IPS}origin = ['canary']"),
        &format!("{TABLE}{IPS}origin = {{ canary = 'canary' }}"),
        &format!("{TABLE}{ORIGIN}{IPS}'unknown-canary' = 'canary'"),
        &format!("{TABLE}{ORIGIN}{IPS}ca_file = ['ca-canary']"),
        &format!("{TABLE}{ORIGIN}{IPS}ca_file = 2026-01-01"),
    ] {
        reject(fields);
    }
}

#[test]
fn malformed_token_toml_does_not_print_source_or_user_keys() {
    for fields in [
        "origin = 'https://origin-canary.example",
        "allowed_ips = ['192.0.2.19'",
        "'duplicate-canary' = 'value-canary'\n'duplicate-canary' = 'value-canary'",
    ] {
        let errors = parse_server_config(&format!("{CONSOLE}{TABLE}{fields}")).unwrap_err();
        assert_eq!(errors.len(), 1);
        let diagnostic = format!("{errors:?} {}", errors[0]);
        assert!(!diagnostic.contains("canary"));
        assert!(!diagnostic.contains("192.0.2.19"));
    }
}

#[test]
fn token_ca_reference_has_discovery_shape_rules_without_file_io() {
    let max = "é".repeat(2048);
    assert!(
        parse_server_config(&format!("{CONSOLE}{TABLE}{ORIGIN}{IPS}ca_file = '{max}'")).is_ok()
    );
    for value in [
        "''",
        "' \u{2003} '",
        r#""file-canary\u0085.pem""#,
        &format!("'{max}a'"),
    ] {
        reject(&format!("{TABLE}{ORIGIN}{IPS}ca_file = {value}"));
    }
    #[cfg(windows)]
    for value in [r"'C:relative-canary.pem'", r"'\rooted-canary.pem'"] {
        reject(&format!("{TABLE}{ORIGIN}{IPS}ca_file = {value}"));
    }
}
