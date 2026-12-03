> Historical: the brief the two porting agents worked from. The PHP source it refers to under `legacy/` was
> deleted once the port finished; `php-schema.sql`, `php-routes.json` and `wayfinder/` here are the PHP
> application's output that the port was checked against.

# Campaigns → Laravel for Rust: brief for workers

The PHP app (Laravel 13, Inertia React) is being rewritten as a Laravel for Rust 0.1.4 app at the repo root.
The PHP lives under `legacy/` as the reference; delete each PHP file in the commit that ports it.
`legacy/spec/` holds the PHP oracle's output: `php-schema.sql`, `php-routes.json`, `wayfinder/` (the TS route
helpers the frontend imported).

## Read first
- `AGENTS.md`-style guides: `.agents/` is gitignored, so read the framework docs directly:
  `~/.cargo/registry/src/*/laravel-rust-0.1.4/docs/*.md` (on the sandbox: `$CARGO_HOME/registry/src/*/laravel-rust-0.1.4/docs`).
  Never guess an API from Laravel PHP; grep the docs or crate source.
- Existing code to match: `src/models/*` (all 23 models done), `src/http/handlers/{dashboard,settings,sessions}.rs`,
  `src/support/{scoped,toast,teams}.rs`, `src/routes/web.rs`, `tests/{auth,support/mod}.rs`.

## Conventions already decided
- Team pages live under `/{current_team}` with `Authenticate`, `RequireVerifiedEmail`, `ensure_team_membership`.
  Handlers take `Bound(team): Bound<CurrentTeam>` (slug, excludes soft-deleted). Never `team: Team`.
- A team-owned record bound from the URL must be checked with `support::scoped::TeamScoped::in_team(&team)`
  (404 for another team or a soft-deleted contact). `Contact::for_team` already excludes `deleted_at`.
- Keep PHP URLs, HTTP methods, Inertia component names and prop shapes byte-identical: the React pages in
  `resources/js/pages/**` are not to change except where a route helper import must. Check each page's props type.
- Toasts: `support::toast::success("...")` (shape `{type, message}`).
- Enum string values must match PHP (see `src/models/*`).
- Route helpers for the frontend come from `resources/routes/manifest.json` via `resources/routes/generate.mjs`.
  When you register a route, remove its name from `PENDING` in `tests/routes_manifest.rs`.
- Placeholders' `owner_type` is `App\Models\EmailTemplate` (`models::EMAIL_TEMPLATE_MORPH`).
- One feature test file per area under `tests/`, ported from the matching Pest files in `legacy/tests/` —
  port the behaviour cases, not framework trivia.
- Commits: one per area, message says what now works and the test result. No AI attribution.

## Building (Boat sandbox, never on ai-om)
- Your sandbox id is given in your task. Push the worktree with `boat push <id> <worktree> --to /home/user/app`
  (tracked + untracked, honours .gitignore), then `boat exec <id> -- bash -lc 'cd /home/user/app && cargo test'`.
  `boat exec` output is JSON (`stdout`, `stderr`, `exitCode`). Its default timeout is 30 s, so always pass
  `--timeout 1800` for cargo (a cold build is several minutes), e.g.
  `boat exec --timeout 1800 <id> -- bash -lc 'cd /home/user/app && cargo test > /tmp/t.log 2>&1; echo EXIT=$?; tail -40 /tmp/t.log'`.
- First time: `cp .env.example .env && cargo run -q -- key:generate`.
- Gate before every commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
- Rust 1.100 and mysql-server/sqlite3 are installed; Docker is available.
