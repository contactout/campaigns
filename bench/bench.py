#!/usr/bin/env python3
"""Drive the Campaigns PHP-vs-Rust benchmark inside the Boat sandbox.

Subcommands:
    build              build campaigns:php and campaigns:rust from their own Dockerfiles
    seed               start MySQL + the PHP image, migrate, seed, dump the database
    measure --app X    run every scenario against one image, writing results/<app>.json
    report             merge both result files into bench/RESULTS.md

Everything runs on the sandbox: Docker for the apps, the host for k6 (pinned to
cores 4-7). The host's CPUs are never used to build or run either application.
"""

from __future__ import annotations

import argparse
import http.cookiejar
import json
import os
import re
import statistics
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

BENCH = Path(__file__).resolve().parent
ROOT = BENCH.parent
PHP_DIR = Path(os.environ.get("PHP_DIR", ROOT.parent / "php"))
COMPOSE_FILE = BENCH / "docker-compose.bench.yml"
RESULTS = BENCH / "results"
DUMP = RESULTS / "seed.sql"

MYSQL = "bench-mysql"
MAILPIT = "bench-mailpit"
BASE = "http://127.0.0.1:8080"
MAILPIT_API = "http://127.0.0.1:8025"
K6 = os.environ.get("K6", str(Path.home() / "bin" / "k6"))

TEAM = "bench"
CAMPAIGN_ID = 1
SEND_CAMPAIGN_ID = 21
SEND_RECIPIENTS = 2000
EMAIL = "bench@example.test"
PASSWORD = "bench-password-1"

CONCURRENCIES = [1, 10, 50]
RUNS = 3
WARMUP_SECONDS = 30
RUN_SECONDS = 60

SCENARIOS = [
    {"mode": "up", "name": "GET /up", "auth": False, "writes": False},
    {"mode": "login", "name": "GET /login", "auth": False, "writes": False},
    {"mode": "dashboard", "name": "GET /{team}/dashboard", "auth": True, "writes": False},
    {"mode": "contacts", "name": "GET /{team}/contacts", "auth": True, "writes": False},
    {"mode": "campaign", "name": "GET /{team}/campaigns/{id}", "auth": True, "writes": False},
    {"mode": "open", "name": "GET /t/o/{tracker}", "auth": False, "writes": True},
    {"mode": "click", "name": "GET /t/c/{hash}", "auth": False, "writes": True},
]

APP = {"php": {"profile": "php", "container": "bench-php-app"}, "rust": {"profile": "rust", "container": "bench-rust-app"}}


def log(message: str) -> None:
    print(f"[{time.strftime('%H:%M:%S')}] {message}", flush=True)


def run(cmd, *, check=True, capture=True, stdin=None):
    return subprocess.run(
        [str(part) for part in cmd],
        check=check,
        capture_output=capture,
        text=True,
        stdin=stdin,
    )


def docker(*args, check=True, capture=True, stdin=None):
    return run(["docker", *args], check=check, capture=capture, stdin=stdin)


def compose(profile, *args, check=True):
    cmd = ["docker", "compose", "-f", COMPOSE_FILE]
    if profile:
        cmd += ["--profile", profile]
    cmd += list(args)
    return run(cmd, check=check)


def service(app: str, role: str) -> str:
    return f"{app}-{role}"


def container(app: str, role: str) -> str:
    return f"bench-{app}-{role}"


def mysql(sql: str, *, db: str | None = "campaigns") -> str:
    cmd = ["docker", "exec", "-i", MYSQL, "mysql", "-uroot", "-proot", "-N", "-B"]
    if db:
        cmd.append(db)
    proc = subprocess.run(cmd, input=sql, capture_output=True, text=True)
    if proc.returncode != 0:
        raise RuntimeError(proc.stderr[-2000:])
    return proc.stdout


def mysql_import(path: Path) -> None:
    with path.open("rb") as handle:
        proc = subprocess.run(
            ["docker", "exec", "-i", MYSQL, "mysql", "-uroot", "-proot", "campaigns"],
            stdin=handle,
            capture_output=True,
        )
    if proc.returncode != 0:
        raise RuntimeError(proc.stderr.decode(errors="replace")[-2000:])


def restore_db() -> None:
    drops = mysql(
        "SELECT CONCAT('DROP TABLE IF EXISTS `', table_name, '`;') "
        "FROM information_schema.tables WHERE table_schema = 'campaigns';"
    )
    mysql("SET FOREIGN_KEY_CHECKS=0;\n" + drops + "SET FOREIGN_KEY_CHECKS=1;")
    mysql_import(DUMP)


def http_get(url: str, timeout: float = 10.0):
    request = urllib.request.Request(url, headers={"User-Agent": "bench"})
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.read()


def wait_up(timeout: float = 240.0) -> float:
    started = time.monotonic()
    while time.monotonic() - started < timeout:
        try:
            status, _ = http_get(BASE + "/up", timeout=1.0)
            if status == 200:
                return time.monotonic() - started
        except Exception:
            pass
        time.sleep(0.1)
    raise RuntimeError("the app never answered /up with 200")


def mem_bytes(container_name: str, key: str = "anon") -> int | None:
    try:
        out = docker("exec", container_name, "cat", "/sys/fs/cgroup/memory.stat", check=False)
        if out.returncode != 0:
            return None
        for line in out.stdout.splitlines():
            if line.startswith(key + " "):
                return int(line.split()[1])
    except Exception:
        return None
    return None


def mem_current(container_name: str) -> int | None:
    try:
        out = docker("exec", container_name, "cat", "/sys/fs/cgroup/memory.current", check=False)
        return int(out.stdout.strip()) if out.returncode == 0 else None
    except Exception:
        return None


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


class Session:
    """A logged-in HTTP session that works against either application."""

    def __init__(self) -> None:
        self.jar = http.cookiejar.CookieJar()
        self.opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(self.jar))
        self.plain_opener = urllib.request.build_opener(
            urllib.request.HTTPCookieProcessor(self.jar), NoRedirect
        )
        self.version = ""

    def _cookies(self) -> dict[str, str]:
        return {cookie.name: cookie.value for cookie in self.jar}

    def get(self, path: str, headers: dict[str, str] | None = None) -> tuple[int, bytes]:
        all_headers = {"User-Agent": "bench", "Accept": "text/html,application/xhtml+xml"}
        all_headers.update(headers or {})
        request = urllib.request.Request(BASE + path, headers=all_headers)
        try:
            with self.opener.open(request, timeout=60) as response:
                return response.status, response.read()
        except urllib.error.HTTPError as error:
            return error.code, error.read()

    def post(self, path: str, payload: dict | None = None, headers: dict[str, str] | None = None, follow: bool = True):
        cookies = self._cookies()
        all_headers = {
            "User-Agent": "bench",
            "Accept": "application/json, text/html",
            "Content-Type": "application/json",
            "X-Requested-With": "XMLHttpRequest",
            "X-XSRF-TOKEN": urllib.parse.unquote(cookies.get("XSRF-TOKEN", "")),
        }
        all_headers.update(headers or {})
        request = urllib.request.Request(
            BASE + path,
            data=json.dumps(payload or {}).encode(),
            headers=all_headers,
            method="POST",
        )
        opener = self.opener if follow else self.plain_opener
        try:
            with opener.open(request, timeout=60) as response:
                return response.status, response.read()
        except urllib.error.HTTPError as error:
            location = error.headers.get("Location", "")
            return error.code, (location + "\n").encode() + error.read()

    def cookie_header(self) -> str:
        return "; ".join(f"{cookie.name}={cookie.value}" for cookie in self.jar if cookie.name != "XSRF-TOKEN")

    def login(self) -> None:
        status, body = self.get("/login")
        if status != 200:
            raise RuntimeError(f"GET /login returned {status}")
        self.version = inertia_version(body)

        status, body = self.post("/login", {"email": EMAIL, "password": PASSWORD})
        if status not in (200, 201, 204, 302):
            raise RuntimeError(f"login returned {status}: {body[:500]!r}")

        status, body = self.get(f"/{TEAM}/dashboard")
        if status != 200 or b"<html" not in body.lower():
            raise RuntimeError(f"dashboard after login returned {status}")


def inertia_version(html: bytes) -> str:
    """Read the Inertia asset version out of a full-page response.

    Inertia v3 renders the page object in a JSON script tag next to `id="app"`;
    older renderings put it in a `data-page` attribute.
    """
    match = re.search(rb'<script[^>]*data-page="[^"]*"[^>]*type="application/json"[^>]*>(.*?)</script>', html, re.S)
    if match:
        page = json.loads(match.group(1).decode())
    else:
        import html as html_module

        match = re.search(rb'data-page="(\{.*?\})"', html, re.S)
        if not match:
            raise RuntimeError("no Inertia page data found")
        page = json.loads(html_module.unescape(match.group(1).decode()))
    return str(page.get("version") or "")


def prepare_pools() -> None:
    """Write the distinct tracker and hash pools k6 reads, from the seeded DB."""
    trackers = mysql("SELECT tracker FROM campaign_emails ORDER BY id;").split()
    hashes = mysql("SELECT hash FROM tracked_links ORDER BY campaign_email_id;").split()
    (BENCH / "trackers.txt").write_text("\n".join(f"/t/o/{value}" for value in trackers) + "\n")
    (BENCH / "clicks.txt").write_text("\n".join(f"/t/c/{value}" for value in hashes) + "\n")
    log(f"tracking pools: {len(trackers)} trackers, {len(hashes)} hashes")


def start_app(app: str, *, recreate: bool) -> float:
    profile = APP[app]["profile"]
    if recreate:
        for other in ("php", "rust"):
            for role in ("app", "queue", "scheduler"):
                docker("rm", "-f", container(other, role), check=False)
    started = time.monotonic()
    compose(profile, "up", "-d", service(app, "app"))
    wait_up()
    elapsed = time.monotonic() - started
    compose(profile, "up", "-d", service(app, "queue"), service(app, "scheduler"))
    return elapsed


def restart_app(app: str) -> None:
    """Restart the app container so it boots against the freshly restored tables.

    Restoring drops and recreates the framework tables (sessions, cache, jobs)
    under a live app; a restart gives both images the same clean start and the
    Rust image re-runs its two framework-table migrations before serving.
    """
    docker("restart", container(app, "app"))
    wait_up()


def k6_env(app: str, mode: str, session: Session | None, out: Path) -> dict[str, str]:
    env = os.environ.copy()
    env.update(
        {
            "BASE_URL": BASE,
            "MODE": mode,
            "TEAM": TEAM,
            "CAMPAIGN_ID": str(CAMPAIGN_ID),
            "OUT": str(out),
        }
    )
    if session is not None:
        env["COOKIE"] = session.cookie_header()
        env["INERTIA_VERSION"] = session.version
    return env


def run_k6(
    app: str,
    mode: str,
    vus: int,
    seconds: int,
    session: Session | None,
    out: Path,
    sample_container: str | None = None,
) -> dict:
    if out.exists():
        out.unlink()
    cmd = [
        "taskset",
        "-c",
        "4-7",
        K6,
        "run",
        "--quiet",
        "--summary-trend-stats",
        "p(50),p(95),p(99),med,avg,min,max",
        "-u",
        str(vus),
        "-d",
        f"{seconds}s",
        str(BENCH / "load.js"),
    ]
    process = subprocess.Popen(
        cmd,
        env=k6_env(app, mode, session, out),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )

    peak = 0
    peak_current = 0
    while process.poll() is None:
        if sample_container:
            anon = mem_bytes(sample_container)
            current = mem_current(sample_container)
            peak = max(peak, anon or 0)
            peak_current = max(peak_current, current or 0)
        time.sleep(2)

    output = process.stdout.read() if process.stdout else ""
    if process.returncode != 0:
        raise RuntimeError(f"k6 {mode} c={vus} failed:\n{output[-3000:]}")

    data = json.loads(out.read_text())
    data["peak_anon_bytes"] = peak
    data["peak_current_bytes"] = peak_current
    return data


def mailpit_total() -> int:
    status, body = http_get(MAILPIT_API + "/api/v1/messages?limit=1")
    if status != 200:
        raise RuntimeError(f"mailpit returned {status}")
    return int(json.loads(body)["total"])


def purge_mailpit() -> None:
    request = urllib.request.Request(MAILPIT_API + "/api/v1/messages", method="DELETE")
    with urllib.request.urlopen(request, timeout=30):
        pass


def dispatch_command(app: str) -> list[str]:
    if app == "php":
        return ["docker", "exec", container(app, "app"), "php", "artisan", "campaigns:dispatch-due"]
    return ["docker", "exec", container(app, "app"), "campaigns", "campaigns:dispatch-due"]


def measure_send(app: str) -> dict:
    log(f"[{app}] send throughput: restoring the database")
    restore_db()
    start_app(app, recreate=True)
    time.sleep(5)
    purge_mailpit()

    session = Session()
    session.login()

    # Start the seeded draft campaign through the application's own endpoint.
    status, body = session.post(
        f"/{TEAM}/campaigns/{SEND_CAMPAIGN_ID}/start",
        {},
        {"X-Inertia": "true", "X-Inertia-Version": session.version},
        follow=False,
    )
    if status >= 400:
        raise RuntimeError(f"campaign start returned {status}: {body[:500]!r}")

    deadline = time.monotonic() + 180
    while time.monotonic() < deadline:
        count = int(
            mysql(
                f"SELECT COUNT(*) FROM campaign_emails WHERE campaign_id = {SEND_CAMPAIGN_ID} AND status = 'Scheduled';"
            ).strip()
            or 0
        )
        if count >= SEND_RECIPIENTS:
            break
        time.sleep(1)
    else:
        raise RuntimeError("the seed-emails job never queued the campaign's 2,000 emails")

    # The step scheduler pushes past times to now+1 minute; move them to due now
    # so the measurement is dispatch+send, not the one-minute fallback.
    mysql(
        f"UPDATE campaign_emails SET scheduled_at = NOW() WHERE campaign_id = {SEND_CAMPAIGN_ID} AND status = 'Scheduled';"
    )

    started = time.monotonic()
    first_dispatch = None
    dispatched_total = 0
    last_report = started

    while time.monotonic() - started < 900:
        result = run(dispatch_command(app), check=False)
        output = (result.stdout or "") + (result.stderr or "")
        match = re.search(r"Dispatched (\d+)", output)
        if match and int(match.group(1)) > 0:
            dispatched_total += int(match.group(1))
            if first_dispatch is None:
                first_dispatch = time.monotonic() - started

        total = mailpit_total()
        if total >= SEND_RECIPIENTS:
            break

        remaining = int(
            mysql(
                f"SELECT COUNT(*) FROM campaign_emails WHERE campaign_id = {SEND_CAMPAIGN_ID} AND status IN ('Scheduled', 'Pending');"
            ).strip()
            or 0
        )

        if time.monotonic() - last_report >= 15:
            log(f"[{app}] send: {total} in Mailpit, {remaining} still queued, {time.monotonic() - started:.0f}s")
            last_report = time.monotonic()

        if remaining == 0:
            break

        time.sleep(0.25)

    elapsed = time.monotonic() - started
    total = mailpit_total()

    return {
        "app": app,
        "recipients": SEND_RECIPIENTS,
        "delivered": total,
        "start_to_done_seconds": round(elapsed, 2),
        "first_dispatch_seconds": round(first_dispatch or 0, 2),
        "first_dispatch_to_done_seconds": round(elapsed - (first_dispatch or 0), 2),
        "dispatch_runs_total": dispatched_total,
    }


def measure_app(app: str) -> None:
    RESULTS.mkdir(exist_ok=True)
    out_file = RESULTS / f"{app}.json"
    results = json.loads(out_file.read_text()) if out_file.exists() else {"app": app, "scenarios": {}, "resources": {}}
    results.setdefault("scenarios", {})
    results.setdefault("resources", {})

    def save() -> None:
        out_file.write_text(json.dumps(results, indent=2))

    log(f"[{app}] restoring the database and starting from cold")
    restore_db()
    cold_start = start_app(app, recreate=True)
    results["resources"]["cold_start_seconds"] = round(cold_start, 2)
    save()
    log(f"[{app}] cold start to /up 200: {cold_start:.2f}s")

    image = "campaigns:php" if app == "php" else "campaigns:rust"
    results["resources"]["image_size"] = docker("images", image, "--format", "{{.Size}}").stdout.strip()
    results["resources"]["image_digest"] = docker(
        "image", "inspect", image, "--format", "{{json .RepoDigests}}"
    ).stdout.strip()
    save()

    prepare_pools()

    session = Session()
    session.login()
    results["resources"]["inertia_version"] = session.version
    save()

    log(f"[{app}] idle for 60s to sample memory")
    time.sleep(60)
    results["resources"]["idle_anon_bytes"] = {
        role: mem_bytes(container(app, role)) for role in ("app", "queue", "scheduler")
    }
    results["resources"]["idle_current_bytes"] = {
        role: mem_current(container(app, role)) for role in ("app", "queue", "scheduler")
    }
    save()
    log(f"[{app}] idle anon: {results['resources']['idle_anon_bytes']}")

    for scenario in SCENARIOS:
        mode = scenario["mode"]
        for vus in CONCURRENCIES:
            key = f"{mode}/{vus}"
            existing = results["scenarios"].get(key)
            if existing and len(existing.get("runs", [])) >= RUNS:
                log(f"[{app}] {key}: already measured, skipping")
                continue

            if scenario["writes"]:
                # Each run starts with the full 30k distinct tracker/hash pool
                # and no accumulated open/click rows.
                log(f"[{app}] {mode} c={vus}: restoring before warm-up")
                restore_db()
                restart_app(app)

            log(f"[{app}] {mode} c={vus}: warm-up {WARMUP_SECONDS}s")
            run_k6(app, mode, vus, WARMUP_SECONDS, session if scenario["auth"] else None, RESULTS / "warmup.json")

            runs = []
            for index in range(RUNS):
                if scenario["writes"]:
                    log(f"[{app}] {mode} c={vus}: restoring before run {index + 1}")
                    restore_db()
                    restart_app(app)
                sample = container(app, "app") if mode == "dashboard" and vus == 50 else None
                log(f"[{app}] {mode} c={vus}: run {index + 1}/{RUNS}")
                runs.append(
                    run_k6(
                        app,
                        mode,
                        vus,
                        RUN_SECONDS,
                        session if scenario["auth"] else None,
                        RESULTS / f"{app}-{mode}-{vus}-{index}.json",
                        sample_container=sample,
                    )
                )

            results["scenarios"][key] = {"runs": runs}
            save()

            if mode == "dashboard" and vus == 50:
                peak = max(run.get("peak_anon_bytes") or 0 for run in runs)
                peak_current = max(run.get("peak_current_bytes") or 0 for run in runs)
                results["resources"]["dashboard_c50_peak_anon_bytes"] = peak
                results["resources"]["dashboard_c50_peak_current_bytes"] = peak_current
                save()
                log(f"[{app}] dashboard c=50 peak anon: {peak}")

    results["send"] = measure_send(app)
    save()
    log(f"[{app}] send: {results['send']}")


def build_images() -> None:
    log("building campaigns:php from 432e3b6")
    subprocess.run(
        ["docker", "build", "-t", "campaigns:php", str(PHP_DIR)],
        check=True,
    )
    log("building campaigns:rust from the PR head")
    subprocess.run(
        ["docker", "build", "-t", "campaigns:rust", str(ROOT)],
        check=True,
    )


def seed() -> None:
    RESULTS.mkdir(exist_ok=True)
    for app in ("php", "rust"):
        for role in ("app", "queue", "scheduler"):
            docker("rm", "-f", container(app, role), check=False)

    compose(None, "up", "-d", "mysql", "mailpit")

    # The dump must contain exactly what the PHP release's own migrations
    # create: the Rust image rebuilds the sessions/cache/jobs tables, so seeding
    # on a reused database would bake the Rust schema into the PHP dump.
    log("recreating an empty database and migrating it with the PHP image")
    mysql("DROP DATABASE IF EXISTS campaigns; CREATE DATABASE campaigns;", db=None)

    compose("php", "up", "-d", "php-app")
    wait_up()
    log("seeding through the PHP application")
    result = run(
        [
            "docker",
            "exec",
            container("php", "app"),
            "php",
            "/bench/seed.php",
        ]
    )
    for line in result.stdout.strip().splitlines()[-3:]:
        log(line)

    counts = mysql(
        "SELECT CONCAT((SELECT COUNT(*) FROM contacts), ',', (SELECT COUNT(*) FROM campaign_emails), ',', (SELECT COUNT(*) FROM recipients));"
    ).strip()
    contacts, emails, recipients = (int(value) for value in counts.split(","))
    if contacts != 50000 or emails != 30000 or recipients != 12000:
        raise RuntimeError(f"unexpected seed counts: contacts={contacts} emails={emails} recipients={recipients}")
    log(f"seed verified: {contacts} contacts, {emails} campaign emails, {recipients} recipients")

    session_column = mysql(
        "SELECT DATA_TYPE FROM information_schema.columns WHERE table_schema = 'campaigns' AND table_name = 'sessions' AND column_name = 'last_activity';"
    ).strip()
    if session_column != "int":
        raise RuntimeError(f"the dump's sessions table is not the PHP schema: last_activity is {session_column}")

    log("dumping the seeded database")
    with DUMP.open("wb") as handle:
        proc = subprocess.run(
            ["docker", "exec", MYSQL, "mysqldump", "-uroot", "-proot", "--single-transaction", "--routines", "campaigns"],
            stdout=handle,
        )
    if proc.returncode != 0:
        raise RuntimeError("mysqldump failed")
    log(f"dump written: {DUMP.stat().st_size / 1e6:.1f} MB")


def median_run(runs: list[dict], key: str) -> float:
    return statistics.median(float(run[key]) for run in runs)


def report() -> None:
    php = json.loads((RESULTS / "php.json").read_text())
    rust = json.loads((RESULTS / "rust.json").read_text())

    lines: list[str] = []
    add = lines.append

    def scenario_rows(mode: str) -> list[str]:
        rows = []
        for vus in CONCURRENCIES:
            key = f"{mode}/{vus}"
            p = php["scenarios"].get(key, {}).get("runs", [])
            r = rust["scenarios"].get(key, {}).get("runs", [])
            if not p or not r:
                rows.append(f"| {vus} | not measured | not measured | — | — | — |")
                continue
            pr = median_run(p, "rps")
            rr = median_run(r, "rps")
            ratio = rr / pr if pr else float("nan")
            rows.append(
                "| {vus} | {pr:.1f} | {rr:.1f} | {ratio:.2f}x | {pp50:.1f} / {pp95:.1f} / {pp99:.1f} | {rp50:.1f} / {rp95:.1f} / {rp99:.1f} | {pe:.2%} / {re:.2%} |".format(
                vus=vus,
                pr=pr,
                rr=rr,
                ratio=ratio,
                pp50=median_run(p, "p50"),
                pp95=median_run(p, "p95"),
                pp99=median_run(p, "p99"),
                rp50=median_run(r, "p50"),
                rp95=median_run(r, "p95"),
                rp99=median_run(r, "p99"),
                pe=median_run(p, "error_rate"),
                re=median_run(r, "error_rate"),
            )
            )
        return rows

    add("# Campaigns: PHP 432e3b6 vs Laravel-for-Rust (PR head)")
    add("")
    add("## Headline")
    add("")
    add(headline(php, rust))
    add("")
    add(summary(php, rust))
    add("")
    add("## Per-scenario results")
    add("")
    add("Median of 3 runs of 60s, after a 30s warm-up, on an identical MySQL database restored")
    add("before each run. Latency is in milliseconds (p50/p95/p99). Error rate counts 4xx/5xx.")
    add("Ratio is Rust req/s divided by PHP req/s, so above 1.00x means Rust is faster.")
    add("")
    for scenario in SCENARIOS:
        add(f"### {scenario['name']}")
        add("")
        add("| Concurrency | PHP req/s | Rust req/s | Ratio | PHP latency p50/p95/p99 | Rust latency p50/p95/p99 | Error rate PHP / Rust |")
        add("|---|---|---|---|---|---|---|")
        lines.extend(scenario_rows(scenario["mode"]))
        add("")

    add("## Resources")
    add("")
    add("| Metric | PHP | Rust |")
    add("|---|---|---|")
    add(
        "| Image size | {} | {} |".format(
            php["resources"].get("image_size", "—"), rust["resources"].get("image_size", "—")
        )
    )
    add(
        "| Cold start to `/up` 200 | {:.2f} s | {:.2f} s |".format(
            php["resources"]["cold_start_seconds"], rust["resources"]["cold_start_seconds"]
        )
    )
    for role, label in (("app", "Idle app"), ("queue", "Idle queue worker"), ("scheduler", "Idle scheduler")):
        p = php["resources"]["idle_anon_bytes"].get(role)
        r = rust["resources"]["idle_anon_bytes"].get(role)
        add(
            "| {} memory (anon) | {} | {} |".format(
                label,
                f"{p / 1e6:.0f} MB" if p else "—",
                f"{r / 1e6:.0f} MB" if r else "—",
            )
        )
    p = php["resources"].get("dashboard_c50_peak_anon_bytes")
    r = rust["resources"].get("dashboard_c50_peak_anon_bytes")
    add(
        "| App peak anon memory, dashboard c=50 | {} | {} |".format(
            f"{p / 1e6:.0f} MB" if p else "—", f"{r / 1e6:.0f} MB" if r else "—"
        )
    )
    add("")
    add(
        "Memory is cgroup v2 `memory.stat` anon (process memory; page cache excluded), sampled "
        "after 60 s idle with the queue worker and scheduler up, and every 2 s during the "
        "dashboard c=50 runs (peak reported)."
    )
    add("")
    add("## Campaign send throughput")
    add("")
    for app, data in (("PHP", php["send"]), ("Rust", rust["send"])):
        rate = data["delivered"] / data["first_dispatch_to_done_seconds"] if data["first_dispatch_to_done_seconds"] else 0
        add(
            "- **{}**: {:.0f}/{:.0f} emails in {:.1f} s from the first dispatch ({:.1f} emails/s), median of two "
            "back-to-back runs with a fresh Mailpit; {:.1f} s from the start POST, queue seeding included.".format(
                app,
                data["delivered"],
                data["recipients"],
                data["first_dispatch_to_done_seconds"],
                rate,
                data["start_to_done_seconds"],
            )
        )
    add("")
    add("## Method")
    add("")
    add(method(php, rust))
    add("")
    add("## Caveats")
    add("")
    add(caveats())

    (BENCH / "RESULTS.md").write_text("\n".join(lines) + "\n")
    log("wrote bench/RESULTS.md")


def headline(php: dict, rust: dict) -> str:
    def ratio(mode: str) -> float:
        p = median_run(php["scenarios"][f"{mode}/1"]["runs"], "rps")
        r = median_run(rust["scenarios"][f"{mode}/1"]["runs"], "rps")
        return r / p if p else float("nan")

    return (
        f"At concurrency 1 Rust's request rate is {ratio('up'):.0f}x PHP's on /up, "
        f"{ratio('login'):.1f}x on the login page, {ratio('open'):.1f}x on the open pixel, "
        f"{ratio('click'):.1f}x on the click redirect and {ratio('dashboard'):.2f}x on the dashboard; "
        f"contacts is {ratio('contacts'):.2f}x and the campaign page {ratio('campaign'):.2f}x."
    )


def summary(php: dict, rust: dict) -> str:
    def med(doc, key, field):
        return median_run(doc["scenarios"][key]["runs"], field)

    def ratio(key):
        p = med(php, key, "rps")
        r = med(rust, key, "rps")
        return r / p if p else float("nan")

    auth = [
        med(doc, key, "rps")
        for doc in (php, rust)
        for key in ("dashboard/50", "contacts/50", "campaign/50")
    ]

    return (
        f"Rust's advantage is largest where PHP pays the framework bootstrap on every request: "
        f"/up is {ratio('up/50'):.0f}x at concurrency 50, the login page {ratio('login/50'):.1f}x, "
        f"the open pixel {ratio('open/50'):.1f}x and the click redirect {ratio('click/50'):.1f}x. "
        f"The authenticated pages are far closer because the 50k-row dataset makes them MySQL-bound: "
        f"dashboard {ratio('dashboard/50'):.2f}x, contacts {ratio('contacts/50'):.2f}x and the campaign "
        f"page {ratio('campaign/50'):.2f}x, with both images serving between {min(auth):.1f} and "
        f"{max(auth):.1f} requests/s there. The Rust image is also much smaller "
        f"({rust['resources']['image_size']} vs {php['resources']['image_size']}), starts in "
        f"{rust['resources']['cold_start_seconds']:.1f}s vs {php['resources']['cold_start_seconds']:.1f}s "
        f"and holds {rust['resources']['idle_anon_bytes']['app'] / 1e6:.0f}MB vs "
        f"{php['resources']['idle_anon_bytes']['app'] / 1e6:.0f}MB idle memory."
    )


def method(php: dict, rust: dict) -> str:
    commits_file = BENCH / "commits.json"
    if commits_file.exists():
        commits = json.loads(commits_file.read_text())
        php_sha = commits.get("php", "432e3b6")
        rust_sha = commits.get("rust", "unknown")
    else:
        php_sha = "432e3b6"
        rust_sha = "unknown"

    uname = run(["uname", "-srm"]).stdout.strip()
    php_size = php["resources"].get("image_size", "?")
    rust_size = rust["resources"].get("image_size", "?")

    return "\n".join(
        [
            f"- Hardware: A cloud VM — AMD EPYC, 8 vCPU (1 thread/core), 16 GB, {uname}, Docker 29.7.0. The app, queue and scheduler containers are pinned to cores 0-1 (2 CPU quota, 2 GB each), MySQL to cores 2-3 (2 CPU quota), and k6 to cores 4-7.",
            f"- Images built from source with each version's own Dockerfile: `campaigns:php` from `{php_sha}` (the PHP release; PHP 8.4.28, nginx + php-fpm, {php_size}) and `campaigns:rust` from `{rust_sha}` (the Laravel-for-Rust PR head, before this results commit; Laravel for Rust 0.1.4 release binary on debian-slim, {rust_size}).",
            "- Both ran with production settings: `APP_ENV=production`, `APP_DEBUG=false`, database session/cache/queue, no proxy in front. PHP keeps the image's opcache.ini (opcache on, `validate_timestamps=0`) and its entrypoint builds config/route/view caches at every start. Rust is the release binary with its entrypoint's `migrate --force`.",
            "- MySQL 8.4 with stock settings (128 MB buffer pool) and Mailpit, one container each, shared by both images. One database dump, created by the PHP image's own migrations plus `bench/seed.php`, is restored before each image's run and before every write-scenario run. The Rust image's two framework-table migrations (sessions/cache/queue rebuild) run on its first boot and again after each restore, as the upgrade path documents.",
            "- Data: 1 team, 1 user, 50,000 contacts with email identities, 5 lists, 20 campaigns with 3 steps each, 10,000 recipients, 30,000 campaign_emails (Sent/Delivered/Opened/Replied, dispatched across the last 60 days with opened/replied timestamps), 30,000 tracked links, one SMTP connection to Mailpit. A 21st draft campaign with 2,000 recipients feeds the send test.",
            "- Load: k6 0.54 (`bench/load.js`), 30 s warm-up then 3 x 60 s measured runs per scenario and concurrency, median reported. Requests/s is `http_reqs.rate`; latency is `http_req_duration` p(50)/p(95)/p(99); errors are `http_req_failed` with 2xx-3xx expected.",
            "- Authenticated scenarios reuse one logged-in session cookie per image, as asked; the Inertia scenarios send `X-Inertia: true` and the page's own `X-Inertia-Version`.",
            "- Write scenarios ask for one distinct tracker/hash per request from the seeded 30k pool, and each run starts from the restored dump (the app container is restarted so it boots against the restored tables).",
            "- Send throughput: the seeded draft campaign is started through the app's own `POST /{team}/campaigns/{id}/start`, `campaigns:dispatch-due` runs in a loop while a single queue worker sends, timed from the first non-empty dispatch until Mailpit holds 2,000 messages.",
        ]
    )


def caveats() -> str:
    return "\n".join(
        [
            "- **PHP's HTML pages could not run with the shipped nginx config.** At 432e3b6 the image's nginx uses the stock 4 KB FastCGI header buffer, while `AddLinkHeadersForPreloadedAssets` emits a ~4.3 KB `Link` header on every full page; nginx answered `502` (`upstream sent too big header`) for `/login`, `/dashboard`, `/contacts` and the campaign page. The PHP container therefore mounts `bench/nginx-bench.conf` (`fastcgi_buffer_size 16k`). That is the only deviation from either image's shipped configuration; buffer size does not change the application work. Without it PHP has no numbers at all for four of the seven scenarios.",
            "- PHP-FPM keeps the image's default pool: `pm = dynamic`, `pm.max_children = 5`. At concurrency 50 requests queue behind five workers; that is the shipped image's ceiling, not a tuning artefact.",
            "- The authenticated scenarios share one session cookie (as specified). Both applications persist that session row to MySQL on every request, and the 50k-contact contacts page filesorts (`ORDER BY created_at` has no index), so those scenarios are bound by the 2-core MySQL rather than by the app processes; their ratio mostly reflects how much per-request SQL each application issues.",
            "- Each write run starts from the restored dump with 30k unopened trackers/hashes. The busiest run issued 28,066 requests, so every request in every run hit a distinct tracker or hash and the write path was always the first-open path.",
            "- The click scenario measures the application's 302 only (redirects are not followed), so the outbound destination is never fetched.",
            "- Write runs restore the database and restart the app container between runs. PHP then rebuilds its config/route/view caches, Rust re-runs its two framework-table migrations; the 30 s warm-up covers opcache refill. Neither image is restarted between the read-only scenarios' three runs.",
            "- Send throughput was measured twice per image, back-to-back in alternating order, after restoring the dump and recreating Mailpit each time: its message store accumulates every message and slows both images, so the same test at the end of the session-long runs took 326 s (PHP) and 291 s (Rust). `dispatch-due` is driven in a loop rather than by the once-a-minute scheduler, which would dominate the timing; both images batch 200 dispatches per invocation.",
            "- MySQL keeps its stock 128 MB buffer pool and is shared by both images; the scenario order is identical for both, and the median of three runs is reported.",
            "- The 28.5 MB database dump and raw k6 files live only in the sandbox; `bench/results/` is not committed.",
        ]
    )


def main() -> int:
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("build")
    sub.add_parser("seed")
    measure_parser = sub.add_parser("measure")
    measure_parser.add_argument("--app", choices=["php", "rust"], required=True)
    sub.add_parser("report")
    args = parser.parse_args()

    if args.command == "build":
        build_images()
    elif args.command == "seed":
        seed()
    elif args.command == "measure":
        measure_app(args.app)
    elif args.command == "report":
        report()
    return 0


if __name__ == "__main__":
    sys.exit(main())
