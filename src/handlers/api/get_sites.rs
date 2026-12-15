use crate::dps_backend::AppState;
use crate::models::Site;
use crate::types::http::SiteSummaryResponse;
use crate::types::SiteError;
use average_record::{Direction, Model};
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::acquire_main_conn;
use super::error::ApiError;

/// `GET /sites`
#[instrument(skip(state))]
pub async fn get_sites(State(state): State<AppState>) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  let sites = Site::query()
    .order_by("id", Direction::Asc)
    .map_err(SiteError::from)?
    .all(&mut main_conn)
    .await
    .map_err(SiteError::from)?;
  let body: Vec<SiteSummaryResponse> = sites.into_iter().map(SiteSummaryResponse::from).collect();
  Ok(Json(body).into_response())
}
