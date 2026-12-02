use laravel::http::middleware::ValidateSignature;
use laravel::prelude::*;

use crate::http::handlers::unsubscribe;

pub fn routes(route: &mut Router) {
    route.middleware(ValidateSignature).group(|route| {
        route.get("/unsubscribe/{recipient}", unsubscribe::show);
    });

    route.fallback(async || laravel::abort(404));
}
