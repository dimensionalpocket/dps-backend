use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::services::{AuthenticateSessionService, UpdateUserPasswordService};
use crate::types::http::{ChangePasswordRequest, ChangePasswordResponse};
use axum::extract::{Extension, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::acquire_main_conn;
use super::error::ApiError;

/// `PATCH /auth/password`
#[instrument(skip(state, session, request))]
pub async fn patch_auth_password(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Json(request): Json<ChangePasswordRequest>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  let actor =
    AuthenticateSessionService::run(&mut main_conn, &session, state.config.as_ref()).await?;

  let updated_user = UpdateUserPasswordService::run(
    &mut main_conn,
    actor.id,
    &request.current_password,
    &request.new_password,
    &request.new_password_confirmation,
  )
  .await?;

  Ok(
    Json(ChangePasswordResponse {
      message: "Password changed successfully".to_string(),
      updated_ts: updated_user.updated_ts,
    })
    .into_response(),
  )
}
