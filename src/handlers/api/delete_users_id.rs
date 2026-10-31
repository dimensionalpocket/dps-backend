use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::services::{AuthorizePermissionService, DeleteUserService};
use crate::types::http::DeleteUserResponse;
use crate::types::UserError;
use axum::extract::{Extension, Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::acquire_main_conn;
use super::error::ApiError;

/// `DELETE /users/{id}`
#[instrument(skip(state, session), fields(user_id = %id))]
pub async fn delete_users_id(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Path(id): Path<i64>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  let actor = AuthorizePermissionService::run(
    &mut main_conn,
    &session,
    state.config.as_ref(),
    &["can_delete_user"],
  )
  .await?;

  if actor.id == id {
    return Err(UserError::SelfDeletion.into());
  }

  let deleted = DeleteUserService::run(&mut main_conn, id).await?;

  if !deleted {
    return Err(UserError::UserNotFound(id).into());
  }

  Ok(Json(DeleteUserResponse { success: true }).into_response())
}
