mod delete_roles_id;
mod delete_sites_id;
mod delete_users_id;
mod get_auth_me;
mod get_role_permissions;
mod get_roles;
mod get_roles_id;
mod get_server_timestamp;
mod get_sites;
mod get_sites_id;
mod get_users;
mod get_users_id;
mod patch_auth_password;
mod patch_roles_id;
mod patch_sites_id;
mod patch_users_id;
mod post_auth_login;
mod post_auth_logout;
mod post_auth_register;
mod post_roles;
mod post_roles_id_default;
mod post_sites;

pub use delete_roles_id::delete_roles_id;
pub use delete_sites_id::delete_sites_id;
pub use delete_users_id::delete_users_id;
pub use get_auth_me::get_auth_me;
pub use get_role_permissions::get_role_permissions;
pub use get_roles::get_roles;
pub use get_roles_id::get_roles_id;
pub use get_server_timestamp::get_server_timestamp;
pub use get_sites::get_sites;
pub use get_sites_id::get_sites_id;
pub use get_users::get_users;
pub use get_users_id::get_users_id;
pub use patch_auth_password::patch_auth_password;
pub use patch_roles_id::patch_roles_id;
pub use patch_sites_id::patch_sites_id;
pub use patch_users_id::patch_users_id;
pub use post_auth_login::post_auth_login;
pub use post_auth_logout::post_auth_logout;
pub use post_auth_register::post_auth_register;
pub use post_roles::post_roles;
pub use post_roles_id_default::post_roles_id_default;
pub use post_sites::post_sites;

pub mod error;

pub use error::ApiError;

use crate::dps_backend::AppState;
use axum::http::{header, HeaderValue};
use axum::response::Response;
use sqlx::pool::PoolConnection;
use sqlx::Sqlite;

/// Append a `Set-Cookie` header to an already-built response.
fn attach_cookie(mut response: Response, cookie: &str) -> Response {
  if let Ok(value) = HeaderValue::from_str(cookie) {
    response.headers_mut().append(header::SET_COOKIE, value);
  } else {
    tracing::error!("Failed to build Set-Cookie header value");
  }
  response
}

/// Acquire a single main-database connection for a handler.
///
/// The same connection is reused for the authorization services and every
/// domain service the handler calls.
async fn acquire_main_conn(state: &AppState) -> Result<PoolConnection<Sqlite>, ApiError> {
  state
    .databases
    .main()
    .acquire()
    .await
    .map_err(ApiError::Database)
}
