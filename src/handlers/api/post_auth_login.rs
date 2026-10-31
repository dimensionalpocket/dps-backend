use crate::controllers::auth::AuthLoginController;
use crate::dps_backend::AppState;
use crate::types::http::{LoginRequest, LoginResponse};
use crate::types::SessionError;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::attach_cookie;
use super::error::ApiError;

/// `POST /auth/login`
#[instrument(skip(state, request), fields(username = %request.username))]
pub async fn post_auth_login(
  State(state): State<AppState>,
  Json(request): Json<LoginRequest>,
) -> Result<Response, ApiError> {
  let result = AuthLoginController::run(
    &state.databases,
    &request.username,
    &request.password,
    state.config.as_ref(),
  )
  .await;

  match result {
    Ok((auth_result, cookie_value)) => {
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
