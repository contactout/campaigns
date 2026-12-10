mod support;

use app::actions::teams;
use app::models::{Membership, Team, TeamInvitation, TeamRole, User};
use app::notifications::TeamInvitationNotification;
use laravel::model::{create, update};
use laravel::notification;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

async fn named_team(name: &str) -> laravel::Result<Team> {
    let slug = Team::unique_slug(name, None).await?;

    create!(Team { name: name, slug: slug }).await
}

async fn join(team: &Team, user: &User, role: TeamRole) -> laravel::Result<()> {
    create!(Membership {
        team_id: team.id,
        user_id: user.id,
        role: role
    })
    .await?;

    Ok(())
}

/// A user with a personal team, as registration leaves them.
async fn user_with_personal_team() -> laravel::Result<(User, Team)> {
    let mut user = User::factory().create().await?;
    let name = user.name.clone();
    let personal = teams::create(&mut user, &name, true).await?;

    Ok((user, personal))
}

async fn user_named(name: &str) -> laravel::Result<User> {
    create!(User::factory() { name: name }).await
}

async fn invitation(team: &Team, inviter: &User, email: &str, role: TeamRole) -> laravel::Result<TeamInvitation> {
    create!(TeamInvitation {
        code: laravel::str::random(64),
        team_id: team.id,
        email: email,
        role: role,
        invited_by: inviter.id,
        expires_at: Some(laravel::now() + 3.days()),
    })
    .await
}

fn toast(message: &str) -> serde_json::Value {
    json!({ "type": "success", "message": message })
}

fn current_team_id(user: &User) -> Option<i64> {
    user.current_team_id
}

async fn fresh(user: &User) -> laravel::Result<User> {
    User::find_or_fail(user.id).await
}

#[laravel::test]
async fn guests_cannot_access_teams(app: Application) -> laravel::Result<()> {
    app.get("/settings/teams").await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn the_teams_index_renders(app: Application) -> laravel::Result<()> {
    let (user, personal) = user_with_personal_team().await?;

    app.get("/settings/teams")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("teams/index")
        .has_count("teams", 1)
        .equals("teams.0.slug", personal.slug.as_str())
        .equals("teams.0.isPersonal", true)
        .equals("teams.0.role", "owner");

    Ok(())
}

#[laravel::test]
async fn teams_can_be_created(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/settings/teams")
        .acting_as(&user)
        .form([("name", "Test Team")])
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("teams/edit")
        .equals("team.name", "Test Team")
        .flash("toast", toast("Team created."));

    let team = Team::query().filter(Team::name.eq("Test Team")).first_or_fail().await?;

    assert!(!team.is_personal);
    assert_eq!(
        Membership::query()
            .filter(Membership::team_id.eq(team.id) & Membership::user_id.eq(user.id))
            .first_or_fail()
            .await?
            .role,
        TeamRole::Owner
    );
    assert_eq!(current_team_id(&fresh(&user).await?), Some(team.id));

    Ok(())
}

#[laravel::test]
async fn a_team_slug_uses_the_next_available_suffix(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for (name, slug) in [("Acme", "acme"), ("Acme One", "acme-1"), ("Acme Ten", "acme-10")] {
        create!(Team { name: name, slug: slug }).await?;
    }

    app.post("/settings/teams")
        .acting_as(&user)
        .form([("name", "Acme")])
        .await
        .assert_redirect_to("/settings/teams/acme-11");

    Ok(())
}

#[laravel::test]
async fn reserved_and_blank_team_names_are_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for name in ["Settings", " LOGIN ", ""] {
        app.post("/settings/teams")
            .acting_as(&user)
            .from("/settings/teams")
            .form([("name", name)])
            .await
            .assert_invalid(&["name"]);
    }

    app.assert_database_empty("teams").await;

    Ok(())
}

#[laravel::test]
async fn the_edit_page_lists_members_and_permissions(app: Application) -> laravel::Result<()> {
    let (user, team) = support::owner().await?;
    let admin = User::factory().create().await?;

    join(&team, &admin, TeamRole::Admin).await?;

    app.get(format!("/settings/teams/{}", team.slug))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("teams/edit")
        .equals("team.slug", team.slug.as_str())
        .equals("team.isPersonal", false)
        .has_count("members", 2)
        .equals("members.0.role", "owner")
        .equals("members.0.role_label", "Owner")
        .equals("members.1.role", "admin")
        .equals("permissions.canUpdateTeam", true)
        .equals("permissions.canDeleteTeam", true)
        .equals(
            "availableRoles",
            json!([{ "value": "admin", "label": "Admin" }, { "value": "member", "label": "Member" }]),
        );

    app.get(format!("/settings/teams/{}", team.slug))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("permissions.canUpdateTeam", true)
        .equals("permissions.canDeleteTeam", false)
        .equals("permissions.canUpdateMember", false);

    Ok(())
}

#[laravel::test]
async fn non_members_cannot_open_a_team(app: Application) -> laravel::Result<()> {
    let (user, _) = support::owner().await?;
    let other = Team::factory().create().await?;

    app.get(format!("/settings/teams/{}", other.slug))
        .acting_as(&user)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_edit_page_shows_one_pending_invitation_per_email(app: Application) -> laravel::Result<()> {
    let (user, team) = support::owner().await?;
    let at = laravel::now();

    for (email, role, age) in [
        ("invited@example.com", TeamRole::Owner, 2),
        ("invited@example.com", TeamRole::Member, 1),
    ] {
        create!(TeamInvitation {
            code: laravel::str::random(64),
            team_id: team.id,
            email: email,
            role: role,
            invited_by: user.id,
            expires_at: Some(at.clone() + 3.days()),
            created_at: Some(at.clone() - age.days()),
        })
        .await?;
    }

    let latest = invitation(&team, &user, "Invited@example.com", TeamRole::Member).await?;

    create!(TeamInvitation {
        code: laravel::str::random(64),
        team_id: team.id,
        email: "expired@example.com",
        role: TeamRole::Member,
        invited_by: user.id,
        expires_at: Some(at - 1.minute()),
    })
    .await?;

    app.get(format!("/settings/teams/{}", team.slug))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("invitations", 1)
        .equals("invitations.0.code", latest.code.as_str())
        .satisfies("invitations.0.url", |url: String| {
            url.ends_with(&format!("/login?invitation={}", latest.code))
        });

    Ok(())
}

#[laravel::test]
async fn owners_can_update_a_team(app: Application) -> laravel::Result<()> {
    let (user, mut team) = support::owner().await?;
    update!(team { name: "Original Name" }).await?;
    let team = Team::find_or_fail(team.id).await?;

    app.patch(format!("/settings/teams/{}", team.slug))
        .acting_as(&user)
        .form([("name", "Updated Name")])
        .await
        .assert_redirect_to("/settings/teams/updated-name");

    let updated = Team::find_or_fail(team.id).await?;

    assert_eq!(
        (updated.name.as_str(), updated.slug.as_str()),
        ("Updated Name", "updated-name")
    );

    Ok(())
}

#[laravel::test]
async fn members_cannot_update_a_team(app: Application) -> laravel::Result<()> {
    let (member, team) = support::member().await?;

    app.patch(format!("/settings/teams/{}", team.slug))
        .acting_as(&member)
        .form([("name", "Updated Name")])
        .await
        .assert_forbidden();

    assert_ne!(Team::find_or_fail(team.id).await?.name, "Updated Name");

    Ok(())
}

#[laravel::test]
async fn owners_can_delete_a_team_by_confirming_its_name(app: Application) -> laravel::Result<()> {
    let (user, team) = support::owner().await?;

    app.delete(format!("/settings/teams/{}", team.slug))
        .acting_as(&user)
        .from(&format!("/settings/teams/{}", team.slug))
        .form([("name", "Wrong Name")])
        .await
        .assert_invalid(&["name"]);

    assert!(Team::find_or_fail(team.id).await?.deleted_at.is_none());

    invitation(&team, &user, "invited@example.com", TeamRole::Member).await?;

    app.delete(format!("/settings/teams/{}", team.slug))
        .acting_as(&user)
        .form([("name", team.name.as_str())])
        .follow_redirects()
        .await
        .assert_inertia()
        .component("teams/index")
        .flash("toast", toast("Team deleted."));

    assert!(Team::find_or_fail(team.id).await?.deleted_at.is_some());
    app.assert_database_empty("team_invitations").await;
    app.assert_database_missing("team_members", json!({ "team_id": team.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn deleting_the_current_team_switches_to_the_first_remaining_team_by_name(
    app: Application,
) -> laravel::Result<()> {
    let mut user = user_named("Mike").await?;
    let zulu = named_team("Zulu Team").await?;
    let alpha = named_team("Alpha Team").await?;
    let beta = named_team("Beta Team").await?;

    for team in [&zulu, &alpha, &beta] {
        join(team, &user, TeamRole::Owner).await?;
    }

    update!(user {
        current_team_id: Some(zulu.id)
    })
    .await?;

    app.delete(format!("/settings/teams/{}", zulu.slug))
        .acting_as(&user)
        .form([("name", "Zulu Team")])
        .await
        .assert_redirect();

    assert!(Team::find_or_fail(zulu.id).await?.deleted_at.is_some());
    assert_eq!(current_team_id(&fresh(&user).await?), Some(alpha.id));

    Ok(())
}

#[laravel::test]
async fn deleting_the_current_team_falls_back_to_the_personal_team_when_it_is_first(
    app: Application,
) -> laravel::Result<()> {
    let mut user = user_named("Mike").await?;
    let personal = teams::create(&mut user, "Aardvark", true).await?;
    let zulu = named_team("Zulu Team").await?;

    join(&zulu, &user, TeamRole::Owner).await?;
    update!(user {
        current_team_id: Some(zulu.id)
    })
    .await?;

    app.delete(format!("/settings/teams/{}", zulu.slug))
        .acting_as(&user)
        .form([("name", "Zulu Team")])
        .await
        .assert_redirect();

    assert_eq!(current_team_id(&fresh(&user).await?), Some(personal.id));

    Ok(())
}

#[laravel::test]
async fn deleting_another_team_leaves_the_current_team_alone(app: Application) -> laravel::Result<()> {
    let (user, personal) = user_with_personal_team().await?;
    let team = named_team("Side Team").await?;

    join(&team, &user, TeamRole::Owner).await?;

    app.delete(format!("/settings/teams/{}", team.slug))
        .acting_as(&user)
        .form([("name", "Side Team")])
        .await
        .assert_redirect();

    assert!(Team::find_or_fail(team.id).await?.deleted_at.is_some());
    assert_eq!(current_team_id(&fresh(&user).await?), Some(personal.id));

    Ok(())
}

#[laravel::test]
async fn deleting_a_team_moves_other_members_to_their_personal_team(app: Application) -> laravel::Result<()> {
    let (mut owner, _) = user_with_personal_team().await?;
    let (mut member, member_personal) = user_with_personal_team().await?;
    let team = named_team("Shared").await?;

    join(&team, &owner, TeamRole::Owner).await?;
    join(&team, &member, TeamRole::Member).await?;
    update!(owner {
        current_team_id: Some(team.id)
    })
    .await?;
    update!(member {
        current_team_id: Some(team.id)
    })
    .await?;

    app.delete(format!("/settings/teams/{}", team.slug))
        .acting_as(&owner)
        .form([("name", "Shared")])
        .await
        .assert_redirect();

    assert_eq!(current_team_id(&fresh(&member).await?), Some(member_personal.id));

    Ok(())
}

#[laravel::test]
async fn personal_teams_and_non_owners_cannot_delete_a_team(app: Application) -> laravel::Result<()> {
    let (user, personal) = user_with_personal_team().await?;
    let (member, team) = support::member().await?;

    app.delete(format!("/settings/teams/{}", personal.slug))
        .acting_as(&user)
        .form([("name", personal.name.as_str())])
        .await
        .assert_forbidden();
    app.delete(format!("/settings/teams/{}", team.slug))
        .acting_as(&member)
        .form([("name", team.name.as_str())])
        .await
        .assert_forbidden();

    assert!(Team::find_or_fail(personal.id).await?.deleted_at.is_none());
    assert!(Team::find_or_fail(team.id).await?.deleted_at.is_none());

    Ok(())
}

#[laravel::test]
async fn members_can_leave_a_team(app: Application) -> laravel::Result<()> {
    let (member, team) = support::member().await?;

    app.delete(format!("/settings/teams/{}/leave", team.slug))
        .acting_as(&member)
        .follow_redirects()
        .await
        .assert_inertia()
        .component("teams/index")
        .flash("toast", toast(&format!("You left the team \"{}\"", team.name)));

    assert!(!member.belongs_to_team(&team).await?);

    Ok(())
}

#[laravel::test]
async fn leaving_the_current_team_switches_to_the_first_remaining_team_by_name(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let mut member = user_named("Mike").await?;
    let zulu = named_team("Zulu Team").await?;
    let alpha = named_team("Alpha Team").await?;
    let beta = named_team("Beta Team").await?;

    join(&zulu, &owner, TeamRole::Owner).await?;

    for team in [&zulu, &alpha, &beta] {
        join(team, &member, TeamRole::Member).await?;
    }

    update!(member {
        current_team_id: Some(zulu.id)
    })
    .await?;

    app.delete(format!("/settings/teams/{}/leave", zulu.slug))
        .acting_as(&member)
        .await
        .assert_redirect_to("/settings/teams");

    let member = fresh(&member).await?;

    assert!(!member.belongs_to_team(&zulu).await?);
    assert_eq!(current_team_id(&member), Some(alpha.id));

    Ok(())
}

#[laravel::test]
async fn personal_teams_owners_and_strangers_cannot_leave(app: Application) -> laravel::Result<()> {
    let (user, personal) = user_with_personal_team().await?;
    let (owner, team) = support::owner().await?;
    let other = Team::factory().create().await?;

    app.delete(format!("/settings/teams/{}/leave", personal.slug))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.delete(format!("/settings/teams/{}/leave", team.slug))
        .acting_as(&owner)
        .await
        .assert_forbidden();
    app.delete(format!("/settings/teams/{}/leave", other.slug))
        .acting_as(&user)
        .await
        .assert_forbidden();

    assert!(user.belongs_to_team(&personal).await?);
    assert!(owner.belongs_to_team(&team).await?);

    Ok(())
}

#[laravel::test]
async fn users_can_switch_teams(app: Application) -> laravel::Result<()> {
    let (user, team) = support::member().await?;
    let other = Team::factory().create().await?;

    app.post(format!("/settings/teams/{}/switch", team.slug))
        .acting_as(&user)
        .await
        .assert_redirect();

    assert_eq!(current_team_id(&fresh(&user).await?), Some(team.id));

    app.post(format!("/settings/teams/{}/switch", other.slug))
        .acting_as(&user)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn owners_can_change_a_members_role_but_not_to_owner(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let member = User::factory().create().await?;
    let path = format!("/settings/teams/{}/members/{}", team.slug, member.id);

    join(&team, &member, TeamRole::Member).await?;

    app.patch(&path)
        .acting_as(&owner)
        .form([("role", "admin")])
        .await
        .assert_redirect_to(format!("/settings/teams/{}", team.slug));

    assert_eq!(member.team_role(&team).await?, Some(TeamRole::Admin));

    app.patch(&path)
        .acting_as(&owner)
        .from(&format!("/settings/teams/{}", team.slug))
        .form([("role", "owner")])
        .await
        .assert_invalid(&["role"]);

    assert_eq!(member.team_role(&team).await?, Some(TeamRole::Admin));

    Ok(())
}

#[laravel::test]
async fn only_owners_manage_members(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let admin = User::factory().create().await?;
    let member = User::factory().create().await?;

    join(&team, &admin, TeamRole::Admin).await?;
    join(&team, &member, TeamRole::Member).await?;

    let path = format!("/settings/teams/{}/members/{}", team.slug, member.id);

    app.patch(&path)
        .acting_as(&admin)
        .form([("role", "admin")])
        .await
        .assert_forbidden();
    app.delete(&path).acting_as(&admin).await.assert_forbidden();

    assert_eq!(member.team_role(&team).await?, Some(TeamRole::Member));

    app.delete(&path)
        .acting_as(&owner)
        .await
        .assert_redirect_to(format!("/settings/teams/{}", team.slug));

    assert!(!member.belongs_to_team(&team).await?);

    Ok(())
}

#[laravel::test]
async fn the_owner_cannot_be_removed(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;

    app.delete(format!("/settings/teams/{}/members/{}", team.slug, owner.id))
        .acting_as(&owner)
        .await
        .assert_forbidden();

    assert!(owner.belongs_to_team(&team).await?);

    Ok(())
}

#[laravel::test]
async fn a_removed_member_lands_on_their_personal_team(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let (mut member, personal) = user_with_personal_team().await?;

    join(&team, &member, TeamRole::Member).await?;
    update!(member {
        current_team_id: Some(team.id)
    })
    .await?;

    app.delete(format!("/settings/teams/{}/members/{}", team.slug, member.id))
        .acting_as(&owner)
        .await
        .assert_redirect();

    assert_eq!(current_team_id(&fresh(&member).await?), Some(personal.id));

    Ok(())
}

#[laravel::test]
async fn owners_and_admins_invite_people_by_email(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let admin = User::factory().create().await?;
    let notifications = notification::fake();

    join(&team, &admin, TeamRole::Admin).await?;

    let path = format!("/settings/teams/{}/invitations", team.slug);

    app.post(&path)
        .acting_as(&owner)
        .form([("email", "invited@example.com"), ("role", "member")])
        .await
        .assert_redirect_to(format!("/settings/teams/{}", team.slug));
    app.post(&path)
        .acting_as(&admin)
        .form([("email", "second@example.com"), ("role", "admin")])
        .await
        .assert_redirect_to(format!("/settings/teams/{}", team.slug));

    let stored = TeamInvitation::query()
        .filter(TeamInvitation::email.eq("invited@example.com"))
        .first_or_fail()
        .await?;

    assert_eq!(
        (stored.team_id, stored.role, stored.invited_by),
        (team.id, TeamRole::Member, owner.id)
    );
    assert_eq!(stored.code.len(), 64);
    assert!(stored.expires_at.is_some());

    app.assert_database_has(
        "team_invitations",
        json!({ "email": "second@example.com", "role": "admin" }),
    )
    .await;

    notifications.assert_sent_times::<TeamInvitationNotification>(2);
    notifications.assert_sent_where::<TeamInvitationNotification>(|sent| {
        let notification = sent.notification();

        notification.code == stored.code
            && sent.mail().is_some_and(|mail| {
                mail.subject() == format!("You've been invited to join {}", team.name)
                    && mail
                        .text()
                        .is_some_and(|text| text.contains(&format!("/login?invitation={}", stored.code)))
            })
    });

    Ok(())
}

#[laravel::test]
async fn invitations_cannot_grant_the_owner_role(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let _notifications = notification::fake();
    let path = format!("/settings/teams/{}/invitations", team.slug);

    app.post(&path)
        .acting_as(&owner)
        .from(&format!("/settings/teams/{}", team.slug))
        .form([("email", "owner@example.com"), ("role", "owner")])
        .await
        .assert_invalid(&["role"]);

    app.assert_database_empty("team_invitations").await;

    Ok(())
}

#[laravel::test]
async fn members_and_existing_invitees_cannot_be_invited(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let member = create!(User::factory() { email: "member@example.com" }).await?;
    let _notifications = notification::fake();
    let path = format!("/settings/teams/{}/invitations", team.slug);
    let back = format!("/settings/teams/{}", team.slug);

    join(&team, &member, TeamRole::Member).await?;
    invitation(&team, &owner, "invited@example.com", TeamRole::Member).await?;

    for email in ["Member@example.com", "invited@example.com", "INVITED@example.com"] {
        app.post(&path)
            .acting_as(&owner)
            .from(&back)
            .form([("email", email), ("role", "member")])
            .await
            .assert_invalid(&["email"]);
    }

    app.assert_database_count("team_invitations", 1).await;

    Ok(())
}

#[laravel::test]
async fn an_invitation_expiring_right_now_still_blocks_a_duplicate(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let _notifications = notification::fake();

    app.freeze_second();

    create!(TeamInvitation {
        code: laravel::str::random(64),
        team_id: team.id,
        email: "invited@example.com",
        role: TeamRole::Member,
        invited_by: owner.id,
        expires_at: Some(laravel::now()),
    })
    .await?;

    app.post(format!("/settings/teams/{}/invitations", team.slug))
        .acting_as(&owner)
        .from(&format!("/settings/teams/{}", team.slug))
        .form([("email", "invited@example.com"), ("role", "member")])
        .await
        .assert_invalid(&["email"]);

    Ok(())
}

#[laravel::test]
async fn an_email_with_a_pending_owner_invitation_can_be_invited_again(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let _notifications = notification::fake();

    invitation(&team, &owner, "invited@example.com", TeamRole::Owner).await?;

    app.post(format!("/settings/teams/{}/invitations", team.slug))
        .acting_as(&owner)
        .form([("email", "invited@example.com"), ("role", "member")])
        .await
        .assert_valid(&["email", "role"])
        .assert_redirect();

    app.assert_database_has(
        "team_invitations",
        json!({ "email": "invited@example.com", "role": "member" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn members_cannot_invite_and_owners_can_cancel(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let member = User::factory().create().await?;

    join(&team, &member, TeamRole::Member).await?;

    let pending = invitation(&team, &owner, "invited@example.com", TeamRole::Member).await?;
    let path = format!("/settings/teams/{}/invitations", team.slug);

    app.post(&path)
        .acting_as(&member)
        .form([("email", "other@example.com"), ("role", "member")])
        .await
        .assert_forbidden();
    app.delete(format!("{path}/{}", pending.code))
        .acting_as(&member)
        .await
        .assert_forbidden();

    app.delete(format!("{path}/{}", pending.code))
        .acting_as(&owner)
        .await
        .assert_redirect_to(format!("/settings/teams/{}", team.slug));

    app.assert_database_missing("team_invitations", json!({ "id": pending.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn an_invitation_of_another_team_cannot_be_cancelled_here(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let other = Team::factory().create().await?;
    let foreign = invitation(&other, &owner, "invited@example.com", TeamRole::Member).await?;

    app.delete(format!("/settings/teams/{}/invitations/{}", team.slug, foreign.code))
        .acting_as(&owner)
        .await
        .assert_not_found();

    app.assert_database_has("team_invitations", json!({ "id": foreign.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn invited_users_can_accept(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let invited = create!(User::factory() { email: "invited@example.com" }).await?;
    let pending = invitation(&team, &owner, "Invited@Example.com", TeamRole::Member).await?;

    app.post(format!("/invitations/{}/accept", pending.code))
        .acting_as(&invited)
        .follow_redirects()
        .await
        .assert_inertia()
        .component("dashboard")
        .flash("toast", toast("Invitation accepted."));

    assert_eq!(invited.team_role(&team).await?, Some(TeamRole::Member));
    assert!(TeamInvitation::find_or_fail(pending.id).await?.accepted_at.is_some());
    assert_eq!(current_team_id(&fresh(&invited).await?), Some(team.id));

    Ok(())
}

#[laravel::test]
async fn pending_owner_invitations_cannot_be_accepted_but_can_be_declined(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let mut invited = create!(User::factory() { email: "invited@example.com" }).await?;
    let pending = invitation(&team, &owner, "invited@example.com", TeamRole::Owner).await?;

    teams::create(&mut invited, "Invited", true).await?;

    app.post(format!("/invitations/{}/accept", pending.code))
        .acting_as(&invited)
        .from("/dashboard")
        .await
        .assert_invalid_messages(&[(
            "invitation",
            "This invitation grants a role that can no longer be assigned. Ask the team for a new invitation.",
        )]);

    assert!(!invited.belongs_to_team(&team).await?);
    assert!(TeamInvitation::find_or_fail(pending.id).await?.accepted_at.is_none());

    app.delete(format!("/invitations/{}", pending.code))
        .acting_as(&invited)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", toast("Invitation declined."));

    app.assert_database_missing("team_invitations", json!({ "id": pending.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn invitations_cannot_be_answered_by_others_or_after_they_close(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let invited = create!(User::factory() { email: "invited@example.com" }).await?;
    let stranger = create!(User::factory() { email: "uninvited@example.com" }).await?;

    let open = invitation(&team, &owner, "invited@example.com", TeamRole::Member).await?;
    let accepted = create!(TeamInvitation {
        code: laravel::str::random(64),
        team_id: team.id,
        email: "invited@example.com",
        role: TeamRole::Member,
        invited_by: owner.id,
        accepted_at: Some(laravel::now()),
    })
    .await?;
    let expired = create!(TeamInvitation {
        code: laravel::str::random(64),
        team_id: team.id,
        email: "invited@example.com",
        role: TeamRole::Member,
        invited_by: owner.id,
        expires_at: Some(laravel::now() - 1.hour()),
    })
    .await?;

    let cases = [
        (
            &stranger,
            &open,
            "This invitation was sent to a different email address.",
        ),
        (&invited, &accepted, "This invitation has already been accepted."),
        (&invited, &expired, "This invitation has expired."),
    ];

    for (user, invitation, message) in cases {
        app.post(format!("/invitations/{}/accept", invitation.code))
            .acting_as(user)
            .from("/dashboard")
            .await
            .assert_invalid_messages(&[("invitation", message)]);
    }

    for (user, invitation) in [(&stranger, &open), (&invited, &accepted)] {
        app.delete(format!("/invitations/{}", invitation.code))
            .acting_as(user)
            .from("/dashboard")
            .await
            .assert_invalid(&["invitation"]);
    }

    assert!(!stranger.belongs_to_team(&team).await?);
    assert!(!invited.belongs_to_team(&team).await?);
    app.assert_database_has("team_invitations", json!({ "id": open.id }))
        .await;
    app.assert_database_has("team_invitations", json!({ "id": accepted.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn an_unknown_invitation_code_is_not_found(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/invitations/nope/accept")
        .acting_as(&user)
        .await
        .assert_not_found();
    app.delete("/invitations/nope")
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}
