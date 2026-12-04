#!/usr/bin/env python3
"""Verify one image end to end before the benchmark: routes, login, tracking.

    python3 bench/smoke.py php
    python3 bench/smoke.py rust

Restores the seeded dump, starts the image (recreating its containers), then
exercises every scenario endpoint once and prints status codes.
"""

import sys
import time
import urllib.error
import urllib.request

import bench


def show(label, status, body):
    text = body[:100].decode(errors="replace").replace("\n", " ")
    print(f"{label}: {status} {text}")


def get_no_redirect(url):
    request = urllib.request.Request(url, headers={"User-Agent": "bench"})
    opener = urllib.request.build_opener(NoRedirect)
    try:
        with opener.open(request, timeout=30) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.read()


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


app = sys.argv[1] if len(sys.argv) > 1 else "php"

bench.restore_db()
started = bench.start_app(app, recreate=True)
print(f"cold start to /up: {started:.2f}s")
time.sleep(3)

show("up", *bench.http_get(bench.BASE + "/up"))

session = bench.Session()
status, body = session.get("/login")
show("login page", status, body)
session.version = bench.inertia_version(body)
print("inertia version:", session.version)

status, body = session.post("/login", {"email": bench.EMAIL, "password": bench.PASSWORD})
print("login post:", status, body[:80])

show("dashboard", *session.get("/bench/dashboard"))
show("contacts", *session.get("/bench/contacts", {"X-Inertia": "true", "X-Inertia-Version": session.version}))
show(
    "campaign",
    *session.get("/bench/campaigns/1", {"X-Inertia": "true", "X-Inertia-Version": session.version}),
)

tracker = bench.mysql("SELECT tracker FROM campaign_emails ORDER BY id LIMIT 1;").strip()
hashed = bench.mysql("SELECT hash FROM tracked_links ORDER BY id LIMIT 1;").strip()
show("open", *bench.http_get(bench.BASE + "/t/o/" + tracker))
show("click", *get_no_redirect(bench.BASE + "/t/c/" + hashed))

print(
    "open rows:",
    bench.mysql("SELECT COUNT(*) FROM email_opens;").strip(),
    "clicks:",
    bench.mysql("SELECT COUNT(*) FROM link_clicks;").strip(),
)

started = time.monotonic()
bench.restore_db()
print(f"restore: {time.monotonic() - started:.1f}s")
