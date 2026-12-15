use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::services::{AuthorizePermissionService, UpdateUserService};
use crate::types::http::{UpdateUserRequest, UserResponse};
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

  let user = UpdateUserService::run(&mut main_conn, id, request).await?;

  Ok(Json(UserResponse::try_from(user)?).into_response())
}
