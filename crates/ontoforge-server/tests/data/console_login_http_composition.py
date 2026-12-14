"""Manual, locked/offline acceptance of test-only HTTP composition around the
console login runtime over loopback TLS.

Run: python crates/ontoforge-server/tests/data/console_login_http_composition.py

Requires a local Cargo cache, Python 3 and OpenSSL. Uses only IPv4 127.0.0.1
sockets on OS-assigned ports and temporary certificates/keys removed on exit.
The synthetic provider fixture observes exact request shapes and connection
counts; logs carry counts and pass/fail outcomes, never credential material.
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

TARGET = "console_login_http_composition"
CASE = "test_only_http_composition_flow"
CLIENT = "synthetic-console-client"
SECRET = "synthetic-secret&=+"
CODE = "synthetic-code+&"
CALLBACK = "https://loopback-fixture.invalid/api/auth/callback"
COUNTERS = ("tcp", "tls", "http")


def build():
    command = [
        "cargo", "test", "--locked", "--offline", "-p", "ontoforge-server",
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


def main():
    if not __debug__:
        raise RuntimeError("run the fixture without Python optimization")
    executable = build()
    with tempfile.TemporaryDirectory(prefix="ontoforge-login-http-fixture-") as temporary:
        directory = Path(temporary)
        contexts = {}
        for role in ("discovery", "token", "jwks"):
            path = directory / role
            path.mkdir()
            contexts[role] = make_tls(path, ca_name=f"B3n-http temporary {role} CA")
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
            env = {key: os.environ[key] for key in ("SystemRoot", "WINDIR") if key in os.environ}
            env.update(ONTOFORGE_LOGIN_FIXTURE_DISCOVERY_PORT=str(ports["discovery"]),
                       ONTOFORGE_LOGIN_FIXTURE_TOKEN_PORT=str(ports["token"]),
                       ONTOFORGE_LOGIN_FIXTURE_JWKS_PORT=str(ports["jwks"]),
                       ONTOFORGE_LOGIN_FIXTURE_AUTHORIZE_PORT=str(ports["authorize"]),
                       ONTOFORGE_LOGIN_FIXTURE_DIR=str(directory),
                       ONTOFORGE_LOGIN_FIXTURE_CLIENT_SECRET=SECRET)
            print(f"+ {TARGET} {CASE} --ignored --exact --nocapture", flush=True)
            proc = resources.enter_context(
                subprocess.Popen([executable, CASE, "--ignored", "--exact", "--nocapture"],
                                 cwd=ROOT, env=env)
            )
            counts = {role: [0, 0, 0] for role in ports}
            try:
                deadline = time.monotonic() + 30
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
                code = proc.wait(timeout=2)
                record = {"case": CASE, "test_exit": code}
                record.update({role: dict(zip(COUNTERS, values)) for role, values in counts.items()})
                print(json.dumps(record), flush=True)
            require(code == 0, "fixture Rust test failed")
            # Decision A overlap plus downstream-failure coverage: two legitimate
            # logins complete end-to-end and a third attempt fails identity
            # verification downstream of its token exchange, so the token
            # endpoint sees exactly three posts (one per consumed attempt).
            # Discovery is cached after the first fetch; JWKS is fetched once
            # for the shared validator. No connection ever reaches authorize.
            require(counts == {"discovery": [1, 1, 1], "token": [3, 3, 3],
                               "jwks": [1, 1, 1], "authorize": [0, 0, 0]},
                    "unexpected fixture connection counts")
    print("1 console login http composition case passed; temporary keys removed.")


if __name__ == "__main__":
    main()
