use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::services::{AuthorizePermissionService, GetRolePermissionsService};
use crate::types::http::RolePermissionsResponse;
use axum::extract::{Extension, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::acquire_main_conn;
use super::error::ApiError;

/// `GET /role-permissions`
#[instrument(skip(state, session))]
pub async fn get_role_permissions(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  let actor = AuthorizePermissionService::run(
    &mut main_conn,
    &session,
    state.config.as_ref(),
    &["can_manage_roles"],
  )
  .await?;

  let permissions = GetRolePermissionsService::run(&mut main_conn, &actor).await?;
  Ok(Json(RolePermissionsResponse(permissions)).into_response())
}
