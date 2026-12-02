use laravel::hash::Password;
use laravel::http::{Next, middleware};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::session::Session;

const CONFIRMED_AT: &str = "auth.password_confirmed_at";
const TIMEOUT_SECONDS: i64 = 3 * 60 * 60;

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmPassword {
    #[validate(required, current_password)]
    pub password: Password,
}

pub async fn create() -> Page {
    inertia::render("auth/confirm-password", props! {})
}

pub async fn store(session: Session, Valid(_input): Valid<ConfirmPassword>) -> laravel::Result<Redirect> {
    session.put(CONFIRMED_AT, laravel::now().timestamp().as_second());

    let intended: Option<String> = session.get("url.intended");
    session.forget("url.intended");

    Ok(Redirect::to(intended.unwrap_or_else(|| "/".to_owned())))
}

pub async fn show(request: Request) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "confirmed": is_recent(&request) }))
}

/// Sends a user who hasn't entered their password in the last three hours to confirm it first...
#[middleware]
pub async fn require_password(request: Request, next: Next) -> laravel::Result<Response> {
    if is_recent(&request) {
        return Ok(next.run(request).await);
    }

    if request.method() == "GET" {
        request.session()?.put("url.intended", request.uri().to_string());
    }

    Ok(redirect!(create).into_response())
}

fn is_recent(request: &Request) -> bool {
    let confirmed_at: Option<i64> = request.session().ok().and_then(|session| session.get(CONFIRMED_AT));

    confirmed_at.is_some_and(|at| laravel::now().timestamp().as_second() - at < TIMEOUT_SECONDS)
}
