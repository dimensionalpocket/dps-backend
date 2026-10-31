use crate::controllers::role::SetDefaultRoleController;
use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::types::http::RoleResponse;
use axum::extract::{Extension, Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::error::ApiError;

/// `POST /roles/{id}/default`
#[instrument(skip(state, session), fields(role_id = %id))]
pub async fn post_roles_id_default(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Path(id): Path<i64>,
) -> Result<Response, ApiError> {
  let role =
    SetDefaultRoleController::run(&state.databases, session, state.config.as_ref(), id).await?;
  Ok(Json(RoleResponse::from(role)).into_response())
}
