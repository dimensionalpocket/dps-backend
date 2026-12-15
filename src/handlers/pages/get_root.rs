use crate::dps_backend::AppState;
use axum::extract::State;
use axum::response::Response;
use inertia_rs::axum::InertiaRequest;
use serde_json::json;
use tracing::instrument;

use super::render_page;

/// `GET /`
#[instrument(skip(state, inertia))]
pub async fn get_root(State(state): State<AppState>, inertia: InertiaRequest) -> Response {
  render_page(&state, &inertia, "Home", json!({}))
}
