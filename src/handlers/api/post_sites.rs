use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::queries::sites::CreateSiteData;
use crate::services::{AuthorizePermissionService, CreateSiteService};
use crate::types::http::{AddSiteRequest, SiteResponse};
use axum::extract::{Extension, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::acquire_main_conn;
use super::error::ApiError;

/// `POST /sites`
#[instrument(skip(state, session, request))]
pub async fn post_sites(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Json(request): Json<AddSiteRequest>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  AuthorizePermissionService::run(
    &mut main_conn,
    &session,
    state.config.as_ref(),
    &["can_create_site"],
  )
  .await?;

  let create_data = CreateSiteData {
    slug: request.slug,
    subdomain: request.subdomain,
    port: request.port,
    protocol: request.protocol,
    metadata_json: request.metadata_json,
  };

  let site = CreateSiteService::run(&mut main_conn, create_data).await?;

  Ok((StatusCode::CREATED, Json(SiteResponse::from(site))).into_response())
}
