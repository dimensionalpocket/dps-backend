use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::queries::roles::CreateRoleData;
use crate::services::{AuthorizePermissionService, CreateRoleService};
use crate::types::http::{AddRoleRequest, RoleResponse};
use axum::extract::{Extension, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::acquire_main_conn;
use super::error::ApiError;

/// `POST /roles`
#[instrument(skip(state, session, request))]
pub async fn post_roles(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Json(request): Json<AddRoleRequest>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  AuthorizePermissionService::run(
    &mut main_conn,
    &session,
    state.config.as_ref(),
    &["can_manage_roles"],
  )
  .await?;

  let create_data = CreateRoleData {
    name: request.name,
    permissions: request.permissions,
    is_default: false,
  };

  let role = CreateRoleService::run(&mut main_conn, create_data).await?;

  Ok((StatusCode::CREATED, Json(RoleResponse::from(role))).into_response())
}
