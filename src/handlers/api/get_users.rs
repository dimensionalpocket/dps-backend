use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::models::User;
use crate::services::AuthorizePermissionService;
use crate::types::http::UserSummaryResponse;
use crate::types::UserError;
use average_record::{Direction, Model};
use axum::extract::{Extension, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::acquire_main_conn;
use super::error::ApiError;

/// `GET /users`
#[instrument(skip(state, session))]
pub async fn get_users(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  AuthorizePermissionService::run(
    &mut main_conn,
    &session,
    state.config.as_ref(),
    &["can_list_users"],
  )
  .await?;

  let users = User::query()
    .includes("role")
    .map_err(UserError::from)?
    .order_by("name", Direction::Asc)
    .map_err(UserError::from)?
    .all(&mut main_conn)
    .await
    .map_err(UserError::from)?;
  let body = users
    .into_iter()
    .map(UserSummaryResponse::try_from)
    .collect::<Result<Vec<_>, _>>()?;
  Ok(Json(body).into_response())
}
