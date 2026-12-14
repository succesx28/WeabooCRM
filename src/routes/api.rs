use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{payment_webhooks, whatsapp_webhooks};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route
        .post("/webhooks/culqi", payment_webhooks::store)
        .middleware(Throttle::per_minute(300).bucket("culqi-webhooks").global());

    // Every store's number shares Meta's one webhook; the payload names the number.
    route
        .get("/whatsapp/webhook", whatsapp_webhooks::show)
        .middleware(Throttle::per_minute(60).bucket("whatsapp-verification").global());
    route
        .post("/whatsapp/webhook", whatsapp_webhooks::store)
        .middleware(Throttle::per_minute(1200).bucket("whatsapp-webhooks").global());
}
