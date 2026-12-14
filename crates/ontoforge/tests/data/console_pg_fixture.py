"""Test-only disposable PostgreSQL cluster fixture (stdlib only).

Starts one throwaway PostgreSQL cluster per ``PgFixture``, from the binaries
the caller passes, and removes it on exit. ``console_login_production.py`` in
this directory uses it for ``--parity <bin>`` (S-25) and ``--rotation-pg <bin>``
(P-11); ``test_console_pg_fixture.py`` holds its own tests.

- Each ``PgFixture`` creates its own cluster: ``initdb`` into a private
  temporary workspace, then ``pg_ctl start`` on one free IPv4 loopback port.
  On exit it stops that cluster and removes the workspace.
- It does not check the server version: the ``initdb``, ``pg_ctl`` and
  ``postgres`` in the given directory are used as they are.

Design contract (fixed before implementation, do not loosen post hoc):

- The caller explicitly passes the absolute path of an already-cached
  PostgreSQL binary directory (the one containing ``initdb``/``pg_ctl``).
  Nothing is downloaded; nothing is read from ambient environment DSNs.
- Preflight verifies the directory and required executables BEFORE any
  cluster work. Missing pieces fail loudly with a precise boundary.
- Each run gets one unique temporary workspace (initdb dir, socket-free,
  no shared state), one free IPv4 loopback port, and one freshly generated
  random password. The password and the connection URL exist only inside
  files inside the workspace — never in command lines, environment, or
  logs/diagnostics.
- initdb, server start, readiness probing and stop are all individually
  time-bounded. Teardown (``__exit__``, which ``__enter__`` also calls when
  entering fails) stops THIS cluster first, waits for confirmation, then
  removes this fixture's own files. If the stop is not confirmed the data
  directory is deliberately left in place (a leaked temp dir is recoverable;
  deleting the data dir of a still running postmaster is corruption). No PID
  outside the one postmaster.pid file this fixture itself created is ever
  signaled.
- IPv4 loopback only: listen_addresses is pinned to 127.0.0.1.

Usage, as the driver does it. The driver gives the Rust test process the
PATH of ``pg.url_file`` (``ONTOFORGE_LOGIN_FIXTURE_PG_URL_FILE``), never the
URL:

    from console_pg_fixture import PgFixture
    with PgFixture(r"C:\\path\\to\\cached\\pgsql\\bin") as pg:
        url = pg.url            # postgresql://postgres:***@127.0.0.1:PORT/postgres
        dsn_file = pg.url_file  # Path to the file the Host config will point at
        ...

The fixture never connects to or depends on any pre-existing database.
"""

from contextlib import AbstractContextManager
import os
from pathlib import Path
import secrets
import shutil
import socket
import string
import subprocess

LOOPBACK = "127.0.0.1"
# All four subprocess phases are individually bounded. initdb is slowest on
# a cold cache; the rest are fast operations on a tiny loopback cluster.
INITDB_TIMEOUT = 120.0
START_TIMEOUT = 60.0
STOP_TIMEOUT = 30.0
PASSWORD_ALPHABET = string.ascii_letters + string.digits


class FixtureError(RuntimeError):
    """A preflight or lifecycle failure of the disposable cluster."""


def _exe(binary_dir, name):
    suffix = ".exe" if os.name == "nt" else ""
    return Path(binary_dir) / (name + suffix)


def _check_preflight(binary_dir):
    directory = Path(binary_dir)
    if not directory.is_absolute():
        raise FixtureError(f"binary dir must be absolute: {binary_dir!r}")
    if not directory.is_dir():
        raise FixtureError(f"binary dir does not exist: {directory}")
    missing = [name for name in ("initdb", "pg_ctl", "postgres")
               if not _exe(directory, name).is_file()]
    if missing:
        raise FixtureError(
            f"binary dir {directory} is missing required executables: {', '.join(missing)}")
    return directory


def _sanitized_env():
    """Child environment with ambient PG* variables stripped.

    libpq and several PostgreSQL tools silently change behavior based on
    PGHOST/PGPORT/PGDATA/PGUSER/... inherited from the test host. The fixture
    pins everything it needs explicitly, so these must never leak through.
    """
    return {k: v for k, v in os.environ.items() if not k.upper().startswith("PG")}


def _run_bounded(argv, timeout, cwd, stdin=None):
    """Run a fixture-owned command.

    The child environment is explicitly sanitized (no ambient PG* variables).
    Output goes to DEVNULL, not a pipe that the server started by pg_ctl
    could inherit and keep open. PostgreSQL writes its own private log via
    pg_ctl -l. The fixture never puts passwords or URLs in argv."""
    try:
        proc = subprocess.run(
            argv, cwd=cwd, stdin=stdin if stdin is not None else subprocess.DEVNULL,
            env=_sanitized_env(),
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            timeout=timeout,
        )
    except subprocess.TimeoutExpired:
        raise FixtureError(f"command timed out after {timeout}s: {argv[0]}") from None
    if proc.returncode != 0:
        raise FixtureError(f"command failed ({proc.returncode}): {argv[0]}")
    return proc


def _free_loopback_port():
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as probe:
        probe.bind((LOOPBACK, 0))
        return probe.getsockname()[1]


def _read_postmaster_pid_record(pid_file):
    """Parse the postmaster.pid record written by THIS fixture's own cluster.

    Returns a dict with the fields we verify, or raises FixtureError when the
    file is missing or malformed. The pid file format is stable across
    supported PostgreSQL versions: one field per line, in order
    pid / data dir / start time / port / socket dir / listen addr / shmem /
    status. We never trust the pid itself and never signal it."""
    try:
        lines = pid_file.read_text(encoding="ascii", errors="replace").splitlines()
    except OSError:
        raise FixtureError(f"postmaster.pid missing or unreadable: {pid_file}") from None
    if len(lines) < 8:
        raise FixtureError(f"postmaster.pid malformed (too few lines): {pid_file}")
    return {
        "data_dir": lines[1].strip(),
        "port": lines[3].strip(),
        "status": lines[7].strip().lower(),
    }


def _verify_ready(data_dir, port):
    """Readiness evidence WITHOUT any network probe.

    Rationale (independent review): a bare TCP connect to the port only proves
    SOMETHING listens there — never that it is our postmaster. Instead we rely
    on two controlled facts:
      1. ``pg_ctl -w start`` already returned success, which means pg_ctl
         itself waited for the postmaster to report ready (PM_STATUS_READY in
         the pid file) — that is the authoritative handshake;
      2. the postmaster.pid record inside OUR private data directory names
         OUR data directory and OUR pinned port with status ``ready``, tying
         the handshake to this specific cluster rather than any other process.
    Anything short of that is an explicit failure, never an assumption."""
    record = _read_postmaster_pid_record(data_dir / "postmaster.pid")
    expected_dir = str(data_dir)
    # The pid file records the data dir as passed on the command line; compare
    # normalized so path-separator/case differences on Windows do not matter.
    norm = lambda p: os.path.normcase(os.path.normpath(p))
    if norm(record["data_dir"]) != norm(expected_dir):
        raise FixtureError(
            "postmaster.pid records a different data directory; "
            "refusing to claim readiness for a cluster we cannot attribute")
    if record["port"] != str(port):
        raise FixtureError(
            "postmaster.pid records a different port than the pinned one; "
            "refusing to claim readiness for a cluster we cannot attribute")
    if record["status"] != "ready":
        raise FixtureError(
            f"postmaster.pid status is {record['status']!r}, not 'ready'; "
            "the cluster never confirmed readiness")




class PgFixture(AbstractContextManager):
    """One disposable, loopback-only PostgreSQL cluster owned by the test driver."""

    def __init__(self, binary_dir):
        self.bin_dir = _check_preflight(binary_dir)
        self.workspace = None
        self.url = None
        self.url_file = None
        self._data_dir = None
        self._log_file = None
        self._started = False
        # Cleanup outcome memory: once a stop is NOT confirmed, this latch stays
        # set forever. __exit__ flipping _started to False must never regress
        # the state machine back into "nothing was ever started, safe to
        # delete" — the unknown state is sticky and never re-inferred.
        self._stop_unconfirmed = False

    def __enter__(self):
        try:
            return self._enter_impl()
        except BaseException as exc:
            # __enter__ raising means the with-body never runs and Python will
            # NOT call __exit__ — teardown is our own responsibility here.
            try:
                self.__exit__(type(exc), exc, exc.__traceback__)
            except FixtureError as cleanup:
                try:
                    exc.add_note(f"fixture cleanup: {cleanup}")
                except AttributeError:  # pragma: no cover - pre-3.11 guard
                    pass
            raise

    def _enter_impl(self):
        import tempfile
        self.workspace = Path(tempfile.mkdtemp(prefix="ontoforge-pg-fixture-"))
        self._data_dir = self.workspace / "data"
        self._log_file = self.workspace / "postgres.log"
        port = _free_loopback_port()
        password = "".join(secrets.choice(PASSWORD_ALPHABET) for _ in range(32))

        # Credentials exist only as files inside the private workspace.
        pwfile = self.workspace / "pwfile"
        pwfile.write_text(password + "\n", encoding="ascii")
        try:
            _run_bounded(
                [str(_exe(self.bin_dir, "initdb")),
                 "-D", str(self._data_dir),
                 "-U", "postgres", "--no-sync",
                 "--auth-local=scram-sha-256", "--auth-host=scram-sha-256",
                 "--pwfile", str(pwfile)],
                INITDB_TIMEOUT, cwd=self.workspace)
        finally:
            pwfile.unlink(missing_ok=True)

        # Loopback-only listener; port and address pinned, no unix socket needed.
        # The start ATTEMPT is recorded before the command runs: pg_ctl start
        # can report failure (or be killed by our own timeout) while the
        # postmaster actually came up. Once attempted, the outcome is unknown,
        # so teardown must conservatively try to stop and must not delete the
        # data directory unless the stop is confirmed.
        self._started = True
        _run_bounded(
            [str(_exe(self.bin_dir, "pg_ctl")),
             "-D", str(self._data_dir),
             "-l", str(self._log_file),
             "-w", "-t", str(int(START_TIMEOUT)),
             "-o", f"-h {LOOPBACK} -p {port} -c listen_addresses={LOOPBACK}",
             "start"],
            START_TIMEOUT + 15, cwd=self.workspace)
        # pg_ctl -w start returning success IS the controlled readiness
        # handshake; the pid-record cross-check ties it to THIS cluster.
        # No bare TCP probe: a port match alone proves nothing about which
        # process accepted the connection.
        _verify_ready(self._data_dir, port)

        self.url = f"postgresql://postgres:{password}@{LOOPBACK}:{port}/postgres"
        self.url_file = self.workspace / "pg.url"
        self.url_file.write_text(self.url, encoding="ascii")
        return self

    def stop_confirmed(self):
        """Stop this fixture's own cluster; True only when the postmaster is down."""
        if self._stop_unconfirmed:
            return False
        if not self._started or self._data_dir is None:
            return True
        try:
            _run_bounded(
                [str(_exe(self.bin_dir, "pg_ctl")),
                 "-D", str(self._data_dir),
                 "-w", "-t", str(int(STOP_TIMEOUT)),
                 "-m", "fast", "stop"],
                STOP_TIMEOUT + 15, cwd=self.workspace)
        except (FixtureError, OSError):
            return False
        # pg_ctl -w already waits for the postmaster to exit; the pid file
        # removal is the confirmation that THIS cluster (not anything else)
        # has stopped. We never signal any PID ourselves.
        return not (self._data_dir / "postmaster.pid").exists()

    def _strip_sensitive_files(self):
        """Remove the DSN/password material even when the data dir must be kept.

        The data directory of a possibly-live postmaster is never touched; the
        connection URL file and any leftover password file live outside it and
        are worthless to keep (the random password dies with the fixture), so
        they are always deleted when the cluster cannot be reused.

        Returns a list of human-readable failure descriptions. A failed strip
        is a credential leak and must NEVER pass silently."""
        failures = []
        for path in (self.url_file,
                     self.workspace / "pwfile" if self.workspace is not None else None):
            if path is None:
                continue
            try:
                path.unlink(missing_ok=True)
                path.lstat()
            except FileNotFoundError:
                pass
            except OSError as err:
                failures.append(
                    f"credential strip failed for {path.name}: {err.__class__.__name__}")
            else:
                failures.append(
                    f"credential strip incomplete for {path.name}: file still present")
        return failures

    def __exit__(self, exc_type, exc, tb):
        stopped = False
        try:
            stopped = self.stop_confirmed()
            if stopped:
                self._started = False
                if self.workspace is None:
                    return False
                # Only delete after confirming stop. Verify absence rather
                # than treating an unreadable directory as already removed.
                try:
                    shutil.rmtree(self.workspace, ignore_errors=True)
                    self.workspace.lstat()
                except FileNotFoundError:
                    return False
                except OSError:
                    pass
        except KeyboardInterrupt as interrupt:
            self._report_cleanup_failure(stopped, interrupt)
            raise
        self._report_cleanup_failure(stopped, exc)
        return False

    def _report_cleanup_failure(self, stopped, exc):
        if stopped:
            message = f"workspace removal incomplete: {self.workspace}"
        else:
            # Latch before cleanup so repeated exit cannot infer a stop from
            # a missing PID file or a cleared start flag. Leave data in place.
            self._stop_unconfirmed = True
            self._started = False
            message = (
                "cluster stop was not confirmed; data directory deliberately "
                f"left in place for manual cleanup: {self._data_dir}")
        message = "; ".join([message, *self._strip_sensitive_files()])
        if exc is None:
            raise FixtureError(message)
        # Diagnose cleanup without masking the exception being propagated.
        try:
            exc.add_note(f"fixture cleanup: {message}")
        except AttributeError:  # pragma: no cover - pre-3.11 guard
            pass
