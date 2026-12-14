use ontoforge_engine::config::parse_server_config;

const CONSOLE: &str = "\
[console]
issuer = 'https://issuer.example/realm'
client_id = 'client-canary'
client_secret_file = 'absent/credential-canary'
discovery_allowed_ips = ['192.0.2.44']
";
const TABLE: &str = "[console.pending_login]\n";
const TTL: &str = "ttl_seconds = 300\n";
const CAPACITY: &str = "capacity = 64\n";
const PATHS: &str = "return_paths = ['/console', '/console/audit']\n";

fn reject(fields: &str) {
    let errors = parse_server_config(&format!("{CONSOLE}{fields}")).unwrap_err();
    assert!(
        !errors.is_empty(),
        "expected rejection for fields: {fields}"
    );
    let diagnostic = format!("{errors:?}");
    for canary in ["canary", "/console", "/console/audit"] {
        assert!(
            !diagnostic.contains(canary),
            "diagnostic must not leak configuration values: {diagnostic}"
        );
    }
}

#[test]
fn pending_login_table_is_optional_and_passive() {
    let absent = parse_server_config(CONSOLE).unwrap().console.unwrap();
    assert!(absent.pending_login.is_none());

    let server = parse_server_config(&format!("{CONSOLE}{TABLE}{TTL}{CAPACITY}{PATHS}")).unwrap();
    let pending = server
        .console
        .as_ref()
        .unwrap()
        .pending_login
        .as_ref()
        .unwrap();
    assert_eq!(pending.ttl_seconds, 300);
    assert_eq!(pending.capacity, 64);
    assert_eq!(
        pending.return_paths,
        ["/console".to_owned(), "/console/audit".to_owned()]
    );
    assert_eq!(
        format!("{pending:#?}"),
        "ConsolePendingLoginConfig([redacted])"
    );
    let diagnostic = format!("{server:#?}");
    for canary in ["client-canary", "/console", "300", "64"] {
        assert!(
            !diagnostic.contains(canary),
            "server diagnostic must not leak pending login values: {diagnostic}"
        );
    }
}

#[test]
fn pending_login_requires_all_three_fields_when_present() {
    for fields in [
        TABLE,
        &format!("{TABLE}{TTL}"),
        &format!("{TABLE}{CAPACITY}"),
        &format!("{TABLE}{PATHS}"),
        &format!("{TABLE}{TTL}{CAPACITY}"),
        &format!("{TABLE}{TTL}{PATHS}"),
        &format!("{TABLE}{CAPACITY}{PATHS}"),
    ] {
        reject(fields);
    }
}

#[test]
fn pending_login_rejects_unknown_keys() {
    for fields in [
        &format!("{TABLE}{TTL}{CAPACITY}{PATHS}unknown-canary = 'canary'"),
        &format!("{TABLE}{TTL}{CAPACITY}{PATHS}ttl_ms = 300"),
        &format!("{TABLE}{TTL}{CAPACITY}{PATHS}max_pending = 64"),
    ] {
        reject(fields);
    }
}

#[test]
fn pending_login_rejects_wrong_field_types() {
    for fields in [
        // ttl_seconds wrong type
        &format!("{TABLE}ttl_seconds = 'canary'\n{CAPACITY}{PATHS}"),
        &format!("{TABLE}ttl_seconds = [300]\n{CAPACITY}{PATHS}"),
        &format!("{TABLE}ttl_seconds = 300.5\n{CAPACITY}{PATHS}"),
        &format!("{TABLE}ttl_seconds = -1\n{CAPACITY}{PATHS}"),
        &format!("{TABLE}ttl_seconds = true\n{CAPACITY}{PATHS}"),
        // capacity wrong type
        &format!("{TABLE}{TTL}capacity = 'canary'\n{PATHS}"),
        &format!("{TABLE}{TTL}capacity = [64]\n{PATHS}"),
        &format!("{TABLE}{TTL}capacity = 64.5\n{PATHS}"),
        &format!("{TABLE}{TTL}capacity = -1\n{PATHS}"),
        // return_paths wrong type
        &format!("{TABLE}{TTL}{CAPACITY}return_paths = '/console'"),
        &format!("{TABLE}{TTL}{CAPACITY}return_paths = [42]"),
        &format!("{TABLE}{TTL}{CAPACITY}return_paths = [2026-01-01]"),
        &format!("{TABLE}{TTL}{CAPACITY}return_paths = [true]"),
    ] {
        reject(fields);
    }
}

#[test]
fn pending_login_table_must_be_a_table() {
    for fields in [
        "pending_login = 'canary'",
        "pending_login = ['canary']",
        "pending_login = 42",
        "[[console.pending_login]]\nttl_seconds = 300\ncapacity = 64\nreturn_paths = ['/console']",
    ] {
        reject(fields);
    }
}

#[test]
fn pending_login_redacted_debug_does_not_leak() {
    let server = parse_server_config(&format!("{CONSOLE}{TABLE}{TTL}{CAPACITY}{PATHS}")).unwrap();
    let diagnostic = format!("{server:#?}");
    // Server-level Debug is redacted at ConsoleConfig level
    for canary in ["client-canary", "issuer.example", "/console", "ttl_seconds"] {
        assert!(
            !diagnostic.contains(canary),
            "redacted diagnostic leaked {canary}: {diagnostic}"
        );
    }
}
