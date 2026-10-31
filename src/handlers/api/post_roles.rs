use crate::controllers::role::AddRoleController;
use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::queries::roles::CreateRoleData;
use crate::types::http::{AddRoleRequest, RoleResponse};
use axum::extract::{Extension, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::error::ApiError;

/// `POST /roles`
#[instrument(skip(state, session, request))]
pub async fn post_roles(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Json(request): Json<AddRoleRequest>,
) -> Result<Response, ApiError> {
  let create_data = CreateRoleData {
    name: request.name,
    permissions: request.permissions,
    is_default: false,
  };

  let role = AddRoleController::run(
    &state.databases,
    session,
    state.config.as_ref(),
    create_data,
  )
  .await?;

  Ok((StatusCode::CREATED, Json(RoleResponse::from(role))).into_response())
}
