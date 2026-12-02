use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequireVerifiedEmail};
use laravel::http::middleware::{Throttle, ValidateSignature};
use laravel::inertia;
use laravel::prelude::*;

use crate::http::handlers::password_confirmations::require_password;
use crate::http::handlers::{
    contact_fields, contact_imports, contact_lists, contacts, dashboard, email_verifications, password_confirmations,
    passwords, registrations, sessions, settings, unsubscribe,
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
        });

    route.fallback(async || laravel::abort(404));
}
