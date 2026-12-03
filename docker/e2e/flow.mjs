// The end-to-end flow: a real browser against the production image, MySQL and a real
// SMTP server (Mailpit), asserting what the pages actually render and what actually
// arrives in the mailbox.
//
// Run through docker/e2e/run.sh. Screenshots go to docker/e2e/out/.
import { execFileSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { chromium } from 'playwright-core';

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, '..', '..');
const out = join(here, 'out');
mkdirSync(out, { recursive: true });

const BASE = process.env.E2E_BASE ?? 'http://localhost:8080';
const MAILPIT = process.env.E2E_MAILPIT ?? 'http://localhost:8025';
const COMPOSE_FILE = 'docker/e2e/docker-compose.e2e.yml';

const run = Date.now().toString(36);
const PASSWORD = 'e2e-password-1';
const NEW_PASSWORD = 'e2e-password-2';
const EMAIL = `e2e-${run}@example.test`;
const CONTACTS = [
    { name: `Ada E2E ${run}`, email: `ada-${run}@example.test` },
    { name: `Grace E2E ${run}`, email: `grace-${run}@example.test` },
];
const IMPORTED = [
    { name: `Import One ${run}`, email: `import1-${run}@example.test` },
    { name: `Import Two ${run}`, email: `import2-${run}@example.test` },
    { name: `Import Three ${run}`, email: `import3-${run}@example.test` },
];
const INVITEE = `invitee-${run}@example.test`;
const TEMPLATE_NAME = `E2E Template ${run}`;
const CAMPAIGN_NAME = `E2E Campaign ${run}`;
const CAMPAIGN_TWO_NAME = `E2E Follow-up ${run}`;

// ---------------------------------------------------------------------------
// Reporting
// ---------------------------------------------------------------------------

const steps = [];
let current = null;

function beginStep(number, name) {
    current = { number, name, passed: 0, failed: [], done: false };
    steps.push(current);
    console.log(`\n=== STEP ${number}: ${name}`);
}

function say(...parts) {
    console.log('   ', ...parts);
}

function check(ok, label, value) {
    const shown =
        value === undefined
            ? ''
            : ` — ${typeof value === 'string' ? value : JSON.stringify(value)}`.slice(
                  0,
                  700,
              );

    console.log(`    ${ok ? 'PASS' : 'FAIL'}  ${label}${shown}`);

    if (ok) {
        current.passed += 1;
    } else {
        current.failed.push(label);
        throw new Error(`check failed: ${label}`);
    }
}

function checkEqual(actual, expected, label) {
    check(
        actual === expected,
        label,
        `${JSON.stringify(actual)} (expected ${JSON.stringify(expected)})`,
    );
}

// ---------------------------------------------------------------------------
// Mailpit
// ---------------------------------------------------------------------------

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function mailpitRequest(path) {
    const response = await fetch(`${MAILPIT}${path}`);
    if (!response.ok) {
        throw new Error(`mailpit ${path} -> ${response.status}`);
    }
    return response;
}

async function mailMessages() {
    const body = await (
        await mailpitRequest('/api/v1/messages?limit=200')
    ).json();
    return body.messages ?? [];
}

async function messageDetail(id) {
    return (await mailpitRequest(`/api/v1/message/${id}`)).json();
}

async function messageRaw(id) {
    return (await mailpitRequest(`/api/v1/message/${id}/raw`)).text();
}

function recipientsOf(message) {
    return (message.To ?? []).map((to) => (to.Address ?? to).toLowerCase());
}

async function waitForMessage({ to, subject, since = 0, timeout = 60000 }) {
    const deadline = Date.now() + timeout;
    let seen = [];

    while (Date.now() < deadline) {
        seen = await mailMessages();
        const match = seen.find((message) => {
            const toMatch = recipientsOf(message).includes(to.toLowerCase());
            const subjectMatch =
                !subject || (message.Subject ?? '').includes(subject);
            const timeMatch =
                !since || new Date(message.Created).getTime() >= since - 3000;
            return toMatch && subjectMatch && timeMatch;
        });

        if (match) {
            return match;
        }

        await sleep(500);
    }

    throw new Error(
        `no mail to ${to}${subject ? ` about "${subject}"` : ''} within ${timeout}ms; mailpit holds ${seen.length} message(s) for ${[...new Set(seen.flatMap(recipientsOf))].join(', ')}`,
    );
}

async function messagesTo(address) {
    return (await mailMessages()).filter((message) =>
        recipientsOf(message).includes(address.toLowerCase()),
    );
}

function decodeEntities(value) {
    return value
        .replaceAll('&amp;', '&')
        .replaceAll('&quot;', '"')
        .replaceAll('&#39;', "'")
        .replaceAll('&apos;', "'")
        .replaceAll('&lt;', '<')
        .replaceAll('&gt;', '>');
}

function urlsIn(text) {
    const found = new Set();

    for (const match of text.matchAll(/https?:\/\/[^\s"'<>]+/g)) {
        found.add(decodeEntities(match[0]).replace(/[),.;]+$/, ''));
    }

    return [...found];
}

function headerBlock(raw) {
    return raw.split(/\r?\n\r?\n/)[0].replace(/\r?\n[ \t]+/g, ' ');
}

function headerValue(raw, name) {
    const line = headerBlock(raw)
        .split(/\r?\n/)
        .find((candidate) =>
            candidate.toLowerCase().startsWith(`${name.toLowerCase()}:`),
        );

    return line ? line.slice(line.indexOf(':') + 1).trim() : null;
}

// ---------------------------------------------------------------------------
// Browser helpers
// ---------------------------------------------------------------------------

let page;
let browser;

const shots = [];
const recentRequests = [];
const trace = [];

async function shot(name) {
    const file = join(
        out,
        `${String(steps.length).padStart(2, '0')}-${name}.png`,
    );
    await page.screenshot({ path: file, fullPage: true });
    shots.push(file);
    say(`screenshot ${file}`);
}

function visible(selector) {
    return page.locator(`${selector}:visible`).first();
}

async function waitFor(selector, timeout = 20000) {
    const locator = visible(selector);
    await locator.waitFor({ state: 'visible', timeout });
    return locator;
}

async function waitForText(text, timeout = 20000) {
    await page
        .getByText(text, { exact: false })
        .first()
        .waitFor({ state: 'visible', timeout });
}

async function poll(fn, label, timeout = 30000, interval = 500) {
    const deadline = Date.now() + timeout;

    while (Date.now() < deadline) {
        const value = await fn();

        if (value) {
            return value;
        }

        await sleep(interval);
    }

    throw new Error(`timed out waiting for ${label}`);
}

function dialog() {
    return page.locator('[role=dialog]:visible').first();
}

async function selectOption(trigger, optionText) {
    await trigger.click();
    await page
        .getByRole('option', { name: optionText, exact: false })
        .first()
        .click();
}

function compose(args, { composeFile = true } = {}) {
    const command = ['compose'];
    if (composeFile) {
        command.push('-f', COMPOSE_FILE);
    }
    command.push(...args);

    return execFileSync('docker', command, {
        cwd: repo,
        encoding: 'utf8',
        env: {
            ...process.env,
            APP_KEY: process.env.APP_KEY || `base64:${'A'.repeat(43)}=`,
        },
    });
}

function dispatchDue({ quiet = false } = {}) {
    const output = execFileSync(
        'docker',
        [
            'compose',
            '-f',
            COMPOSE_FILE,
            'exec',
            '-T',
            'app',
            'campaigns',
            'campaigns:dispatch-due',
        ],
        {
            cwd: repo,
            encoding: 'utf8',
            stdio: ['ignore', 'pipe', quiet ? 'ignore' : 'pipe'],
            env: {
                ...process.env,
                APP_KEY: process.env.APP_KEY || `base64:${'A'.repeat(43)}=`,
            },
        },
    );

    if (!quiet) {
        say(`dispatch-due: ${output.trim()}`);
    }

    return output;
}

function databaseValue(sql) {
    return compose([
        'exec',
        '-T',
        'mysql',
        'mysql',
        '-ucampaigns',
        '-pcampaigns',
        'campaigns',
        '-N',
        '-e',
        sql,
    ]).trim();
}

// ---------------------------------------------------------------------------
// The flow
// ---------------------------------------------------------------------------

async function main() {
    browser = await chromium.launch({
        headless: true,
        args: ['--no-sandbox', '--disable-dev-shm-usage'],
    });
    page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    page.on('console', (message) => {
        if (message.type() === 'error') {
            say(`browser console error: ${message.text()}`);
        }
    });
    // A ring buffer of document requests, printed when a step fails.
    page.on('request', (request) => {
        if (request.resourceType() === 'document') {
            recentRequests.push(`${request.method()} ${request.url()}`);
            if (recentRequests.length > 40) {
                recentRequests.shift();
            }
        }
    });
    // Every navigation and Inertia visit, for diagnosing a failed run after the fact.
    page.on('response', (response) => {
        const request = response.request();
        const kind = request.resourceType();
        if (kind === 'document' || kind === 'xhr' || kind === 'fetch') {
            trace.push(
                `${response.status()} ${request.method()} ${request.url()} inertia=${response.headers()['x-inertia'] ?? ''} location=${response.headers()['x-inertia-location'] ?? ''}`,
            );
        }
    });
    page.on('framenavigated', (frame) => {
        if (frame === page.mainFrame()) {
            trace.push(`NAV ${frame.url()}`);
        }
    });

    await step1Register();
    const teamSlug = new URL(page.url()).pathname.split('/')[1];
    say(`team slug: ${teamSlug}`);

    await step2PasswordReset(teamSlug);
    await step3MailerConnection(teamSlug);
    await step4Contacts(teamSlug);
    await step5Template(teamSlug);
    await step6Campaign(teamSlug);
    await step7TrackingAndUnsubscribe(teamSlug);
    await step8TeamInvitation(teamSlug);

    await finalChecks();

    console.log('\n=== SUMMARY');
    summarize();
}

function summarize(failedAt = null) {
    for (const step of steps) {
        const passed = step.failed.length === 0 && step !== failedAt;
        console.log(
            `STEP ${step.number} ${passed ? 'PASS' : 'FAIL'} (${step.passed} checks) ${step.name}`,
        );
    }
    const flowSteps = steps.filter((step) => step.number <= 8);
    const passedSteps = flowSteps.filter(
        (step) => step.failed.length === 0 && step !== failedAt,
    ).length;
    console.log(`steps passed ${passedSteps}/8`);
}

async function step1Register() {
    beginStep(1, 'Register, read the verification mail, open its link');

    await page.goto(`${BASE}/register`);
    await page.locator('#name').fill('E2E Verifier');
    await page.locator('#email').fill(EMAIL);
    await page.locator('#password').fill(PASSWORD);
    await page.locator('#password_confirmation').fill(PASSWORD);
    await page.locator('[data-test=register-user-button]').click();
    await poll(
        async () => page.url().includes('/email/verify'),
        'the verify-email page',
        20000,
    );

    check(
        page.url().includes('/email/verify'),
        'register redirects to the verify-email page',
        page.url(),
    );
    say(
        `page text: ${(await page.locator('body').innerText()).replaceAll('\n', ' | ').slice(0, 300)}`,
    );
    await shot('register-verify');

    const mail = await waitForMessage({ to: EMAIL, subject: 'Verify' });
    const detail = await messageDetail(mail.ID);
    const body = `${detail.Text ?? ''}\n${detail.HTML ?? ''}`;
    const link = urlsIn(body).find((url) => url.includes('/email/verify/'));

    check(
        Boolean(link),
        'the verification mail carries a verification link',
        link,
    );
    say(`subject: ${detail.Subject}`);

    await page.goto(link);
    await poll(
        async () => /\/[^/]+\/dashboard/.test(new URL(page.url()).pathname),
        'the team dashboard',
        20000,
    );

    check(
        /\/[^/]+\/dashboard$/.test(new URL(page.url()).pathname),
        'the verification link lands on the team dashboard',
        page.url(),
    );
    say(
        `dashboard heading: ${await page
            .locator('h1')
            .first()
            .innerText()
            .catch(() => '(none)')}`,
    );
    await shot('dashboard-after-verification');
}

async function logout() {
    await page.goto(`${BASE}/dashboard`);
    await visible('[data-test=sidebar-menu-button]').click();
    // The menu's Settings item is hover-prefetched. Clicking straight through that hover leaves a
    // request in flight past the logout, and the framework then treats the guest's Settings visit as
    // `url.intended`, so the next login lands there instead of the dashboard. A person pauses on a
    // menu; the flow waits that pause out so its session checks are deterministic.
    await page.waitForTimeout(500);
    await visible('[data-test=logout-button]').click();
    await poll(
        async () => !new URL(page.url()).pathname.includes('/dashboard'),
        'the session to end',
        20000,
    );
}

async function login(password) {
    await page.goto(`${BASE}/login`);
    await page.locator('#email').fill(EMAIL);
    await page.locator('#password').fill(password);
    await page.locator('[data-test=login-button]').click();
    await poll(
        async () => /\/[^/]+\/dashboard/.test(new URL(page.url()).pathname),
        'the dashboard after login',
        20000,
    );
}

async function step2PasswordReset(teamSlug) {
    beginStep(2, 'Log out, log in, reset the password, log in with it');

    await logout();
    check(
        new URL(page.url()).pathname === '/',
        'logout ends the session and leaves the dashboard',
        page.url(),
    );
    say(`after logout: ${page.url()}`);

    await login(PASSWORD);
    check(
        page.url().includes(`/${teamSlug}/dashboard`),
        'login lands on the dashboard',
        page.url(),
    );
    await shot('login-dashboard');

    await logout();
    await page.goto(`${BASE}/forgot-password`);
    await page.locator('#email').fill(EMAIL);
    await page.locator('[data-test=email-password-reset-link-button]').click();
    await waitForText('We have emailed your password reset link', 20000).catch(
        () => {},
    );
    say(
        `forgot-password page: ${(await page.locator('body').innerText()).replaceAll('\n', ' | ').slice(0, 200)}`,
    );

    const mail = await waitForMessage({ to: EMAIL, subject: 'Reset' });
    const detail = await messageDetail(mail.ID);
    const link = urlsIn(`${detail.Text ?? ''}\n${detail.HTML ?? ''}`).find(
        (url) => url.includes('/reset-password/'),
    );

    check(Boolean(link), 'the reset mail carries a reset link', link);
    await shot('password-reset-mail');

    await page.goto(link);
    await waitFor('#password');
    await page.locator('#password').fill(NEW_PASSWORD);
    await page.locator('#password_confirmation').fill(NEW_PASSWORD);
    await page.locator('[data-test=reset-password-button]').click();
    await poll(
        async () =>
            /\/[^/]+\/dashboard/.test(new URL(page.url()).pathname) ||
            page.url().includes('/login'),
        'the post-reset page',
        20000,
    );
    say(`after reset: ${page.url()}`);
    await shot('password-reset-done');

    if (!/\/[^/]+\/dashboard/.test(new URL(page.url()).pathname)) {
        await login(NEW_PASSWORD);
    } else {
        await logout();
        await login(NEW_PASSWORD);
    }

    check(
        page.url().includes(`/${teamSlug}/dashboard`),
        'the new password logs in',
        page.url(),
    );
}

async function step3MailerConnection(teamSlug) {
    beginStep(3, 'Add an SMTP connection to Mailpit and verify it');

    await page.goto(`${BASE}/${teamSlug}/mailer-connections`);
    await visible('[data-test=connection-new]').click();
    const modal = dialog();
    await modal.locator('#name').fill('Mailpit SMTP');
    await modal.locator('#host').fill('mailpit');
    await modal.locator('#port').fill('1025');
    await modal.locator('#encryption').selectOption('none');
    await modal.locator('#from_email').fill('sender@campaigns.test');
    await modal.locator('#from_name').fill('Campaign Sender');
    await modal.getByRole('button', { name: 'Create connection' }).click();
    await poll(
        async () =>
            (await page.locator('[data-test=connection-row]').count()) > 0,
        'the connection row',
        20000,
    );

    const row = page.locator('[data-test=connection-row]').first();
    say(`connection row: ${(await row.innerText()).replaceAll('\n', ' | ')}`);
    await shot('connection-created');

    await row.locator('[data-test=connection-verify]').click();
    await poll(
        async () =>
            (await row.innerText()).includes('Verified') ||
            (await page
                .locator('[data-test=connection-failure-banner]')
                .count()) > 0,
        'the connection verification result',
        30000,
    );

    const rowText = (await row.innerText()).replaceAll('\n', ' | ');
    check(
        rowText.includes('Verified'),
        'the SMTP connection verifies against Mailpit',
        rowText,
    );
    say(
        `status badge: ${await row
            .locator('[class*=badge], span')
            .first()
            .innerText()
            .catch(() => '(unknown)')}`,
    );
    await shot('connection-verified');
}

async function step4Contacts(teamSlug) {
    beginStep(4, 'Create two contacts by the UI and import a three-row CSV');

    await page.goto(`${BASE}/${teamSlug}/contacts`);

    for (const contact of CONTACTS) {
        await page.goto(`${BASE}/${teamSlug}/contacts`);
        await visible('[data-test=contacts-new-button]').click();
        const modal = dialog();
        await modal.locator('#name').fill(contact.name);
        await modal.locator('#email').fill(contact.email);
        await modal.getByRole('button', { name: 'Create contact' }).click();
        await poll(
            async () => (await dialog().count()) === 0,
            `the new-contact dialog to close (${contact.email})`,
            20000,
        );
        say(`created contact ${contact.name} <${contact.email}>`);
    }

    const csv = [
        'name,email',
        ...IMPORTED.map((contact) => `${contact.name},${contact.email}`),
    ].join('\n');
    const csvPath = join(out, `contacts-${run}.csv`);
    writeFileSync(csvPath, csv);

    await page.goto(`${BASE}/${teamSlug}/contacts`);
    await visible('[data-test=contacts-import-button]').click();
    const modal = dialog();
    await modal.locator('#import-file').setInputFiles(csvPath);
    await modal.getByRole('button', { name: 'Next' }).click();
    await modal.getByRole('button', { name: 'Next' }).click();
    await modal.getByRole('button', { name: 'Start import' }).click();
    await poll(
        async () => (await dialog().count()) === 0,
        'the import dialog to close',
        30000,
    );

    // The import runs on the queue and the summary polls until it finishes.
    await poll(
        async () => {
            const summary = page.locator('[data-test=contacts-import-summary]');

            if ((await summary.count()) === 0) {
                return false;
            }

            return (await summary.innerText()).includes('Import complete');
        },
        'the import to finish',
        90000,
    );
    const summaryText = (
        await page.locator('[data-test=contacts-import-summary]').innerText()
    ).replaceAll('\n', ' ');
    say(`import summary: ${summaryText}`);
    check(
        /Created\s+3/.test(summaryText),
        'the import creates three contacts',
        summaryText,
    );

    await poll(
        async () => {
            const grid = await page
                .locator('[data-test=contacts-grid]')
                .innerText()
                .catch(() => '');
            return IMPORTED.every((contact) => grid.includes(contact.email));
        },
        'the imported contacts to appear in the table',
        30000,
    );

    const gridText = await page
        .locator('[data-test=contacts-grid]')
        .innerText()
        .catch(() => page.locator('body').innerText());
    for (const contact of [...CONTACTS, ...IMPORTED]) {
        check(
            gridText.includes(contact.email),
            `the contacts table shows ${contact.email}`,
            contact.email,
        );
    }
    say(
        `contacts table rows: ${await page.locator('[data-test=contact-row]').count()}`,
    );
    await shot('contacts');
}

async function step5Template(teamSlug) {
    beginStep(5, 'Create a template with a merge field and a tracked link');

    await page.goto(`${BASE}/${teamSlug}/templates`);
    await visible('[data-test=templates-new-button]').click();
    const modal = dialog();
    await modal.locator('#name').fill(TEMPLATE_NAME);
    await modal.locator('#subject').fill('Hello {{name}}');
    await modal.getByRole('button', { name: 'Create template' }).click();
    await poll(
        async () => /\/templates\/\d+/.test(page.url()),
        'the template editor',
        20000,
    );

    const editor = page.locator('[contenteditable=true]').first();
    await editor.click();
    await page.keyboard.type('Hi {{name}},');
    await page.keyboard.press('Enter');
    await page.keyboard.press('Enter');
    await page.keyboard.type('Here is your offer:');
    await page.keyboard.press('Enter');
    await page.keyboard.type('https://example.com/offer');
    await page.keyboard.down('Shift');
    await page.keyboard.press('Home');
    await page.keyboard.up('Shift');
    await visible('button[aria-label="Link"]').click();
    await page
        .locator('input[aria-label="Link URL"]')
        .fill('https://example.com/offer');
    await page.locator('input[aria-label="Link URL"]').press('Enter');

    await visible('[data-test=template-save-button]').click();
    await waitForText('Template saved', 20000).catch(() => {});
    await sleep(1000);
    await page.reload();

    const editorHtml = await page
        .locator('[contenteditable=true]')
        .first()
        .innerHTML();
    check(
        editorHtml.includes('{{name}}'),
        'the saved template body keeps the {{name}} merge field',
        editorHtml.slice(0, 200),
    );
    check(
        /<a [^>]*href="https:\/\/example\.com\/offer"/.test(editorHtml),
        'the saved template body links to example.com/offer',
        editorHtml.slice(0, 300),
    );
    const subject = await page.locator('#subject').inputValue();
    checkEqual(subject, 'Hello {{name}}', 'the template subject is stored');
    await shot('template');
}

async function createCampaign(teamSlug, name) {
    await page.goto(`${BASE}/${teamSlug}/campaigns`);
    const newButton =
        (await page
            .locator('[data-test=campaigns-new-button]:visible')
            .count()) > 0
            ? '[data-test=campaigns-new-button]'
            : '[data-test=campaigns-new-button-panel]';
    await visible(newButton).click();
    const modal = dialog();
    await modal.locator('#name').fill(name);
    await modal
        .locator('#mailer_connection_id')
        .selectOption({ label: 'Mailpit SMTP' });
    await modal.getByRole('button', { name: 'Create campaign' }).click();
    await poll(
        async () => /\/campaigns\/\d+/.test(page.url()),
        `the campaign page for ${name}`,
        20000,
    );
    return page.url();
}

async function addTemplateStep() {
    await visible('[data-test=campaign-add-step-button]').click();
    await waitFor('[data-test=campaign-sequence-editor]');
    await selectOption(
        page.locator('[aria-label="Apply template"]'),
        TEMPLATE_NAME,
    );

    const subject = await page
        .locator('[data-test=campaign-sequence-editor] #subject')
        .inputValue();
    checkEqual(
        subject,
        'Hello {{name}}',
        'applying the template fills the step subject',
    );

    // Day 0 defaults to 09:00 recipient-local, which is still ahead when the run starts before
    // nine; an early hour makes the send time fall back to "about now".
    await page
        .locator('[data-test=campaign-sequence-editor] #time')
        .fill('00:01');

    await visible('[data-test=campaign-save-step-button]').click();
    await poll(
        async () =>
            (await page.locator('[data-test=campaign-step-row]').count()) > 0,
        'the saved step row',
        20000,
    );
    const stepsText = await page
        .locator('[data-test=campaign-step-row]')
        .first()
        .innerText();
    check(
        stepsText.includes('Hello'),
        'the campaign shows the saved step',
        stepsText.replaceAll('\n', ' | ').slice(0, 200),
    );
}

async function addRecipients(contacts) {
    await visible('[data-test=campaign-add-recipients-button]').click();
    const modal = dialog();
    for (const contact of contacts) {
        await modal
            .locator('label', { hasText: contact.name })
            .locator('[role=checkbox]')
            .click();
    }
    await modal.getByRole('button', { name: 'Add recipients' }).click();
    await poll(
        async () => (await dialog().count()) === 0,
        'the recipients dialog to close',
        20000,
    );
}

async function openRecipientsTab() {
    await page
        .getByRole('tab', { name: 'Recipients', exact: true })
        .first()
        .click();
    await page
        .locator('[data-test=campaign-recipient-row]')
        .first()
        .waitFor({ timeout: 20000 });
}

async function step6Campaign(teamSlug) {
    beginStep(
        6,
        'Create a campaign, a step and recipients, start it and mail both contacts',
    );

    await createCampaign(teamSlug, CAMPAIGN_NAME);
    say(`campaign page: ${page.url()}`);
    await addTemplateStep();
    await addRecipients(CONTACTS);

    await openRecipientsTab();
    const rows = await poll(
        async () =>
            (await page
                .locator('[data-test=campaign-recipient-row]')
                .count()) >= CONTACTS.length,
        'both recipients in the campaign',
        20000,
    );
    check(
        rows,
        'both contacts are campaign recipients',
        `${await page.locator('[data-test=campaign-recipient-row]').count()} recipient row(s)`,
    );
    await shot('campaign-recipients');

    await page.getByRole('tab', { name: 'Steps', exact: true }).first().click();
    await visible('[data-test=campaign-start-button]').click();
    await poll(
        async () => {
            await page.reload();
            return (await page.locator('body').innerText()).includes('Active');
        },
        'the campaign to become Active',
        30000,
    );
    const header = (await page.locator('body').innerText()).replaceAll(
        '\n',
        ' | ',
    );
    check(
        header.includes('Active'),
        'starting the campaign makes it Active',
        header.slice(0, 200),
    );
    await shot('campaign-started');

    const since = Date.now();
    const campaignId = new URL(page.url()).pathname.split('/').pop();

    // Starting queues the seeding job; it has to insert the day-0 emails before a dispatch finds any.
    await poll(
        async () => {
            const scheduled = await databaseValue(
                `select count(*) from campaign_emails where campaign_id = ${campaignId}`,
            );
            return Number(scheduled) >= CONTACTS.length;
        },
        'the campaign emails to be scheduled',
        45000,
    );
    say(
        `scheduled: ${await databaseValue(`select group_concat(scheduled_at) from campaign_emails where campaign_id = ${campaignId}`)}`,
    );

    const mails = [];
    await poll(
        async () => {
            const found = [];

            for (const contact of CONTACTS) {
                const delivered = (await messagesTo(contact.email)).filter(
                    (message) => new Date(message.Created).getTime() >= since,
                );
                if (delivered[0]) {
                    found.push({ contact, mail: delivered[0] });
                }
            }

            if (found.length === CONTACTS.length) {
                mails.splice(0, mails.length, ...found);
                return true;
            }

            dispatchDue({ quiet: true });
            return false;
        },
        'both campaign mails to arrive',
        120000,
        5000,
    );

    for (const { contact, mail } of mails) {
        say(`delivered to ${contact.email}: "${mail.Subject}"`);
    }
    checkEqual(
        mails.length,
        CONTACTS.length,
        'every recipient got exactly one campaign email',
    );

    for (const { contact, mail } of mails) {
        const detail = await messageDetail(mail.ID);
        const html = detail.HTML ?? '';
        const raw = await messageRaw(mail.ID);

        checkEqual(
            mail.Subject,
            `Hello ${contact.name}`,
            `the subject merges {{name}} for ${contact.email}`,
        );
        check(
            html.includes(`Hi ${contact.name},`),
            `the body merges {{name}} for ${contact.email}`,
            html.slice(0, 200),
        );
        check(
            !html.includes('{{'),
            'no unrendered merge field is delivered',
            (html.match(/\{\{[^}]*\}\}/g) ?? []).join(','),
        );
        check(
            headerValue(raw, 'List-Unsubscribe') !== null,
            'the mail carries List-Unsubscribe',
            headerValue(raw, 'List-Unsubscribe'),
        );
        checkEqual(
            headerValue(raw, 'List-Unsubscribe-Post'),
            'List-Unsubscribe=One-Click',
            'the mail carries one-click unsubscribe',
        );
        check(
            /\/t\/o\/[A-Za-z0-9]+/.test(html),
            'the mail carries an open-tracking pixel',
            (html.match(/\/t\/o\/[^"']+/) ?? [])[0],
        );
        check(
            /\/t\/c\/[A-Za-z0-9]+/.test(html),
            'the link is rewritten to a tracked URL',
            (html.match(/\/t\/c\/[^"']+/) ?? [])[0],
        );
        check(
            !/href="https:\/\/example\.com\/offer"/.test(html),
            'no href points at the original destination',
            'ok',
        );
    }

    await shot('campaign-mail');
}

async function step7TrackingAndUnsubscribe(teamSlug) {
    beginStep(
        7,
        'Request the pixel and a tracked link, then unsubscribe and stop that recipient',
    );

    const campaignUrl = page.url();
    const mails = [];
    for (const contact of CONTACTS) {
        mails.push({ contact, mail: (await messagesTo(contact.email))[0] });
    }
    check(
        mails.every((entry) => entry.mail),
        'both campaign mails are in mailpit',
        mails.map((entry) => entry.mail?.Subject),
    );

    const first = mails[0];
    const detail = await messageDetail(first.mail.ID);
    const html = detail.HTML ?? '';
    const pixel = urlsIn(html).find((url) => url.includes('/t/o/'));
    const trackedLink = urlsIn(html).find((url) => url.includes('/t/c/'));
    check(
        Boolean(pixel) && Boolean(trackedLink),
        'the delivered mail has a pixel and a tracked link',
        `${pixel} ${trackedLink}`,
    );

    const pixelResponse = await fetch(pixel);
    const pixelType = pixelResponse.headers.get('content-type') ?? '';
    const pixelBytes = (await pixelResponse.arrayBuffer()).byteLength;
    check(
        pixelResponse.ok && pixelType.includes('image/gif') && pixelBytes > 0,
        'the pixel URL returns a GIF',
        `${pixelResponse.status} ${pixelType} ${pixelBytes} bytes`,
    );

    const clickResponse = await fetch(trackedLink, { redirect: 'manual' });
    const location = clickResponse.headers.get('location') ?? '';
    check(
        [301, 302, 303, 307].includes(clickResponse.status),
        'the tracked link redirects',
        clickResponse.status,
    );
    checkEqual(
        location,
        'https://example.com/offer',
        'the tracked link redirects to the original destination',
    );

    await page.goto(campaignUrl);
    const stats = {
        body: (await page.locator('body').innerText()).replace(/\s+/g, ' '),
    };
    const openedPercent = (stats.body.match(/Opened ([\d.]+)%/) ?? [])[1];
    say(`opened rate rendered: ${openedPercent ?? '(not parsed)'}`);
    check(
        Number(openedPercent) === 50,
        'the campaign page shows the open rate as 50% (1 of 2 sent)',
        stats.body.match(/Sent \d+ Opened [^ ]+/)?.[0],
    );

    const opens = Number(
        await databaseValue('select count(*) from email_opens'),
    );
    const clicks = Number(
        await databaseValue('select count(*) from link_clicks'),
    );
    check(
        opens >= 1 && clicks >= 1,
        'the open and the click are recorded',
        `${opens} open(s), ${clicks} click(s)`,
    );

    await page.goto(campaignUrl);
    await openRecipientsTab();
    const rowTexts = await page
        .locator('[data-test=campaign-recipient-row]')
        .allInnerTexts();
    say(
        `recipient rows: ${JSON.stringify(rowTexts.map((text) => text.replace(/\s+/g, ' ').slice(0, 120)))}`,
    );
    check(
        rowTexts.some((text) => /Opened/i.test(text)),
        'the campaign lists the opened recipient as Opened',
        rowTexts.join(' | ').slice(0, 200),
    );
    await shot('campaign-opened');

    // The unsubscribe link the recipient's mail client would open.
    const unsubscribe = urlsIn(html).find((url) =>
        url.includes('/unsubscribe/'),
    );
    check(
        Boolean(unsubscribe),
        'the delivered mail carries an unsubscribe link',
        unsubscribe,
    );
    await page.goto(unsubscribe);
    await waitForText('Confirm unsubscribe', 20000);
    await page.getByRole('button', { name: 'Confirm unsubscribe' }).click();
    await poll(
        async () => page.url().includes('/unsubscribe/done'),
        'the unsubscribed page',
        20000,
    );
    check(
        page.url().includes('/unsubscribe/done'),
        'confirming the unsubscribe lands on the done page',
        page.url(),
    );
    await shot('unsubscribed');

    await page.goto(campaignUrl);
    await openRecipientsTab();
    const recipientRow = await poll(
        async () => {
            const rows = await page
                .locator('[data-test=campaign-recipient-row]')
                .allInnerTexts();
            return rows.find((text) => /Unsubscribed/i.test(text));
        },
        'the unsubscribed recipient row',
        20000,
    );
    check(
        /Unsubscribed/i.test(recipientRow),
        'the campaign lists the recipient as Unsubscribed',
        recipientRow.replace(/\s+/g, ' ').slice(0, 200),
    );
    await shot('recipient-unsubscribed');

    // A fresh campaign to the same contacts proves the unsubscribe suppresses later sends.
    const since = Date.now();
    await createCampaign(teamSlug, CAMPAIGN_TWO_NAME);
    const followUpId = new URL(page.url()).pathname.split('/').pop();
    await addTemplateStep();
    await addRecipients(CONTACTS);
    await page.getByRole('tab', { name: 'Steps', exact: true }).first().click();
    await visible('[data-test=campaign-start-button]').click();
    await poll(
        async () => {
            await page.reload();
            return (await page.locator('body').innerText()).includes('Active');
        },
        'the follow-up campaign to become Active',
        30000,
    );

    await poll(
        async () => {
            const scheduled = await databaseValue(
                `select count(*) from campaign_emails where campaign_id = ${followUpId}`,
            );
            return Number(scheduled) >= 1;
        },
        'the follow-up emails to be scheduled',
        45000,
    );

    const second = mails[1];
    await poll(
        async () => {
            const delivered = (await messagesTo(second.contact.email)).filter(
                (message) => new Date(message.Created).getTime() >= since,
            );

            if (delivered.length > 0) {
                return true;
            }

            dispatchDue({ quiet: true });
            return false;
        },
        'the follow-up mail to the still-subscribed contact',
        120000,
        5000,
    );
    await sleep(6000);

    const suppressed = await messagesTo(first.contact.email).then((list) =>
        list.filter((message) => new Date(message.Created).getTime() >= since),
    );
    check(
        suppressed.length === 0,
        'a later dispatch does not mail the unsubscribed recipient',
        `${suppressed.length} message(s) to ${first.contact.email}`,
    );
    const delivered = await messagesTo(second.contact.email).then((list) =>
        list.filter((message) => new Date(message.Created).getTime() >= since),
    );
    check(
        delivered.length === 1,
        'the still-subscribed recipient got the follow-up',
        `${delivered.length} message(s) to ${second.contact.email}`,
    );
    await shot('suppression-check');
}

async function step8TeamInvitation(teamSlug) {
    beginStep(
        8,
        'Invite a second person from team settings and see the invitation mail',
    );

    await page.goto(`${BASE}/settings/teams/${teamSlug}`);
    await visible('[data-test=invite-member-button]').click();
    const modal = dialog();
    await modal.locator('[data-test=invite-email]').fill(INVITEE);
    await modal.locator('[data-test=invite-submit]').click();
    await poll(
        async () => (await dialog().count()) === 0,
        'the invite dialog to close',
        20000,
    );
    await poll(
        async () =>
            (await page.locator('[data-test=invitation-row]').count()) > 0,
        'the pending invitation row',
        20000,
    );
    const row = await page
        .locator('[data-test=invitation-row]')
        .first()
        .innerText();
    check(
        row.includes(INVITEE),
        'the invitation is listed as pending',
        row.replaceAll('\n', ' | '),
    );

    const mail = await waitForMessage({ to: INVITEE, subject: 'invit' });
    const detail = await messageDetail(mail.ID);
    const body = `${detail.Text ?? ''}\n${detail.HTML ?? ''}`;
    const invitationUrl = urlsIn(body).find((url) =>
        url.includes('/login?invitation='),
    );
    check(
        Boolean(invitationUrl),
        'the invitation mail links to the login page with the invitation',
        invitationUrl,
    );
    say(`invitation subject: ${detail.Subject}`);

    // The link, opened by someone who is not signed in, shows the invitation on the login page.
    const guest = await browser.newContext();
    const guestPage = await guest.newPage();
    await guestPage.goto(invitationUrl);
    const alert = guestPage.locator('[data-test=team-invitation-alert]');
    await alert.waitFor({ timeout: 20000 });
    const alertText = (await alert.innerText()).replace(/\s+/g, ' ').trim();
    check(
        alertText.includes("E2E Verifier's Team"),
        'the invitation link shows the invitation on the login page',
        alertText,
    );
    await guest.close();

    await shot('team-invitation');
}

async function finalChecks() {
    beginStep(
        9,
        'Health, container stability and clean logs (not one of the eight)',
    );

    const up = await fetch(`${BASE}/up`);
    check(up.ok, '/up is healthy', up.status);

    const ps = compose(['ps', '--format', 'json']);
    const containers = ps
        .split('\n')
        .filter(Boolean)
        .map((line) => {
            try {
                return JSON.parse(line);
            } catch {
                return null;
            }
        })
        .filter(Boolean);
    say(
        `compose ps: ${JSON.stringify(containers.map((container) => [container.Service, container.State, container.Health]))}`,
    );

    const inspect = JSON.parse(
        execFileSync(
            'docker',
            ['inspect', ...containers.map((container) => container.Name)],
            { encoding: 'utf8' },
        ),
    );
    for (const container of inspect) {
        const name = container.Name.replace(/^\//, '');
        const service = container.Config.Labels['com.docker.compose.service'];
        const restarts = container.RestartCount;
        const running = container.State.Running;
        check(
            running && restarts === 0,
            `${service} is up with no restarts`,
            `${name} running=${running} restarts=${restarts}`,
        );
    }

    const logs = compose(['logs', '--no-color', 'app', 'queue', 'scheduler']);
    const errors = logs
        .split('\n')
        .filter((line) => /\b(ERROR|panic|PANIC)\b/.test(line));
    say(`log lines matching ERROR/panic: ${errors.length}`);
    for (const line of errors.slice(0, 20)) {
        say(`  ${line.slice(0, 300)}`);
    }
    check(
        errors.length === 0,
        'app/queue/scheduler logs hold no ERROR or panic lines',
        `${errors.length} line(s)`,
    );

    await shot('final');
}

main()
    .then(async () => {
        writeFileSync(join(out, 'requests.log'), trace.join('\n'));
        await browser.close();
        process.exit(0);
    })
    .catch(async (error) => {
        console.error(`\nFAILED: ${error.message}`);
        console.error(
            `recent document requests:\n  ${recentRequests.join('\n  ')}`,
        );
        console.error(`last trace lines:\n  ${trace.slice(-25).join('\n  ')}`);
        console.error(`trace: ${join(out, 'requests.log')}`);
        if (page) {
            console.error(
                `page.url=${page.url()} location=${await page.evaluate(() => location.href).catch(() => '?')}`,
            );
            await page
                .screenshot({ path: join(out, 'failure.png'), fullPage: true })
                .catch(() => {});
            console.error(`failure screenshot: ${join(out, 'failure.png')}`);
        }
        writeFileSync(join(out, 'requests.log'), trace.join('\n'));
        console.log('\n=== SUMMARY');
        summarize(current);
        if (browser) {
            await browser.close().catch(() => {});
        }
        process.exit(1);
    });
