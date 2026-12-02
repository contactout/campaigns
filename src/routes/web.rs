use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequireVerifiedEmail};
use laravel::http::middleware::{Throttle, ValidateSignature};
use laravel::inertia;
use laravel::prelude::*;

use crate::http::handlers::password_confirmations::require_password;
use crate::http::handlers::{
    dashboard, email_verifications, password_confirmations, passwords, registrations, sessions, settings, unsubscribe,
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
        });

    route.middleware(ValidateSignature).group(|route| {
        route.get("/unsubscribe/{recipient}", unsubscribe::show);
    });

    route
        .prefix("/{current_team}")
        .middleware(Authenticate)
        .middleware(RequireVerifiedEmail)
        .middleware(ensure_team_membership)
        .group(|route| {
            route.get("/dashboard", dashboard::show);
        });

    route.fallback(async || laravel::abort(404));
}
