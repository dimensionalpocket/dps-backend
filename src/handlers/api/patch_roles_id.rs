use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::queries::roles::UpdateRoleData;
use crate::services::{AuthorizePermissionService, UpdateRoleService};
use crate::types::http::{RoleResponse, UpdateRoleRequest};
use axum::extract::{Extension, Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::acquire_main_conn;
use super::error::ApiError;

/// `PATCH /roles/{id}`
#[instrument(skip(state, session, request), fields(role_id = %id))]
pub async fn patch_roles_id(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Path(id): Path<i64>,
  Json(request): Json<UpdateRoleRequest>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  AuthorizePermissionService::run(
    &mut main_conn,
    &session,
    state.config.as_ref(),
    &["can_manage_roles"],
  )
  .await?;

  let update_data = UpdateRoleData {
    id,
    name: request.name,
    permissions: request.permissions,
  };

  let role = UpdateRoleService::run(&mut main_conn, id, update_data).await?;

  Ok(Json(RoleResponse::from(role)).into_response())
}
