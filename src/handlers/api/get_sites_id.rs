use crate::controllers::site::GetSiteController;
use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::types::http::SiteResponse;
use axum::extract::{Extension, Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::error::ApiError;

/// `GET /sites/{id}`
#[instrument(skip(state, session), fields(site_id = %id))]
pub async fn get_sites_id(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Path(id): Path<i64>,
) -> Result<Response, ApiError> {
  let site = GetSiteController::run(&state.databases, session, state.config.as_ref(), id).await?;
  Ok(Json(SiteResponse::from(site)).into_response())
}
