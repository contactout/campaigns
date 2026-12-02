mod support;

use app::models::{Membership, Team, User};
use laravel::model::create;
use laravel::testing::prelude::*;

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
