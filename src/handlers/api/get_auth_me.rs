use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::services::AuthGetCurrentUserService;
use crate::types::http::MeResponse;
use axum::extract::{Extension, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::acquire_main_conn;
use super::error::ApiError;

/// `GET /auth/me`
#[instrument(skip(state, session))]
pub async fn get_auth_me(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
) -> Result<Response, ApiError> {
  if session.payload.is_none() {
    return Err(ApiError::Unauthorized);
  }

  let mut main_conn = acquire_main_conn(&state).await?;

  let result =
    AuthGetCurrentUserService::run(&mut main_conn, &session, state.config.as_ref()).await?;

  Ok(Json(MeResponse::from_auth_me_result(result)).into_response())
}
