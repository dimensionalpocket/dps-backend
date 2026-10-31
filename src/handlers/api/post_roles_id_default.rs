use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::services::{AuthorizePermissionService, SetDefaultRoleService};
use crate::types::http::RoleResponse;
use axum::extract::{Extension, Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::acquire_main_conn;
use super::error::ApiError;

/// `POST /roles/{id}/default`
#[instrument(skip(state, session), fields(role_id = %id))]
pub async fn post_roles_id_default(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Path(id): Path<i64>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  AuthorizePermissionService::run(
    &mut main_conn,
    &session,
    state.config.as_ref(),
    &["can_manage_roles"],
  )
  .await?;

  let role = SetDefaultRoleService::run(&mut main_conn, id).await?;

  Ok(Json(RoleResponse::from(role)).into_response())
}
