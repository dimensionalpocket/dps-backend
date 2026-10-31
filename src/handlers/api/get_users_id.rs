use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::queries::users::GetUserByIdWithRoleQuery;
use crate::services::AuthorizePermissionService;
use crate::types::http::UserResponse;
use crate::types::UserError;
use axum::extract::{Extension, Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::acquire_main_conn;
use super::error::ApiError;

/// `GET /users/{id}`
#[instrument(skip(state, session), fields(user_id = %id))]
pub async fn get_users_id(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Path(id): Path<i64>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  AuthorizePermissionService::run(
    &mut main_conn,
    &session,
    state.config.as_ref(),
    &["can_view_user_details"],
  )
  .await?;

  let user = GetUserByIdWithRoleQuery::run(&mut main_conn, id)
    .await?
    .ok_or(UserError::UserNotFound(id))?;

  Ok(Json(UserResponse::from(user)).into_response())
}
