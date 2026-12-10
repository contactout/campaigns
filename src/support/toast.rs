use laravel::inertia;
use serde_json::json;

/// Flashes the `{ type, message }` toast that the frontend's toaster shows after a redirect...
pub fn success(message: impl Into<String>) -> laravel::Result<()> {
    flash("success", message)
}

pub fn error(message: impl Into<String>) -> laravel::Result<()> {
    flash("error", message)
}

pub fn flash(kind: &str, message: impl Into<String>) -> laravel::Result<()> {
    inertia::flash("toast", json!({ "type": kind, "message": message.into() }))
}
