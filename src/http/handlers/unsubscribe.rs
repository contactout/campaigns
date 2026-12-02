use laravel::prelude::*;

pub async fn show(Params(recipient): Params<i64>) -> laravel::Result<&'static str> {
    let _ = recipient;

    Err(laravel::abort(404))
}
