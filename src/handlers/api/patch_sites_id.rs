use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::queries::sites::UpdateSiteData;
use crate::services::{AuthorizePermissionService, UpdateSiteService};
use crate::types::http::{SiteResponse, UpdateSiteRequest};
use crate::types::SiteError;
use axum::extract::{Extension, Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::acquire_main_conn;
use super::error::ApiError;

/// `PATCH /sites/{id}`
#[instrument(skip(state, session, request), fields(site_id = %id))]
pub async fn patch_sites_id(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Path(id): Path<i64>,
  Json(request): Json<UpdateSiteRequest>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  AuthorizePermissionService::run(
    &mut main_conn,
    &session,
    state.config.as_ref(),
    &["can_update_site"],
  )
  .await?;

  let update_data = UpdateSiteData {
    id,
    slug: request.slug,
    subdomain: request.subdomain.map(Some),
    port: request.port.map(Some),
    protocol: request.protocol,
    metadata_json: request.metadata_json.map(Some),
  };

  match UpdateSiteService::run(&mut main_conn, id, update_data).await? {
    Some(site) => Ok(Json(SiteResponse::from(site)).into_response()),
    None => Err(ApiError::Site(SiteError::SiteNotFound(id))),
  }
}
