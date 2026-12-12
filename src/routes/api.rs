use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::payment_webhooks;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route
        .post("/webhooks/culqi", payment_webhooks::store)
        .middleware(Throttle::per_minute(300).bucket("culqi-webhooks").global());
}
