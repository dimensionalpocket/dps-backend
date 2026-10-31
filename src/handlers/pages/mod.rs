mod get_admin;
mod get_admin_sites;
mod get_admin_sites_id_edit;
mod get_admin_sites_new;
mod get_admin_users;
mod get_login;
mod get_login_success;
mod get_password_change;
mod get_register;
mod get_root;

pub use get_admin::get_admin;
pub use get_admin_sites::get_admin_sites;
pub use get_admin_sites_id_edit::get_admin_sites_id_edit;
pub use get_admin_sites_new::get_admin_sites_new;
pub use get_admin_users::get_admin_users;
pub use get_login::get_login;
pub use get_login_success::get_login_success;
pub use get_password_change::get_password_change;
pub use get_register::get_register;
pub use get_root::get_root;

use crate::dps_backend::AppState;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use inertia_rs::axum::{InertiaError, InertiaRequest};
use inertia_rs::Inertia;
use serde::Serialize;

/// Render an Inertia page using the frontend root document.
pub(super) fn render_page<T: Serialize>(
  state: &AppState,
  inertia: &InertiaRequest,
  component: &str,
  props: T,
) -> Response {
  let frontend = state.frontend.clone();
  inertia
    .render(Inertia::response(component, props), |ctx| {
      Html(frontend.root_html(ctx.data_page())).into_response()
    })
    .unwrap_or_else(|error: InertiaError| {
      tracing::error!(?error, "failed to render Inertia page");
      (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error").into_response()
    })
}
