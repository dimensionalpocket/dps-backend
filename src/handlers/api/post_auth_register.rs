use crate::dps_backend::AppState;
use crate::services::{AuthRegisterService, GenerateSessionCookieService};
use crate::types::http::{RegisterRequest, RegisterResponse};
use crate::types::SessionError;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::acquire_main_conn;
use super::attach_cookie;
use super::error::ApiError;

/// `POST /auth/register`
#[instrument(skip(state, request), fields(username = %request.username))]
pub async fn post_auth_register(
  State(state): State<AppState>,
  Json(request): Json<RegisterRequest>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  let register_result = AuthRegisterService::run(
    &mut main_conn,
    &request.username,
    &request.password,
    &request.password_confirmation,
    state.config.as_ref(),
  )
  .await
  .map_err(|e| SessionError::AuthenticationError(e.to_string()))?;

  let cookie_value =
    GenerateSessionCookieService::run(state.config.as_ref(), &register_result.session_token);

  let response = (
    StatusCode::CREATED,
    Json(RegisterResponse::from_register_result(register_result)),
  )
    .into_response();

  Ok(attach_cookie(response, &cookie_value))
}
