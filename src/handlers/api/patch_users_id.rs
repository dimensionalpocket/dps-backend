use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::queries::users::{GetUserByIdWithRoleQuery, UpdateUserData};
use crate::services::{
  AuthorizePermissionService, UpdateUserService, ValidatePasswordConfirmationService,
};
use crate::types::http::{UpdateUserRequest, UserResponse};
use crate::types::UserError;
use axum::extract::{Extension, Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::acquire_main_conn;
use super::error::ApiError;

/// `PATCH /users/{id}`
#[instrument(skip(state, session, request), fields(user_id = %id))]
pub async fn patch_users_id(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Path(id): Path<i64>,
  Json(request): Json<UpdateUserRequest>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  AuthorizePermissionService::run(
    &mut main_conn,
    &session,
    state.config.as_ref(),
    &["can_edit_user"],
  )
  .await?;

  let password_to_update = ValidatePasswordConfirmationService::run(
    request.password.as_deref(),
    request.password_confirmation.as_deref(),
  )?;

  let update_data = UpdateUserData {
    id,
    name: request.name,
    role_id: request.role_id,
    password_hash: None,
    metadata_json: request.metadata_json.map(Some),
  };

  UpdateUserService::run(&mut main_conn, id, update_data, password_to_update).await?;

  let user = GetUserByIdWithRoleQuery::run(&mut main_conn, id)
    .await?
    .ok_or(UserError::UserNotFound(id))?;

  Ok(Json(UserResponse::from(user)).into_response())
}
