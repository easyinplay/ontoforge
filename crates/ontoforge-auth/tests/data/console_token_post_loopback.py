"""Manual B3n17: python crates/ontoforge-auth/tests/data/console_token_post_loopback.py.

Requires a local Cargo cache, Python 3 and OpenSSL. Only temporary certificates
and IPv4 127.0.0.1 sockets on OS-assigned ports are used. Logs contain counts
and pass/fail outcomes, never request/response data.
"""

import base64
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
from urllib.parse import parse_qsl, quote_plus

sys.dont_write_bytecode = True  # No cache in the source tree for the shared helper.
from console_discovery_tls import ROOT, SUFFIX, make_tls, metadata

TARGET = "console_token_post_loopback"
LOOPBACK = "127.0.0.1"
SUCCESS = b'{"token_type":"Bearer","access_token":"fixture-access","id_token":"synthetic-not-a-jwt"}'
TOKEN_PATH = "/token?hint=a%2bb"
LIMIT = 8192


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def build():
    command = [
        "cargo", "test", "--locked", "--offline", "-p", "ontoforge-auth",
        "--test", TARGET, "--no-run", "--message-format=json-render-diagnostics",
    ]
    print("+", " ".join(command), flush=True)
    output = subprocess.check_output(command, cwd=ROOT, text=True, encoding="utf-8")
    for line in output.splitlines():
        event = json.loads(line)
        if (event["reason"] == "compiler-artifact" and event["target"]["name"] == TARGET
                and event["profile"]["test"]):
            return event["executable"]
    raise RuntimeError("missing fixture test executable")


def read_request(stream):
    data = bytearray()
    deadline = time.monotonic() + 2

    def read(size):
        remaining = deadline - time.monotonic()
        require(remaining > 0 and size > 0, "fixture request exceeded read bound")
        stream.settimeout(remaining)
        chunk = stream.recv(size)
        require(bool(chunk), "incomplete fixture HTTP request")
        return chunk

    while b"\r\n\r\n" not in data:
        data.extend(read(LIMIT - len(data)))
    head, body = data.split(b"\r\n\r\n", 1)
    try:
        first, *lines = head.decode("ascii").split("\r\n")
        headers = {}
        for line in lines:
            name, value = line.split(":", 1)
            headers.setdefault(name.lower(), []).append(value.strip())
        length = headers.get("content-length", ["0"])
        require(len(length) == 1 and length[0].isascii() and length[0].isdecimal(),
                "invalid fixture content length")
        length = int(length[0])
    except ValueError:
        raise RuntimeError("invalid fixture HTTP framing") from None
    require("transfer-encoding" not in headers and len(body) <= length <= LIMIT,
            "unexpected fixture request body framing")
    while len(body) < length:
        body.extend(read(length - len(body)))
    return first, headers, body


def verify_post(first, headers, body, token_authority, discovery_origin, post_auth):
    require(first == f"POST {TOKEN_PATH} HTTP/1.1", "unexpected token method or target")
    require(headers.get("host") == [token_authority], "unexpected token authority")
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
        "code": "fixture code+&",
        "redirect_uri": discovery_origin + "/callback",
    }
    client, secret = "fixture client+id", "fixture secret&="
    if post_auth:
        expected.update(client_id=client, client_secret=secret)
        require("authorization" not in headers, "form authentication sent an Authorization header")
    else:
        encoded = f"{quote_plus(client)}:{quote_plus(secret)}".encode("ascii")
        basic = base64.b64encode(encoded).decode("ascii")
        require(headers.get("authorization") == [f"Basic {basic}"],
                "Basic authentication header did not match")
    require(fields == expected, "unexpected token form fields or values")


def serve(listener, tls, role, counts, authorities, case):
    conn, peer = listener.accept()
    with conn:
        require(peer[0] == LOOPBACK, "non-loopback fixture peer")
        counts[0] += 1
        conn.settimeout(2)
        try:
            stream = tls.wrap_socket(conn, server_side=True)
        except ssl.SSLError as error:
            require(role == "token" and case == "discovery_root_rejected_before_token_http"
                    and error.reason == "TLSV1_ALERT_UNKNOWN_CA", "unexpected fixture TLS failure")
            counts[3] += 1
            return
        with stream:
            counts[1] += 1
            first, headers, body = read_request(stream)
            counts[2] += 1
            discovery = "https://" + authorities["discovery"]
            token = "https://" + authorities["token"]
            status, location = "200 OK", ""
            response = SUCCESS
            if role == "discovery":
                require(first == f"GET /tenant{SUFFIX} HTTP/1.1"
                        and headers.get("host") == [authorities["discovery"]]
                        and "authorization" not in headers and not body,
                        "unexpected Discovery request")
                document = json.loads(metadata(discovery, "/tenant"))
                document["token_endpoint"] = token + TOKEN_PATH
                document["token_endpoint_auth_methods_supported"] = [
                    "client_secret_basic", "client_secret_post",
                ]
                response = json.dumps(document).encode("ascii")
            elif role == "token":
                verify_post(first, headers, body, authorities["token"], discovery,
                            case == "form_one_post")
                if case == "redirect_no_destination_connection":
                    status = "307 Temporary Redirect"
                    location = f"Location: https://{authorities['redirect']}/destination\r\n"
            # The redirect listener would return valid JSON with a valid token
            # certificate. Its count must remain zero regardless of auth headers.
            reply = (f"HTTP/1.1 {status}\r\n{location}Content-Type: application/json\r\n"
                     f"Content-Length: {len(response)}\r\nConnection: close\r\n\r\n")
            stream.sendall(reply.encode("ascii") + response)


def run(executable, directory, contexts, case, expected_token):
    print(f"\n+ {TARGET} {case} --ignored --exact", flush=True)
    with ExitStack() as resources:
        listeners = {}
        for role in ("discovery", "token", "redirect"):
            listener = resources.enter_context(socket.socket(socket.AF_INET, socket.SOCK_STREAM))
            listener.bind((LOOPBACK, 0))
            listener.listen()
            listeners[listener] = role
        ports = {role: sock.getsockname()[1] for sock, role in listeners.items()}
        require(len(set(ports.values())) == 3, "fixture ports must be distinct")
        authorities = {role: f"{LOOPBACK}:{port}" for role, port in ports.items()}
        # Only Windows process essentials and fixture coordinates. No proxy,
        # TLS key logging or application diagnostics inherited from the caller.
        env = {key: os.environ[key] for key in ("SystemRoot", "WINDIR") if key in os.environ}
        env.update(ONTOFORGE_TOKEN_FIXTURE_DISCOVERY_PORT=str(ports["discovery"]),
                   ONTOFORGE_TOKEN_FIXTURE_TOKEN_PORT=str(ports["token"]),
                   ONTOFORGE_TOKEN_FIXTURE_CA_DIR=str(directory))
        proc = resources.enter_context(
            subprocess.Popen([executable, case, "--ignored", "--exact"], cwd=ROOT, env=env)
        )
        counts = {role: [0, 0, 0, 0] for role in ports}
        try:
            deadline = time.monotonic() + 15
            while time.monotonic() < deadline:
                exited = proc.poll() is not None
                ready, _, _ = select.select(list(listeners), [], [], 0 if exited else 0.05)
                if exited and not ready:
                    break  # Drain queued accepts even if the child has already exited.
                for listener in ready:
                    role = listeners[listener]
                    serve(listener, contexts[role], role, counts[role], authorities, case)
            else:
                raise RuntimeError("fixture case timed out")
        finally:
            if proc.poll() is None:
                proc.kill()
            proc.wait(timeout=2)
            print("tcp/tls/http/unknown-ca:", counts, flush=True)
        require(proc.returncode == 0, "fixture integration test failed")
        require(counts == {"discovery": [1, 1, 1, 0], "token": expected_token,
                           "redirect": [0, 0, 0, 0]}, "unexpected fixture connection counts")


def main():
    executable = build()
    with tempfile.TemporaryDirectory(prefix="ontoforge-token-fixture-") as temporary:
        directory = Path(temporary)
        contexts = {}
        for role in ("discovery", "token"):
            path = directory / role
            path.mkdir()
            contexts[role] = make_tls(path, ca_name=f"B3n17 temporary {role} CA")
        require((directory / "discovery/ca.pem").read_bytes()
                != (directory / "token/ca.pem").read_bytes(), "fixture roots must be distinct")
        contexts["redirect"] = contexts["token"]
        for case, expected_token in (
            ("basic_one_post", [1, 1, 1, 0]),
            ("form_one_post", [1, 1, 1, 0]),
            ("no_token_approval_no_connection", [0, 0, 0, 0]),
            ("wrong_token_ip_no_connection", [0, 0, 0, 0]),
            ("discovery_root_rejected_before_token_http", [1, 0, 0, 1]),
            ("redirect_no_destination_connection", [1, 1, 1, 0]),
        ):
            run(executable, directory, contexts, case, expected_token)
    print("6 loopback token TLS cases passed; temporary keys removed.")


if __name__ == "__main__":
    main()
