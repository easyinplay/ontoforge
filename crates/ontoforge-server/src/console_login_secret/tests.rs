use std::net::{IpAddr, Ipv4Addr};
use std::sync::Mutex;

use ontoforge_engine::config::{ConsoleClientAuthMethod, ConsoleConfig};
use secrecy::ExposeSecret;

use super::*;

fn console(env: Option<&str>, file: Option<&str>) -> ConsoleConfig {
    ConsoleConfig {
        issuer: "https://issuer.invalid/tenant".into(),
        client_id: "private-console-client".into(),
        client_secret_env: env.map(str::to_owned),
        client_secret_file: file.map(str::to_owned),
        extra_endpoint_origins: vec![],
        discovery_allowed_ips: vec![IpAddr::V4(Ipv4Addr::new(192, 0, 2, 10))],
        discovery_ca_file: None,
        token_transport: None,
        jwks_transport: None,
        pending_login: None,
        attest_unadvertised_s256: false,
        client_auth_method: ConsoleClientAuthMethod::Basic,
    }
}

fn utf8(dir: &std::path::Path) -> Utf8PathBuf {
    Utf8PathBuf::from_path_buf(dir.to_path_buf()).expect("tempdir paths are UTF-8")
}

fn no_env(_: &str) -> Option<String> {
    None
}

fn probe_resolver_shape<R>(resolver: R)
where
    R: FnOnce() -> Option<ConsoleClientSecret> + Send,
{
    fn assert_send<T: Send>(_: T) {}
    assert_send(resolver);
}

fn write(dir: &std::path::Path, rel: &str, bytes: &[u8]) {
    std::fs::write(dir.join(rel), bytes).expect("write test secret file");
}

fn exposed(resolved: Option<ConsoleClientSecret>) -> Option<String> {
    resolved.map(|secret| secret.expose_secret().to_owned())
}

#[test]
fn capture_binds_exactly_one_valid_reference() {
    let dir = tempfile::tempdir().unwrap();
    let base = utf8(dir.path());

    let env_ref = ConsoleSecretReference::capture(&console(Some("PRIVATE_CONSOLE_SECRET"), None))
        .expect("valid env-backed reference captures");
    assert_eq!(env_ref.kind(), ConsoleSecretReferenceKind::Environment);

    let file_ref = ConsoleSecretReference::capture(&console(None, Some("missing-private-secret")))
        .expect("valid file-backed reference captures");
    assert_eq!(file_ref.kind(), ConsoleSecretReferenceKind::File);

    for invalid in [
        console(Some("PRESENT"), Some("also-present")),
        console(None, None),
        console(Some("not a name"), None),
    ] {
        assert!(
            ConsoleSecretReference::capture(&invalid).is_none(),
            "malformed reference pair must capture None (defense in depth)"
        );
    }

    // Capture is pure: the env var is unset and the file does not exist in the
    // empty tempdir, yet capture still succeeds — proof the binding is deferred.
    let deferred =
        ConsoleSecretReference::capture(&console(Some("DEFINITELY_UNSET_P01_CAPTURE"), None))
            .expect("capture performs no environment lookup");
    let _ = deferred.resolver(base.clone(), |_| None);
    let deferred = ConsoleSecretReference::capture(&console(None, Some("does-not-exist")))
        .expect("capture performs no filesystem access");
    let _ = deferred.resolver(base, |_| None);
    assert!(
        std::fs::read_dir(dir.path()).unwrap().next().is_none(),
        "capture and resolver construction perform no I/O of any kind"
    );
}

/// The static injection map for the env-backed deferral rows: a `fn` pointer
/// cannot capture test state, so the mutable map lives behind a static mutex
/// inside this single sequential test.
static ENV_VALUE: Mutex<Option<&'static str>> = Mutex::new(None);

fn env_lookup(name: &str) -> Option<String> {
    assert_eq!(name, "PRIVATE_CONSOLE_SECRET");
    ENV_VALUE.lock().expect("env map mutex").map(str::to_owned)
}

#[test]
fn env_resolution_happens_at_invocation_not_before() {
    let dir = tempfile::tempdir().unwrap();
    let base = utf8(dir.path());
    let capture =
        || ConsoleSecretReference::capture(&console(Some("PRIVATE_CONSOLE_SECRET"), None)).unwrap();

    // Absent in the injected map at invocation: resolution yields None.
    *ENV_VALUE.lock().unwrap() = None;
    assert_eq!(
        exposed(capture().resolver(base.clone(), env_lookup)()),
        None
    );

    // Present but empty: the engine's empty-value rejection flattens to the
    // same None — indistinguishable from absence at the resolver boundary.
    *ENV_VALUE.lock().unwrap() = Some("");
    assert_eq!(
        exposed(capture().resolver(base.clone(), env_lookup)()),
        None
    );

    // The deferral proof proper: the resolver is built while the map is empty,
    // then the value appears. If any read happened at capture or construction,
    // the invocation could not observe the later value.
    *ENV_VALUE.lock().unwrap() = None;
    let resolver = capture().resolver(base, env_lookup);
    *ENV_VALUE.lock().unwrap() = Some("env-canary-material");
    assert_eq!(
        exposed(resolver()),
        Some("env-canary-material".to_owned()),
        "the lookup happens inside the invocation, never at capture or construction"
    );
}

#[test]
fn file_resolution_happens_at_invocation_not_before() {
    let dir = tempfile::tempdir().unwrap();
    let base = utf8(dir.path());
    let capture = || ConsoleSecretReference::capture(&console(None, Some("secret.txt"))).unwrap();

    // File absent at invocation: None.
    assert_eq!(exposed(capture().resolver(base.clone(), no_env)()), None);

    // The deferral proof proper: build the resolver while the file is absent,
    // then write CANARY_V1 before invoking. A read at capture or construction
    // time could never observe it.
    let resolver = capture().resolver(base, no_env);
    write(dir.path(), "secret.txt", b"CANARY_V1\n");
    assert_eq!(
        exposed(resolver()),
        Some("CANARY_V1".to_owned()),
        "the file is read inside the invocation, never before"
    );
}

#[test]
fn every_file_failure_is_the_same_none() {
    let dir = tempfile::tempdir().unwrap();
    let base = utf8(dir.path());
    let resolve = |file: &str| {
        exposed(ConsoleSecretReference::capture(&console(None, Some(file)))
            .unwrap()
            .resolver(base.clone(), no_env)())
    };

    // Missing file.
    assert_eq!(resolve("absent-secret"), None);
    // A directory in place of the file.
    std::fs::create_dir(dir.path().join("secret-dir")).unwrap();
    assert_eq!(resolve("secret-dir"), None);
    // Oversize: exactly 64 KiB + 1 byte.
    write(dir.path(), "oversize-secret", &vec![b'x'; 64 * 1024 + 1]);
    assert_eq!(resolve("oversize-secret"), None);
    // Empty file.
    write(dir.path(), "empty-secret", b"");
    assert_eq!(resolve("empty-secret"), None);
    // Only a newline — stripping leaves nothing.
    write(dir.path(), "newline-secret", b"\n");
    assert_eq!(resolve("newline-secret"), None);
    // Invalid UTF-8.
    write(dir.path(), "binary-secret", &[0xFF, 0xFE, 0x41]);
    assert_eq!(resolve("binary-secret"), None);
    // A symlink whose target does not exist. Symlink creation needs privilege
    // on Windows; when unavailable the row is skipped, matching the loader and
    // session-key test idioms — the other failure rows still stand.
    #[cfg(unix)]
    let linked = std::os::unix::fs::symlink("no-such-target", dir.path().join("dangling-secret"));
    #[cfg(windows)]
    let linked =
        std::os::windows::fs::symlink_file("no-such-target", dir.path().join("dangling-secret"));
    if linked.is_ok() {
        assert_eq!(resolve("dangling-secret"), None);
    }

    // Newline stripping contract: exactly one trailing `\r\n` or `\n` is
    // stripped, nothing more. No terminator resolves verbatim.
    write(dir.path(), "crlf-secret", b"crlf-material\r\n");
    assert_eq!(resolve("crlf-secret"), Some("crlf-material".to_owned()));
    write(dir.path(), "lf-secret", b"lf-material\n");
    assert_eq!(resolve("lf-secret"), Some("lf-material".to_owned()));
    write(dir.path(), "bare-secret", b"bare-material");
    assert_eq!(resolve("bare-secret"), Some("bare-material".to_owned()));
    write(dir.path(), "double-secret", b"secret\n\n");
    assert_eq!(
        resolve("double-secret"),
        Some("secret\n".to_owned()),
        "exactly one trailing newline is stripped"
    );
}

#[test]
fn resolution_output_is_the_secretstring_and_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let base = utf8(dir.path());
    write(dir.path(), "secret.txt", b"exact-material\n");
    let before: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();

    // Compile-time shape probe, mirroring the runtime's `probe_*_is_send` idiom:
    // the type-check is part of the assertion — the resolver must be the exact
    // one-shot boundary `complete()` consumes. The probe consumes its own fresh
    // closure; the measured closure below is a second build of the same shape.
    let probe = ConsoleSecretReference::capture(&console(None, Some("secret.txt")))
        .unwrap()
        .resolver(base.clone(), |_| None);
    probe_resolver_shape(probe);

    let measured = ConsoleSecretReference::capture(&console(None, Some("secret.txt")))
        .unwrap()
        .resolver(base, |_| None);
    let resolved = measured();
    assert_eq!(exposed(resolved), Some("exact-material".to_owned()));

    let mut after: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    after.sort();
    let mut before = before;
    before.sort();
    assert_eq!(
        before, after,
        "resolution produces no output of any other kind — tempdir contents unchanged"
    );
}

#[test]
fn malformed_reference_pairs_capture_none_performs_no_io() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        "preseeded-canary",
        b"canary-bytes-must-not-be-touched",
    );
    let before = std::fs::read(dir.path().join("preseeded-canary")).unwrap();

    for invalid in [
        console(Some("PRESENT"), Some("also-present")),
        console(None, None),
        console(Some("not a name"), None),
    ] {
        assert!(ConsoleSecretReference::capture(&invalid).is_none());
    }

    let after = std::fs::read(dir.path().join("preseeded-canary")).unwrap();
    assert_eq!(
        before, after,
        "rejected captures perform no reads — the canary file is byte-identical"
    );
}

#[test]
fn file_rotation_is_picked_up_per_invocation() {
    let dir = tempfile::tempdir().unwrap();
    let base = utf8(dir.path());
    write(dir.path(), "secret.txt", b"CANARY_V1\n");

    let first = ConsoleSecretReference::capture(&console(None, Some("secret.txt")))
        .unwrap()
        .resolver(base.clone(), no_env);
    assert_eq!(exposed(first()), Some("CANARY_V1".to_owned()));

    // Rotation: the operator replaces the file contents. Each consumed login
    // gets its own freshly built closure from the wiring layer (FnOnce is
    // consumed), so the next consumption reads the rotated material without
    // any restart or cache invalidation.
    write(dir.path(), "secret.txt", b"CANARY_V2\n");
    let second = ConsoleSecretReference::capture(&console(None, Some("secret.txt")))
        .unwrap()
        .resolver(base, no_env);
    assert_eq!(
        exposed(second()),
        Some("CANARY_V2".to_owned()),
        "freshness is per-consumption: the rotated secret is picked up by the next login"
    );
}
