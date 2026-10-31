use crate::controllers::role::GetRolesController;
use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::types::http::RoleSummaryResponse;
use axum::extract::{Extension, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::error::ApiError;

/// `GET /roles`
#[instrument(skip(state, session))]
pub async fn get_roles(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
) -> Result<Response, ApiError> {
  let roles = GetRolesController::run(&state.databases, session, state.config.as_ref()).await?;
  let body: Vec<RoleSummaryResponse> = roles.into_iter().map(RoleSummaryResponse::from).collect();
  Ok(Json(body).into_response())
}
