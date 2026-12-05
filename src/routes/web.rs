use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequireVerifiedEmail};
use laravel::http::middleware::{PreventRequestForgery, Throttle, ValidateSignature};
use laravel::inertia;
use laravel::prelude::*;

use crate::http::handlers::password_confirmations::require_password;
use crate::http::handlers::{
    campaign_recipients, campaign_steps, campaigns, contact_fields, contact_imports, contact_lists, contacts,
    dashboard, email_verifications, mailer_connection_oauth, mailer_connections, password_confirmations, passwords,
    placeholders, registrations, sessions, settings, signatures, team_invitations, team_members, teams,
    template_folders, templates, tracking, unsubscribe,
};
use crate::http::middleware::ensure_team_membership;

pub fn routes(route: &mut Router) {
    route.get("/", async || inertia::render("welcome", ()));

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", sessions::create);
        route.post("/login", sessions::store);
        route.get("/register", registrations::create);
        route.post("/register", registrations::store);
        route.get("/forgot-password", passwords::create);
        route
            .post("/forgot-password", passwords::store)
            .middleware(Throttle::per_minute(6).bucket("password-reset"));
        route.get("/reset-password/{token}", passwords::edit);
        route.post("/reset-password", passwords::update);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", sessions::destroy);
        route.get("/dashboard", dashboard::home);

        route.get("/email/verify", email_verifications::notice);
        route
            .post("/email/verification-notification", email_verifications::store)
            .middleware(Throttle::per_minute(6).bucket("verification-resend"));
        route
            .get("/email/verify/{id}/{hash}", email_verifications::verify)
            .middleware(Throttle::per_minute(6).bucket("verification-verify"));

        route.get("/user/confirm-password", password_confirmations::create);
        route.post("/user/confirm-password", password_confirmations::store);
        route.get("/user/confirmed-password-status", password_confirmations::show);

        route.get("/oauth/google/callback", mailer_connection_oauth::google);
        route.get("/oauth/microsoft/callback", mailer_connection_oauth::microsoft);

        route.post("/invitations/{invitation}/accept", team_invitations::accept);
        route.delete("/invitations/{invitation}", team_invitations::decline);

        route.redirect("/settings", "/settings/profile");
        route.get("/settings/profile", settings::edit_profile);
        route.patch("/settings/profile", settings::update_profile);
    });

    route
        .middleware(Authenticate)
        .middleware(RequireVerifiedEmail)
        .group(|route| {
            route.delete("/settings/profile", settings::destroy_profile);
            route
                .get("/settings/security", settings::edit_security)
                .middleware(require_password);
            route
                .put("/settings/password", settings::update_password)
                .middleware(Throttle::per_minute(6).bucket("password-update"));
            route.get("/settings/appearance", settings::edit_appearance);

            route.get("/settings/teams", teams::index);
            route.post("/settings/teams", teams::store);

            route.middleware(ensure_team_membership).group(|route| {
                route.get("/settings/teams/{team}", teams::edit);
                route.patch("/settings/teams/{team}", teams::update);
                route.delete("/settings/teams/{team}", teams::destroy);
                route.post("/settings/teams/{team}/switch", teams::switch);
                route.delete("/settings/teams/{team}/leave", teams::leave);

                route.patch("/settings/teams/{team}/members/{user}", team_members::update);
                route.delete("/settings/teams/{team}/members/{user}", team_members::destroy);

                route.post("/settings/teams/{team}/invitations", team_invitations::store);
                route.delete(
                    "/settings/teams/{team}/invitations/{invitation}",
                    team_invitations::destroy,
                );
            });
        });

    // Public routes: mail clients hit the tracking URLs, and unsubscribe links are validated by a
    // signed URL rather than a session.
    route.get("/t/o/{campaign_email:tracker}", tracking::open);
    route.get("/t/c/{tracked_link}", tracking::click);
    route.get("/unsubscribe/done", unsubscribe::done);

    route.middleware(ValidateSignature).group(|route| {
        route.get("/unsubscribe/{recipient}", unsubscribe::show);
        // Mail providers POST RFC 8058 one-click unsubscribes without a CSRF token; the signed URL
        // protects the route instead.
        route
            .post("/unsubscribe/{recipient}", unsubscribe::store)
            .without_middleware::<PreventRequestForgery>();
    });

    route
        .prefix("/{current_team}")
        .middleware(Authenticate)
        .middleware(RequireVerifiedEmail)
        .middleware(ensure_team_membership)
        .group(|route| {
            route.get("/dashboard", dashboard::show);

            route.get("/campaigns", campaigns::index);
            route.post("/campaigns", campaigns::store);
            route.get("/campaigns/{campaign}", campaigns::show);
            route.patch("/campaigns/{campaign}", campaigns::update);
            route.delete("/campaigns/{campaign}", campaigns::destroy);
            route.post("/campaigns/{campaign}/start", campaigns::start);
            route.post("/campaigns/{campaign}/stop", campaigns::stop);
            route.post("/campaigns/{campaign}/archive", campaigns::archive);
            route.post("/campaigns/{campaign}/duplicate", campaigns::duplicate);

            route.post("/campaigns/{campaign}/recipients", campaign_recipients::store);
            route.post(
                "/campaigns/{campaign}/recipients/bulk-destroy",
                campaign_recipients::bulk_destroy,
            );
            route.delete(
                "/campaigns/{campaign}/recipients/{recipient}",
                campaign_recipients::destroy,
            );

            route.post("/campaigns/{campaign}/steps", campaign_steps::store);
            route.post("/campaigns/{campaign}/steps/reorder", campaign_steps::reorder);
            route.patch("/campaigns/{campaign}/steps/{step}", campaign_steps::update);
            route.delete("/campaigns/{campaign}/steps/{step}", campaign_steps::destroy);

            route.get("/contacts", contacts::index);
            route.post("/contacts", contacts::store);
            route.post("/contacts/imports", contact_imports::store);
            route.get("/contacts/{contact}", contacts::show);
            route.patch("/contacts/{contact}", contacts::update);
            route.patch("/contacts/{contact}/cell", contacts::cell);
            route.patch("/contacts/{contact}/property", contacts::property);
            route.delete("/contacts/{contact}", contacts::destroy);

            route.post("/contact-fields", contact_fields::store);
            route.patch("/contact-fields/{field}", contact_fields::update);
            route.delete("/contact-fields/{field}", contact_fields::destroy);

            route.post("/lists", contact_lists::store);
            route.patch("/lists/{list}", contact_lists::update);
            route.delete("/lists/{list}", contact_lists::destroy);
            route.post("/lists/{list}/contacts", contact_lists::attach_contacts);
            route.delete("/lists/{list}/contacts/{contact}", contact_lists::detach_contact);

            route.get("/templates", templates::index);
            route.post("/templates", templates::store);
            route.get("/templates/{template}", templates::show);
            route.patch("/templates/{template}", templates::update);
            route.delete("/templates/{template}", templates::destroy);

            route.post("/folders", template_folders::store);
            route.patch("/folders/{folder}", template_folders::update);
            route.delete("/folders/{folder}", template_folders::destroy);

            route.get("/mailer-connections", mailer_connections::index);
            route.post("/mailer-connections", mailer_connections::store);
            route.get(
                "/mailer-connections/oauth/{provider}",
                mailer_connection_oauth::redirect,
            );
            route.patch("/mailer-connections/{mailerConnection}", mailer_connections::update);
            route.delete("/mailer-connections/{mailerConnection}", mailer_connections::destroy);
            route.post(
                "/mailer-connections/{mailerConnection}/verify",
                mailer_connections::verify,
            );
            route.put(
                "/mailer-connections/{mailerConnection}/signature",
                mailer_connections::signature,
            );

            route.get("/signatures", signatures::index);
            route.post("/signatures", signatures::store);
            route.patch("/signatures/{signature}", signatures::update);
            route.delete("/signatures/{signature}", signatures::destroy);

            route.post("/templates/{template}/placeholders", placeholders::store);
            route.patch("/placeholders/{placeholder}", placeholders::update);
            route.delete("/placeholders/{placeholder}", placeholders::destroy);
        });

    route.fallback(async || laravel::abort(404));
}
