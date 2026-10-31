use crate::controllers::site::GetSitesController;
use crate::dps_backend::AppState;
use crate::types::http::SiteSummaryResponse;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::error::ApiError;

/// `GET /sites`
#[instrument(skip(state))]
pub async fn get_sites(State(state): State<AppState>) -> Result<Response, ApiError> {
  let sites = GetSitesController::run(&state.databases).await?;
  let body: Vec<SiteSummaryResponse> = sites.into_iter().map(SiteSummaryResponse::from).collect();
  Ok(Json(body).into_response())
}
