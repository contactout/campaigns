# Upgrading from the PHP release

Campaigns now runs on Laravel for Rust: one compiled binary serves the web app, the queue
and the scheduler. Your data stays in the same database, and the URLs, pages and Docker
Compose services keep their names.

## Before you upgrade

- **Back up the database** (see the README's Backups section).
- **Drain the queue.** Queued jobs from the PHP app can't be read by the new one. Stop
  starting campaigns, wait until `docker compose exec mysql ... "select count(*) from jobs"`
  is 0, then upgrade. Due emails that haven't been queued yet are picked up by the new
  scheduler as usual.
- **Expect everyone to be logged out.** The cache, queue and session tables are rebuilt in a
  new format on first start.

## Upgrade

```bash
git fetch --tags
git checkout vX.Y.Z          # the first Rust release
docker compose build
docker compose up -d
```

The app container runs the migrations on start. On an existing database only two new
migrations run: the cache, queue and session table rebuild, and a SQLite timestamp rewrite
(a no-op on MySQL). Your campaigns, contacts, connections and history are untouched.

## `.env` changes

Most settings carry over. Check these:

- **`LOG_CHANNEL`** must be `stderr`, `stdout` or `daily`. The Docker entrypoint replaces a
  PHP value such as `stack` with `stderr` for you; running the binary outside Docker, change
  it yourself.
- **`APP_KEY`** stays the same. Encrypted SMTP passwords and OAuth tokens, and unsubscribe
  links already in sent emails, keep working with it.
- **`MAIL_*`** for system mail (verification, password reset, invitations) is read as before:
  `MAIL_MAILER=smtp` with `MAIL_HOST`, `MAIL_PORT`, `MAIL_USERNAME`, `MAIL_PASSWORD`. Set
  `MAIL_SCHEME=smtps` (or use port 465) for implicit TLS; otherwise STARTTLS is used when the
  server offers it.
- **Unused now:** `APP_MAINTENANCE_*`, `BROADCAST_CONNECTION`, `MEMCACHED_HOST`, `REDIS_*`,
  `SESSION_ENCRYPT`, `SESSION_PATH`, `SESSION_DOMAIN`, `LOG_STACK`,
  `LOG_DEPRECATIONS_CHANNEL`, `PHP_CLI_SERVER_WORKERS`, `BCRYPT_ROUNDS` (existing hashes
  still verify). They can stay; they are ignored.

## What changed for users

- **Two-factor authentication and passkeys are not available yet.** Users who had two-factor
  enabled sign in with their password alone until it returns. Their stored secrets are kept.
- **Password reset links sent before the upgrade stop working.** Request a new one.
- **Password confirmation** before the security settings page lasts three hours, as before.

## What changed for operators

- **Commands** are run with the binary instead of `php artisan`:
    - `docker compose exec app campaigns campaigns:verify-user you@example.com`
    - `docker compose exec app campaigns migrate:status`
    - `docker compose exec app campaigns route:list`
- **The container runs as a non-root user** (`campaigns`, uid 10001). The `app_storage` and
  `app_logs` volumes are mounted at `/app/storage/app` and `/app/storage/logs`.
- **Timestamps** are written in whole seconds, as the PHP app did. Set `DB_TIME_PRECISION` to
  store fractions on a new install.
- **Nginx, PHP-FPM and Supervisor are gone** from the image; the binary serves HTTP on 8080
  behind Caddy, and the queue and scheduler containers run `campaigns queue:work` and
  `campaigns schedule:work`.

## Rolling back

Restore the database backup and check out the last PHP release. The new framework tables
are not readable by the PHP app, so rolling back without the backup loses sessions and any
jobs queued since the upgrade.
