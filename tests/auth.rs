mod support;

use app::models::{Membership, Team, TeamInvitation, TeamRole, User};
use laravel::auth::{ResetPasswordEmail, VerificationEmail};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

#[laravel::test]
async fn users_log_in_to_their_current_teams_dashboard(app: Application) -> laravel::Result<()> {
    let (user, team) = support::owner().await?;

    let response = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;

    response
        .assert_redirect_to(format!("/{}/dashboard", team.slug))
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn a_wrong_password_keeps_the_user_out(app: Application) -> laravel::Result<()> {
    let (user, _) = support::owner().await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "wrong")])
        .await
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn registering_creates_a_personal_team(app: Application) -> laravel::Result<()> {
    let response = app
        .post("/register")
        .form([
            ("name", "Ada Lovelace"),
            ("email", "ada@example.com"),
            ("password", "correct-horse-battery"),
            ("password_confirmation", "correct-horse-battery"),
        ])
        .await;

    let user = User::query()
        .filter(User::email.eq("ada@example.com"))
        .first_or_fail()
        .await?;
    let membership = Membership::query()
        .filter(Membership::user_id.eq(user.id))
        .first_or_fail()
        .await?;
    let team = Team::find_or_fail(membership.team_id).await?;

    assert!(team.is_personal);
    assert_eq!(team.name, "Ada Lovelace's Team");
    assert_eq!(user.current_team_id, Some(team.id));
    response.assert_redirect_to(format!("/{}/dashboard", team.slug));

    Ok(())
}

fn closed_registration() -> Application {
    app::testing::configure()
        .with_env("REGISTRATION_ENABLED", "false")
        .create()
}

#[laravel::test(app = closed_registration)]
async fn registration_closes_after_the_first_user_when_disabled(app: Application) -> laravel::Result<()> {
    app.get("/register").await.assert_ok();

    create!(User::factory() {}).await?;

    app.get("/register").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_dashboard_renders_for_members(app: Application) -> laravel::Result<()> {
    let (user, team) = support::owner().await?;

    app.get(format!("/{}/dashboard", team.slug))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("dashboard")
        .has("metrics")
        .equals("currentTeam.slug", team.slug.as_str());

    Ok(())
}

#[laravel::test]
async fn other_teams_dashboards_are_forbidden(app: Application) -> laravel::Result<()> {
    let (user, _) = support::owner().await?;
    let other = Team::factory().create().await?;

    app.get(format!("/{}/dashboard", other.slug))
        .acting_as(&user)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn visiting_a_team_makes_it_the_current_team(app: Application) -> laravel::Result<()> {
    let (user, _) = support::owner().await?;
    let second = support::team_for(&user, app::models::TeamRole::Member).await?;

    app.get(format!("/{}/dashboard", second.slug))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("currentTeam.slug", second.slug.as_str());

    assert_eq!(User::find_or_fail(user.id).await?.current_team_id, Some(second.id));

    Ok(())
}

#[laravel::test]
async fn logged_in_users_visiting_login_land_on_their_dashboard(app: Application) -> laravel::Result<()> {
    let (user, team) = support::owner().await?;

    app.get("/login")
        .acting_as(&user)
        .await
        .assert_redirect_to("/dashboard");
    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/{}/dashboard", team.slug));

    Ok(())
}

#[laravel::test]
async fn unverified_users_are_sent_to_verify_their_email(app: Application) -> laravel::Result<()> {
    let mut user = User::factory().unverified().create().await?;
    let team = support::team_for(&user, app::models::TeamRole::Owner).await?;
    laravel::model::update!(user {
        current_team_id: Some(team.id)
    })
    .await?;

    app.get(format!("/{}/dashboard", team.slug))
        .acting_as(&user)
        .await
        .assert_redirect_to("/email/verify");

    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Login and logout screens
// ---------------------------------------------------------------------------------------------

#[laravel::test]
async fn the_login_screen_renders(app: Application) -> laravel::Result<()> {
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/login");

    Ok(())
}

#[laravel::test]
async fn the_login_screen_names_the_team_an_invitation_is_for(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let invitation = create!(TeamInvitation {
        code: laravel::str::random(64),
        team_id: team.id,
        email: "invited@example.com",
        role: TeamRole::Member,
        invited_by: owner.id,
        expires_at: Some(laravel::now().timestamp().checked_add(24.hours()).unwrap()),
    })
    .await?;

    app.get(format!("/login?invitation={}", invitation.code))
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/login")
        .equals("teamInvitation.code", invitation.code.as_str())
        .equals("teamInvitation.teamName", team.name.as_str());

    Ok(())
}

#[laravel::test]
async fn the_login_screen_hides_an_invitation_whose_role_cannot_be_assigned(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let invitation = create!(TeamInvitation {
        code: laravel::str::random(64),
        team_id: team.id,
        email: "invited@example.com",
        role: TeamRole::Owner,
        invited_by: owner.id,
    })
    .await?;

    app.get(format!("/login?invitation={}", invitation.code))
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/login")
        .equals("teamInvitation", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn users_can_log_out(app: Application) -> laravel::Result<()> {
    let (user, _) = support::owner().await?;

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn repeated_failed_logins_are_rate_limited(app: Application) -> laravel::Result<()> {
    let (user, _) = support::owner().await?;

    for _ in 0..5 {
        app.post("/login")
            .form([("email", user.email.as_str()), ("password", "wrong-password")])
            .await
            .assert_guest();
    }

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "wrong-password")])
        .await
        .assert_too_many_requests();

    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Registration
// ---------------------------------------------------------------------------------------------

#[laravel::test]
async fn the_registration_screen_renders(app: Application) -> laravel::Result<()> {
    app.get("/register")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/register")
        .has("passwordRules");

    Ok(())
}

#[laravel::test]
async fn the_registration_screen_names_the_team_an_invitation_is_for(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let invitation = create!(TeamInvitation {
        code: laravel::str::random(64),
        team_id: team.id,
        email: "invited@example.com",
        role: TeamRole::Member,
        invited_by: owner.id,
        expires_at: Some(laravel::now().timestamp().checked_add(24.hours()).unwrap()),
    })
    .await?;

    app.get(format!("/register?invitation={}", invitation.code))
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/register")
        .equals("teamInvitation.code", invitation.code.as_str())
        .equals("teamInvitation.teamName", team.name.as_str());

    Ok(())
}

#[laravel::test(app = closed_registration)]
async fn the_first_user_can_register_while_registration_is_closed(app: Application) -> laravel::Result<()> {
    app.get("/register").await.assert_ok();

    app.post("/register")
        .form([
            ("name", "New User"),
            ("email", "new@example.com"),
            ("password", "password"),
            ("password_confirmation", "password"),
        ])
        .await
        .assert_authenticated();

    app.assert_database_count("users", 1).await;

    Ok(())
}

#[laravel::test(app = closed_registration)]
async fn later_users_are_blocked_while_registration_is_closed(app: Application) -> laravel::Result<()> {
    create!(User::factory() {}).await?;

    app.get("/register").await.assert_not_found();

    app.post("/register")
        .form([
            ("name", "New User"),
            ("email", "new@example.com"),
            ("password", "password"),
            ("password_confirmation", "password"),
        ])
        .await
        .assert_forbidden()
        .assert_guest();

    app.assert_database_count("users", 1).await;

    Ok(())
}

#[laravel::test]
async fn later_users_can_register_while_registration_is_open(app: Application) -> laravel::Result<()> {
    create!(User::factory() {}).await?;

    app.get("/register").await.assert_ok();

    app.post("/register")
        .form([
            ("name", "New User"),
            ("email", "new@example.com"),
            ("password", "password"),
            ("password_confirmation", "password"),
        ])
        .await
        .assert_authenticated();

    app.assert_database_count("users", 2).await;

    Ok(())
}

#[laravel::test(app = closed_registration)]
async fn an_invitation_for_the_email_opens_registration(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let invitation = create!(TeamInvitation {
        code: laravel::str::random(64),
        team_id: team.id,
        email: "new@example.com",
        role: TeamRole::Member,
        invited_by: owner.id,
    })
    .await?;

    app.get(format!("/register?invitation={}", invitation.code))
        .await
        .assert_ok();

    app.post("/register")
        .form([
            ("name", "New User"),
            ("email", "new@example.com"),
            ("password", "password"),
            ("password_confirmation", "password"),
            ("invitation", invitation.code.as_str()),
        ])
        .await
        .assert_authenticated();

    Ok(())
}

#[laravel::test(app = closed_registration)]
async fn an_invitation_for_another_email_does_not_open_registration(app: Application) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;
    let invitation = create!(TeamInvitation {
        code: laravel::str::random(64),
        team_id: team.id,
        email: "someone-else@example.com",
        role: TeamRole::Member,
        invited_by: owner.id,
    })
    .await?;

    app.post("/register")
        .form([
            ("name", "New User"),
            ("email", "new@example.com"),
            ("password", "password"),
            ("password_confirmation", "password"),
            ("invitation", invitation.code.as_str()),
        ])
        .await
        .assert_forbidden()
        .assert_guest();

    Ok(())
}

#[laravel::test(app = closed_registration)]
async fn invalid_expired_accepted_or_owner_invitations_do_not_open_registration(
    app: Application,
) -> laravel::Result<()> {
    let (owner, team) = support::owner().await?;

    let invitation = |role: TeamRole, expires_at: Option<laravel::time::Timestamp>, accepted: bool| {
        let owner_id = owner.id;

        create!(TeamInvitation {
            code: laravel::str::random(64),
            team_id: team.id,
            email: "new@example.com",
            role: role,
            invited_by: owner_id,
            expires_at: expires_at,
            accepted_at: accepted.then(|| laravel::now()),
        })
    };

    let codes = [
        "not-a-real-code".to_owned(),
        invitation(
            TeamRole::Member,
            Some(laravel::now().timestamp().checked_sub(1.hours()).unwrap()),
            false,
        )
        .await?
        .code,
        invitation(TeamRole::Member, None, true).await?.code,
        invitation(TeamRole::Owner, None, false).await?.code,
    ];

    for code in codes {
        app.get(format!("/register?invitation={code}")).await.assert_not_found();

        app.post("/register")
            .form([
                ("name", "New User"),
                ("email", "new@example.com"),
                ("password", "password"),
                ("password_confirmation", "password"),
                ("invitation", code.as_str()),
            ])
            .await
            .assert_forbidden()
            .assert_guest();
    }

    Ok(())
}

#[laravel::test(app = closed_registration)]
async fn the_login_page_tells_the_frontend_whether_registration_is_open(app: Application) -> laravel::Result<()> {
    create!(User::factory() {}).await?;

    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("canRegister", false);

    Ok(())
}

#[laravel::test]
async fn the_login_page_reports_open_registration(app: Application) -> laravel::Result<()> {
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("canRegister", true);

    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Email verification
// ---------------------------------------------------------------------------------------------

async fn unverified_user() -> laravel::Result<(User, Team)> {
    let mut user = User::factory().unverified().create().await?;
    let team = support::team_for(&user, TeamRole::Owner).await?;
    laravel::model::update!(user {
        current_team_id: Some(team.id)
    })
    .await?;

    Ok((user, team))
}

#[laravel::test]
async fn the_verification_notice_renders_for_an_unverified_user(app: Application) -> laravel::Result<()> {
    let (user, _) = unverified_user().await?;

    app.get("/email/verify")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/verify-email");

    Ok(())
}

#[laravel::test]
async fn the_notice_sends_a_verification_link_again(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let (user, _) = unverified_user().await?;

    app.post("/email/verification-notification")
        .acting_as(&user)
        .await
        .assert_redirect();

    mail.assert_queued::<VerificationEmail>();
    assert!(User::find_or_fail(user.id).await?.email_verified_at.is_none());

    Ok(())
}

#[laravel::test]
async fn a_verified_user_gets_no_new_verification_link(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let (user, team) = support::owner().await?;

    app.post("/email/verification-notification")
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/{}/dashboard", team.slug));

    mail.assert_not_sent::<VerificationEmail>();
    assert!(User::find_or_fail(user.id).await?.email_verified_at.is_some());

    Ok(())
}

#[laravel::test]
async fn a_verification_link_verifies_the_email(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let (user, team) = unverified_user().await?;

    app.post("/email/verification-notification")
        .acting_as(&user)
        .await
        .assert_redirect();

    let queued = mail.queued::<VerificationEmail>();
    let link = queued[0].mailable().url.clone();

    app.get(&link)
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/{}/dashboard", team.slug));

    assert!(User::find_or_fail(user.id).await?.email_verified_at.is_some());

    Ok(())
}

/// A signed verification link for the user carrying a hash that no longer matches their address.
async fn link_with_hash(user: &User, hash: &str) -> laravel::Result<String> {
    laravel::url::temporary_signed_route(
        app::http::handlers::email_verifications::verify,
        60.minutes(),
        [("id", user.id.to_string()), ("hash", hash.to_owned())],
    )
}

#[laravel::test]
async fn an_invalid_hash_does_not_verify_the_email(app: Application) -> laravel::Result<()> {
    let (user, _) = unverified_user().await?;
    let link = link_with_hash(&user, "not-the-hash-of-this-address").await?;

    app.get(&link)
        .acting_as(&user)
        .await
        .assert_redirect_to("/email/verify")
        .assert_session_has(
            "status",
            "That verification link has expired or is invalid. Please request a new one.",
        );

    assert!(User::find_or_fail(user.id).await?.email_verified_at.is_none());

    Ok(())
}

#[laravel::test]
async fn an_invalid_user_id_does_not_verify_the_email(app: Application) -> laravel::Result<()> {
    let (user, _) = unverified_user().await?;
    let link = laravel::url::temporary_signed_route(
        app::http::handlers::email_verifications::verify,
        60.minutes(),
        [("id", "123".to_owned()), ("hash", laravel::str::random(40))],
    )?;

    app.get(&link)
        .acting_as(&user)
        .await
        .assert_redirect_to("/email/verify");

    assert!(User::find_or_fail(user.id).await?.email_verified_at.is_none());

    Ok(())
}

#[laravel::test]
async fn a_verified_user_is_sent_on_from_the_notice(app: Application) -> laravel::Result<()> {
    let (user, team) = support::owner().await?;

    app.get("/email/verify")
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/{}/dashboard", team.slug));

    Ok(())
}

#[laravel::test]
async fn an_already_verified_user_opening_the_link_stays_verified(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let (user, team) = unverified_user().await?;

    app.post("/email/verification-notification")
        .acting_as(&user)
        .await
        .assert_redirect();
    let link = mail.queued::<VerificationEmail>()[0].mailable().url.clone();

    app.get(&link)
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/{}/dashboard", team.slug));
    app.get(&link)
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/{}/dashboard", team.slug));

    assert!(User::find_or_fail(user.id).await?.email_verified_at.is_some());

    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Password confirmation and reset
// ---------------------------------------------------------------------------------------------

#[laravel::test]
async fn the_confirm_password_screen_renders(app: Application) -> laravel::Result<()> {
    let (user, _) = support::owner().await?;

    app.get("/user/confirm-password")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/confirm-password");

    Ok(())
}

#[laravel::test]
async fn password_confirmation_requires_a_login(app: Application) -> laravel::Result<()> {
    app.get("/user/confirm-password").await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn the_forgot_password_screen_renders(app: Application) -> laravel::Result<()> {
    app.get("/forgot-password")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/forgot-password");

    Ok(())
}

#[laravel::test]
async fn a_reset_link_is_emailed(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let (user, _) = support::owner().await?;

    app.post("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect();

    mail.assert_queued_where::<ResetPasswordEmail>(|queued| queued.has_to(user.email.as_str()));

    Ok(())
}

#[laravel::test]
async fn the_reset_screen_renders_with_the_emailed_token(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let (user, _) = support::owner().await?;

    app.post("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect();

    let token = mail.queued::<ResetPasswordEmail>()[0].mailable().token.clone();

    app.get(format!("/reset-password/{token}?email={}", user.email))
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/reset-password")
        .equals("token", token.as_str());

    Ok(())
}

#[laravel::test]
async fn a_valid_token_resets_the_password(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let (user, _) = support::owner().await?;

    app.post("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect();

    let token = mail.queued::<ResetPasswordEmail>()[0].mailable().token.clone();

    app.post("/reset-password")
        .form([
            ("token", token.as_str()),
            ("email", user.email.as_str()),
            ("password", "new-password"),
            ("password_confirmation", "new-password"),
        ])
        .await
        .assert_valid(&["email", "password"])
        .assert_redirect_to("/login");

    let user = User::find_or_fail(user.id).await?;

    assert!(laravel::hash::check(&laravel::hash::Password::from("new-password"), &user.password).await);

    Ok(())
}

#[laravel::test]
async fn an_invalid_token_cannot_reset_the_password(app: Application) -> laravel::Result<()> {
    let (user, _) = support::owner().await?;
    let before = User::find_or_fail(user.id).await?.password.as_str().to_owned();

    app.post("/reset-password")
        .form([
            ("token", "not-a-real-token"),
            ("email", user.email.as_str()),
            ("password", "new-password"),
            ("password_confirmation", "new-password"),
        ])
        .await
        .assert_invalid(&["email"]);

    let after = User::find_or_fail(user.id).await?;

    assert!(laravel::hash::check(&laravel::hash::Password::from("password"), &after.password).await);
    assert_eq!(before, after.password.as_str());

    Ok(())
}
