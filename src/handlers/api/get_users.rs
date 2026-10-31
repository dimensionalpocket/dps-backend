use crate::controllers::user::GetUsersController;
use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::types::http::UserSummaryResponse;
use axum::extract::{Extension, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::error::ApiError;

/// `GET /users`
#[instrument(skip(state, session))]
pub async fn get_users(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
) -> Result<Response, ApiError> {
  let users = GetUsersController::run(&state.databases, session, state.config.as_ref()).await?;
  let body: Vec<UserSummaryResponse> = users.into_iter().map(UserSummaryResponse::from).collect();
  Ok(Json(body).into_response())
}
