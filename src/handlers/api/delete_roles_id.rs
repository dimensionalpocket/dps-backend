use crate::controllers::role::RemoveRoleController;
use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::types::http::RemoveRoleResponse;
use axum::extract::{Extension, Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::error::ApiError;

/// `DELETE /roles/{id}`
#[instrument(skip(state, session), fields(role_id = %id))]
pub async fn delete_roles_id(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Path(id): Path<i64>,
) -> Result<Response, ApiError> {
  let role =
    RemoveRoleController::run(&state.databases, session, state.config.as_ref(), id).await?;
  Ok(
    Json(RemoveRoleResponse {
      success: true,
      id: role.id,
      name: role.name,
    })
    .into_response(),
  )
}
