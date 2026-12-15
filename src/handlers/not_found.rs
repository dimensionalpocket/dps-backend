use crate::dps_backend::AppState;
use axum::extract::State;
use axum::http::{StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use inertia_rs::axum::InertiaRequest;
use serde_json::json;
use tracing::instrument;

use super::pages::render_page;

/// Root fallback: API paths keep the plain-text 404; everything else renders the
/// Inertia `Error` page.
#[instrument(skip(state, inertia))]
pub async fn not_found(
  State(state): State<AppState>,
  uri: Uri,
  inertia: InertiaRequest,
) -> Response {
  let api_prefix = format!("/{}", state.config.get_api_path());
  let path = uri.path();
  if path == api_prefix || path.starts_with(&format!("{api_prefix}/")) {
    return (StatusCode::NOT_FOUND, "NOT FOUND").into_response();
  }
  let response = render_page(&state, &inertia, "Error", json!({ "status": 404 }));
  (StatusCode::NOT_FOUND, response).into_response()
}
