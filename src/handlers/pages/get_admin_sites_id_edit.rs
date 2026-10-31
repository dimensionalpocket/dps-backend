use crate::dps_backend::AppState;
use axum::extract::{Path, State};
use axum::response::Response;
use inertia_rs::axum::InertiaRequest;
use serde_json::json;
use tracing::instrument;

use super::render_page;

/// `GET /admin/sites/{id}/edit`
#[instrument(skip(state, inertia))]
pub async fn get_admin_sites_id_edit(
  State(state): State<AppState>,
  Path(id): Path<i64>,
  inertia: InertiaRequest,
) -> Response {
  render_page(&state, &inertia, "Admin/SitesEdit", json!({ "id": id }))
}
