"""Manual, locked/offline acceptance with IPv4 loopback TLS and temporary keys."""

from contextlib import ExitStack
import json
import os
from pathlib import Path
import select
import socket
import ssl
import subprocess
import sys
import tempfile
import time

sys.dont_write_bytecode = True
from console_discovery_tls import LOOPBACK, ROOT, SUFFIX, make_tls, metadata
from console_token_post_loopback import read_request, require

TARGET = "console_jwks_loopback"
JWKS_PATH = "/tenant/keys?view=a%2Fb&rev=2"
COUNTERS = ("tcp", "completed_tls", "http_get", "unknown_ca_alert")
ONE_GET = [1, 1, 1, 0]
CA_REJECT = [1, 0, 0, 1]
NO_CONNECTION = [0, 0, 0, 0]


def build():
    command = [
        "cargo", "test", "--locked", "--offline", "-p", "ontoforge-auth",
        "--test", TARGET, "--no-run", "--message-format=json-render-diagnostics",
    ]
    print("+", " ".join(command), flush=True)
    output = subprocess.check_output(command, cwd=ROOT, encoding="utf-8", timeout=180)
    for line in output.splitlines():
        event = json.loads(line)
        if (event["reason"] == "compiler-artifact" and event["target"]["name"] == TARGET
                and event["profile"]["test"]):
            return event["executable"]
    raise RuntimeError("missing fixture executable")


def serve(listener, tls, role, counts, authorities, expected, directory, key_get_times):
    conn, peer = listener.accept()
    with conn:
        counts[0] += 1
        require(peer[0] == LOOPBACK, "non-loopback fixture peer")
        require(counts[0] <= expected[0], "unexpected fixture TCP connection")
        conn.settimeout(2)
        try:
            stream = tls.wrap_socket(conn, server_side=True)
        except ssl.SSLError as error:
            require(error.reason == "TLSV1_ALERT_UNKNOWN_CA", "unexpected fixture TLS failure")
            counts[3] += 1
            require(counts[3] <= expected[3], "unexpected unknown-CA alert")
            return
        with stream:
            counts[1] += 1
            first, headers, body = read_request(stream)
            path = "/tenant" + SUFFIX if role == "discovery" else JWKS_PATH
            require(first == f"GET {path} HTTP/1.1"
                    and headers.get("host") == [authorities[role]]
                    and "authorization" not in headers and not body,
                    "unexpected fixture GET target, authority or framing")
            counts[2] += 1
            require(counts[2] <= expected[2], "unexpected fixture HTTP GET")
            if role == "discovery":
                document = json.loads(metadata("https://" + authorities[role], "/tenant"))
                document["jwks_uri"] = "https://" + authorities["jwks"] + JWKS_PATH
                response = json.dumps(document).encode("ascii")
            else:
                key_get_times.append(time.monotonic())
                if counts[2] == 2:
                    require(key_get_times[1] - key_get_times[0] >= 30,
                            "second JWKS GET arrived before real refresh interval")
                filename = "first.json" if counts[2] == 1 else "successor.json"
                response = (directory / filename).read_bytes()
            stream.settimeout(2)
            reply = ("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n"
                     "Cache-Control: max-age=600\r\nConnection: close\r\n"
                     f"Content-Length: {len(response)}\r\n\r\n")
            stream.sendall(reply.encode("ascii") + response)


def run(executable, directory, contexts, case, discovery_expected, jwks_expected, seconds):
    print(f"+ {TARGET} {case} --ignored --exact --nocapture", flush=True)
    expected = {"discovery": discovery_expected, "jwks": jwks_expected}
    counts = {role: [0] * len(COUNTERS) for role in expected}
    key_get_times = []
    with ExitStack() as resources:
        listeners = {}
        for role in expected:
            listener = resources.enter_context(socket.socket(socket.AF_INET, socket.SOCK_STREAM))
            listener.bind((LOOPBACK, 0))
            listener.listen(4)
            listener.settimeout(2)
            listeners[listener] = role
        ports = {role: sock.getsockname()[1] for sock, role in listeners.items()}
        authorities = {role: f"{LOOPBACK}:{port}" for role, port in ports.items()}
        env = {key: os.environ[key] for key in ("SystemRoot", "WINDIR") if key in os.environ}
        env.update(ONTOFORGE_JWKS_FIXTURE_DISCOVERY_PORT=str(ports["discovery"]),
                   ONTOFORGE_JWKS_FIXTURE_KEYS_PORT=str(ports["jwks"]),
                   ONTOFORGE_JWKS_FIXTURE_DIR=str(directory))
        proc = resources.enter_context(subprocess.Popen(
            [executable, case, "--ignored", "--exact", "--nocapture"], cwd=ROOT, env=env,
        ))
        try:
            deadline = time.monotonic() + seconds
            while time.monotonic() < deadline:
                exited = proc.poll() is not None
                ready, _, _ = select.select(list(listeners), [], [], 0 if exited else 0.05)
                if exited and not ready:
                    break
                for listener in ready:
                    role = listeners[listener]
                    serve(listener, contexts[role], role, counts[role], authorities,
                          expected[role], directory, key_get_times)
            else:
                raise RuntimeError("fixture case exceeded deadline")
        finally:
            if proc.poll() is None:
                proc.kill()
            code = proc.wait(timeout=2)
            record = {"case": case, "test_exit": code}
            record.update({role: dict(zip(COUNTERS, values)) for role, values in counts.items()})
            if len(key_get_times) == 2:
                record["jwks_get_gap_seconds"] = round(key_get_times[1] - key_get_times[0], 3)
            print(json.dumps(record), flush=True)
        require(code == 0, "fixture Rust test failed")
        require(counts == expected, "unexpected fixture counts")


def main():
    executable = build()
    with tempfile.TemporaryDirectory(prefix="ontoforge-jwks-fixture-") as temporary:
        directory = Path(temporary)
        contexts = {}
        for role in ("discovery", "jwks"):
            path = directory / role
            path.mkdir()
            contexts[role] = make_tls(path, ca_name=f"B3n25 temporary {role} CA")
        require((directory / "discovery/ca.pem").read_bytes()
                != (directory / "jwks/ca.pem").read_bytes(), "fixture roots must differ")
        for kid in ("first", "successor"):
            subprocess.run(
                ["openssl", "genpkey", "-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048",
                 "-out", f"{kid}.key"],
                cwd=directory, check=True, timeout=15,
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            )
        for case, discovery, jwks, seconds in (
            ("same_url_same_cache_rotation", ONE_GET, [2, 2, 2, 0], 55),
            ("discovery_root_rejected_by_jwks_before_http", ONE_GET, CA_REJECT, 15),
            ("jwks_root_rejected_by_discovery_before_http", CA_REJECT, NO_CONNECTION, 15),
            ("unapproved_jwks_ip_rejected_before_tcp", ONE_GET, NO_CONNECTION, 15),
        ):
            run(executable, directory, contexts, case, discovery, jwks, seconds)
    print("4 loopback JWKS TLS cases passed; temporary keys removed.")


if __name__ == "__main__":
    main()
