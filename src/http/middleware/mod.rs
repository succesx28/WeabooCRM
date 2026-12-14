mod handle_inertia_requests;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;

use crate::models::CLIENT_IP;

/// Keeps the client's address at hand for the audit trail, out of the logs.
#[middleware]
pub async fn remember_client_ip(request: Request, next: Next) -> Response {
    laravel::context::add_hidden(CLIENT_IP, request.ip().to_string());

    next.run(request).await
}
