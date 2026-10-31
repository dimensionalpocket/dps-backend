use crate::controllers::site::RemoveSiteController;
use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::types::http::SiteResponse;
use axum::extract::{Extension, Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::error::ApiError;

/// `DELETE /sites/{id}`
#[instrument(skip(state, session), fields(site_id = %id))]
pub async fn delete_sites_id(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Path(id): Path<i64>,
) -> Result<Response, ApiError> {
  let site =
    RemoveSiteController::run(&state.databases, session, state.config.as_ref(), id).await?;
  Ok(Json(SiteResponse::from(site)).into_response())
}
