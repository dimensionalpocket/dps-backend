use crate::controllers::auth::AuthMeController;
use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::types::http::MeResponse;
use axum::extract::{Extension, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::error::ApiError;

/// `GET /auth/me`
#[instrument(skip(state, session))]
pub async fn get_auth_me(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
) -> Result<Response, ApiError> {
  match AuthMeController::run(&state.databases, session, state.config.as_ref()).await {
    Ok(Some(result)) => Ok(Json(MeResponse::from_auth_me_result(result)).into_response()),
    Ok(None) => Err(ApiError::Unauthorized),
    Err(error) => Err(ApiError::Session(error)),
  }
}
