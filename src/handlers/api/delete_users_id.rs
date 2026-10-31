use crate::controllers::user::DeleteUserController;
use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::types::http::DeleteUserResponse;
use axum::extract::{Extension, Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::error::ApiError;

/// `DELETE /users/{id}`
#[instrument(skip(state, session), fields(user_id = %id))]
pub async fn delete_users_id(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Path(id): Path<i64>,
) -> Result<Response, ApiError> {
  DeleteUserController::run(&state.databases, session, state.config.as_ref(), id).await?;
  Ok(Json(DeleteUserResponse { success: true }).into_response())
}
