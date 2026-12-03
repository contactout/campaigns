# End-to-end verification

`docker/e2e` runs the production image against a real MySQL, a real SMTP server (Mailpit)
and a real browser (Playwright/Chromium), and drives the application the way a person
would: register, verify, log in, connect a mailbox, import contacts, build a template and a
campaign, send it, open and click the tracked links, unsubscribe, and invite a teammate.

Everything runs in Docker. The host needs `docker`, `node` and `curl` only.

## Run it

```sh
docker/e2e/run.sh
```

The script generates an `APP_KEY`, builds `campaigns:e2e` from the repository `Dockerfile`,
starts the stack, waits for `/up`, installs `playwright-core` and Chromium on first use, and
runs `docker/e2e/flow.mjs`. On success it tears the stack down (with its volumes); on failure
it leaves it running so the logs can be read. `KEEP=1` keeps it up either way and
`SKIP_BUILD=1` reuses the image already built.

Services (compose project `campaigns-e2e`):

| service     | what it is                                                                     |
| ----------- | ------------------------------------------------------------------------------ |
| `app`       | the release image on <http://localhost:8080>, migrations run by the entrypoint |
| `queue`     | `campaigns queue:work`                                                         |
| `scheduler` | `campaigns schedule:work` (`campaigns:dispatch-due` every minute)              |
| `mysql`     | MySQL 8.4, database `campaigns`                                                |
| `mailpit`   | SMTP on `localhost:1025`, API/UI on <http://localhost:8025>                    |

Mailpit is both the application mailer (`MAIL_MAILER=smtp`, `MAIL_HOST=mailpit`) and the
campaign SMTP connection the flow creates through the UI, so verification links, password
resets, invitations and campaign email all land in one mailbox.

## What the flow checks

1. **Registration and verification.** A new user registers, is sent to the verify-email page,
   the verification mail arrives, and its signed link lands on `/{team}/dashboard`.
2. **Sessions and passwords.** Log out, log in, request a password reset, read the reset mail,
   set a new password, and log in with it.
3. **Mailer connection.** An SMTP connection to `mailpit:1025` (encryption none) is created and
   verified, and the connection shows as Verified.
4. **Contacts.** Two contacts are created through the dialog and a three-row CSV is imported
   through the import modal; the import runs on the queue and the table shows all five.
5. **Template.** A template is created, given a `{{name}}` merge field and a link in the rich
   text editor, and saved.
6. **Campaign and send.** A campaign is created on the verified connection, the template is
   applied to a day-0 step at an early hour (a day-0 step with no time defaults to 09:00
   recipient-local, which is still in the future for most of the day; an early time makes the
   send fall back to "about now"), both contacts are added as recipients, the campaign is started, and
   `campaigns:dispatch-due` plus the queue worker deliver one mail per recipient. Each mail is
   asserted for merged fields, `List-Unsubscribe` headers, the tracking pixel and a rewritten
   link.
7. **Tracking and unsubscribe.** The pixel URL returns a GIF and the tracked link redirects to
   the original destination; the campaign page shows the open; the unsubscribe link is opened in
   the browser and confirmed; the recipient is listed Unsubscribed; and a second campaign to the
   same contacts mails the still-subscribed contact but not the unsubscribed one.
8. **Teams.** A second person is invited from team settings and the invitation mail arrives.

It also checks `/up`, that every container is running with no restarts, and that the
`app`, `queue` and `scheduler` logs contain no `ERROR` or `panic` lines.

## Output

`docker/e2e/out/` (gitignored) holds a screenshot per step, `failure.png` when a step fails,
`requests.log` with every navigation and Inertia response, and `compose.log` with the stack's
logs after the run. The flow prints every rendered value it asserts on, and a per-step
summary at the end.

## Reusing the sandbox

The flow is deterministic but each run registers a new user and team, so it can be run
repeatedly against the same stack without cleaning anything up.
