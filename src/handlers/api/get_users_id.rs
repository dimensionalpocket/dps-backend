use crate::controllers::user::GetUserController;
use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::types::http::UserResponse;
use axum::extract::{Extension, Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::error::ApiError;

/// `GET /users/{id}`
#[instrument(skip(state, session), fields(user_id = %id))]
pub async fn get_users_id(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Path(id): Path<i64>,
) -> Result<Response, ApiError> {
  let user = GetUserController::run(&state.databases, session, state.config.as_ref(), id).await?;
  Ok(Json(UserResponse::from(user)).into_response())
}
