<!-- Included by the VitePress page `docs-site/architecture.md` (region `body`). Keep new sections inside that region. -->

# Architecture

A tour of how Campaigns is put together. For deployment, see the [README](../README.md).

<!-- #region body -->

## Stack

Laravel for Rust 0.1 on axum and tokio: one `campaigns` binary serves the web app, the queue
worker and the scheduler. The UI is Inertia with React and Tailwind 4. SQLite locally and
MySQL 8.4 in production, both through sqlx. Queue, cache, and sessions all use the
**database** driver, so no Redis is required.

The application's own mail (verification links, password resets, invitations) goes out through
a lettre SMTP driver that reads the same `MAIL_*` settings; campaign mail goes through each
connection's provider and IMAP is read with async-imap. Sign-in, registration, password resets,
email verification and password confirmation are handlers in `src/http/handlers/`, not a
framework package: there is no Fortify.

The typed route helpers the pages import (`@/routes/...`) are generated from
`resources/routes/manifest.json` by `npm run routes` into `resources/js/routes/`.
`tests/routes_manifest.rs` fails when an entry there no longer matches a registered route.

In Docker Compose, Caddy terminates TLS and proxies to `app` (the `campaigns` binary on port
8080). Two more containers run the same image: `queue` (`campaigns queue:work`) and
`scheduler` (`campaigns schedule:work`). Only `app` runs `campaigns migrate --force`, at
startup; the other two wait for its health check.

## Domain model

Everything is owned by a **team**. Team pages live under `/{current_team}/...`. The
`{current_team}` parameter resolves to a `CurrentTeam` (the team with that slug, deleted teams
excluded) and handlers take it as `Bound(team): Bound<CurrentTeam>`. The
`ensure_team_membership` middleware (`src/http/middleware/team_membership.rs`) answers `403` to
non-members and switches their current team to it. A record bound from the URL is then checked
with `support::scoped::TeamScoped::in_team`, which answers `404` for another team's record or a
soft-deleted contact, so the URL never reveals that it exists. There are no policies: the
middleware carries the authorization and queries filter on `Model::for_team(team_id)`.

| Concept            | Models                                                                           | Notes                                                                                                                                                                                                                                           |
| ------------------ | -------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Teams              | `Team`, `Membership`, `TeamInvitation`                                           | Users belong to many teams with a role and permissions (`TeamRole`, `TeamPermission` in `src/models/team.rs`). Expired invitations are pruned daily.                                                                                            |
| Contacts           | `Contact`, `ContactIdentity`, `ContactField`, `ContactProperty`, `ContactImport` | A contact has identities (email, phone) and custom properties defined by team-level fields (the spreadsheet's custom columns). `ContactImport` tracks a CSV import's progress.                                                                  |
| Lists              | `ContactList` (pivot `contact_list`)                                             | Lists group contacts; the UI shows them as tabs in the contacts spreadsheet.                                                                                                                                                                    |
| Mailer connections | `MailerConnection`                                                               | A sending inbox of type SMTP (optional IMAP), Gmail, or Outlook (`MailerType`). Its status is a `MailerConnectionStatus`, with a display status derived from it and any recorded failure; it also keeps rate-limit state and `last_checked_at`. |
| Campaigns          | `Campaign`, `CampaignStep`                                                       | A campaign belongs to a team, uses a mailer connection, and has ordered steps. Lifecycle in `CampaignStatus`.                                                                                                                                   |
| Recipients         | `Recipient`                                                                      | Links a contact to a campaign and tracks progress (`RecipientStatus`), including replied, bounced, and unsubscribed.                                                                                                                            |
| Campaign emails    | `CampaignEmail`                                                                  | One row per recipient per step: scheduled time, message and thread IDs, status (`EmailStatus`), and open/reply timestamps.                                                                                                                      |
| Templates          | `EmailTemplate`, `TemplateFolder`, `Signature`, `Placeholder`                    | Reusable content for the step editor; placeholders are merge fields rendered per contact.                                                                                                                                                       |
| Tracking           | `EmailOpen`, `TrackedLink`, `LinkClick`                                          | Open events, rewritten links, and click events.                                                                                                                                                                                                 |
| Unsubscribe        | `Unsubscribe`                                                                    | Per-team suppression list of addresses and `@domain` entries, read through `support::suppression`.                                                                                                                                              |

The models live in `src/models/`, one file per area, and declare their columns, defaults and
relations with the `#[model]` attribute; status and type enums sit beside them.

## Campaign lifecycle

```mermaid
stateDiagram-v2
    [*] --> Draft: create or duplicate
    Draft --> Active: start (needs a step)
    Active --> Stopped: stop
    Stopped --> Active: resume
    Draft --> Archived: archive
    Active --> Archived: archive
    Stopped --> Archived: archive
```

Starting a campaign records `started_at` the first time and queues `SeedCampaignEmails`
(`src/jobs/seed_campaign_emails.rs`); only `Active` campaigns send. Use **Stop** to stop an
active campaign and **Resume** to continue a `Stopped` campaign (a `Draft` uses **Start**).
Stopping keeps scheduled emails in place, and resuming keeps the original `started_at`, so later
steps stay on the days they were planned for. Duplicating creates a new `Draft`.
`CampaignStatus` also defines `Completed`, which no action sets yet.

The actions behind those buttons are functions in `src/actions/campaigns.rs`
(`start_campaign`, `stop_campaign`, `update_campaign`, `archive_campaign`,
`duplicate_campaign`); handlers in `src/http/handlers/campaigns.rs` validate the form and call
them.

### Editing a running campaign

- **Reordering steps** (`reorder_steps`) must list every step of the campaign exactly once, and is
  refused once the campaign has started. Steps are ordered by `sequence`, then by id.
- **Deleting a step** (`delete_step`) is refused once any of its emails has gone out, so sent
  history and thread ids are kept. Recipients still waiting on the step move to the following step,
  or are completed if it was the last one.
- **Switching the connection** (`update_campaign`, which repoints the unsent emails on the way)
  moves the campaign's pending and scheduled emails to the new connection and clears any deferral
  for the old one. Clearing the connection leaves them where they are. Next steps are scheduled on
  the campaign's current connection, falling back to the previous email's connection only when the
  campaign has none.

Deleting a step, switching the connection, and `CampaignStepScheduler` (seeding first steps and
scheduling next steps) lock the campaign row, so an edit can't strand a recipient whose next step
is being scheduled at the same moment. They run in `db::transaction_with_attempts`, which retries on
deadlocks and SQLite `database is locked` errors. One race remains: an email already being sent
when its step is deleted loses its sent record.

## Sending pipeline

```mermaid
flowchart TD
    start([Start campaign]) --> seed[[SeedCampaignEmails job]]
    seed -->|CampaignStepScheduler| scheduled[(Scheduled CampaignEmail rows)]
    cron[[scheduler, every minute:<br/>campaigns:dispatch-due]] -->|due emails of active campaigns| scheduled
    scheduled -->|one SendEmail job per email| job[[SendEmail on the queue worker]]

    job --> checks{Still due, campaign active,<br/>address present and not suppressed?}
    checks -->|no| failed([Failed or skipped])
    checks -->|yes| conn{Connection usable now?}
    conn -->|inactive| deferConn([Deferred: re-checked hourly])
    conn -->|outside the sending window, at the<br/>daily limit, or inside the minimum interval| deferLater([Deferred: rescheduled within the sending window])
    conn -->|yes| render[Render placeholders, rewrite links,<br/>add unsubscribe link and open pixel]
    render --> mailer[CampaignMailer: SMTP, Gmail, or Outlook]
    mailer -->|sent| next([Sent: next step scheduled])
    mailer -->|recipient rejected| bounced([Bounced: address suppressed])
    mailer -->|transient error| retry([Retried with backoff, failed after 5 attempts])
    mailer -->|auth or connection error| deactivated([Connection deactivated, email deferred])
```

In detail, `campaigns:dispatch-due` (`src/console/dispatch_due_campaign_emails.rs`) takes due,
scheduled emails of active campaigns, oldest first, in batches of 200. Connections at their daily
sending limit are left out until the limit refreshes, so their backlog can't crowd out other
connections. Connections with a minimum interval also stay out of the batch; each gets its oldest
due email instead, once its last send is outside the interval. Each email is queued once:
`SendEmail::dispatch_once` (`src/jobs/send_email.rs`) holds a cache marker keyed on the email so a
backlog is not queued again on every run. The job carries the email row, without its relations.
Each `SendEmail` job then calls `send_email` (`src/services/mail/send.rs`), which:

- takes a short cache lock on the email, so two workers never send it; a job that cannot take the
  lock leaves the email scheduled for the next minute
- skips unless the email is still scheduled and due; a job whose email was deleted while queued is
  dropped
- skips if the campaign is not active
- fails if the address is missing or suppressed, or no connection is set (the email's own
  connection, else the campaign's)
- defers an hour if the connection is not active (flagged for resume)
- reschedules to the next allowed moment if the recipient's sending window is closed right now
- resets the connection's daily send counter when the UTC day rolls over (`src/services/mail/quota.rs`)
- holds the email until the limit refreshes (the next UTC midnight, moved onto the sending window)
  if the connection is at its daily limit
- defers to the end of the connection's minimum interval since its last send (within the sending window)
- renders placeholders (`PlaceholderRenderer`, `src/services/mail/placeholder.rs`): contact values
  are HTML-escaped in the body and filled as plain text in the subject; `{{signature}}` escapes the
  connection's plain-text signature and converts its newlines to HTML line breaks
- rewrites links, decoding HTML entities in each `href` first, and adds the unsubscribe link and
  the open pixel (`build_body`, `src/services/mail/body.rs`)
- reserves the send against the daily limit with a conditional increment, tied to the current UTC
  day, so concurrent workers can't exceed it; a failed send gives the slot back to that same day
- sends via the `CampaignMailer` for the connection type
- records the connection that sent the email, which replies and bounces are matched on
- schedules the recipient's next step on the campaign's current connection (`CampaignStepScheduler`)

`support::suppression` holds the suppression rules for sending, enrollment (`add_recipients`),
CSV import (`ImportContactsFromCsv`), and the unsubscribe page: a contact is skipped when it has `do_not_contact_at` set, a
bounced, unsubscribed, or do-not-contact status, or any of its addresses matches the team's
`unsubscribes` list exactly or by an `@domain` entry (entries are stored lowercased). Hard bounces,
from a send-time rejection or an inbound report with a `Status: 5.x.x` line, a `55x 5.x.x` reply,
or a bare `55x` reply opening a line or `smtp;` diagnostic, bounce the contact and are added to
that list. Other bounce reports, including delay reports (`Status: 4.x.x` or `Action: delayed`),
5.7.x refusals, full mailboxes (5.2.2 or bare 552), and bare replies blaming a relay, spam, a
blocklist, SPF or DMARC, bounce only the recipient. A qualifying enhanced code such as 5.1.1 wins
over any bare refusal in the same report.

`CampaignStepScheduler` (`src/services/mail/scheduler.rs`) counts a step's `day` from the later of
the campaign start and the moment the recipient joined, then moves the result onto the campaign's
sending window (`SendingWindow`, `src/services/mail/window.rs`): the allowed weekdays and hour
range, evaluated in the recipient's timezone when it has one. Seeding reads only recipients that
are still missing their first-step email, in chunks of 200. Adding recipients checks and inserts
them in chunks of 500, so a large list stays under the database's placeholder limit.

`CampaignMailerResolver` (`src/services/mail/mailer.rs`) picks the implementation of the
`CampaignMailer` trait: `SmtpCampaignMailer` (`smtp.rs`), `GmailCampaignMailer` (`gmail.rs`, Gmail
API), or `OutlookCampaignMailer` (`outlook.rs`). OAuth tokens are refreshed by `OAuthTokenManager`
(`src/services/oauth/token.rs`). Send jobs make a single queue attempt; when the mailer throws,
`SendFailureClassifier` (`src/services/mail/failure.rs`) decides what the failure means:

- **Recipient** (SMTP 550/551/553/554 answering `RCPT TO`, unless it is a 5.7.x or relay policy
  refusal; Gmail 400 "Invalid To header"; Graph 400 `ErrorInvalidRecipients`): the email,
  recipient, and contact are marked bounced and the address joins the team's suppression list. The
  connection is left alone and no further steps are scheduled. The same SMTP codes after `MAIL FROM` or `DATA` reject the sender or the content, so
  they are retried as transient rather than bouncing every contact in turn.
- **Transient** (SMTP 4xx, timeouts and dropped connections, HTTP 429 and 5xx, Gmail 403 rate-limit
  reasons, and anything unrecognised): the email stays scheduled and is retried with exponential
  backoff (15 minutes doubling, capped at 6 hours, within the sending window). The fifth failed
  attempt marks it failed. The attempt count and last error are kept in `campaign_emails.data`.
- **Connection** (SMTP 530/534/535 or a failed login, HTTP 401 or non-rate-limit 403, missing OAuth
  tokens, `invalid_grant` on refresh): the connection is deactivated and the email is deferred.

Deferred emails carry `deferred_for_connection` in `data` and are re-checked hourly. When the
connection is verified again, or an OAuth connection is reconnected, `resume_deferred_emails`
(`src/actions/campaigns.rs`) reschedules them for the next moment the sending window allows.

## Threading follow-up steps

A step marked `is_threaded` is sent as a reply to the recipient's previous sent email. `send_email`
looks that email up and passes an `EmailThread` (`src/services/mail/data.rs`) to the mailer, then
stores the ids the next step needs on the sent email: `message_id` (RFC 5322, also used to match
replies), `thread_id` (the Gmail thread or Outlook conversation), and `reply_to_id` (the Graph
message id Outlook replies on). SMTP sets `In-Reply-To`/`References`; Gmail files the message into
the thread id; Outlook creates the reply on the previous message. An unthreaded step, or a threaded
step whose previous email has no ids, starts a new conversation.

Provider thread and message ids only exist in the mailbox that sent the previous email. If the
campaign has since moved to another connection, only the Message-ID is passed on: SMTP and Gmail
still thread the follow-up through `In-Reply-To`/`References`. Outlook starts a new conversation,
because Graph's JSON `sendMail` only accepts custom `x-` headers.

Message construction (`src/services/mail/message.rs`) builds one MIME message with HTML and
plain-text alternatives for both SMTP and Gmail; the plain text keeps link destinations and drops
the tracking pixel. Outlook builds its own.

## Replies and bounces

```mermaid
flowchart TD
    cron[[scheduler, every 10 minutes:<br/>campaigns:check-mailboxes]] --> job[[CheckConnectionMailbox job per connection]]
    job --> reader[Mailbox reader: IMAP, Gmail, or Outlook]
    reader -->|InboundMessage| bounce{Bounce report?}
    bounce -->|yes| matchB{Matches a sent email<br/>by Message-ID or failed address?}
    matchB -->|yes| permanent{Permanent failure?}
    permanent -->|yes| hard([Email, recipient, contact bounced;<br/>address suppressed])
    permanent -->|no| soft([Email and recipient bounced])
    matchB -->|no| ignored([Ignored])
    bounce -->|no| matchR{In-Reply-To or References<br/>match a sent email?}
    matchR -->|yes| replied([Email, recipient, contact marked replied])
    matchR -->|no| ignored
```

The scheduler runs `campaigns:check-mailboxes` (`src/console/check_campaign_mailboxes.rs`) every ten
minutes, which queues a `CheckConnectionMailbox` job (`src/jobs/check_connection_mailbox.rs`) per
active connection. `MailboxReaderResolver` (`src/services/mail/reader.rs`) selects a reader
(`ImapMailboxReader` in `imap.rs`, `GmailMailboxReader` in `gmail_reader.rs`, or
`OutlookMailboxReader` in `outlook_reader.rs`) that produces `InboundMessage` objects. The
`ProcessInboundMessage` processor (`src/services/mail/inbound.rs`) first skips mail sent from the
connection's own address: a threaded follow-up references the previous step and would otherwise
count as a reply. The Gmail query excludes it as well (`-from:me`). Next it checks for a bounce
report and matches it to the latest email the connection sent, by the Message-ID it refers to or
else by the failed recipient address. Bounce reports often carry `In-Reply-To`/`References`, so this
runs before reply matching. Other messages are matched to a sent email via those headers (a reply).
Message-IDs match with or without angle brackets, because IMAP strips them. Either way the email,
recipient, and contact status is updated, and processing the same message twice changes nothing.
Unmatched messages are ignored.

For Gmail, the reader walks the message's whole MIME tree. It prefers plain text over HTML, and
fetches delivery-status parts that Gmail stores as attachments, so multipart bounce reports keep
their `Status:` line.

`check_mailbox` (`src/services/mail/mailbox.rs`) uses `last_checked_at` as the poll cursor:
everything received before it has been processed. A connection that was never polled starts from
when it was created. A failed read throws and leaves the cursor where it was. A Gmail or Outlook
check reads at most 100 messages, oldest first:

- A complete batch moves the cursor to when the check started, so mail that arrives during a slow
  poll is read again next time.
- A truncated batch moves the cursor to the second of the newest message processed, and the next
  run carries on from there.
- If more mail landed in one second than a run takes, the processed message ids for that second are
  checkpointed in the cache. The second is drained over several runs before the cursor moves past it.

The IMAP reader is not bounded this way, because IMAP `SINCE` only has day precision.

## Tracking and unsubscribe

Public routes in `src/routes/web.rs` sit outside the authenticated team group:

- `GET /t/o/{campaign_email:tracker}` serves the 1x1 open pixel and records an `EmailOpen`
  (`src/http/handlers/tracking.rs`).
- `GET /t/c/{tracked_link}` records a `LinkClick` for a `TrackedLink` and redirects to the original
  URL; the `TrackedLink` route key is its `hash`.
- `GET|POST /unsubscribe/{recipient}` is protected by a signed URL (`ValidateSignature`);
  confirming writes an `Unsubscribe` row and stops further sends to that address for the team. The
  POST carries no CSRF token, because mail providers send RFC 8058 one-click unsubscribes.

The tracking and unsubscribe URLs the sender embeds are built from the routes with `url::route`
and, for unsubscribe, `url::signed_route`, rather than stored as strings.

Opens and clicks are approximate: mail clients may prefetch or block images. Known proxy user
agents are ignored (`support::tracking_user_agent`), and a click records an open as well, because a
blocked pixel leaves no other trace that the message was read. Link rewriting and the pixel can each
be turned off per campaign; the unsubscribe link is always added.

## Directory conventions

| Path                          | Convention                                                                                                                                                                    |
| ----------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `src/models/`                 | One file per area: `#[model]` structs with their columns, relations and status enums. Queries start from `Model::query()`.                                                    |
| `src/http/handlers/`          | One module per domain. Inertia pages and redirects; handlers validate and stay thin, calling actions.                                                                         |
| `src/http/middleware/`        | `ensure_team_membership` (team authorization) and `HandleInertiaRequests` (shared Inertia props).                                                                             |
| `src/http/params.rs`          | Route parameters whose names differ from their model (`{list}`, `{template}`, `{step}`, ...).                                                                                 |
| `src/actions/<domain>.rs`     | Single-purpose write functions (`create_campaign`, `start_campaign`, ...).                                                                                                    |
| `src/support/scoped.rs`       | `TeamScoped::in_team`: the team and soft-delete check for records bound from the URL.                                                                                         |
| `src/services/mail/`          | Mailers, mailbox readers, message building, rendering, scheduling, sending limits and the failure classifier, behind the traits in `mailer.rs`, `reader.rs` and `inbound.rs`. |
| `src/services/oauth/`         | Google and Microsoft OAuth clients plus `OAuthTokenManager`.                                                                                                                  |
| `src/services/system_mail.rs` | The lettre SMTP driver for the application's own email.                                                                                                                       |
| `src/jobs/`                   | Queue jobs (`SendEmail`, `SeedCampaignEmails`, `CheckConnectionMailbox`, `ImportContactsFromCsv`).                                                                            |
| `src/console/`                | Scheduled commands; the schedule is defined with `#[schedule::tasks]` in `src/console/mod.rs`.                                                                                |
| `src/routes/web.rs`           | Every web route, grouped by middleware.                                                                                                                                       |
| `resources/js/pages/`         | Inertia pages, one directory per domain. Layouts are mapped in `resources/js/app.tsx`.                                                                                        |
| `resources/js/routes/`        | Generated (gitignored) from `resources/routes/manifest.json` by `npm run routes`; import `@/routes/...` instead of hardcoding paths.                                          |
| `database/migrations/`        | Migrations, run by `campaigns migrate`.                                                                                                                                       |
| `tests/`                      | `#[laravel::test]` tests, one file per area, with shared fixtures in `tests/support/`.                                                                                        |

<!-- #endregion body -->
