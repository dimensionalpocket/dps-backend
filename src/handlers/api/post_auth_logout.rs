use crate::dps_backend::AppState;
use crate::services::GenerateLogoutCookieService;
use crate::types::http::LogoutResponse;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::attach_cookie;
use super::error::ApiError;

/// `POST /auth/logout`
#[instrument(skip(state))]
pub async fn post_auth_logout(State(state): State<AppState>) -> Result<Response, ApiError> {
  let cookie_value = GenerateLogoutCookieService::run(state.config.as_ref());
  let response = Json(LogoutResponse {
    message: "Successfully logged out".to_string(),
  })
  .into_response();

  Ok(attach_cookie(response, &cookie_value))
}
