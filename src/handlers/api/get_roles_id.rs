use crate::controllers::role::GetRoleController;
use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::types::http::RoleResponse;
use axum::extract::{Extension, Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::error::ApiError;

/// `GET /roles/{id}`
#[instrument(skip(state, session), fields(role_id = %id))]
pub async fn get_roles_id(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Path(id): Path<i64>,
) -> Result<Response, ApiError> {
  let role = GetRoleController::run(&state.databases, session, state.config.as_ref(), id).await?;
  Ok(Json(RoleResponse::from(role)).into_response())
}
