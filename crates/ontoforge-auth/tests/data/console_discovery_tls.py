"""Run manually: python crates/ontoforge-auth/tests/data/console_discovery_tls.py

Requires local Cargo cache, Python 3 and OpenSSL. Uses only 127.0.0.1;
temporary certificates and keys are removed on exit.
"""

import json
import os
from pathlib import Path
import select
import socket
import ssl
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[4]
LOOPBACK = "127.0.0.1"
NAME = "discovery.example"
TENANT = "/tenant"
TARGET_TENANT = "/redirect-target"
SUFFIX = "/.well-known/openid-configuration"
MODULE = "console_discovery::transport::local_tls::"


def build_tests():
    command = [
        "cargo", "test", "--locked", "--offline", "-p", "ontoforge-auth",
        "--lib", "--test", "console_discovery_configured_tls", "--no-run",
        "--message-format=json-render-diagnostics",
    ]
    print("+", " ".join(command), flush=True)
    output = subprocess.check_output(command, cwd=ROOT, text=True, encoding="utf-8")
    artifacts = [json.loads(line) for line in output.splitlines()]
    tests = {
        event["target"]["name"]: event["executable"] for event in artifacts
        if event["reason"] == "compiler-artifact"
        and event["profile"]["test"]
    }
    return tests["ontoforge_auth"], tests["console_discovery_configured_tls"]


def make_tls(directory, ca_name="B3n04 temporary CA"):
    config = directory / "fixture.cnf"
    config.write_text(
        "[req]\ndistinguished_name = dn\n[dn]\n"
        "[leaf]\nbasicConstraints = critical,CA:FALSE\n"
        "extendedKeyUsage = serverAuth\n"
        f"subjectAltName = DNS:{NAME},IP:{LOOPBACK}\n",
        encoding="ascii",
    )

    def openssl(*args):
        subprocess.run(
            ["openssl", *args], cwd=directory,
            env=dict(os.environ, OPENSSL_CONF=str(config)),
            check=True, timeout=15, stdout=subprocess.DEVNULL,
        )

    # Both are valid CA certificates, but only ca.pem signs the server leaf.
    for stem, name in (("ca", ca_name), ("wrong-ca", "B3n07 independent CA")):
        openssl("req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256",
                "-nodes", "-subj", f"/CN={name}", "-days", "1",
                "-addext", "basicConstraints=critical,CA:TRUE",
                "-addext", "keyUsage=critical,keyCertSign",
                "-keyout", f"{stem}.key", "-out", f"{stem}.pem")
    openssl("req", "-new", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256",
            "-nodes", "-subj", "/CN=B3n04 fixture leaf", "-keyout", "leaf.key", "-out", "leaf.csr")
    openssl("x509", "-req", "-in", "leaf.csr", "-CA", "ca.pem", "-CAkey", "ca.key",
            "-set_serial", "1", "-days", "1", "-extfile", "fixture.cnf",
            "-extensions", "leaf", "-out", "leaf.pem")
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(directory / "leaf.pem", directory / "leaf.key")
    return context


def metadata(origin, tenant):
    return json.dumps({
        "issuer": origin + tenant,
        "authorization_endpoint": origin + "/authorize",
        "token_endpoint": origin + "/token",
        "jwks_uri": origin + "/keys",
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["RS256"],
        "code_challenge_methods_supported": ["S256"],
    }).encode("ascii")


def serve_request(stream, event, body, redirect, unavailable):
    received = bytearray()
    deadline = time.monotonic() + 2
    while not received.endswith(b"\r\n\r\n"):
        remaining = deadline - time.monotonic()
        assert remaining > 0 and len(received) < 8192, "incomplete fixture request"
        stream.settimeout(remaining)
        chunk = stream.recv(8192 - len(received))
        assert chunk, "unexpected HTTP EOF"
        received.extend(chunk)
    request, extra = received.split(b"\r\n\r\n", 1)
    assert not extra, "unexpected data after fixture request"
    first, *headers = request.decode("ascii").split("\r\n")
    method, path, version = first.split()
    assert (method, version) == ("GET", "HTTP/1.1")
    host = [value.strip() for name, value in (line.split(":", 1) for line in headers)
            if name.lower() == "host"]
    location = TARGET_TENANT + SUFFIX if redirect and path == TENANT + SUFFIX else None
    status = "503 Service Unavailable" if unavailable else ("302 Found" if location else "200 OK")
    response = f"HTTP/1.1 {status}\r\n"
    if location:
        response += f"Location: {location}\r\n"
    # Both the redirect and its target would carry admissible JSON. Only the
    # status and whether a second request is made distinguish the rejection.
    response += f"Content-Type: application/json\r\nContent-Length: {len(body)}\r\n"
    event.update(host=host, path=path, status=status, location=location)
    stream.sendall((response + "Connection: close\r\n\r\n").encode("ascii") + body)


def run_case(exe, listener, tls, config_dir, case, host=NAME, tenant=TENANT,
             alert=None, redirect=False, retry=False):
    ip, port = listener.getsockname()
    authority = f"{host}:{port}"
    body = metadata(f"https://{authority}", tenant)
    events = []

    def sni(_stream, name, _context):
        events[-1]["sni"] = name

    tls.sni_callback = sni
    print(f"\n+ {Path(exe).name} {case} --ignored --exact", flush=True)
    env = dict(os.environ, ONTOFORGE_DISCOVERY_TLS_PORT=str(port))
    if case.startswith(MODULE):
        env["ONTOFORGE_DISCOVERY_TLS_CA"] = str(config_dir / "ca.pem")
    else:
        env.pop("ONTOFORGE_DISCOVERY_TLS_CA", None)
        env["ONTOFORGE_DISCOVERY_TLS_CONFIG_DIR"] = str(config_dir)
    with subprocess.Popen([exe, case, "--ignored", "--exact"], cwd=ROOT, env=env) as proc:
        try:
            deadline = time.monotonic() + 15
            while time.monotonic() < deadline:
                if not select.select([listener], [], [], 0.1)[0]:
                    if proc.poll() is not None:
                        break
                    continue
                conn, peer = listener.accept()
                with conn:
                    assert peer[0] == ip == LOOPBACK
                    assert conn.getsockname() == (ip, port)
                    assert len(events) < 4, "unexpected repeat connections"
                    event = {"peer": peer, "listener": (ip, port)}
                    events.append(event)
                    conn.settimeout(2)
                    try:
                        stream = tls.wrap_socket(conn, server_side=True)
                    except ssl.SSLError as error:
                        event["alert"] = error.reason
                        continue
                    with stream:
                        event["tls"] = stream.version()
                        serve_request(stream, event, body, redirect, retry and len(events) == 1)
            else:
                raise TimeoutError(case)
        finally:
            if proc.poll() is None:
                proc.kill()
            print(json.dumps({"case": case, "events": events}), flush=True)
        assert proc.returncode == 0, f"{case}: Rust test exited {proc.returncode}"

    # Responses close the connection; a retry or redirect would be seen as
    # another connection before the client can finish.
    assert len(events) == (2 if retry else 1), (case, events)
    for index, event in enumerate(events):
        # TLS SNI names are DNS names, not IP literals.
        assert event["sni"] == (None if host == LOOPBACK else host), event
        if alert:
            assert event["alert"] == alert and "tls" not in event and "path" not in event, event
        else:
            assert event["tls"] and event["host"] == [authority], event
            assert event["path"] == tenant + SUFFIX, event
            status = ("503 Service Unavailable" if retry and index == 0
                      else "302 Found" if redirect else "200 OK")
            assert event["status"] == status, event
            assert event["location"] == (TARGET_TENANT + SUFFIX if redirect else None), event


def main():
    if not __debug__:
        raise RuntimeError("run the fixture without Python optimization")
    unit_exe, integration_exe = build_tests()
    scratch = ROOT / ".tmp-b3n12-host"
    scratch.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="keys-", dir=scratch) as temporary:
        directory = Path(temporary)
        tls = make_tls(directory)
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as listener:
            listener.bind((LOOPBACK, 0))
            listener.listen()
            fixture = (unit_exe, listener, tls, directory)
            run_case(*fixture, MODULE + "admits_matching_name_and_root")
            run_case(*fixture, MODULE + "rejects_wrong_name", host="wrong-name.example",
                     alert="SSLV3_ALERT_BAD_CERTIFICATE")
            run_case(*fixture, MODULE + "rejects_unknown_root", alert="TLSV1_ALERT_UNKNOWN_CA")
            run_case(*fixture, MODULE + "rejects_same_origin_redirect", redirect=True)
            run_case(*fixture, MODULE + "admits_redirect_destination_directly", tenant=TARGET_TENANT)
            fixture = (integration_exe, listener, tls, directory)
            run_case(*fixture, "configured_ca_admits_matching_name_and_root")
            run_case(*fixture, "configured_ca_rejects_independent_root",
                     alert="TLSV1_ALERT_UNKNOWN_CA")
            run_case(*fixture, "configured_ca_rejects_wrong_name", host="wrong-name.example",
                     alert="SSLV3_ALERT_BAD_CERTIFICATE")
            run_case(*fixture, "configured_ca_rejects_same_origin_redirect", redirect=True)
            run_case(*fixture, "configured_ca_admits_redirect_destination_directly",
                     tenant=TARGET_TENANT)
            run_case(*fixture, "provider_admits_configured_ca_for_literal_ip", host=LOOPBACK)
            run_case(*fixture, "provider_reuses_metadata_without_reconnecting", host=LOOPBACK)
            run_case(*fixture, "provider_rejects_unrelated_ca_before_http", host=LOOPBACK,
                     alert="TLSV1_ALERT_UNKNOWN_CA")
            run_case(*fixture, "provider_retains_startup_ca_across_first_use_and_retry",
                     host=LOOPBACK, retry=True)
    print("14 loopback TLS cases and fixture observations passed; temporary keys removed.")


if __name__ == "__main__":
    main()
