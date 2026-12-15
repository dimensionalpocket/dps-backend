use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::models::Site;
use crate::services::AuthorizePermissionService;
use crate::types::http::SiteResponse;
use crate::types::SiteError;
use average_record::Model;
use axum::extract::{Extension, Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::acquire_main_conn;
use super::error::ApiError;

/// `GET /sites/{id}`
#[instrument(skip(state, session), fields(site_id = %id))]
pub async fn get_sites_id(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Path(id): Path<i64>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  AuthorizePermissionService::run(
    &mut main_conn,
    &session,
    state.config.as_ref(),
    &["can_view_site_details"],
  )
  .await?;

  let site = Site::find(&mut main_conn, id)
    .await
    .map_err(SiteError::from)?
    .ok_or(SiteError::SiteNotFound(id))?;

  Ok(Json(SiteResponse::from(site)).into_response())
}
