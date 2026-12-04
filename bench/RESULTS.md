# Campaigns: PHP 432e3b6 vs Laravel-for-Rust (PR head)

## Headline

At concurrency 1 Rust's request rate is 27x PHP's on /up, 2.5x on the login page, 1.8x on the open pixel, 1.4x on the click redirect and 1.33x on the dashboard; contacts is 1.08x and the campaign page 1.17x.

Rust's advantage is largest where PHP pays the framework bootstrap on every request: /up is 84x at concurrency 50, the login page 4.6x, the open pixel 3.2x and the click redirect 3.6x. The authenticated pages are far closer because the 50k-row dataset makes them MySQL-bound: dashboard 1.28x, contacts 1.09x and the campaign page 0.89x, with both images serving between 7.7 and 23.7 requests/s there. The Rust image is also much smaller (248MB vs 1.63GB), starts in 1.2s vs 3.7s and holds 24MB vs 41MB idle memory.

## Per-scenario results

Median of 3 runs of 60s, after a 30s warm-up, on an identical MySQL database restored
before each run. Latency is in milliseconds (p50/p95/p99). Error rate counts 4xx/5xx.
Ratio is Rust req/s divided by PHP req/s, so above 1.00x means Rust is faster.

### GET /up

| Concurrency | PHP req/s | Rust req/s | Ratio | PHP latency p50/p95/p99 | Rust latency p50/p95/p99 | Error rate PHP / Rust |
|---|---|---|---|---|---|---|
| 1 | 196.6 | 5230.4 | 26.60x | 4.8 / 6.9 / 8.4 | 0.1 / 0.2 / 0.4 | 0.00% / 0.00% |
| 10 | 388.5 | 33423.4 | 86.02x | 25.2 / 34.7 / 41.0 | 0.2 / 0.5 / 0.9 | 0.00% / 0.00% |
| 50 | 486.0 | 40834.8 | 84.02x | 101.4 / 122.4 / 135.9 | 1.0 / 2.8 / 4.9 | 0.00% / 0.00% |

### GET /login

| Concurrency | PHP req/s | Rust req/s | Ratio | PHP latency p50/p95/p99 | Rust latency p50/p95/p99 | Error rate PHP / Rust |
|---|---|---|---|---|---|---|
| 1 | 41.9 | 102.8 | 2.46x | 21.2 / 42.1 / 81.9 | 5.8 / 31.6 / 53.9 | 0.00% / 0.00% |
| 10 | 151.3 | 1055.2 | 6.98x | 62.3 / 94.6 / 127.3 | 6.3 / 36.4 / 64.1 | 0.00% / 0.00% |
| 50 | 155.9 | 723.0 | 4.64x | 299.2 / 485.6 / 745.9 | 36.0 / 239.7 / 404.0 | 0.00% / 0.00% |

### GET /{team}/dashboard

| Concurrency | PHP req/s | Rust req/s | Ratio | PHP latency p50/p95/p99 | Rust latency p50/p95/p99 | Error rate PHP / Rust |
|---|---|---|---|---|---|---|
| 1 | 8.1 | 10.8 | 1.33x | 118.8 / 152.0 / 165.4 | 89.9 / 118.8 / 138.5 | 0.00% / 0.00% |
| 10 | 16.4 | 21.4 | 1.30x | 600.9 / 804.5 / 876.7 | 460.5 / 597.4 / 687.3 | 0.00% / 0.00% |
| 50 | 16.5 | 21.2 | 1.28x | 2950.0 / 3492.9 / 3681.3 | 2323.6 / 3030.8 / 3534.2 | 0.00% / 0.00% |

### GET /{team}/contacts

| Concurrency | PHP req/s | Rust req/s | Ratio | PHP latency p50/p95/p99 | Rust latency p50/p95/p99 | Error rate PHP / Rust |
|---|---|---|---|---|---|---|
| 1 | 4.6 | 4.9 | 1.08x | 214.2 / 259.9 / 282.1 | 202.5 / 238.8 / 266.1 | 0.00% / 0.00% |
| 10 | 7.7 | 8.2 | 1.06x | 1290.2 / 1573.4 / 1650.1 | 1193.7 / 1488.5 / 1598.8 | 0.00% / 0.00% |
| 50 | 7.7 | 8.4 | 1.09x | 6630.3 / 7062.2 / 7229.3 | 6072.9 / 7080.7 / 9704.8 | 0.00% / 0.00% |

### GET /{team}/campaigns/{id}

| Concurrency | PHP req/s | Rust req/s | Ratio | PHP latency p50/p95/p99 | Rust latency p50/p95/p99 | Error rate PHP / Rust |
|---|---|---|---|---|---|---|
| 1 | 10.9 | 12.8 | 1.17x | 88.5 / 114.0 / 127.4 | 71.0 / 109.7 / 121.2 | 0.00% / 0.00% |
| 10 | 24.1 | 23.8 | 0.99x | 414.5 / 518.2 / 580.3 | 411.9 / 614.0 / 700.8 | 0.00% / 0.00% |
| 50 | 23.7 | 21.2 | 0.89x | 1977.8 / 3384.8 / 3536.7 | 2217.1 / 3232.0 / 3872.5 | 0.00% / 0.00% |

### GET /t/o/{tracker}

| Concurrency | PHP req/s | Rust req/s | Ratio | PHP latency p50/p95/p99 | Rust latency p50/p95/p99 | Error rate PHP / Rust |
|---|---|---|---|---|---|---|
| 1 | 34.9 | 63.4 | 1.82x | 26.8 / 46.4 / 81.1 | 12.7 / 30.9 / 93.3 | 0.00% / 0.00% |
| 10 | 120.5 | 416.0 | 3.45x | 71.4 / 150.3 / 221.6 | 16.1 / 86.7 / 159.9 | 0.00% / 0.00% |
| 50 | 111.0 | 355.0 | 3.20x | 379.7 / 1030.4 / 1689.8 | 86.8 / 597.2 / 845.5 | 0.00% / 0.00% |

### GET /t/c/{hash}

| Concurrency | PHP req/s | Rust req/s | Ratio | PHP latency p50/p95/p99 | Rust latency p50/p95/p99 | Error rate PHP / Rust |
|---|---|---|---|---|---|---|
| 1 | 25.0 | 34.7 | 1.39x | 32.5 / 99.7 / 175.7 | 18.7 / 68.7 / 193.7 | 0.00% / 0.00% |
| 10 | 48.3 | 257.0 | 5.32x | 126.2 / 475.8 / 635.5 | 25.6 / 108.4 / 261.1 | 0.00% / 0.00% |
| 50 | 93.8 | 341.1 | 3.64x | 394.5 / 1219.4 / 2336.3 | 108.2 / 360.3 / 645.3 | 0.00% / 0.00% |

## Resources

| Metric | PHP | Rust |
|---|---|---|
| Image size | 1.63GB | 248MB |
| Cold start to `/up` 200 | 3.70 s | 1.21 s |
| Idle app memory (anon) | 41 MB | 24 MB |
| Idle queue worker memory (anon) | 49 MB | 16 MB |
| Idle scheduler memory (anon) | 48 MB | 19 MB |
| App peak anon memory, dashboard c=50 | 48 MB | 34 MB |

Memory is cgroup v2 `memory.stat` anon (process memory; page cache excluded), sampled after 60 s idle with the queue worker and scheduler up, and every 2 s during the dashboard c=50 runs (peak reported).

## Campaign send throughput

- **PHP**: 2000/2000 emails in 148.0 s from the first dispatch (13.5 emails/s), median of two back-to-back runs with a fresh Mailpit; 149.1 s from the start POST, queue seeding included.
- **Rust**: 2000/2000 emails in 44.4 s from the first dispatch (45.0 emails/s), median of two back-to-back runs with a fresh Mailpit; 45.0 s from the start POST, queue seeding included.

## Running it

```bash
git worktree add ../php 432e3b6   # the last PHP release
./bench/run.sh all                 # build, seed, measure both, write this file
```

See `bench/run.sh` for the individual phases; `python3 bench/qcount.py <php|rust>` counts
the SQL statements of one campaign-page request.

## Method

- Hardware: A cloud VM — AMD EPYC, 8 vCPU (1 thread/core), 16 GB, Linux 6.8.0-117-generic x86_64, Docker 29.7.0. The app, queue and scheduler containers are pinned to cores 0-1 (2 CPU quota, 2 GB each), MySQL to cores 2-3 (2 CPU quota), and k6 to cores 4-7.
- Images built from source with each version's own Dockerfile: `campaigns:php` from `432e3b6ead0ede154bb4d81cf9aa2081c3c17e85` (the PHP release; PHP 8.4.28, nginx + php-fpm, 1.63GB) and `campaigns:rust` from `dbbc407f66cd0aece33a2ed6fd9b2c5f8f2e091e` (the Laravel-for-Rust PR head, before this results commit; Laravel for Rust 0.1.4 release binary on debian-slim, 248MB).
- Both ran with production settings: `APP_ENV=production`, `APP_DEBUG=false`, database session/cache/queue, no proxy in front. PHP keeps the image's opcache.ini (opcache on, `validate_timestamps=0`) and its entrypoint builds config/route/view caches at every start. Rust is the release binary with its entrypoint's `migrate --force`.
- MySQL 8.4 with stock settings (128 MB buffer pool) and Mailpit, one container each, shared by both images. One database dump, created by the PHP image's own migrations plus `bench/seed.php`, is restored before each image's run and before every write-scenario run. The Rust image's two framework-table migrations (sessions/cache/queue rebuild) run on its first boot and again after each restore, as the upgrade path documents.
- Data: 1 team, 1 user, 50,000 contacts with email identities, 5 lists, 20 campaigns with 3 steps each, 10,000 recipients, 30,000 campaign_emails (Sent/Delivered/Opened/Replied, dispatched across the last 60 days with opened/replied timestamps), 30,000 tracked links, one SMTP connection to Mailpit. A 21st draft campaign with 2,000 recipients feeds the send test.
- Load: k6 0.54 (`bench/load.js`), 30 s warm-up then 3 x 60 s measured runs per scenario and concurrency, median reported. Requests/s is `http_reqs.rate`; latency is `http_req_duration` p(50)/p(95)/p(99); errors are `http_req_failed` with 2xx-3xx expected.
- Authenticated scenarios reuse one logged-in session cookie per image, as asked; the Inertia scenarios send `X-Inertia: true` and the page's own `X-Inertia-Version`.
- Write scenarios ask for one distinct tracker/hash per request from the seeded 30k pool, and each run starts from the restored dump (the app container is restarted so it boots against the restored tables).
- Send throughput: the seeded draft campaign is started through the app's own `POST /{team}/campaigns/{id}/start`, `campaigns:dispatch-due` runs in a loop while a single queue worker sends, timed from the first non-empty dispatch until Mailpit holds 2,000 messages.

## Caveats

- **Campaign page re-measured after a fix.** The first run (Rust at `dbbc407`) had Rust's campaign page at 0.92x / 0.80x / 0.77x. Rust `5d37e06` batches its per-contact email lookups and per-email counts (37 statements per request vs PHP's 46, measured with MySQL's general log, `bench/qcount.py`). Both images' campaign scenario was then re-measured on a freshly created MySQL volume, after the original one was corrupted by a sandbox stop, which is why both PHP and Rust are faster on that page than in the other tables. The cold-start figures in the Resources table come from that second boot. The other scenarios are from the first session.

- **PHP's HTML pages could not run with the shipped nginx config.** At 432e3b6 the image's nginx uses the stock 4 KB FastCGI header buffer, while `AddLinkHeadersForPreloadedAssets` emits a ~4.3 KB `Link` header on every full page; nginx answered `502` (`upstream sent too big header`) for `/login`, `/dashboard`, `/contacts` and the campaign page. The PHP container therefore mounts `bench/nginx-bench.conf` (`fastcgi_buffer_size 16k`). That is the only deviation from either image's shipped configuration; buffer size does not change the application work. Without it PHP has no numbers at all for four of the seven scenarios.
- PHP-FPM keeps the image's default pool: `pm = dynamic`, `pm.max_children = 5`. At concurrency 50 requests queue behind five workers; that is the shipped image's ceiling, not a tuning artefact.
- The authenticated scenarios share one session cookie (as specified). Both applications persist that session row to MySQL on every request, and the 50k-contact contacts page filesorts (`ORDER BY created_at` has no index), so those scenarios are bound by the 2-core MySQL rather than by the app processes; their ratio mostly reflects how much per-request SQL each application issues.
- Each write run starts from the restored dump with 30k unopened trackers/hashes. The busiest run issued 28,066 requests, so every request in every run hit a distinct tracker or hash and the write path was always the first-open path.
- The click scenario measures the application's 302 only (redirects are not followed), so the outbound destination is never fetched.
- Write runs restore the database and restart the app container between runs. PHP then rebuilds its config/route/view caches, Rust re-runs its two framework-table migrations; the 30 s warm-up covers opcache refill. Neither image is restarted between the read-only scenarios' three runs.
- Send throughput was measured twice per image, back-to-back in alternating order, after restoring the dump and recreating Mailpit each time: its message store accumulates every message and slows both images, so the same test at the end of the session-long runs took 326 s (PHP) and 291 s (Rust). `dispatch-due` is driven in a loop rather than by the once-a-minute scheduler, which would dominate the timing; both images batch 200 dispatches per invocation.
- MySQL keeps its stock 128 MB buffer pool and is shared by both images; the scenario order is identical for both, and the median of three runs is reported.
- The 28.5 MB database dump and raw k6 files live only in the sandbox; `bench/results/` is not committed.
