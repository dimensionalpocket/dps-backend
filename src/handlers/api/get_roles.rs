use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::services::{AuthorizePermissionService, GetAllRolesService};
use crate::types::http::RoleSummaryResponse;
use axum::extract::{Extension, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::acquire_main_conn;
use super::error::ApiError;

/// `GET /roles`
#[instrument(skip(state, session))]
pub async fn get_roles(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  AuthorizePermissionService::run(
    &mut main_conn,
    &session,
    state.config.as_ref(),
    &["can_manage_roles", "can_edit_user_role"],
  )
  .await?;

  let roles = GetAllRolesService::run(&mut main_conn).await?;
  let body: Vec<RoleSummaryResponse> = roles.into_iter().map(RoleSummaryResponse::from).collect();
  Ok(Json(body).into_response())
}
