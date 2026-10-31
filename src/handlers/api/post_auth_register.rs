use crate::controllers::auth::AuthRegisterController;
use crate::dps_backend::AppState;
use crate::types::http::{RegisterRequest, RegisterResponse};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::attach_cookie;
use super::error::ApiError;

/// `POST /auth/register`
#[instrument(skip(state, request), fields(username = %request.username))]
pub async fn post_auth_register(
  State(state): State<AppState>,
  Json(request): Json<RegisterRequest>,
) -> Result<Response, ApiError> {
  let (register_result, cookie_value) = AuthRegisterController::run(
    &state.databases,
    &request.username,
    &request.password,
    &request.password_confirmation,
    state.config.as_ref(),
  )
  .await?;

  let response = (
    StatusCode::CREATED,
    Json(RegisterResponse::from_register_result(register_result)),
  )
    .into_response();

  Ok(attach_cookie(response, &cookie_value))
}
