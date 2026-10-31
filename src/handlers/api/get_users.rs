use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::queries::users::GetAllUsersWithRolesQuery;
use crate::services::AuthorizePermissionService;
use crate::types::http::UserSummaryResponse;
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

  let users = GetAllUsersWithRolesQuery::run(&mut main_conn).await?;
  let body: Vec<UserSummaryResponse> = users.into_iter().map(UserSummaryResponse::from).collect();
  Ok(Json(body).into_response())
}
