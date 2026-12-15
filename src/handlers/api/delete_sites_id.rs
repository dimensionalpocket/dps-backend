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

/// `DELETE /sites/{id}`
#[instrument(skip(state, session), fields(site_id = %id))]
pub async fn delete_sites_id(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Path(id): Path<i64>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  AuthorizePermissionService::run(
    &mut main_conn,
    &session,
    state.config.as_ref(),
    &["can_delete_site"],
  )
  .await?;

  let mut site = Site::find(&mut main_conn, id)
    .await
    .map_err(SiteError::from)?
    .ok_or(SiteError::SiteNotFound(id))?;

  site
    .destroy(&mut main_conn)
    .await
    .map_err(SiteError::from)?;

  Ok(Json(SiteResponse::from(site)).into_response())
}
