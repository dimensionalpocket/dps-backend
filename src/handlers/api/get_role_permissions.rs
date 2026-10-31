use crate::controllers::role::GetRolePermissionsController;
use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::types::http::RolePermissionsResponse;
use axum::extract::{Extension, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::error::ApiError;

/// `GET /role-permissions`
#[instrument(skip(state, session))]
pub async fn get_role_permissions(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
) -> Result<Response, ApiError> {
  let permissions =
    GetRolePermissionsController::run(&state.databases, session, state.config.as_ref()).await?;
  Ok(Json(RolePermissionsResponse(permissions)).into_response())
}
