<?php

declare(strict_types=1);

/**
 * Seed the benchmark dataset through the application itself.
 *
 * Runs inside the campaigns:php image (which has the framework and the MySQL
 * client) against an already-migrated database:
 *
 *   docker exec bench-php-app php /bench/seed.php
 *
 * The dataset is deterministic: fixed ids, fixed random seed. It is dumped once
 * and the same dump is restored before each application's benchmark run, so
 * both images see byte-identical data.
 *
 * Shape (as requested): 1 team, 1 user, 50k contacts with email identities,
 * 5 lists, 20 campaigns with 3 steps each, 10k recipients, 30k campaign_emails
 * spread over the last 60 days with mixed statuses, one tracked link per email.
 * Plus one extra draft campaign with 2,000 recipients for the send-throughput
 * measurement.
 */

use App\Models\MailerConnection;
use Illuminate\Support\Facades\DB;

$root = getenv('APP_ROOT') ?: '/var/www/html';

require $root.'/vendor/autoload.php';

/** @var Illuminate\Foundation\Application $app */
$app = require $root.'/bootstrap/app.php';
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();

mt_srand(20261203);

const TEAM_ID = 1;
const USER_ID = 1;
const CONNECTION_ID = 1;
const CONTACTS = 50000;
const LISTS = 5;
const CAMPAIGNS = 20;
const STEPS_PER_CAMPAIGN = 3;
const RECIPIENTS = 10000;
const SEND_CAMPAIGN_ID = 21;
const SEND_RECIPIENTS = 2000;

$now = \Carbon\CarbonImmutable::now('UTC');
$fmt = static fn (\DateTimeInterface $at): string => $at->format('Y-m-d H:i:s');

$tables = [
    'link_clicks',
    'email_opens',
    'tracked_links',
    'campaign_emails',
    'recipients',
    'campaign_steps',
    'campaigns',
    'contact_list',
    'contact_properties',
    'contact_identities',
    'contacts',
    'contact_fields',
    'contact_lists',
    'mailer_connections',
    'team_members',
    'team_invitations',
    'teams',
    'users',
    'sessions',
    'cache',
    'cache_locks',
    'jobs',
    'job_batches',
    'failed_jobs',
    'password_reset_tokens',
];

DB::statement('SET FOREIGN_KEY_CHECKS=0');
foreach ($tables as $table) {
    DB::table($table)->truncate();
}
DB::statement('SET FOREIGN_KEY_CHECKS=1');

// --- team, user, membership -------------------------------------------------

$created = $now->subDays(90);

DB::table('teams')->insert([
    'id' => TEAM_ID,
    'name' => 'Bench Team',
    'slug' => 'bench',
    'is_personal' => false,
    'created_at' => $fmt($created),
    'updated_at' => $fmt($created),
    'deleted_at' => null,
]);

DB::table('users')->insert([
    'id' => USER_ID,
    'name' => 'Bench User',
    'email' => 'bench@example.test',
    'email_verified_at' => $fmt($created),
    'password' => password_hash('bench-password-1', PASSWORD_BCRYPT, ['cost' => 12]),
    'current_team_id' => TEAM_ID,
    'remember_token' => null,
    'two_factor_secret' => null,
    'two_factor_recovery_codes' => null,
    'two_factor_confirmed_at' => null,
    'created_at' => $fmt($created),
    'updated_at' => $fmt($created),
]);

DB::table('team_members')->insert([
    'team_id' => TEAM_ID,
    'user_id' => USER_ID,
    'role' => 'owner',
    'created_at' => $fmt($created),
    'updated_at' => $fmt($created),
]);

// --- mailer connection (encrypted by the application's own cast) ------------

MailerConnection::query()->create([
    'id' => CONNECTION_ID,
    'team_id' => TEAM_ID,
    'user_id' => USER_ID,
    'name' => 'Mailpit',
    'mailer_type' => 'Smtp',
    'status' => 'Active',
    'smtp_setting' => [
        'host' => 'mailpit',
        'port' => '1025',
        'username' => '',
        'password' => '',
        'encryption' => 'none',
        'from_email' => 'bench@example.test',
        'from_name' => 'Bench Team',
    ],
]);

// --- contact fields, lists, contacts, identities ----------------------------

DB::table('contact_fields')->insert([
    ['id' => 1, 'team_id' => TEAM_ID, 'user_id' => USER_ID, 'name' => 'Company', 'type' => 'Text', 'fallback' => null, 'position' => 0, 'created_at' => $fmt($created), 'updated_at' => $fmt($created)],
    ['id' => 2, 'team_id' => TEAM_ID, 'user_id' => USER_ID, 'name' => 'Role', 'type' => 'Text', 'fallback' => null, 'position' => 1, 'created_at' => $fmt($created), 'updated_at' => $fmt($created)],
]);

$listNames = ['Newsletter', 'Customers', 'Partners', 'Trial', 'Webinar'];
for ($l = 1; $l <= LISTS; $l++) {
    DB::table('contact_lists')->insert([
        'id' => $l,
        'team_id' => TEAM_ID,
        'user_id' => USER_ID,
        'name' => $listNames[$l - 1],
        'is_default' => $l === 1,
        'settings' => null,
        'created_at' => $fmt($created),
        'updated_at' => $fmt($created),
    ]);
}

$statuses = ['NotContacted', 'Contacted', 'Replied', 'Bounced', 'Unsubscribed'];

$contacts = [];
$identities = [];
$properties = [];
$listMembers = [];
$contactId = 0;

for ($i = 1; $i <= CONTACTS; $i++) {
    $contactId = $i;
    $at = $now->subDays(mt_rand(0, 89))->subMinutes(mt_rand(0, 1439));
    $email = sprintf('contact%05d@example.test', $i);
    $contacts[] = [
        'id' => $contactId,
        'team_id' => TEAM_ID,
        'user_id' => USER_ID,
        'name' => sprintf('Contact %05d', $i),
        'source' => $i % 10 === 0 ? 'import' : 'manual',
        'avatar_url' => null,
        'status' => $statuses[$i % count($statuses)],
        'timezone' => 'UTC',
        'last_contacted_at' => $i % 3 === 0 ? $fmt($now->subDays(mt_rand(0, 60))) : null,
        'last_responded_at' => null,
        'do_not_contact_at' => null,
        'do_not_contact_by' => null,
        'created_at' => $fmt($at),
        'updated_at' => $fmt($at),
        'deleted_at' => null,
    ];
    $identities[] = [
        'team_id' => TEAM_ID,
        'contact_id' => $contactId,
        'identity_type' => 'email',
        'normalized_value' => $email,
        'created_at' => $fmt($at),
        'updated_at' => $fmt($at),
    ];
    $listMembers[] = [
        'contact_id' => $contactId,
        'contact_list_id' => ($i % LISTS) + 1,
        'created_at' => $fmt($at),
        'updated_at' => $fmt($at),
    ];

    if ($i <= 10000) {
        $properties[] = [
            'contact_id' => $contactId,
            'contact_field_id' => 1,
            'value' => 'Company '.($i % 500),
            'created_at' => $fmt($at),
            'updated_at' => $fmt($at),
        ];
        $properties[] = [
            'contact_id' => $contactId,
            'contact_field_id' => 2,
            'value' => $i % 2 === 0 ? 'Engineering' : 'Sales',
            'created_at' => $fmt($at),
            'updated_at' => $fmt($at),
        ];
    }

    if (count($contacts) >= 2000) {
        DB::table('contacts')->insert($contacts);
        DB::table('contact_identities')->insert($identities);
        DB::table('contact_list')->insert($listMembers);
        $contacts = [];
        $identities = [];
        $listMembers = [];
    }

    if ($properties !== [] && (count($properties) >= 4000 || $i === CONTACTS)) {
        DB::table('contact_properties')->insert($properties);
        $properties = [];
    }
}

if ($contacts !== []) {
    DB::table('contacts')->insert($contacts);
    DB::table('contact_identities')->insert($identities);
    DB::table('contact_list')->insert($listMembers);
}

if ($properties !== []) {
    DB::table('contact_properties')->insert($properties);
}

// --- campaigns with three steps each ---------------------------------------

$campaignStatuses = ['Draft', 'Draft', 'Draft', 'Draft', 'Draft', 'Completed', 'Completed', 'Completed', 'Completed', 'Completed', 'Completed', 'Completed', 'Completed', 'Completed', 'Completed', 'Stopped', 'Stopped', 'Stopped', 'Stopped', 'Stopped'];
$stepIds = [];

for ($c = 1; $c <= CAMPAIGNS; $c++) {
    $started = $now->subDays(60 - $c * 2);
    DB::table('campaigns')->insert([
        'id' => $c,
        'team_id' => TEAM_ID,
        'user_id' => USER_ID,
        'name' => sprintf('Campaign %02d', $c),
        'status' => $campaignStatuses[$c - 1],
        'timezone' => 'UTC',
        'mailer_connection_id' => CONNECTION_ID,
        'settings' => null,
        'started_at' => $fmt($started),
        'interrupted_reason' => null,
        'created_at' => $fmt($created),
        'updated_at' => $fmt($started),
    ]);

    for ($s = 1; $s <= STEPS_PER_CAMPAIGN; $s++) {
        $stepId = ($c - 1) * STEPS_PER_CAMPAIGN + $s;
        $stepIds[$c][$s] = $stepId;
        DB::table('campaign_steps')->insert([
            'id' => $stepId,
            'campaign_id' => $c,
            'sequence' => $s,
            'subject' => sprintf('Campaign %02d step %d', $c, $s),
            'body' => '<p>Hello {{name}},</p><p>Read more at <a href="https://example.test/landing">our site</a>.</p>',
            'day' => ($s - 1) * 3,
            'time' => '09:00:00',
            'is_threaded' => $s > 1,
            'setting' => null,
            'created_at' => $fmt($created),
            'updated_at' => $fmt($created),
        ]);
    }
}

// --- recipients (10k across the 20 campaigns) -------------------------------

$recipientCampaign = [];
$recipientStatuses = ['Active', 'Active', 'Active', 'Completed', 'Replied'];
$recipients = [];

for ($r = 1; $r <= RECIPIENTS; $r++) {
    $campaign = intdiv($r - 1, 500) + 1;
    $recipientCampaign[$r] = $campaign;
    $at = $now->subDays(mt_rand(0, 60));
    $recipients[] = [
        'id' => $r,
        'campaign_id' => $campaign,
        'contact_id' => $r,
        'timezone' => 'UTC',
        'status' => $recipientStatuses[$r % count($recipientStatuses)],
        'source' => 'list',
        'placeholders' => null,
        'sequence' => STEPS_PER_CAMPAIGN,
        'next_scheduled_at' => null,
        'last_responded_at' => null,
        'last_delivered_at' => null,
        'created_at' => $fmt($at),
        'updated_at' => $fmt($at),
    ];

    if (count($recipients) >= 1000) {
        DB::table('recipients')->insert($recipients);
        $recipients = [];
    }
}
if ($recipients !== []) {
    DB::table('recipients')->insert($recipients);
}

// --- 30k campaign emails, one per recipient step ---------------------------

$emails = [];
$links = [];
$seenHashes = [];
$emailId = 0;

for ($r = 1; $r <= RECIPIENTS; $r++) {
    $campaign = $recipientCampaign[$r];

    for ($s = 1; $s <= STEPS_PER_CAMPAIGN; $s++) {
        $emailId++;
        $dispatched = $now->subDays(mt_rand(0, 59))->subHours(mt_rand(0, 23));
        $mod = ($r + $s) % 10;

        if ($mod < 4) {
            $status = 'Sent';
            $openedAt = null;
            $repliedAt = null;
        } elseif ($mod < 6) {
            $status = 'Delivered';
            $openedAt = null;
            $repliedAt = null;
        } elseif ($mod < 8) {
            $status = 'Opened';
            $openedAt = $dispatched->addHours(mt_rand(1, 20));
            $repliedAt = null;
        } elseif ($mod < 9) {
            $status = 'Replied';
            $openedAt = $dispatched->addHours(mt_rand(1, 6));
            $repliedAt = $openedAt->addHours(mt_rand(1, 10));
        } else {
            $status = 'Delivered';
            $openedAt = null;
            $repliedAt = null;
        }

        do {
            $tracker = bin2hex(random_bytes(16));
        } while (isset($seenHashes[$tracker]));
        $seenHashes[$tracker] = true;

        $emails[] = [
            'id' => $emailId,
            'campaign_id' => $campaign,
            'campaign_step_id' => $stepIds[$campaign][$s],
            'recipient_id' => $r,
            'mailer_connection_id' => CONNECTION_ID,
            'thread_id' => '',
            'message_id' => sprintf('<%032x@example.test>', $emailId),
            'reply_to_id' => '',
            'tracker' => $tracker,
            'status' => $status,
            'data' => null,
            'reply_count' => $repliedAt === null ? 0 : 1,
            'scheduled_at' => $fmt($dispatched),
            'dispatched_at' => $fmt($dispatched),
            'delivered_at' => $fmt($dispatched->addMinutes(1)),
            'opened_at' => $openedAt === null ? null : $fmt($openedAt),
            'replied_at' => $repliedAt === null ? null : $fmt($repliedAt),
            'created_at' => $fmt($dispatched),
            'updated_at' => $fmt($repliedAt ?? $openedAt ?? $dispatched),
        ];

        do {
            $hash = bin2hex(random_bytes(16));
        } while (isset($seenHashes[$hash]));
        $seenHashes[$hash] = true;

        $links[] = [
            'id' => $emailId,
            'campaign_email_id' => $emailId,
            'url' => 'https://example.test/landing',
            'hash' => $hash,
            'created_at' => $fmt($dispatched),
            'updated_at' => $fmt($dispatched),
        ];

        if (count($emails) >= 1000) {
            DB::table('campaign_emails')->insert($emails);
            DB::table('tracked_links')->insert($links);
            $emails = [];
            $links = [];
        }
    }
}

if ($emails !== []) {
    DB::table('campaign_emails')->insert($emails);
    DB::table('tracked_links')->insert($links);
}

// --- the send-throughput campaign: 2,000 recipients, one step, drafts ------

DB::table('campaigns')->insert([
    'id' => SEND_CAMPAIGN_ID,
    'team_id' => TEAM_ID,
    'user_id' => USER_ID,
    'name' => 'Bench send',
    'status' => 'Draft',
    'timezone' => 'UTC',
    'mailer_connection_id' => CONNECTION_ID,
    'settings' => null,
    'started_at' => null,
    'interrupted_reason' => null,
    'created_at' => $fmt($created),
    'updated_at' => $fmt($created),
]);

DB::table('campaign_steps')->insert([
    'id' => 100,
    'campaign_id' => SEND_CAMPAIGN_ID,
    'sequence' => 1,
    'subject' => 'Bench send',
    'body' => '<p>Hello {{name}},</p><p>Benchmark body.</p>',
    'day' => 0,
    'time' => '00:01:00',
    'is_threaded' => false,
    'setting' => null,
    'created_at' => $fmt($created),
    'updated_at' => $fmt($created),
]);

$recipients = [];
$sendContactStart = CONTACTS - SEND_RECIPIENTS;

for ($i = 1; $i <= SEND_RECIPIENTS; $i++) {
    $recipients[] = [
        'id' => RECIPIENTS + $i,
        'campaign_id' => SEND_CAMPAIGN_ID,
        'contact_id' => $sendContactStart + $i,
        'timezone' => 'UTC',
        'status' => 'Active',
        'source' => 'list',
        'placeholders' => null,
        'sequence' => 0,
        'next_scheduled_at' => null,
        'last_responded_at' => null,
        'last_delivered_at' => null,
        'created_at' => $fmt($now),
        'updated_at' => $fmt($now),
    ];
}

DB::table('recipients')->insert($recipients);

// The send-throughput contacts must all be mailable: the mixed statuses above
// (Bounced, Unsubscribed) would be suppressed by the send job and never reach
// Mailpit.
DB::table('contacts')
    ->whereBetween('id', [$sendContactStart + 1, CONTACTS])
    ->update(['status' => 'NotContacted', 'do_not_contact_at' => null]);

printf(
    "Seeded: %d contacts, %d campaigns, %d recipients, %d campaign emails\n",
    DB::table('contacts')->count(),
    DB::table('campaigns')->count(),
    DB::table('recipients')->count(),
    DB::table('campaign_emails')->count(),
);
