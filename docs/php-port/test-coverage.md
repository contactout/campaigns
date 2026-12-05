# Test coverage: the Pest files the port dropped

The PHP application shipped 28 Pest files that had no Rust counterpart when `legacy/` was
deleted. This audit walks every case in those files (`docs/php-port/tests/` before it was removed)
and records what happened to it:

- **covered** — an existing Rust test already holds the behaviour; the Rust test is named.
- **n-a** — the case cannot exist in the Rust application: the feature was deliberately dropped
  (two-factor, passkeys), it tests Eloquent/ORM mechanics that the Rust type system replaces, or
  it is a starter-kit "example" test.
- **ported** — no Rust test held the behaviour, so it was written; the new Rust test is named.

Where a case was ported with an intentional difference, the reason column says so. The three
framework-level differences that recur are collected under
[Deliberate differences](#deliberate-differences).

New and extended test files:

| File | Added |
| --- | --- |
| `tests/auth.rs` | login/logout, registration access, invitations on login and sign-up, verification, password confirmation and reset |
| `tests/settings.rs` | new: profile, account deletion, security page, password change |
| `tests/dashboard.rs` | new: setup flags, pending invitations, 30-day metrics, jump-back-in rows |
| `tests/migrations.rs` | new: schema inspection, the duplicate-merge migration, the suppression-list migration |
| `tests/middleware.rs` | new: trusted proxies and trusted hosts |
| `tests/contacts.rs` | identity normalisation, the email helper, one default list per team, list permissions |
| `tests/inbound.rs` | bounce permanence rules, delayed-report handling, bounce bookkeeping |
| `tests/send_email.rs` | send-time suppression: flags, statuses, domains, cross-campaign bounce |

---

## Feature/Auth/AuthenticationTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| login screen can be rendered | ported | `auth::the_login_screen_renders` |
| login screen includes team invitation context | ported | `auth::the_login_screen_names_the_team_an_invitation_is_for` |
| login screen omits invitations with a role that can no longer be assigned | ported | `auth::the_login_screen_hides_an_invitation_whose_role_cannot_be_assigned` |
| users can authenticate using the login screen | covered | `auth::users_log_in_to_their_current_teams_dashboard` |
| passkey login response redirects to the current team dashboard | n-a | passkeys were dropped from the rewrite |
| users with two factor enabled are redirected to two factor challenge | n-a | two-factor was dropped from the rewrite |
| users can not authenticate with invalid password | covered | `auth::a_wrong_password_keeps_the_user_out` |
| users can logout | ported | `auth::users_can_log_out` |
| users are rate limited | ported | `auth::repeated_failed_logins_are_rate_limited` |

## Feature/Auth/EmailVerificationTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| email verification screen can be rendered | ported | `auth::the_verification_notice_renders_for_an_unverified_user` |
| unverified users are redirected to the email verification prompt | covered | `auth::unverified_users_are_sent_to_verify_their_email` (same `RequireVerifiedEmail` middleware, reached from the dashboard) |
| email can be verified | ported | `auth::a_verification_link_verifies_the_email` (redirect has no `?verified=1`; see below) |
| email is not verified with invalid hash | ported | `auth::an_invalid_hash_does_not_verify_the_email` (a signed link for the wrong hash; the Rust handler redirects to the notice with a status instead of returning 403) |
| email is not verified with invalid user id | ported | `auth::an_invalid_user_id_does_not_verify_the_email` |
| verified user is redirected to dashboard from verification prompt | ported | `auth::a_verified_user_is_sent_on_from_the_notice` |
| already verified user visiting verification link is redirected without firing event again | ported | `auth::an_already_verified_user_opening_the_link_stays_verified` (there is no `Verified` event in the Rust app; `email_verified_at` staying set is the observable result) |

## Feature/Auth/PasswordConfirmationTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| confirm password screen can be rendered | ported | `auth::the_confirm_password_screen_renders` |
| password confirmation requires authentication | ported | `auth::password_confirmation_requires_a_login` |

## Feature/Auth/PasswordResetTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| reset password link screen can be rendered | ported | `auth::the_forgot_password_screen_renders` |
| reset password link can be requested | ported | `auth::a_reset_link_is_emailed` |
| reset password screen can be rendered | ported | `auth::the_reset_screen_renders_with_the_emailed_token` |
| password can be reset with valid token | ported | `auth::a_valid_token_resets_the_password` |
| password cannot be reset with invalid token | ported | `auth::an_invalid_token_cannot_reset_the_password` |

## Feature/Auth/RegistrationAccessTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| the first user can register when registration is disabled | ported | `auth::the_first_user_can_register_while_registration_is_closed` |
| additional users are blocked when registration is disabled | ported | `auth::later_users_are_blocked_while_registration_is_closed` (GET 404, POST 403, still one user) |
| additional users can register when registration is enabled | ported | `auth::later_users_can_register_while_registration_is_open` |
| a valid invitation allows registration when registration is disabled | ported | `auth::an_invitation_for_the_email_opens_registration` |
| an invitation for a different email does not allow registration | ported | `auth::an_invitation_for_another_email_does_not_open_registration` |
| invalid, expired, accepted or owner-role invitations do not allow registration (4 rows) | ported | `auth::invalid_expired_accepted_or_owner_invitations_do_not_open_registration` |
| canRegister is shared with the frontend | ported | `auth::the_login_page_tells_the_frontend_whether_registration_is_open` and `auth::the_login_page_reports_open_registration` |

## Feature/Auth/RegistrationTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| registration screen can be rendered | ported | `auth::the_registration_screen_renders` |
| registration screen includes team invitation context | ported | `auth::the_registration_screen_names_the_team_an_invitation_is_for` |
| new users can register | covered | `auth::registering_creates_a_personal_team` |

## Feature/Auth/TwoFactorChallengeTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| two factor challenge redirects to login when not authenticated | n-a | two-factor was dropped from the rewrite |
| two factor challenge can be rendered | n-a | two-factor was dropped from the rewrite |

## Feature/Auth/VerificationNotificationTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| sends verification notification | ported | `auth::the_notice_sends_a_verification_link_again` |
| does not send verification notification if email is verified | ported | `auth::a_verified_user_gets_no_new_verification_link` |

## Feature/TrustedProxiesTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| forwarded headers are trusted only from private network proxies | ported | `middleware::forwarded_headers_are_trusted_only_from_private_network_proxies` (the client IP is observed through the login rate-limit bucket, the one route that exposes it) |
| requests for untrusted hosts are rejected in production | ported | `middleware::requests_for_untrusted_hosts_are_rejected_in_production` |

## Feature/Campaigns/CampaignEmailLookupIndexTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| campaign emails are indexed for dispatch, reply and bounce lookups | ported | `migrations::campaign_emails_are_indexed_for_dispatch_reply_and_bounce_lookups` |
| rolling the lookup indexes back keeps the mailer connection foreign key indexed | n-a | Laravel for Rust migrations are forward-only: there is no `down()`. The part that matters — the foreign key and its `set null` — is ported as `migrations::the_lookup_indexes_leave_the_mailer_connection_foreign_key_alone` |

## Feature/Campaigns/CampaignEmailModelTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| campaign email status is cast to an enum | n-a | `CampaignEmail.status` is `EmailStatus` at compile time |
| scheduled scope only returns scheduled emails | n-a | there are no model scopes; queries filter `EmailStatus` inline and the dispatch path is covered by `tests/dispatch_due.rs` |
| pending scope only returns pending emails | n-a | as above; covered by `tests/send_email.rs::does_not_send_an_email_that_is_still_pending` |
| campaign email relationships resolve to the same campaign | n-a | belongs-to is a typed `BelongsTo` with a foreign key, not runtime behaviour to test |

## Feature/Campaigns/CampaignEmailUniqueIndexTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| a recipient and step pair cannot hold two emails | ported | `migrations::a_recipient_and_step_pair_cannot_hold_two_emails` |
| the migration merges duplicates and keeps their tracking rows | ported | `migrations::the_unique_index_migration_merges_duplicates_and_keeps_their_tracking_rows` |
| the migration leaves distinct recipient and step pairs alone | ported | `migrations::the_unique_index_migration_leaves_distinct_recipient_and_step_pairs_alone` |

## Feature/Campaigns/CampaignModelTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| campaign factory creates a valid campaign | n-a | no campaign factory; the migration defaults (`status` `Draft`, `timezone` `UTC`) are what the factory asserted |
| campaign belongs to a team and a user | n-a | typed belongs-to relations |
| campaign status is cast to an enum | n-a | `Campaign.status` is `CampaignStatus` at compile time |
| campaign has many steps ordered by sequence | covered | `tests/campaigns.rs` asserts `Campaign::ordered_steps()` order (e.g. `members_view_a_campaign_with_its_steps_and_stats`, the reorder cases) |
| campaign has many recipients | n-a | typed has-many relation |
| campaign has many emails | n-a | typed has-many relation |
| forTeam scope only returns campaigns for the given team | covered | `tests/campaigns.rs::a_campaign_from_another_team_is_not_found` and `another_teams_campaign_answers_exactly_like_a_missing_one` |
| active scope only returns active campaigns | covered | `tests/contacts.rs::the_index_lists_only_draft_and_stopped_campaigns` filters by status through `Campaign::is_active()` |

## Feature/Campaigns/MailerConnectionModelTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| mailer connection casts mailer type and status | n-a | `MailerType` and `MailerConnectionStatus` are compile-time types |
| mailer connection casts smtp settings to an array | covered | `tests/mailer_connections.rs` creates and reads connections through `smtp_setting`, and `tests/php_compat.rs::php_encrypted_array_casts_decrypt_as_json_maps` proves the stored JSON the PHP app wrote reads back |
| mailer connection has many campaigns | n-a | typed has-many relation |
| mailer connection belongs to a team and a user | n-a | typed belongs-to relations |

## Feature/Campaigns/RecipientModelTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| recipient contact must be unique per campaign | ported | `migrations::a_recipient_can_appear_once_in_each_campaign` (schema unique index + a refused duplicate insert) and `tests/campaigns.rs::adding_the_same_contact_twice_is_idempotent` for the HTTP path |
| the same contact can be added to different campaigns | ported | same `migrations::a_recipient_can_appear_once_in_each_campaign` |
| recipient belongs to a contact | n-a | typed belongs-to relation |
| recipient status is cast to an enum | n-a | `Recipient.status` is `RecipientStatus` at compile time |
| recipient placeholders are cast to an array | n-a | `placeholders` is a typed JSON field; rendering is covered by `tests/placeholders.rs` |
| forCampaign scope only returns recipients for the given campaign | n-a | inline filter; the recipient pages are covered by `tests/campaigns.rs` |

## Feature/Campaigns/SuppressionTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| a hard bounce adds the address to the team suppression list | ported | `inbound::a_hard_bounce_records_its_campaign_and_recipient_once` (also proves a repeated report keeps one row) |
| a delayed delivery report does not add the address to the suppression list | ported | `inbound::a_delayed_report_bounces_the_recipient_without_condemning_the_address` |
| numbers quoted in a delayed delivery report are not read as a permanent failure | ported | `inbound::figures_in_a_delayed_report_are_not_read_as_a_permanent_failure` |
| a delay for one recipient rules out a two-recipient bounce report | ported | `inbound::a_delay_in_a_two_recipient_report_rules_out_a_bounce` |
| a bounce report that does not condemn the address is not added to the suppression list (16 rows) | ported | `inbound::a_report_that_does_not_condemn_the_address_suppresses_nothing` |
| a real 5.1.1 code wins over a bare relay refusal in the same report | ported | `inbound::a_real_enhanced_code_wins_over_a_bare_relay_refusal` |
| a recipient-unknown reply that mentions a relay is still a permanent failure | ported | `inbound::a_recipient_unknown_reply_that_mentions_a_relay_is_permanent` |
| a bare 55x reply without an enhanced code bounces the contact and suppresses the address (7 rows) | ported | `inbound::a_bare_5xx_reply_without_an_enhanced_code_still_condemns_the_address` |
| a permanent failure identified by its enhanced status code is added to the suppression list | covered | `tests/inbound.rs::only_a_permanent_report_suppresses_the_address` (`Status: 5.1.1`) |
| a recipient rejected at send time is added to the team suppression list | covered | `tests/send_email.rs::bounces_only_the_email_when_the_provider_rejects_the_recipient` (asserts the entry's `reason` is `bounce`) |
| a hard bounce keeps an existing unsubscribe entry for the address | ported | `inbound::a_hard_bounce_keeps_an_existing_unsubscribe_entry` |
| a contact flagged do not contact is not emailed | ported | `send_email::a_contact_flagged_do_not_contact_is_not_emailed` |
| a contact with a suppressed status is not emailed (3 rows) | ported | `send_email::a_contact_carrying_a_suppressed_status_is_not_emailed` |
| a domain entry suppresses every address at that domain regardless of case | ported | `send_email::a_listed_domain_suppresses_every_address_in_it` |
| a domain entry does not suppress other domains or other teams | ported | `send_email::a_listed_domain_leaves_other_domains_and_teams_alone` |
| a contact that hard bounced in one campaign is not emailed from another | ported | `send_email::a_contact_that_bounced_once_is_not_emailed_again_even_after_its_status_is_cleared` |
| a contact is not emailed when any of its addresses is suppressed | ported | `send_email::a_contact_is_not_emailed_when_any_of_its_addresses_is_suppressed` |
| unsubscribe addresses are stored lowercased | ported | `migrations::suppression_addresses_are_stored_lowercased` (the Rust model has no mutator; every writer goes through `support::suppression::add`, which normalises) |
| the migration lowercases legacy unsubscribe addresses and drops case duplicates | ported | `migrations::the_migration_lowercases_legacy_unsubscribe_addresses_and_drops_case_duplicates` |

## Feature/Contacts/ContactIdentityModelTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| email identity normalizes by trimming and lowercasing | ported | `contacts::identity_values_are_normalized_before_they_are_stored` |
| phone identity normalizes by stripping non-digits | ported | same test |
| identity type is cast to an enum | n-a | `ContactIdentity.identity_type` is `ContactIdentityType` at compile time |
| identity belongs to a contact | n-a | typed belongs-to relation |
| normalized value must be unique per team and identity type | ported | `migrations::a_contact_identity_is_unique_per_team_and_type` (index inspection + refused duplicate) and `contacts::an_email_is_unique_within_a_team` for the form path |
| the same normalized value can exist for different teams | covered | `migrations::a_contact_identity_is_unique_per_team_and_type` inserts the same address for another team; `contacts::an_email_is_unique_within_a_team` posts it to another team |
| forType scope only returns identities of the given type | n-a | inline filter; contact pages are covered by `tests/contacts.rs` |

## Feature/Contacts/ContactListModelTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| list factory creates a valid list | n-a | no list factory; the migration default is `is_default = false` |
| default state marks the list as default | n-a | factory state, no Rust equivalent |
| list belongs to many contacts through the pivot | covered | `tests/contacts.rs::members_attach_and_detach_contacts` |
| a contact can only be attached to a list once | covered | same test attaches an already-attached contact and keeps the pivot at one row per pair |
| only one default list is kept per team | ported | `contacts::only_one_list_per_team_is_the_default` — this needed an application fix, see [Application behaviour changed](#application-behaviour-changed) |
| settings are cast to an array | n-a | `settings` is a typed JSON field |
| forTeam scope only returns lists for the given team | n-a | inline filter; list scoping is covered by `tests/contacts.rs::lists_of_other_teams_are_not_found` |

## Feature/Contacts/ContactListPolicyTest.php

The Rust application enforces this with `ensure_team_membership` plus team-scoped route binding rather than a Gate policy.

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| team members can view any list for their team | covered | `tests/contacts.rs::members_view_a_contact` / `members_manage_lists` (a member reaches the pages) |
| team members can create a list | covered | `tests/contacts.rs::members_manage_lists` |
| team members can view update and delete a list | covered | `tests/contacts.rs::members_manage_lists` and `members_attach_and_detach_contacts` |
| non members cannot view any list for a team | covered | `tests/contacts.rs::non_members_cannot_manage_lists` (POST/PATCH/DELETE 403) and `non_members_cannot_access_contacts` for the page |
| non members cannot create a list | ported | `contacts::non_members_cannot_manage_lists` |
| non members cannot view update or delete a list | ported | `contacts::non_members_cannot_manage_lists` |

## Feature/Contacts/ContactModelTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| contact factory creates a valid contact | n-a | no contact factory; the migration defaults (`status` `NotContacted`, `source` `manual`) are what the factory asserted |
| contact belongs to a team and a creator | n-a | typed belongs-to relations |
| contact status is cast to an enum | n-a | `Contact.status` is `ContactStatus` at compile time |
| contact has many identities | n-a | typed has-many relation |
| contact email helper returns the email identity value | ported | `contacts::the_email_helper_finds_the_contacts_address` |
| contact email helper returns null without an email identity | ported | same test |
| contact belongs to many lists through the pivot | covered | `tests/contacts.rs::members_attach_and_detach_contacts` |
| contact has many recipients | n-a | typed has-many relation |
| contact uses soft deletes | covered | `tests/contacts.rs::members_delete_a_contact` (sets `deleted_at`, removes list membership) and `a_contact_from_another_team_or_a_deleted_one_is_not_found` |
| forTeam scope only returns contacts for the given team | covered | `tests/contacts.rs::members_list_only_their_teams_contacts` |
| notDoNotContact scope excludes contacts flagged do not contact | covered | `tests/campaigns.rs::suppressed_contacts_are_skipped_at_enrollment` (flagged contacts are never enrolled) |

## Feature/Contacts/ContactPolicyTest.php

The Rust application enforces this with `ensure_team_membership` plus `TeamScoped` route binding rather than a Gate policy.

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| team members can view any contact for their team | covered | `tests/contacts.rs::members_list_only_their_teams_contacts` |
| team members can create a contact | covered | `tests/contacts.rs::members_create_a_contact_with_identities_and_lists` |
| team members can view update and delete a contact | covered | `tests/contacts.rs::members_view_a_contact`, `members_update_a_contact`, `members_delete_a_contact` |
| non members cannot view any contact for a team | covered | `tests/contacts.rs::non_members_cannot_access_contacts` |
| non members cannot create a contact | covered | same test's forbidden POST path (membership middleware runs before the handler) |
| non members cannot view update or delete a contact | covered | `tests/contacts.rs::a_contact_from_another_team_or_a_deleted_one_is_not_found` (404 for another team's or a soft-deleted contact) and `non_members_cannot_access_contacts` (403 for a team the user is not in) |

## Feature/DashboardTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| guests are redirected to the login page | ported | `dashboard::guests_are_redirected_to_the_login_page` |
| authenticated users can visit the dashboard | covered | `auth::the_dashboard_renders_for_members` |
| dashboard includes setup flags for the current team | ported | `dashboard::the_setup_flags_follow_the_current_teams_own_rows` |
| dashboard setup flags ignore other teams data | ported | `dashboard::the_setup_flags_ignore_other_teams` |
| dashboard includes pending invitations for the authenticated user | ported | `dashboard::pending_invitations_are_listed_for_the_signed_in_email` |
| dashboard does not include accepted invitations | ported | `dashboard::pending_invitations_leave_out_accepted_owner_and_expired_rows` |
| dashboard excludes invitations with a role that can no longer be assigned | ported | same test |
| dashboard excludes expired invitations without deleting them | ported | same test (asserts the row still exists) |
| dashboard does not include or delete other users invitations | ported | same test (another address's invitation still exists) |
| dashboard reports 30 day email metrics and their previous window deltas | ported | `dashboard::the_metrics_compare_the_last_thirty_days_with_the_thirty_before` |
| dashboard reports the counts behind the jump back in rows | ported | `dashboard::the_jump_back_in_rows_count_the_teams_rows` |
| dashboard metrics ignore other teams data and leave empty rates null | ported | `dashboard::the_metrics_and_rows_ignore_other_teams` and `empty_windows_leave_the_rates_and_deltas_null` |
| dashboard flags every non-active connection and every active connection with an exception | ported | `dashboard::every_connection_that_cannot_send_needs_attention` |
| a team with no connections gets an empty connection payload and no attention count | ported | `dashboard::a_team_with_no_connections_gets_an_empty_payload` |

## Feature/Settings/ProfileUpdateTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| profile page is displayed | ported | `settings::the_profile_page_is_displayed` |
| profile information can be updated | ported | `settings::profile_information_can_be_updated` |
| email verification status is unchanged when the email address is unchanged | ported | `settings::the_verification_status_is_unchanged_when_the_email_is_unchanged` |
| user can delete their account | ported | `settings::a_user_can_delete_their_account` |
| correct password must be provided to delete account | ported | `settings::the_right_password_is_needed_to_delete_the_account` |

## Feature/Settings/SecurityTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| security page is displayed | ported | `settings::the_security_page_shows_the_password_rules_once_confirmed` (two-factor and passkeys were dropped, so `canManageTwoFactor`/`canManagePasskeys`/`twoFactorEnabled` no longer exist) |
| security page requires password confirmation when enabled | ported | `settings::the_security_page_requires_a_recent_password_confirmation` (the Rust app always requires it) |
| security page renders without two factor when feature is disabled | n-a | the feature flags and their props were dropped with two-factor |
| password can be updated | ported | `settings::the_password_can_be_updated` |
| correct password must be provided to update password | ported | `settings::the_current_password_must_be_right_to_update_it` |

## Feature/Teams/PruneExpiredTeamInvitationsTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| expired invitations are deleted by the scheduled cleanup | covered | `tests/schedule.rs::expired_team_invitations_are_deleted_and_the_rest_are_kept` (plus `the_schedule_lists_the_dispatch_mailbox_and_invitation_tasks`) |

## Unit/Enums/MailerConnectionDisplayStatusTest.php

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| an active connection with no exception is verified | covered | `tests/mailer_connections.rs::each_connection_exposes_its_display_status` (`Verified`) and `tests/campaigns.rs` connection payload cases |
| an exception fails the connection whatever its stored status is | covered | `tests/mailer_connections.rs::each_connection_exposes_its_display_status` (`Active` + exception → `Failed`); `tests/campaigns.rs` covers the per-status payload |
| a stored status without an exception maps to its own display status | covered | same two tests (`Pending`, `Deactivated`, `Disconnected`) |

## Example tests

| PHP case | Status | Rust test or reason |
| --- | --- | --- |
| `Feature/ExampleTest.php`: returns a successful response | n-a | starter-kit smoke test for the PHP app's home page; the Rust home route is exercised by the route manifest test |
| `Unit/ExampleTest.php`: that true is true | n-a | starter-kit placeholder |

---

## Deliberate differences

These are framework-level differences, not regressions. Each is exercised by a ported test.

- **`?verified=1` is not appended.** The PHP `VerifyEmailResponse` (Fortify) sent a new user to
  `/{team}/dashboard?verified=1`. Nothing in the React pages reads that flag, and the Rust
  handler sends the user through `dashboard::redirect_intended`, which preserves an intended URL
  instead. `auth::a_verification_link_verifies_the_email` asserts the team dashboard.
- **Invalid verification links redirect instead of 403.** PHP signed a link with a wrong hash, so
  the signature passed and Fortify returned 403. The Rust handler catches signature and
  verification-link failures and redirects to the notice page with a status message; the test
  asserts the address stays unverified.
- **Migrations have no `down()`.** `CampaignEmailLookupIndexTest`'s rollback round trip cannot be
  ported; the index inspection, the duplicate-merge, and the foreign key are.
- **`ContactList` default uniqueness lives in the write path.** PHP enforced it with a model
  `saving` hook. The Rust models have no mutator hook, so `actions::contacts::create_contact_list`
  and the list update handler clear the previous default instead.
- **JSON keeps the fractional zero.** PHP's `json_encode` writes `50`, the Rust `serde_json`
  writes `50.0`. `dashboard::the_metrics_compare_the_last_thirty_days_with_the_thirty_before`
  asserts `50.0` for a `+50%` delta; the page renders both the same.
- **Suppression-list case folding lives in `support::suppression::add`.** PHP normalised in the
  `Unsubscribe` model's `setEmailAttribute`; the Rust table stores what a writer gives it, and the
  only writers (unsubscribe flow, inbound bounce) go through `add`, which normalises.

## Application behaviour changed

Ported tests exposed one behaviour the Rust port had dropped:

- **One default contact list per team.** Creating or updating a list with `is_default = true` did
  not clear the team's previous default, so two lists could both be default. `POST` and `PATCH`
  now clear the other lists in the same transaction, matching the PHP model hook.
  `contacts::only_one_list_per_team_is_the_default` covers both paths. Changed in
  `src/actions/contacts.rs` and `src/http/handlers/contact_lists.rs`.

No other ported case failed: the bounce-classification, suppression, registration, verification,
dashboard and settings behaviour already matched the PHP spec.
