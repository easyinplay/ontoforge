"""Deterministic stdlib tests for console_pg_fixture.

No real PostgreSQL processes are ever started: subprocess.run and the
readiness probe are fully mocked. Files created are confined to fresh
temp directories owned by each test.
"""

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import console_pg_fixture as fx  # noqa: E402


def make_bin_dir(testcase):
    tmp = Path(tempfile.mkdtemp(prefix="fxtest-bin-"))
    testcase.addCleanup(lambda: shutil.rmtree(tmp, ignore_errors=True))
    suffix = ".exe" if os.name == "nt" else ""
    for name in ("initdb", "pg_ctl", "postgres"):
        (tmp / (name + suffix)).write_bytes(b"x")
    return tmp


def build_fake_run(opts):
    """Scriptable subprocess.run replacement.

    opts keys: initdb / start / stop -> "ok" | "fail" | "timeout" | "interrupt";
    start_creates_pid / stop_removes_pid -> bool.
    Returns (calls, fake_run) where calls records (argv, kwargs).
    """
    calls = []

    def fake_run(argv, **kwargs):
        argv = [str(a) for a in argv]
        calls.append((argv, kwargs))
        exe = Path(argv[0]).stem.lower()
        data_dir = None
        if "-D" in argv:
            data_dir = Path(argv[argv.index("-D") + 1])
        outcome = "ok"
        if exe == "initdb":
            data_dir.mkdir(parents=True, exist_ok=True)
            outcome = opts.get("initdb", "ok")
        elif exe == "pg_ctl" and argv[-1] == "start":
            if opts.get("start_creates_pid", True) and data_dir is not None and data_dir.exists():
                import re
                port = "1"
                if "-o" in argv:
                    m = re.search(r"-p (\d+)", argv[argv.index("-o") + 1])
                    if m:
                        port = m.group(1)
                lines = [
                    "12345",                                          # pid
                    opts.get("start_pid_datadir", str(data_dir)),     # data dir
                    "1700000000",                                     # start time
                    opts.get("start_pid_port", port),                 # port
                    "",                                               # socket dir
                    "127.0.0.1",                                      # listen addr
                    "  12345         1",                              # shmem key
                    opts.get("start_pid_status", "ready"),            # status
                ]
                (data_dir / "postmaster.pid").write_text(
                    "\n".join(lines) + "\n", encoding="ascii")
            outcome = opts.get("start", "ok")
        elif exe == "pg_ctl" and argv[-1] == "stop":
            pid_exists = data_dir is not None and (data_dir / "postmaster.pid").exists()
            if not pid_exists:
                # Real pg_ctl: "PID file ... does not exist — is server running?"
                outcome = "fail"
            else:
                if opts.get("stop_removes_pid", True):
                    (data_dir / "postmaster.pid").unlink(missing_ok=True)
                outcome = opts.get("stop", "ok")
        if outcome == "launch_error":
            raise FileNotFoundError("mock executable unavailable")
        if outcome == "timeout":
            raise subprocess.TimeoutExpired(argv[0], 5)
        if outcome == "interrupt":
            raise KeyboardInterrupt("interrupted while waiting for pg_ctl")
        rc = 0 if outcome == "ok" else 1
        return subprocess.CompletedProcess(argv, rc, stdout=b"", stderr=b"")

    return calls, fake_run


class FixtureTestBase(unittest.TestCase):
    def enter_fixture(self, opts, extra_patches=()):
        self.bindir = make_bin_dir(self)
        calls, fake_run = build_fake_run(opts)
        patchers = [
            mock.patch("subprocess.run", fake_run),
            *extra_patches,
        ]
        for p in patchers:
            p.start()
            self.addCleanup(p.stop)
        self.calls = calls
        return fx.PgFixture(str(self.bindir))

    def verbs(self):
        out = []
        for argv, _kw in self.calls:
            exe = Path(argv[0]).stem.lower()
            out.append(exe + (":" + argv[-1] if exe == "pg_ctl" else ""))
        return out


class LifecycleTests(FixtureTestBase):
    def test_happy_path_workspace_removed(self):
        pg = self.enter_fixture({})
        with pg:
            self.assertTrue(pg.workspace.is_dir())
            workspace = pg.workspace
        self.assertFalse(workspace.exists(), "workspace should be removed after confirmed stop")
        self.assertIn("pg_ctl:stop", self.verbs())

    def test_stop_unconfirmed_keeps_data_reports_and_strips_dsn(self):
        pg = self.enter_fixture({"stop": "fail", "stop_removes_pid": False})
        workspace = None
        with self.assertRaises(fx.FixtureError) as cm:
            with pg:
                workspace = pg.workspace
        self.assertTrue((workspace / "data").is_dir(),
                        "data dir must be kept when stop is unconfirmed")
        self.assertFalse((workspace / "pg.url").exists(),
                         "DSN file must be stripped even when the data dir is kept")
        self.assertNotIn("postgresql://", str(cm.exception),
                         "error must not echo credentials or URLs")
        shutil.rmtree(workspace, ignore_errors=True)

    def test_original_exception_preserved_with_cleanup_diagnostic(self):
        pg = self.enter_fixture({"stop": "fail", "stop_removes_pid": False})
        workspace = None
        with self.assertRaises(ValueError) as cm:
            with pg:
                workspace = pg.workspace
                raise ValueError("boom")
        self.assertEqual(str(cm.exception), "boom")
        notes = getattr(cm.exception, "__notes__", [])
        self.assertTrue(any("stop" in n.lower() or "clean" in n.lower() for n in notes),
                        f"expected cleanup diagnostic note on original exception, got {notes!r}")
        self.assertTrue((workspace / "data").is_dir())
        shutil.rmtree(workspace, ignore_errors=True)

    def test_stop_launch_failure_preserves_original_error_and_unknown(self):
        pg = self.enter_fixture({"stop": "launch_error", "stop_removes_pid": False})
        with self.assertRaisesRegex(ValueError, "original failure"):
            with pg:
                raise ValueError("original failure")
        self.assertFalse(pg.stop_confirmed())
        self.assertTrue((pg.workspace / "data").is_dir())
        self.assertFalse(pg.url_file.exists())

    def test_interrupted_stop_preserves_interrupt_and_latches_unknown(self):
        pg = self.enter_fixture({"stop": "interrupt"})
        with self.assertRaisesRegex(KeyboardInterrupt, "interrupted while waiting") as cm:
            with pg:
                self.addCleanup(shutil.rmtree, pg.workspace, ignore_errors=True)
                (pg.workspace / "pwfile").write_text("leftover test password", encoding="ascii")
        self.assertFalse(pg.url_file.exists(), "interrupted stop must strip the DSN file")
        self.assertFalse((pg.workspace / "pwfile").exists())
        self.assertTrue((pg.workspace / "data").is_dir())
        diagnostic = " ".join(cm.exception.__notes__)
        self.assertIn("stop was not confirmed", diagnostic)
        self.assertNotIn(pg.url, diagnostic)
        self.assertFalse(pg.stop_confirmed(), "absence of the PID file is not stop evidence")
        with self.assertRaisesRegex(fx.FixtureError, "stop was (?:not|never) confirmed"):
            pg.__exit__(None, None, None)
        self.assertTrue((pg.workspace / "data").is_dir())
        self.assertEqual(self.verbs().count("pg_ctl:stop"), 1)

    def test_failed_start_still_attempts_stop(self):
        # pg_ctl start reports failure but the postmaster actually came up:
        # the fixture must be conservative and still try to stop it.
        pg = self.enter_fixture({"start": "fail", "start_creates_pid": True})
        with self.assertRaises(fx.FixtureError):
            with pg:
                pass
        self.assertIn("pg_ctl:stop", self.verbs(),
                      "a start attempt with unknown outcome must still be followed by a stop attempt")

    def test_start_timeout_unconfirmed_stop_keeps_data(self):
        pg = self.enter_fixture({"start": "timeout", "start_creates_pid": True,
                                 "stop": "fail", "stop_removes_pid": False})
        workspace = None
        with self.assertRaises(fx.FixtureError):
            with pg:
                pass
        # locate the workspace that was created (parent of any data dir we know)
        for argv, _kw in self.calls:
            if "-D" in argv:
                workspace = Path(argv[argv.index("-D") + 1]).parent
                break
        self.assertIsNotNone(workspace)
        self.assertTrue((workspace / "data").is_dir(),
                        "data dir must be kept when neither start nor stop outcome is confirmed")
        shutil.rmtree(workspace, ignore_errors=True)

    def test_initdb_failure_before_start_deletes_workspace(self):
        # Nothing was ever started, so deletion cannot corrupt a live postmaster.
        pg = self.enter_fixture({"initdb": "fail"})
        with self.assertRaises(fx.FixtureError):
            with pg:
                pass
        for argv, _kw in self.calls:
            if "-D" in argv:
                workspace = Path(argv[argv.index("-D") + 1]).parent
                break
        self.assertFalse(workspace.exists(),
                         "workspace should be removed when no start was ever attempted")
        self.assertNotIn("pg_ctl:stop", self.verbs(),
                         "no stop needed when start was never attempted")


class HygieneTests(FixtureTestBase):
    def test_stderr_not_echoed_in_errors(self):
        secret = "SECRET-PG-PASSWORD-xyz"
        _, fake_run = build_fake_run({"initdb": "fail"})

        def noisy_run(argv, **kwargs):
            proc = fake_run(argv, **kwargs)
            if isinstance(proc, subprocess.CompletedProcess) and proc.returncode != 0:
                proc.stderr = ("leaked " + secret).encode()
            return proc

        self.bindir = make_bin_dir(self)
        with mock.patch("subprocess.run", noisy_run):
            pg = fx.PgFixture(str(self.bindir))
            with self.assertRaises(fx.FixtureError) as cm:
                with pg:
                    pass
        self.assertNotIn(secret, str(cm.exception),
                         "subprocess stderr must not be echoed into fixture errors")

    def test_ambient_pg_environment_not_inherited(self):
        pg = self.enter_fixture({})
        env = dict(os.environ)
        env["PGHOST"] = "evil.example.invalid"
        env["PGPORT"] = "1"
        env["PGDATA"] = "C:/evil"
        with mock.patch.dict(os.environ, env, clear=True):
            with pg:
                pass
        for argv, kwargs in self.calls:
            child_env = kwargs.get("env")
            self.assertIsNotNone(child_env, "fixture must pass an explicit sanitized env")
            leaked = [k for k in child_env if k.upper().startswith("PG")]
            self.assertEqual(leaked, [], f"ambient PG* variables leaked into child env: {leaked}")

    def test_rmtree_failure_reports_workspace_and_strips_credentials(self):
        pg = self.enter_fixture({})
        # Stop confirmed, but bulk removal does nothing. Individual files can
        # still be removed (e.g. another file in the workspace is locked).
        real_rmtree = shutil.rmtree

        def ineffective_rmtree(path, **kwargs):
            self.assertFalse((path / "data" / "postmaster.pid").exists(),
                             "bulk removal must wait for confirmed stop")

        with mock.patch.object(fx.shutil, "rmtree", side_effect=ineffective_rmtree) as rmtree:
            with self.assertRaisesRegex(fx.FixtureError, "workspace removal incomplete") as cm:
                with pg:
                    self.addCleanup(real_rmtree, pg.workspace, ignore_errors=True)
                    (pg.workspace / "pwfile").write_text("leftover test password", encoding="ascii")
        rmtree.assert_called_once()
        self.assertTrue(pg.workspace.is_dir())
        self.assertIn(str(pg.workspace), str(cm.exception))
        self.assertFalse(pg.url_file.exists(), "bulk removal failure must not leave the DSN file")
        self.assertFalse((pg.workspace / "pwfile").exists())

    def test_rmtree_error_or_interrupt_still_strips_credentials(self):
        for removal_error, expected in ((PermissionError(), fx.FixtureError),
                                        (KeyboardInterrupt(), KeyboardInterrupt)):
            with self.subTest(removal_error=type(removal_error).__name__):
                pg = self.enter_fixture({})
                real_rmtree = shutil.rmtree
                with mock.patch.object(fx.shutil, "rmtree", side_effect=removal_error):
                    with self.assertRaises(expected) as cm:
                        with pg:
                            self.addCleanup(real_rmtree, pg.workspace, ignore_errors=True)
                self.assertFalse(pg.url_file.exists())
                self.assertTrue(pg.workspace.is_dir())
                if expected is KeyboardInterrupt:
                    self.assertIs(cm.exception, removal_error)
                    diagnostic = " ".join(cm.exception.__notes__)
                else:
                    diagnostic = str(cm.exception)
                self.assertIn("workspace removal incomplete", diagnostic)
                self.assertIn(str(pg.workspace), diagnostic)
                self.assertNotIn(pg.url, diagnostic)

    def test_rmtree_failure_with_unreadable_workspace_still_strips_credentials(self):
        pg = self.enter_fixture({})
        def deny_workspace_probe(probe):
            def probe_path(path, **kwargs):
                if path == pg.workspace:
                    raise PermissionError()
                return probe(path, **kwargs)
            return probe_path

        pg.__enter__()
        self.addCleanup(shutil.rmtree, pg.workspace, ignore_errors=True)
        with (mock.patch.object(fx.shutil, "rmtree", lambda *a, **k: None),
              mock.patch.object(Path, "exists", deny_workspace_probe(Path.exists)),
              mock.patch.object(Path, "lstat", deny_workspace_probe(Path.lstat))):
            with self.assertRaisesRegex(fx.FixtureError, "workspace removal incomplete"):
                pg.__exit__(None, None, None)
        self.assertFalse(pg.url_file.exists())
        self.assertTrue(pg.workspace.is_dir())


class ReviewFindingTests(FixtureTestBase):
    """Regression tests for the independent review round (S-25 fixture).

    Each test discriminates a specific failure mode the review identified;
    they must fail on naive implementations and pass on the corrected one.
    """

    def test_subprocess_stdin_is_devnull(self):
        # Without DEVNULL stdin the child inherits the pytest/driver console
        # stdin — pg_ctl and initdb can block reading from it.
        pg = self.enter_fixture({})
        with pg:
            pass
        for argv, kwargs in self.calls:
            self.assertIs(kwargs.get("stdin"), subprocess.DEVNULL,
                          f"stdin must be DEVNULL for {argv[0]}, got {kwargs.get('stdin')!r}")

    def test_subprocess_does_not_wait_for_inherited_output_pipes(self):
        # A postmaster can outlive pg_ctl and retain its inherited handles.
        pg = self.enter_fixture({})
        with pg:
            pass
        for _, kwargs in self.calls:
            self.assertEqual(kwargs.get("stdout"), subprocess.DEVNULL)
            self.assertEqual(kwargs.get("stderr"), subprocess.DEVNULL)

    def test_no_bare_tcp_readiness_probe(self):
        # A bare TCP connect to the port proves nothing: it matches whatever
        # process happens to listen there, not necessarily our postmaster.
        # The fixture must not even define such a probe anymore; readiness
        # comes from pg_ctl -w start's controlled result plus the private
        # postmaster.pid contents (verified by the reject/allow tests below).
        self.assertFalse(hasattr(fx, "_wait_ready"),
                         "the bare-TCP readiness probe must be removed, not shimmed")
        # No raw socket connect may happen anywhere in the enter path either:
        pg = self.enter_fixture({})
        with mock.patch.object(fx.socket, "create_connection",
                               side_effect=AssertionError("bare TCP probe used")) as conn:
            with pg:
                pass
        conn.assert_not_called()

    def test_pidfile_wrong_port_rejects_ready(self):
        # pid file exists but records a DIFFERENT port: this is not proof our
        # postmaster is serving the fixture's port.
        pg = self.enter_fixture({"start_pid_port": "1"})
        with self.assertRaises(fx.FixtureError) as cm:
            with pg:
                pass
        self.assertNotIn("postgresql://", str(cm.exception))

    def test_pidfile_wrong_datadir_rejects_ready(self):
        pg = self.enter_fixture({"start_pid_datadir": "C:/someone/elses/data"})
        with self.assertRaises(fx.FixtureError):
            with pg:
                pass

    def test_pidfile_not_ready_status_rejects_ready(self):
        pg = self.enter_fixture({"start_pid_status": "starting"})
        with self.assertRaises(fx.FixtureError):
            with pg:
                pass

    def test_pidfile_ready_allows_enter(self):
        pg = self.enter_fixture({})
        with pg:
            self.assertIsNotNone(pg.url)

    def test_second_exit_never_infers_stop_from_missing_pidfile(self):
        # Critical state-machine boundary: pg_ctl start timed out (or failed)
        # and the postmaster never even wrote its pid file. pid-file absence
        # then means "never confirmed started", NOT "confirmed stopped".
        # A second cleanup pass must NOT treat the missing file as evidence
        # of a clean stop and must never delete the workspace on that guess.
        pg = self.enter_fixture({"start": "timeout", "start_creates_pid": False,
                                 "stop": "fail", "stop_removes_pid": False})
        workspace = None
        with self.assertRaises(fx.FixtureError):
            with pg:
                pass
        for argv, _kw in self.calls:
            if "-D" in argv:
                workspace = Path(argv[argv.index("-D") + 1]).parent
                break
        self.assertIsNotNone(workspace)
        self.assertTrue(workspace.exists(),
                        "first pass must keep the workspace (stop unconfirmed)")
        # Second cleanup pass: pid file was never written at all. The fixture
        # must preserve the unknown state — sticky unknown, no inference.
        try:
            pg.__exit__(None, None, None)
        except fx.FixtureError:
            pass
        self.assertTrue(workspace.exists(),
                        "second pass must never infer 'stopped' from a pid file "
                        "that was never written; workspace must be preserved")
        shutil.rmtree(workspace, ignore_errors=True)

    def test_stop_mock_without_pid_returns_nonzero(self):
        # Harness honesty check: pg_ctl stop against a cluster with no pid
        # file is a failure in reality (pg_ctl: PID file ... does not exist),
        # not a success. The mock must mirror that or tests prove nothing.
        calls, fake_run = build_fake_run({"stop_creates_pid": False})
        tmp = Path(tempfile.mkdtemp(prefix="fxtest-mockcheck-"))
        self.addCleanup(lambda: shutil.rmtree(tmp, ignore_errors=True))
        data = tmp / "data"
        data.mkdir()
        proc = fake_run(["pg_ctl", "-D", str(data), "stop"])
        self.assertNotEqual(proc.returncode, 0,
                            "mock must return non-zero for stop when no pid file exists")

    def test_double_exit_does_not_delete_after_unconfirmed_stop(self):
        # State regression: after an unconfirmed stop, _started flips to False.
        # A second __exit__ (e.g. driver retries cleanup, or __enter__ failure
        # path plus with-exit) must NOT treat "never started" as "safe to delete".
        pg = self.enter_fixture({"stop": "fail", "stop_removes_pid": False})
        workspace = None
        with self.assertRaises(fx.FixtureError):
            with pg:
                workspace = pg.workspace
        self.assertTrue((workspace / "data").is_dir())
        # Second cleanup pass: must keep the data dir, must NOT raise-stop-again
        # semantics beyond reporting, and crucially must not delete anything.
        try:
            pg.__exit__(None, None, None)
        except fx.FixtureError:
            pass  # reporting again is acceptable
        self.assertTrue((workspace / "data").is_dir(),
                        "second cleanup pass must not delete data whose stop was never confirmed")
        shutil.rmtree(workspace, ignore_errors=True)

    def test_credential_strip_failure_not_silent(self):
        # If stripping the DSN file fails (e.g. locked file), that failure must
        # surface — a leftover credential file is a secret leak.
        pg = self.enter_fixture({"stop": "fail", "stop_removes_pid": False})
        workspace = None
        real_unlink = Path.unlink

        def failing_unlink(self_path, *a, **k):
            if self_path.name == "pg.url":
                raise OSError("simulated lock")
            return real_unlink(self_path, *a, **k)

        with mock.patch.object(Path, "unlink", failing_unlink):
            with self.assertRaises(fx.FixtureError) as cm:
                with pg:
                    workspace = pg.workspace
        self.assertIn("credential", str(cm.exception).lower(),
                      "credential strip failure must be reported, not silently swallowed")
        if workspace is not None:
            shutil.rmtree(workspace, ignore_errors=True)

    def test_credential_strip_failure_note_on_original_exception(self):
        pg = self.enter_fixture({"stop": "fail", "stop_removes_pid": False})
        workspace = None
        real_unlink = Path.unlink

        def failing_unlink(self_path, *a, **k):
            if self_path.name == "pg.url":
                raise OSError("simulated lock")
            return real_unlink(self_path, *a, **k)

        with mock.patch.object(Path, "unlink", failing_unlink):
            with self.assertRaises(ValueError) as cm:
                with pg:
                    workspace = pg.workspace
                    raise ValueError("body error")
        notes = getattr(cm.exception, "__notes__", [])
        self.assertTrue(any("credential" in n.lower() for n in notes),
                        f"credential strip failure must appear in notes, got {notes!r}")
        if workspace is not None:
            shutil.rmtree(workspace, ignore_errors=True)


if __name__ == "__main__":
    unittest.main()
