use std::error::Error;

use ontoforge_auth::console_callback::{ConsoleCallbackConfigError, callback_from_server_config};
use ontoforge_engine::config::{BrowserRequestProofConfig, ServerConfig, parse_server_config};

const CONSOLE: &str = "
[[auth.oidc]]
issuer = 'https://idp.example/realm'
jwks_uri = 'https://idp.example/keys'
audience = 'api'
algorithms = ['ES256']

[console]
issuer = 'https://idp.example/realm'
client_id = 'console'
client_secret_file = 'absent-client-secret.raw'
";

fn request_proof(origin: &str) -> String {
    format!(
        "\n[browser_request_proof]\norigin = '{origin}'\ncsrf_key_file = 'absent-csrf-key.raw'\n"
    )
}

#[test]
fn either_missing_section_leaves_callback_absent() {
    for input in [
        String::new(),
        CONSOLE.to_owned(),
        request_proof("not an origin"),
    ] {
        let config = parse_server_config(&input).unwrap();
        assert_eq!(callback_from_server_config(&config).unwrap(), None);
    }
}

#[test]
fn parsed_origins_produce_the_literal_callback_without_loading_keys() {
    for (origin, callback) in [
        (
            "https://console.example",
            "https://console.example/api/auth/callback",
        ),
        (
            "https://console.example:8443",
            "https://console.example:8443/api/auth/callback",
        ),
        (
            "https://192.0.2.18:1",
            "https://192.0.2.18:1/api/auth/callback",
        ),
        (
            "https://[2001:db8::]",
            "https://[2001:db8::]/api/auth/callback",
        ),
        (
            "https://[2001:db8::1]:65535",
            "https://[2001:db8::1]:65535/api/auth/callback",
        ),
        (
            "https://xn--bcher-kva.example",
            "https://xn--bcher-kva.example/api/auth/callback",
        ),
    ] {
        let config = parse_server_config(&format!("{CONSOLE}{}", request_proof(origin))).unwrap();
        assert_eq!(
            callback_from_server_config(&config).unwrap().as_deref(),
            Some(callback),
        );
    }
}

fn assert_static_rejection(config: &ServerConfig) {
    let error: ConsoleCallbackConfigError = callback_from_server_config(config).unwrap_err();
    assert_eq!(error.to_string(), "invalid console callback configuration");
    assert_eq!(format!("{error:?}"), "ConsoleCallbackConfigError");
    assert_eq!(format!("{error:#?}"), "ConsoleCallbackConfigError");
    assert!(error.source().is_none());
}

#[test]
fn rejects_noncanonical_or_unusable_parsed_origins() {
    for origin in [
        "http://console.example",
        "http://localhost",
        "https://console.example:0",
        "https://[2001:db8::1]:0",
        "https://console.example:443",
        "https://console.example:08443",
        "https://console.example:65536",
        "HTTPS://console.example",
        "https://Console.example",
        "https://console.example/",
        "https://console.example/api/auth/callback",
        "https://console.example?private",
        "https://console.example#private",
        "https://operator:private@console.example",
        " https://console.example",
        "https://*.example",
        "https://bücher.example",
        "null",
    ] {
        let config = parse_server_config(&format!("{CONSOLE}{}", request_proof(origin))).unwrap();
        assert_static_rejection(&config);
    }
}

#[test]
fn caller_built_request_proof_is_validated_at_the_same_boundary() {
    let mut config = parse_server_config(CONSOLE).unwrap();
    config.browser_request_proof = Some(BrowserRequestProofConfig {
        origin: "https://[2001:db8::1]:8443".to_owned(),
        csrf_key_file: String::new(),
    });
    assert_eq!(
        callback_from_server_config(&config).unwrap().as_deref(),
        Some("https://[2001:db8::1]:8443/api/auth/callback"),
    );

    for origin in [
        "https://console.example:0".to_owned(),
        "https://console.example\0".to_owned(),
        format!("https://{}aaa", "a.".repeat(1019)), // 2049 bytes.
    ] {
        config.browser_request_proof.as_mut().unwrap().origin = origin;
        assert_static_rejection(&config);
    }
}
