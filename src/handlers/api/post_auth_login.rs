use crate::dps_backend::AppState;
use crate::services::{AuthLoginService, GenerateSessionCookieService};
use crate::types::http::{LoginRequest, LoginResponse};
use crate::types::SessionError;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::acquire_main_conn;
use super::attach_cookie;
use super::error::ApiError;

/// `POST /auth/login`
#[instrument(skip(state, request), fields(username = %request.username))]
pub async fn post_auth_login(
  State(state): State<AppState>,
  Json(request): Json<LoginRequest>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  match AuthLoginService::run(
    &mut main_conn,
    &request.username,
    &request.password,
    state.config.as_ref(),
  )
  .await
  {
    Ok(auth_result) => {
      let cookie_value =
        GenerateSessionCookieService::run(state.config.as_ref(), &auth_result.session_token);
      let response = (
        StatusCode::OK,
        Json(LoginResponse::from_auth_result(auth_result)),
      )
        .into_response();
      Ok(attach_cookie(response, &cookie_value))
    }
    Err(SessionError::AuthenticationError(_)) => Err(ApiError::InvalidCredentials),
    Err(error) => Err(ApiError::Session(error)),
  }
}
