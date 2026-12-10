//! The schema the PHP application shipped with, and the data migrations that carry an upgraded
//! database across: the campaign email lookup and uniqueness indexes and the lowercased
//! suppression list.
//!
//! The migrations run once while the test database is built, so the tests here inspect the schema
//! that left them, then re-run a migration against rows that reproduce the pre-migration state.
mod support;

use app::models::{
    Campaign, CampaignEmail, CampaignStatus, CampaignStep, ContactIdentity, ContactIdentityType, EmailOpen,
    EmailStatus, LinkClick, Recipient, Team, TrackedLink, Unsubscribe,
};
use app::support::suppression;
use laravel::db::schema::{Index, ReferentialAction};
use laravel::db::{self, Driver, values};
use laravel::model::create;
use laravel::testing::prelude::*;

// The migration sources are plain modules that take a connection, so a test can run one again
// against rows written after it first ran.
#[path = "../database/migrations/2026_10_15_000000_lowercase_unsubscribe_emails.rs"]
mod lowercase_unsubscribe_emails;
#[path = "../database/migrations/2026_10_02_000000_add_unique_index_to_campaign_emails_recipient_step.rs"]
mod recipient_step_unique;

fn has_index(indexes: &[Index], columns: &[&str]) -> bool {
    indexes
        .iter()
        .any(|index| index.columns.iter().map(String::as_str).eq(columns.iter().copied()))
}

struct CampaignFixture {
    campaign: Campaign,
    step: CampaignStep,
    recipient: Recipient,
}

/// An active campaign with one step and one recipient.
async fn campaign_fixture() -> laravel::Result<CampaignFixture> {
    let team = Team::factory().create().await?;
    let campaign = create!(Campaign {
        team_id: team.id,
        name: "Campaign",
        status: CampaignStatus::Active,
    })
    .await?;
    let step = create!(CampaignStep {
        campaign_id: campaign.id,
        sequence: 1,
        body: "<p>Hi</p>",
    })
    .await?;
    let contact = support::contact(&team, "Ada", Some("ada@example.com")).await?;
    let recipient = create!(Recipient {
        campaign_id: campaign.id,
        contact_id: contact.id,
    })
    .await?;

    Ok(CampaignFixture {
        campaign,
        step,
        recipient,
    })
}

#[laravel::test]
async fn campaign_emails_are_indexed_for_dispatch_reply_and_bounce_lookups(_app: Application) -> laravel::Result<()> {
    let db = db::default_connection()?;
    let indexes = db.schema().indexes("campaign_emails").await?;

    assert!(has_index(&indexes, &["status", "scheduled_at"]));
    assert!(has_index(&indexes, &["mailer_connection_id", "message_id"]));
    assert!(has_index(&indexes, &["mailer_connection_id", "dispatched_at"]));

    Ok(())
}

#[laravel::test]
async fn the_lookup_indexes_leave_the_mailer_connection_foreign_key_alone(_app: Application) -> laravel::Result<()> {
    let db = db::default_connection()?;
    let keys = db.schema().foreign_keys("campaign_emails").await?;
    let key = keys
        .into_iter()
        .find(|key| key.columns == ["mailer_connection_id"])
        .expect("a foreign key on mailer_connection_id");

    assert_eq!(key.foreign_table, "mailer_connections");
    assert_eq!(key.foreign_columns, ["id"]);
    assert_eq!(key.on_delete, ReferentialAction::SetNull);

    Ok(())
}

#[laravel::test]
async fn a_recipient_and_step_pair_cannot_hold_two_emails(_app: Application) -> laravel::Result<()> {
    let db = db::default_connection()?;

    assert!(
        db.schema()
            .has_unique("campaign_emails", ["recipient_id", "campaign_step_id"])
            .await?
    );

    let fixture = campaign_fixture().await?;
    let (campaign_id, step_id, recipient_id) = (fixture.campaign.id, fixture.step.id, fixture.recipient.id);
    let row = |tracker: &str| {
        values! {
            campaign_id: campaign_id,
            campaign_step_id: step_id,
            recipient_id: recipient_id,
            tracker: tracker,
        }
    };

    db.table("campaign_emails").insert(row("first")).await?;

    let duplicate = db.table("campaign_emails").insert(row("second")).await;

    assert!(
        duplicate.is_err(),
        "the database must refuse a second email for the pair"
    );

    Ok(())
}

#[laravel::test]
async fn the_unique_index_migration_merges_duplicates_and_keeps_their_tracking_rows(
    _app: Application,
) -> laravel::Result<()> {
    let db = db::default_connection()?;

    // Reproduce the rows the migration has to cope with: duplicates inserted before the index
    // existed, each with its own opens and clicks.
    db.schema()
        .alter("campaign_emails", |table| {
            table.drop_unique(["recipient_id", "campaign_step_id"]);
        })
        .await?;

    let fixture = campaign_fixture().await?;
    let email_for = |tracker: &str| {
        let (campaign_id, step_id, recipient_id) = (fixture.campaign.id, fixture.step.id, fixture.recipient.id);

        create!(CampaignEmail {
            campaign_id: campaign_id,
            campaign_step_id: step_id,
            recipient_id: recipient_id,
            tracker: tracker,
            status: EmailStatus::Sent,
        })
    };

    let kept = email_for("kept").await?;
    let duplicate = email_for("duplicate").await?;

    let open = create!(EmailOpen {
        campaign_email_id: duplicate.id,
        recipient_id: duplicate.recipient_id,
        opened_at: laravel::now(),
    })
    .await?;
    let link = create!(TrackedLink {
        campaign_email_id: duplicate.id,
        url: "https://example.com",
        hash: "0123456789abcdef0123456789abcdef",
    })
    .await?;
    let click = create!(LinkClick {
        tracked_link_id: link.id,
        campaign_email_id: duplicate.id,
        recipient_id: duplicate.recipient_id,
        clicked_at: laravel::now(),
    })
    .await?;

    recipient_step_unique::migrate(&db).await?;

    let remaining = CampaignEmail::query()
        .filter(CampaignEmail::campaign_id.eq(fixture.campaign.id))
        .get()
        .await?;

    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].id, kept.id);
    assert_eq!(EmailOpen::find_or_fail(open.id).await?.campaign_email_id, kept.id);
    assert_eq!(TrackedLink::find_or_fail(link.id).await?.campaign_email_id, kept.id);
    assert_eq!(LinkClick::find_or_fail(click.id).await?.campaign_email_id, kept.id);

    // A schema change commits on MySQL, so the rows are removed explicitly rather than left for
    // the test's transaction to roll back.
    fixture.campaign.clone().delete().await?;

    Ok(())
}

#[laravel::test]
async fn the_unique_index_migration_leaves_distinct_recipient_and_step_pairs_alone(
    _app: Application,
) -> laravel::Result<()> {
    let db = db::default_connection()?;

    db.schema()
        .alter("campaign_emails", |table| {
            table.drop_unique(["recipient_id", "campaign_step_id"]);
        })
        .await?;

    let fixture = campaign_fixture().await?;
    let team = Team::find_or_fail(fixture.campaign.team_id).await?;
    let grace = support::contact(&team, "Grace", Some("grace@example.com")).await?;
    let other = create!(Recipient {
        campaign_id: fixture.campaign.id,
        contact_id: grace.id,
    })
    .await?;
    let email_for = |tracker: &str, recipient_id: i64| {
        let (campaign_id, step_id) = (fixture.campaign.id, fixture.step.id);

        create!(CampaignEmail {
            campaign_id: campaign_id,
            campaign_step_id: step_id,
            recipient_id: recipient_id,
            tracker: tracker,
            status: EmailStatus::Sent,
        })
    };

    let first = email_for("first", fixture.recipient.id).await?;
    let second = email_for("second", other.id).await?;
    let mut expected = vec![first.id, second.id];
    expected.sort_unstable();

    recipient_step_unique::migrate(&db).await?;

    let mut remaining: Vec<i64> = CampaignEmail::query()
        .filter(CampaignEmail::campaign_id.eq(fixture.campaign.id))
        .pluck(CampaignEmail::id)
        .await?;
    remaining.sort_unstable();

    assert_eq!(remaining, expected);

    fixture.campaign.clone().delete().await?;

    Ok(())
}

#[laravel::test]
async fn the_migration_lowercases_legacy_unsubscribe_addresses_and_drops_case_duplicates(
    _app: Application,
) -> laravel::Result<()> {
    let db = db::default_connection()?;
    let team = Team::factory().create().await?;
    let other = Team::factory().create().await?;
    let now = laravel::now().timestamp();

    db.table("unsubscribes")
        .insert([
            values! { team_id: team.id, email: "Ada@Example.com", reason: "recipient", created_at: now, updated_at: now },
            values! { team_id: team.id, email: "Bob@Example.com", reason: "recipient", created_at: now, updated_at: now },
            values! { team_id: other.id, email: "ADA@example.com", reason: "recipient", created_at: now, updated_at: now },
        ])
        .await?;

    // MySQL's case-insensitive unique index already rules out case duplicates; only
    // case-sensitive drivers such as SQLite can hold them.
    if db.driver() == Driver::Sqlite {
        db.table("unsubscribes")
            .insert(
                values! { team_id: team.id, email: "bob@example.com", reason: "bounce", created_at: now, updated_at: now },
            )
            .await?;
    }

    lowercase_unsubscribe_emails::migrate(&db).await?;

    let ours = Unsubscribe::query()
        .filter(Unsubscribe::team_id.eq(team.id))
        .order_by(Unsubscribe::email)
        .get()
        .await?;

    assert_eq!(
        ours.iter().map(|entry| entry.email.as_str()).collect::<Vec<_>>(),
        ["ada@example.com", "bob@example.com"]
    );
    assert!(
        ours.iter().all(|entry| entry.reason.as_deref() == Some("recipient")),
        "the older entry of a case pair keeps its reason"
    );

    let theirs: Vec<String> = Unsubscribe::query()
        .filter(Unsubscribe::team_id.eq(other.id))
        .pluck(Unsubscribe::email)
        .await?;

    assert_eq!(theirs, ["ada@example.com"]);

    let contact = support::contact(&team, "Ada", Some("ada@example.com")).await?;

    assert!(suppression::is_suppressed(&contact, "ada@example.com").await?);

    Ok(())
}

#[laravel::test]
async fn suppression_addresses_are_stored_lowercased(_app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;

    suppression::add(team.id, " Ada@Example.COM ", "manual", None, None).await?;

    let entry = Unsubscribe::query()
        .filter(Unsubscribe::team_id.eq(team.id))
        .first_or_fail()
        .await?;

    assert_eq!(entry.email, "ada@example.com");

    Ok(())
}

#[laravel::test]
async fn a_recipient_can_appear_once_in_each_campaign(_app: Application) -> laravel::Result<()> {
    let db = db::default_connection()?;

    assert!(
        db.schema()
            .has_unique("recipients", ["campaign_id", "contact_id"])
            .await?
    );

    let team = Team::factory().create().await?;
    let contact = support::contact(&team, "Ada", Some("ada@example.com")).await?;
    let first = create!(Campaign {
        team_id: team.id,
        name: "First",
    })
    .await?;
    let second = create!(Campaign {
        team_id: team.id,
        name: "Second",
    })
    .await?;

    create!(Recipient {
        campaign_id: first.id,
        contact_id: contact.id,
    })
    .await?;
    create!(Recipient {
        campaign_id: second.id,
        contact_id: contact.id,
    })
    .await?;

    let repeat = db
        .table("recipients")
        .insert(values! { campaign_id: first.id, contact_id: contact.id })
        .await;

    assert!(
        repeat.is_err(),
        "the same contact cannot be a recipient twice in one campaign"
    );

    Ok(())
}

#[laravel::test]
async fn a_contact_identity_is_unique_per_team_and_type(_app: Application) -> laravel::Result<()> {
    let db = db::default_connection()?;

    assert!(
        db.schema()
            .has_unique("contact_identities", ["team_id", "identity_type", "normalized_value"])
            .await?
    );

    let team = Team::factory().create().await?;
    let other = Team::factory().create().await?;
    let grace = support::contact(&team, "Grace", None).await?;

    support::contact(&team, "Ada", Some("dup@example.com")).await?;
    support::contact(&other, "Ada", Some("dup@example.com")).await?;

    let error = create!(ContactIdentity {
        team_id: team.id,
        contact_id: grace.id,
        identity_type: ContactIdentityType::Email,
        normalized_value: "dup@example.com",
    })
    .await
    .expect_err("the same address cannot repeat inside one team");

    assert!(!error.to_string().is_empty());

    assert_eq!(
        ContactIdentity::query()
            .filter(ContactIdentity::contact_id.eq(grace.id))
            .count()
            .await?,
        0
    );

    Ok(())
}

#[laravel::test]
async fn the_suppression_list_keeps_one_row_per_team_and_address(_app: Application) -> laravel::Result<()> {
    let db = db::default_connection()?;

    assert!(db.schema().has_unique("unsubscribes", ["team_id", "email"]).await?);

    let team = Team::factory().create().await?;

    suppression::add(team.id, "ada@example.com", "recipient", None, None).await?;
    suppression::add(team.id, "ADA@example.com", "bounce", None, None).await?;

    let entries = Unsubscribe::query()
        .filter(Unsubscribe::team_id.eq(team.id))
        .get()
        .await?;

    assert_eq!(entries.len(), 1, "a repeated bounce keeps the address's first entry");
    assert_eq!(entries[0].reason.as_deref(), Some("recipient"));

    // The same address can still be listed for another team.
    let other = Team::factory().create().await?;
    suppression::add(other.id, "ada@example.com", "manual", None, None).await?;

    assert_eq!(
        Unsubscribe::query()
            .filter(Unsubscribe::email.eq("ada@example.com"))
            .count()
            .await?,
        2
    );

    // A raw insert that ignores the pair is refused.
    let duplicate = db
        .table("unsubscribes")
        .insert(values! { team_id: team.id, email: "ada@example.com" })
        .await;

    assert!(duplicate.is_err());

    Ok(())
}
