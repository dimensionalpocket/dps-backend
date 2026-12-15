use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::models::User;
use crate::services::AuthorizePermissionService;
use crate::types::http::UserResponse;
use crate::types::UserError;
use average_record::Model;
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

  let user = User::query()
    .where_eq("id", id)
    .map_err(UserError::from)?
    .includes("role")
    .map_err(UserError::from)?
    .first(&mut main_conn)
    .await
    .map_err(UserError::from)?
    .ok_or(UserError::UserNotFound(id))?;

  Ok(Json(UserResponse::try_from(user)?).into_response())
}
