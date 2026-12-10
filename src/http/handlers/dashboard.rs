use laravel::auth::Auth;
use laravel::db::{self, col};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::time::ToSpan;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions;
use crate::models::{
    Campaign, CampaignStatus, Contact, ContactList, CurrentTeam, EmailTemplate, MailerConnection, Team, TeamInvitation,
    TemplateFolder, User,
};

/// `/dashboard` without a team, where a logged-in user lands from the guest-only pages...
#[laravel::auth::page(home)]
pub async fn home(auth: Auth<User>) -> laravel::Result<Redirect> {
    redirect_intended(&auth).await
}

pub async fn show(Authenticated(user): Authenticated<User>, Bound(team): Bound<CurrentTeam>) -> laravel::Result<Page> {
    let pending_invitations = pending_invitations(&user).await?;
    let overview = overview(&team).await?;

    Ok(inertia::render(
        "dashboard",
        props! {
            pendingInvitations => pending_invitations,
            setup => json!({
                "has_connection": MailerConnection::query().filter(MailerConnection::team_id.eq(team.id)).exists().await?,
                "has_contact": Contact::query().filter(Contact::for_team(team.id)).exists().await?,
                "has_campaign": Campaign::query().filter(Campaign::for_team(team.id)).exists().await?,
            }),
            metrics => overview.metrics,
            jumpBackIn => overview.jump_back_in,
            mailerConnections => overview.mailer_connections,
            can => json!({ "create": true }),
        },
    ))
}

/// Sends a user who just logged in, signed up or verified their email to the page they wanted, or
/// to their landing team's dashboard...
pub async fn redirect_intended(auth: &Auth<User>) -> laravel::Result<Redirect> {
    let mut user = auth.user().await?.ok_or_else(|| laravel::abort(403))?;

    // A user who joined only through an invitation has no personal team, so leaving or being removed
    // from that team can leave them with none at all. They get a personal team here rather than a
    // dead end.
    let team = match actions::teams::landing(&user).await? {
        Some(team) => team,
        None => {
            let team_name = format!("{}'s Team", user.name);
            actions::teams::create(&mut user, &team_name, true).await?
        }
    };

    Ok(Redirect::intended(show, team.slug.as_str()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PendingInvitation {
    code: String,
    inviter_name: String,
    team: Value,
}

async fn pending_invitations(user: &User) -> laravel::Result<Vec<PendingInvitation>> {
    let email = user.email.to_lowercase();
    let invitations = TeamInvitation::query()
        .filter(db::raw!("LOWER(email) = {email}"))
        .filter(TeamInvitation::is_valid())
        .with((TeamInvitation::inviter, TeamInvitation::team))
        .latest(TeamInvitation::created_at)
        .get()
        .await?;

    Ok(invitations
        .into_iter()
        .map(|invitation| PendingInvitation {
            code: invitation.code.clone(),
            inviter_name: invitation.inviter.name.clone(),
            team: json!({ "name": invitation.team.name, "slug": invitation.team.slug }),
        })
        .collect())
}

struct Overview {
    metrics: Value,
    jump_back_in: Value,
    mailer_connections: Vec<Value>,
}

async fn overview(team: &Team) -> laravel::Result<Overview> {
    let window_start = laravel::now().checked_sub(30.days())?.timestamp();
    let previous_start = laravel::now().checked_sub(60.days())?.timestamp();

    let campaign_ids = db::table("campaigns").select(["id"]).filter(col("team_id").eq(team.id));
    let stats: Option<(i64, i64, i64, i64, i64, i64)> = db::table("campaign_emails")
        .select([
            db::raw!("count(case when dispatched_at >= {window_start} then 1 end)").alias("current_sent"),
            db::raw!("count(case when dispatched_at >= {window_start} and opened_at is not null then 1 end)")
                .alias("current_opened"),
            db::raw!("count(case when dispatched_at >= {window_start} and replied_at is not null then 1 end)")
                .alias("current_replied"),
            db::raw!("count(case when dispatched_at < {window_start} then 1 end)").alias("previous_sent"),
            db::raw!("count(case when dispatched_at < {window_start} and opened_at is not null then 1 end)")
                .alias("previous_opened"),
            db::raw!("count(case when dispatched_at < {window_start} and replied_at is not null then 1 end)")
                .alias("previous_replied"),
        ])
        .filter(col("campaign_id").is_in(campaign_ids))
        .filter(col("dispatched_at").ge(previous_start))
        .first()
        .await?;
    let (current_sent, current_opened, current_replied, previous_sent, previous_opened, previous_replied) =
        stats.unwrap_or_default();

    let open_rate = rate(current_opened, current_sent);
    let reply_rate = rate(current_replied, current_sent);
    let previous_open_rate = rate(previous_opened, previous_sent);
    let previous_reply_rate = rate(previous_replied, previous_sent);

    let active_campaigns = Campaign::query()
        .filter(Campaign::for_team(team.id) & Campaign::is_active())
        .count()
        .await?;
    let draft_campaigns = Campaign::query()
        .filter(Campaign::for_team(team.id) & Campaign::status.eq(CampaignStatus::Draft))
        .count()
        .await?;
    let connections = MailerConnection::query()
        .filter(MailerConnection::team_id.eq(team.id))
        .order_by(MailerConnection::name)
        .get()
        .await?;

    let delta = |current: Option<f64>, previous: Option<f64>| match (current, previous) {
        (Some(current), Some(previous)) => Some(round1(current - previous)),
        _ => None,
    };

    Ok(Overview {
        metrics: json!({
            "emails_sent": current_sent,
            "open_rate": open_rate,
            "reply_rate": reply_rate,
            "active_campaigns": active_campaigns,
            "emails_sent_delta": (previous_sent > 0).then(|| round1((current_sent - previous_sent) as f64 / previous_sent as f64 * 100.0)),
            "open_rate_delta": delta(open_rate, previous_open_rate),
            "reply_rate_delta": delta(reply_rate, previous_reply_rate),
        }),
        jump_back_in: json!({
            "contacts": Contact::query().filter(Contact::for_team(team.id)).count().await?,
            "lists": ContactList::query().filter(ContactList::for_team(team.id)).count().await?,
            "active_campaigns": active_campaigns,
            "draft_campaigns": draft_campaigns,
            "templates": EmailTemplate::query().filter(EmailTemplate::for_team(team.id)).count().await?,
            "template_folders": TemplateFolder::query().filter(TemplateFolder::for_team(team.id)).count().await?,
            "connections": connections.len(),
            "connections_needing_attention": connections.iter().filter(|connection| connection.needs_attention()).count(),
        }),
        mailer_connections: connections.iter().map(MailerConnection::option_payload).collect(),
    })
}

fn rate(part: i64, total: i64) -> Option<f64> {
    (total > 0).then(|| round1(part as f64 / total as f64 * 100.0))
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}
