<p align="center">
  <img src="docs/brand/connie.png" alt="Connie, the ContactOut owl" width="260">
</p>

# Campaigns

[![tests](https://github.com/contactout/campaigns/actions/workflows/tests.yml/badge.svg)](https://github.com/contactout/campaigns/actions/workflows/tests.yml)
[![Docs](https://img.shields.io/badge/docs-GitHub%20Pages-blue)](https://contactout.github.io/campaigns/)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A self-hosted email outreach / campaign tool by [ContactOut](https://github.com/contactout).

<!-- screenshot: docs/screenshot.png -->

**Why Campaigns?** It sends multi-step outreach sequences (cold and sales outreach) from your
own inboxes, with replies and bounces detected automatically. It is not a newsletter or bulk
email service provider like Listmonk or Mautic.

Team-owned campaigns, a contacts spreadsheet (lists included), SMTP / Gmail / Outlook
sending, open & click tracking, unsubscribe, and reply/bounce detection.

Built with Laravel for Rust, Inertia React, and Tailwind: one binary serves the app, the
queue and the scheduler. Designed to run on your own server
via Docker Compose. Documentation: [contactout.github.io/campaigns](https://contactout.github.io/campaigns/).

## Features

- **Campaigns** — multi-step email sequences, recipients from contacts, start/stop/resume lifecycle
- **Contacts** — spreadsheet-style editor, lists as tabs, custom columns
- **Connections** — SMTP (+ optional IMAP), Gmail, or Outlook (BYO OAuth apps)
- **Sending** — database queue, scheduled dispatch, placeholder merge fields
- **Engagement** — open pixel, tracked links, signed unsubscribe
- **Replies & bounces** — IMAP or Gmail/Outlook API polling
- **Teams** — multi-user teams with invitations and roles

## Requirements (production)

- Docker Engine 24+ and Docker Compose v2
- A DNS **A** (and optional **AAAA**) record for your domain
- Ports **80** and **443** open (Let's Encrypt HTTP-01 via Caddy)

## Quick start

```bash
git clone https://github.com/contactout/campaigns.git
cd campaigns
cp .env.docker.example .env
```

Edit `.env`:

| Variable                           | Notes                                                            |
| ---------------------------------- | ---------------------------------------------------------------- |
| `DOMAIN`                           | Hostname Caddy will serve (e.g. `mail.example.com`)              |
| `ACME_EMAIL`                       | Email for Let's Encrypt registration                             |
| `APP_URL`                          | Must be `https://YOUR_DOMAIN` (include `:HTTPS_PORT` if not 443) |
| `APP_KEY`                          | Required — see below                                             |
| `HTTP_PORT` / `HTTPS_PORT`         | Host ports mapped to Caddy (default `80` / `443`)                |
| `DB_PASSWORD` / `DB_ROOT_PASSWORD` | Strong unique passwords                                          |

Generate `APP_KEY` (shared by app, queue, and scheduler):

```bash
echo "base64:$(openssl rand -base64 32)"
```

Paste into `APP_KEY=...`, then:

```bash
docker compose up -d --build
```

> **Confirm HTTPS first.** `docker/Caddyfile` sends a one-year `Strict-Transport-Security`
> (HSTS) header (`max-age=31536000; includeSubDomains`) and `.env.docker.example` sets
> `SESSION_SECURE_COOKIE=true`. Once a browser sees HSTS it refuses plain HTTP for the domain
> and its subdomains, so make sure `DOMAIN` resolves to this host and Caddy obtains a
> certificate before real users visit. If unsure, comment out the HSTS line for the first
> boot, confirm `https://YOUR_DOMAIN` loads with a valid certificate, then re-enable it and
> run `docker compose restart caddy`. Adding `; preload` (HSTS preload list) is a separate,
> deliberate opt-in.
>
> **`includeSubDomains` covers every subdomain of `DOMAIN`.** If `DOMAIN` is e.g. `example.com`,
> browsers will also refuse plain HTTP for `www.example.com`, `intranet.example.com`, and so on.
> If any subdomain is still HTTP-only, remove `; includeSubDomains` from `docker/Caddyfile`
> before deploying.

Open `https://YOUR_DOMAIN` and register the first user. The dashboard checklist walks you through:

1. Connect an inbox (SMTP / Gmail / Outlook)
2. Add contacts
3. Create a campaign

### System email & registration

System mail (email verification, password reset, team invitations) needs SMTP `MAIL_*`
settings in `.env` (`MAIL_MAILER=smtp`, `MAIL_HOST`, `MAIL_PORT`, `MAIL_USERNAME`,
`MAIL_PASSWORD`, `MAIL_FROM_ADDRESS`). This is separate from the inboxes you connect for
campaign sending.

- The first registered user can always register.
- Set `REGISTRATION_ENABLED=true` to allow open sign-up. Otherwise, others join through team invitations.
- If mail isn't configured, verify a user from the command line:

```bash
docker compose exec app campaigns campaigns:verify-user you@example.com
```

### Gmail / Outlook OAuth (optional)

Connect buttons appear only when credentials are set. Add to `.env`:

```env
GOOGLE_CLIENT_ID=...
GOOGLE_CLIENT_SECRET=...
GOOGLE_REDIRECT_URI="${APP_URL}/oauth/google/callback"

MICROSOFT_CLIENT_ID=...
MICROSOFT_CLIENT_SECRET=...
MICROSOFT_REDIRECT_URI="${APP_URL}/oauth/microsoft/callback"
MICROSOFT_TENANT=common
```

Register these redirect URIs in Google Cloud / Azure app settings:

- `https://YOUR_DOMAIN/oauth/google/callback`
- `https://YOUR_DOMAIN/oauth/microsoft/callback`

Then recreate containers: `docker compose up -d`.

## Performance

Compared with the PHP release on the same hardware, database and data (app pinned to 2 CPUs):
the open-tracking pixel and click redirect serve 1.4-5.3x the requests per second, the login
page 2.5-7x, authenticated pages 0.9-1.3x (they wait on MySQL), and one queue worker sends
2,000 campaign emails in 90 s instead of 239 s. The image is 248 MB instead of 1.63 GB.
Method and full tables: [bench/RESULTS.md](bench/RESULTS.md).

## Architecture

See [docs/architecture.md](docs/architecture.md) for the domain model and sending pipeline.

```
Internet → Caddy (HTTPS) → app (campaigns binary)
                              ├─ queue (campaign sends)
                              └─ scheduler (dispatch + mailbox checks)
                         → MySQL 8.4
```

| Service     | Role                                                          |
| ----------- | ------------------------------------------------------------- |
| `caddy`     | TLS termination (Let's Encrypt) → reverse proxy to the app    |
| `app`       | The `campaigns` binary serving HTTP on 8080                   |
| `queue`     | `campaigns queue:work` — sends campaign emails                |
| `scheduler` | `campaigns schedule:work` — due emails + reply/bounce polling |
| `mysql`     | MySQL 8.4                                                     |

Queue, cache, and sessions use the **database** driver (no Redis required).

## Local smoke test (self-signed TLS)

Useful on a laptop without public DNS:

```bash
cp .env.docker.example .env
# DOMAIN=localhost
# HTTP_PORT=8088
# HTTPS_PORT=8443
# APP_URL=https://localhost:8443
# APP_KEY=...  DB_PASSWORD=...  DB_ROOT_PASSWORD=...

docker compose -f docker-compose.yml -f docker-compose.local.yml up -d --build
```

Open https://localhost:8443 (or your `HTTPS_PORT`) and accept the certificate warning.

## Operations

```bash
# Logs
docker compose logs -f app queue scheduler caddy

# Commands
docker compose exec app campaigns list
docker compose exec app campaigns migrate:status
```

### Upgrades

Once releases exist, deploy a release tag rather than tracking `main`:

```bash
git fetch --tags
git checkout vX.Y.Z
docker compose up -d --build
```

Read [CHANGELOG.md](CHANGELOG.md) before upgrading. If you track `main` instead, use `git pull`
followed by the same `docker compose up -d --build`.

The app entrypoint runs `campaigns migrate --force` on start.

Upgrading from the PHP release? Read [docs/upgrading-to-rust.md](docs/upgrading-to-rust.md) first:
drain the queue, and expect everyone to be logged out once.

The Docker image is named `campaigns` (previously `mmos`). Existing installs keep
working — Compose picks up the new image on rebuild, and the database is untouched: keep
whatever `DB_DATABASE` / `DB_USERNAME` your `.env` already sets. To pick up the new
branding on an existing install, set `APP_NAME=Campaigns` in your `.env`.

### Backups

| Data      | Volume / command         |
| --------- | ------------------------ |
| Database  | `mysql_data` — see below |
| Uploads   | `app_storage`            |
| TLS certs | `caddy_data`             |

The database credentials are read from the `mysql` container's own environment, so this
works whether your `.env` uses the original `mmos` names or the current `campaigns` ones:

```bash
docker compose exec -T mysql sh -c \
  'mysqldump --single-transaction --no-tablespaces --skip-lock-tables \
     -u"$MYSQL_USER" -p"$MYSQL_PASSWORD" "$MYSQL_DATABASE"' > backup.sql
```

`--no-tablespaces` avoids needing the `PROCESS` privilege the app user does not have, and
`--single-transaction` keeps the dump consistent without locking the tables of a live app.

### Common issues

- **`APP_KEY is empty`** — set `APP_KEY` in `.env` before `compose up`; all containers must share the same key.
- **HTTP works but redirects/links are `http://`** — set `APP_URL=https://...` and recreate; the app trusts the Caddy proxy.
- **Gmail/Outlook buttons missing** — credentials not set or containers not recreated after editing `.env`.
- **Campaigns not sending** — check `queue` and `scheduler` are up: `docker compose ps` and `docker compose logs queue scheduler`.

## Deliverability & compliance

- Configure **SPF**, **DKIM**, and **DMARC** for every domain you send from.
- Warm up new inboxes gradually and keep daily volume modest; providers throttle and flag bursts.
- Every campaign email carries an unsubscribe link and one-click `List-Unsubscribe` headers.
  Unsubscribed addresses are suppressed for the team.
- You, the operator, are responsible for complying with laws such as CAN-SPAM and GDPR: having
  a lawful basis for contacting people, including a physical postal address in your email
  footer, and honoring unsubscribe requests.
- Open and click tracking stores events together with the user agent. How long you retain that
  data, and how you handle deletion requests, is your responsibility.

This section is general information, not legal advice.

## Development (without the production stack)

Rust **1.99+**, Node **24**, and SQLite (default) or MySQL. `npm run dev` starts the server,
queue worker, scheduler and Vite together, restarting the Rust processes when code changes:

```bash
cp .env.example .env
cargo run -- key:generate
cargo run -- migrate
npm ci
npm run dev            # or: npm run build && cargo run
```

Optional local mail catcher (e.g. Mailpit) for SMTP connection tests.

```bash
# Quality checks
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test -- --test-threads=1
npm run types:check
npm run check
```

Frontend route helpers (`@/routes/...`) are generated from `resources/routes/manifest.json`
by `npm run routes`; `tests/routes_manifest.rs` fails when an entry has no matching route.

More architecture notes: [`docs/architecture.md`](docs/architecture.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Please report security issues privately via
[SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE)
