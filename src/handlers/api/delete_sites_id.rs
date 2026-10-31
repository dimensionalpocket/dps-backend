use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::services::{AuthorizePermissionService, DeleteSiteService};
use crate::types::http::SiteResponse;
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

  let site = DeleteSiteService::run(&mut main_conn, id).await?;

  Ok(Json(SiteResponse::from(site)).into_response())
}
