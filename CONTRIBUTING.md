# Contributing

Thanks for helping improve Campaigns.

## Development setup

Rust **1.99+**, Node **24**, and SQLite (default) or MySQL. `npm run dev` starts the server,
queue worker, scheduler and Vite together, restarting the Rust processes when code changes:

```bash
cp .env.example .env
cargo run -- key:generate
cargo run -- migrate
npm ci
npm run dev            # or: npm run build && cargo run
```

The manual equivalent, in separate terminals, is the binary for each role plus Vite:

```bash
cargo run              # the app on http://localhost:8000
cargo run -- queue:work
cargo run -- schedule:work
npm run dev:vite
```

For anything that sends mail (SMTP connections, invitations), use a local mail catcher such as
[Mailpit](https://mailpit.axllent.org/) and point `MAIL_HOST` / `MAIL_PORT` at it.

Production self-hosting uses Docker Compose — see [README.md](https://github.com/contactout/campaigns/blob/main/README.md).

## Before you open a PR

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test -- --test-threads=2
npm run types:check
npm run check
```

`npm run types:check` regenerates the route helpers from `resources/routes/manifest.json` and
then type-checks the pages, so a page importing a helper that no longer exists fails. `cargo test`
runs the suite on SQLite; pass `--test-threads=2`, because the framework's per-test SQLite copies
race at boot when every test runs at once (`database is locked`). CI runs it exactly that way.

- Prefer small, focused pull requests
- Add or update tests for backend behaviour changes: `#[laravel::test]` tests in `tests/*.rs`,
  one file per area, with shared fixtures in `tests/support/`
- Do not commit `.env`, secrets, or personal OAuth credentials
- Match existing code style: `cargo fmt`, Clippy with `-D warnings`, and the project's
  Prettier/ESLint rules through `vp check`

## AI assistants

Project rules for AI coding assistants live in `.ai/rules/` and are committed; start at
`.ai/rules/index.md` to find the rule file for the path you are editing.

`.agents/skills/`, `AGENTS.md` and `CLAUDE.md` are gitignored: they hold agent instructions and
skills written locally for an assistant, so don't commit them. The framework's own guides ship
with the crate — read them under `$CARGO_HOME/registry/src/*/laravel-rust-*/docs/` (for example
`routing.md`, `models.md`, `queries.md`, `queues.md`, `inertia.md`, `testing.md`) before reaching
for an API. Laravel PHP's documentation is not a reference for this app's code.

## Scope notes

Campaigns is email-campaign focused. Large new surfaces (SMS, non-email steps, AI composer,
billing) should be discussed in an issue first.

## Code of conduct

This project follows the [Code of Conduct](https://github.com/contactout/campaigns/blob/main/CODE_OF_CONDUCT.md). Report security issues
privately via [SECURITY.md](https://github.com/contactout/campaigns/blob/main/SECURITY.md).

## License

By contributing, you agree that your contributions are licensed under the MIT License
([LICENSE](https://github.com/contactout/campaigns/blob/main/LICENSE)).
