use crate::controllers::user::UpdateUserController;
use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::types::http::{UpdateUserRequest, UserResponse};
use crate::types::UpdateUserInput;
use axum::extract::{Extension, Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::error::ApiError;

/// `PATCH /users/{id}`
#[instrument(skip(state, session, request), fields(user_id = %id))]
pub async fn patch_users_id(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Path(id): Path<i64>,
  Json(request): Json<UpdateUserRequest>,
) -> Result<Response, ApiError> {
  let input = UpdateUserInput {
    id,
    name: request.name,
    role_id: request.role_id,
    password: request.password,
    password_confirmation: request.password_confirmation,
    metadata_json: request.metadata_json,
  };

  let user =
    UpdateUserController::run(&state.databases, session, state.config.as_ref(), input).await?;

  Ok(Json(UserResponse::from(user)).into_response())
}
