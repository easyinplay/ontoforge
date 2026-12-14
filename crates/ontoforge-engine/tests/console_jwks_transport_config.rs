use ontoforge_engine::config::parse_server_config;

const CONSOLE: &str = "\
[console]
issuer = 'https://issuer.example/realm'
client_id = 'client-canary'
client_secret_file = 'absent/credential-canary'
discovery_allowed_ips = ['192.0.2.44']
discovery_ca_file = 'absent/discovery-ca-canary.pem'

[console.token_transport]
origin = 'https://issuer.example'
allowed_ips = ['192.0.2.45']
ca_file = 'absent/token-ca-canary.pem'
";
const TABLE: &str = "[console.jwks_transport]\n";
const IPS: &str = "allowed_ips = ['192.0.2.19', '2001:db8::19']\n";

fn accept(fields: &str) {
    parse_server_config(&format!("{CONSOLE}{fields}")).expect("passive console configuration");
}

fn reject(fields: &str) {
    let errors = parse_server_config(&format!("{CONSOLE}{fields}")).unwrap_err();
    assert_eq!(errors.len(), 1);
    assert!(errors[0].message.contains("console"));
    let diagnostic = format!("{errors:?} {}", errors[0]);
    for canary in ["canary", "192.0.2.19", "2001:db8::19"] {
        assert!(!diagnostic.contains(canary));
    }
}

#[test]
fn jwks_table_is_optional_and_does_not_read_ca_or_credentials() {
    accept("");
    accept(&format!("{TABLE}{IPS}"));
    accept(&format!(
        "{TABLE}{IPS}ca_file = 'absent/jwks-ca-canary.pem'"
    ));
}

#[test]
fn jwks_ip_approvals_require_one_to_64_exact_literals() {
    accept(&format!("{TABLE}allowed_ips = ['192.0.2.19']"));
    let values = "'192.0.2.19', '2001:db8::19',".repeat(32);
    accept(&format!("{TABLE}allowed_ips = [{values}]"));
    for invalid in [
        "[]",
        &format!("[{values}'192.0.2.19']"),
        "'192.0.2.19'",
        "['canary.example']",
        "['192.0.2.19/24']",
        "['192.0.2.19:443']",
        "['[2001:db8::19]']",
        "['2001:db8::19%canary']",
        "[42]",
    ] {
        reject(&format!("{TABLE}allowed_ips = {invalid}"));
    }
}

#[test]
fn jwks_rejects_second_destination_unknown_fields_and_invalid_ca_references() {
    reject(TABLE);
    for invalid in [
        "origin = 'https://canary.example'",
        "jwks_uri = 'https://canary.example/keys'",
        "ca_file = ['canary']",
        "ca_file = ''",
        r#"ca_file = "canary\u0085.pem""#,
        &format!("ca_file = '{}a'", "é".repeat(2048)),
    ] {
        reject(&format!("{TABLE}{IPS}{invalid}"));
    }
    #[cfg(windows)]
    for invalid in [
        r"ca_file = 'C:relative-canary.pem'",
        r"ca_file = '\rooted-canary.pem'",
    ] {
        reject(&format!("{TABLE}{IPS}{invalid}"));
    }
}
