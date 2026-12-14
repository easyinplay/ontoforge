"""Manual, locked/offline activation acceptance of the console login flow on
the production host over loopback TLS.

Run: python crates/ontoforge/tests/data/console_login_production.py
S-25: add --parity <absolute-path-to-cached-postgresql-bin>.
P-11 (PostgreSQL rotation only): add --rotation-pg <absolute-path-to-cached-postgresql-bin>.

Requires a local Cargo cache, Python 3 and OpenSSL. Uses only IPv4 127.0.0.1
sockets on OS-assigned ports and temporary certificates/keys removed on exit.
The synthetic provider fixture observes exact request shapes and connection
counts; logs carry counts and pass/fail outcomes, never credential material.

Where console_login_http_composition drives a test-only Axum adapter, this
driver exercises the REAL serve/ServerHost path: production route registration,
strict-extraction handlers, real startup wiring, and deferred per-request
secret resolution (file-backed, absent at startup, written in the consumption
window, deleted and restored). Exact-count expectations below are derived
FROM THE TEST SCRIPT before running — never adjusted to observed values.
"""

from contextlib import ExitStack
import json
import os
from pathlib import Path
import re
import select
import socket
import ssl
import subprocess
import sys
import tempfile
import time
from urllib.parse import parse_qsl

sys.dont_write_bytecode = True  # No cache in the source tree for the shared helpers.
HELPERS = Path(__file__).resolve().parents[3] / "ontoforge-auth" / "tests" / "data"
sys.path.insert(0, str(HELPERS))
from console_discovery_tls import LOOPBACK, ROOT, SUFFIX, make_tls
from console_token_post_loopback import read_request, require

TARGET = "console_login_activation"
PACKAGE = "ontoforge"
CASE = "production_activation_flow"
DRILL_CASE = "production_callback_rotation_drill"
PARITY_CASE = "production_backend_parity"
CLIENT = "synthetic-console-client"
SECRET = "synthetic-secret&=+"
CODE = "synthetic-code+&"
CALLBACK = "https://loopback-fixture.invalid/api/auth/callback"
COUNTERS = ("tcp", "tls", "http")


def build():
    command = [
        "cargo", "test", "--locked", "--offline", "-p", PACKAGE,
        "--test", TARGET, "--no-run", "--message-format=json-render-diagnostics",
    ]
    print("+", " ".join(command), flush=True)
    output = subprocess.check_output(command, cwd=ROOT, encoding="utf-8", timeout=300)
    for line in output.splitlines():
        event = json.loads(line)
        if (event["reason"] == "compiler-artifact" and event["target"]["name"] == TARGET
                and event["profile"]["test"]):
            return event["executable"]
    raise RuntimeError("missing fixture executable")


def discovery_document(authorities):
    return json.dumps({
        "issuer": "https://" + authorities["discovery"] + "/tenant",
        "authorization_endpoint": "https://" + authorities["authorize"] + "/tenant/authorize",
        "token_endpoint": "https://" + authorities["token"] + "/tenant/token?hint=a%2bb",
        "jwks_uri": "https://" + authorities["jwks"] + "/tenant/keys?rev=1",
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["RS256"],
        "token_endpoint_auth_methods_supported": ["client_secret_post"],
        "code_challenge_methods_supported": ["S256"],
    }).encode("ascii")


def verify_token_post(first, headers, body, authorities):
    require(first == "POST /tenant/token?hint=a%2bb HTTP/1.1",
            "unexpected token method or target")
    require(headers.get("host") == [authorities["token"]], "unexpected token authority")
    require(headers.get("content-type") == ["application/x-www-form-urlencoded"],
            "unexpected token content type")
    try:
        pairs = parse_qsl(body.decode("ascii"), strict_parsing=True, keep_blank_values=True,
                          errors="strict", max_num_fields=6)
    except ValueError:
        raise RuntimeError("invalid fixture token form") from None
    fields = dict(pairs)
    require(len(fields) == len(pairs), "duplicate token form field")
    verifier = fields.pop("code_verifier", "")
    require(re.fullmatch(r"[A-Za-z0-9._~-]{43,128}", verifier) is not None,
            "invalid fixture PKCE verifier shape")
    expected = {
        "grant_type": "authorization_code",
        "code": CODE,
        "redirect_uri": CALLBACK,
        "client_id": CLIENT,
        "client_secret": SECRET,
    }
    require(fields == expected, "unexpected token form fields or values")
    require("authorization" not in headers, "form authentication sent an Authorization header")


def reply(stream, response, cache):
    header = ("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n"
              + ("Cache-Control: max-age=600\r\n" if cache else "")
              + f"Content-Length: {len(response)}\r\nConnection: close\r\n\r\n")
    stream.sendall(header.encode("ascii") + response)


def serve(listener, contexts, role, counts, authorities, directory):
    conn, peer = listener.accept()
    with conn:
        require(peer[0] == LOOPBACK, "non-loopback fixture peer")
        counts[0] += 1
        conn.settimeout(2)
        if role == "authorize":
            return  # No connection is ever legitimate here; counted and closed.
        try:
            stream = contexts[role].wrap_socket(conn, server_side=True)
        except ssl.SSLError:
            return  # Unexpected TLS failure; the tcp/tls count mismatch fails the run.
        with stream:
            counts[1] += 1
            first, headers, body = read_request(stream)
            counts[2] += 1
            cache = False
            if role == "discovery":
                require(first == f"GET /tenant{SUFFIX} HTTP/1.1"
                        and headers.get("host") == [authorities["discovery"]]
                        and "authorization" not in headers and not body,
                        "unexpected discovery request")
                response = discovery_document(authorities)
            elif role == "token":
                verify_token_post(first, headers, body, authorities)
                response = (directory / "token_response.json").read_bytes()
            else:
                require(first == "GET /tenant/keys?rev=1 HTTP/1.1"
                        and headers.get("host") == [authorities["jwks"]]
                        and "authorization" not in headers and not body,
                        "unexpected JWKS request")
                response = (directory / "jwks.json").read_bytes()
                cache = True
            reply(stream, response, cache)


def run_case(executable, case, env, listeners, contexts, authorities, directory,
             deadline_seconds):
    """Drives one ignored Rust test against the live fixture listeners and
    returns its per-role connection counts. The child is bounded by deadline;
    fixture serve errors and count oracles fail the run closed."""
    print(f"+ {TARGET} {case} --ignored --exact --nocapture", flush=True)
    proc = subprocess.Popen([executable, case, "--ignored", "--exact", "--nocapture"],
                            cwd=ROOT, env=env)
    counts = {role: [0, 0, 0] for role in ("discovery", "token", "jwks", "authorize")}
    try:
        deadline = time.monotonic() + deadline_seconds
        while time.monotonic() < deadline:
            exited = proc.poll() is not None
            ready, _, _ = select.select(list(listeners), [], [], 0 if exited else 0.05)
            if exited and not ready:
                break  # Drain queued accepts even if the child has already exited.
            for listener in ready:
                role = listeners[listener]
                serve(listener, contexts, role, counts[role], authorities, directory)
        else:
            raise RuntimeError("fixture case exceeded deadline")
    finally:
        if proc.poll() is None:
            proc.kill()
        # After killing the owned child, reap it before unwinding the outer
        # database context. A second deadline here could stop the DB first.
        code = proc.wait()
        record = {"case": case, "test_exit": code}
        record.update({role: dict(zip(COUNTERS, values)) for role, values in counts.items()})
        print(json.dumps(record), flush=True)
    require(code == 0, "fixture Rust test failed")
    return counts


def run_rotation(executable, env, listeners, contexts, authorities, directory):
    counts = run_case(executable, DRILL_CASE, env, listeners, contexts,
                      authorities, directory, 120)
    # Ring A and overlap each drive one callback, each with its own cached
    # discovery and JWKS. Retired and rollback hosts only replay cookies.
    # Authorization is a redirect target, never fetched.
    require(counts == {"discovery": [2, 2, 2], "token": [2, 2, 2],
                       "jwks": [2, 2, 2], "authorize": [0, 0, 0]},
            "unexpected drill fixture connection counts")


def run_fixture(executable, backend=None, pg_url_file=None, *, rotation_only=False):
    with tempfile.TemporaryDirectory(prefix="ontoforge-login-production-fixture-") as temporary:
        directory = Path(temporary)
        contexts = {}
        for role in ("discovery", "token", "jwks"):
            path = directory / role
            path.mkdir()
            contexts[role] = make_tls(path, ca_name=f"B3h-production temporary {role} CA")
        require(len({(directory / role / "ca.pem").read_bytes() for role in contexts}) == 3,
                "fixture roots must be distinct")
        subprocess.run(
            ["openssl", "genpkey", "-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048",
             "-out", "login.key"],
            cwd=directory, check=True, timeout=15,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        with ExitStack() as resources:
            listeners = {}
            for role in ("discovery", "token", "jwks", "authorize"):
                listener = resources.enter_context(socket.socket(socket.AF_INET, socket.SOCK_STREAM))
                listener.bind((LOOPBACK, 0))
                listener.listen(4)
                listeners[listener] = role
            ports = {role: sock.getsockname()[1] for sock, role in listeners.items()}
            require(len(set(ports.values())) == 4, "fixture ports must be distinct")
            authorities = {role: f"{LOOPBACK}:{port}" for role, port in ports.items()}
            # Only Windows process essentials and fixture coordinates. No proxy,
            # TLS key logging or application diagnostics inherited from the caller.
            # The client secret is deliberately NOT in the environment: this
            # fixture proves the file-backed resolution branch end to end.
            env = {key: os.environ[key] for key in ("SystemRoot", "WINDIR") if key in os.environ}
            env.update(ONTOFORGE_LOGIN_FIXTURE_DISCOVERY_PORT=str(ports["discovery"]),
                       ONTOFORGE_LOGIN_FIXTURE_TOKEN_PORT=str(ports["token"]),
                       ONTOFORGE_LOGIN_FIXTURE_JWKS_PORT=str(ports["jwks"]),
                       ONTOFORGE_LOGIN_FIXTURE_AUTHORIZE_PORT=str(ports["authorize"]),
                       ONTOFORGE_LOGIN_FIXTURE_DIR=str(directory))

            if backend is not None:
                env["ONTOFORGE_LOGIN_FIXTURE_BACKEND"] = backend
            if pg_url_file is not None:
                env["ONTOFORGE_LOGIN_FIXTURE_PG_URL_FILE"] = str(pg_url_file)

            if rotation_only:
                require(backend == "postgres" and pg_url_file is not None,
                        "PostgreSQL rotation requires an isolated fixture URL file")
                print("P-11 rotation backend: postgres", flush=True)
                run_rotation(executable, env, listeners, contexts, authorities, directory)
                return

            if backend is not None:
                print(f"S-25 backend: {backend}", flush=True)
                counts = run_case(executable, PARITY_CASE, env, listeners, contexts,
                                  authorities, directory, 90)
                # Both valid callbacks run on the original host: two token
                # exchanges share one discovery and one JWKS fetch. Reopen
                # only probes the original cookies; no host fetches authorize.
                require(counts == {"discovery": [1, 1, 1], "token": [2, 2, 2],
                                   "jwks": [1, 1, 1], "authorize": [0, 0, 0]},
                        "unexpected parity fixture connection counts")
                return

            counts = run_case(executable, CASE, env, listeners, contexts, authorities,
                              directory, 60)
            # Exact-count oracle — derived FROM THE TEST SCRIPT before running,
            # never adjusted to observed values post hoc.
            #
            # The script drives exactly four consumed non-denied attempts that
            # reach the token exchange:
            #   1. the first correct callback (state, step 4)
            #   2. the downstream-failure callback (state3, step 8) — consumed,
            #      exchanged, then verification fails on the nonce mismatch
            #   3. the step-10 correct callback (state4)
            #   4. the disabled-principal callback (state6, step 14) — the identity
            #      IS genuinely validated: secret resolution succeeds (file present),
            #      the token exchange completes, JWKS verification passes; the
            #      denial happens only at session issuance, downstream of the
            #      whole valid validation. So it DOES reach the token endpoint.
            # The step-9 file-deleted callback (state2) is consumed but fails
            # resolution BEFORE the token exchange, so it never reaches the
            # token endpoint. The IdP-denied callback (state5) performs no
            # resolution and no exchange. Discovery is fetched once and cached
            # across every begin/complete; JWKS is fetched once when the shared
            # validator initializes (the OnceCell validator is reused for the
            # disabled step — same kid, no refetch). No connection ever reaches
            # authorize — authorization endpoints are redirect targets, never fetched.
            require(counts == {"discovery": [1, 1, 1], "token": [4, 4, 4],
                               "jwks": [1, 1, 1], "authorize": [0, 0, 0]},
                    "unexpected fixture connection counts")

            # The rotation drill runs AFTER activation: it writes the client
            # secret file up front, which the activation case's deferred-resolution
            # precondition (file absent at startup) forbids in the reverse order.
            # Reset the shared edit store so activation's session rows cannot
            # confound the drill's exact row-count and key-id assertions; the
            # drill re-seeds everything it needs through its own fixture path.
            # Also clear the client secret the activation flow deleted and
            # restored — the drill provisions its own copy deterministically.
            for name in ("edit.sqlite", "edit.sqlite-shm", "edit.sqlite-wal",
                         "activation-secret", "token_response.json"):
                residue = directory / name
                if residue.exists():
                    residue.unlink()
            run_rotation(executable, env, listeners, contexts, authorities, directory)
    print("2 console login production cases passed; temporary keys removed.")


def main():
    if not __debug__:
        raise RuntimeError("run the fixture without Python optimization")
    args = sys.argv[1:]
    if not args:
        run_fixture(build())
        return
    if len(args) != 2 or args[0] not in ("--parity", "--rotation-pg"):
        raise SystemExit(
            "usage: console_login_production.py [--parity|--rotation-pg <cached-postgresql-bin>]"
        )
    from console_pg_fixture import PgFixture

    pg_fixture = PgFixture(args[1])  # Preflight before Cargo; no skip or download.
    executable = build()
    rotation_only = args[0] == "--rotation-pg"
    if not rotation_only:
        run_fixture(executable, "sqlite")
    with pg_fixture as pg:
        # run_fixture waits for its Rust child before the cluster is stopped.
        run_fixture(executable, "postgres", pg.url_file, rotation_only=rotation_only)
    if rotation_only:
        print("P-11 rotation passed on PostgreSQL; temporary fixtures removed.")
    else:
        print("S-25 parity passed on SQLite and PostgreSQL; temporary fixtures removed.")


if __name__ == "__main__":
    main()
