use crate::middleware::session::SessionContext;
use crate::models::user::User;
use crate::services::AuthenticateSessionService;
use crate::services::CheckUserPermissionService;
use crate::types::PermissionError;
use dps_config::DpsConfig;
use sqlx::SqliteConnection;

pub struct AuthorizePermissionService;

impl AuthorizePermissionService {
  /// Authenticate the session and require at least one of `permissions`.
  ///
  /// Returns the acting user so callers can reuse the same connection for the
  /// service calls that follow.
  pub async fn run(
    main_conn: &mut SqliteConnection,
    session_context: &SessionContext,
    config: &DpsConfig,
    permissions: &[&str],
  ) -> Result<User, PermissionError> {
    let user = AuthenticateSessionService::run(main_conn, session_context, config).await?;

    for permission in permissions {
      if CheckUserPermissionService::run(&mut *main_conn, &user, permission).await? {
        return Ok(user);
      }
    }

    Err(PermissionError::Forbidden)
  }
}

#[cfg(test)]
mod tests {
  use dps_backend_test_macros::dps_backend_db_test;

  use super::*;
  use crate::middleware::session::SessionContext;
  use crate::test_utils::{
    create_test_dps_config, create_test_role_with_databases, create_test_user_with_databases,
  };
  use dps_auth_session::DpsAuthSessionPayload;

  fn session_for(user_id: i64) -> SessionContext {
    SessionContext::new(Some(DpsAuthSessionPayload {
      sub: user_id.to_string(),
      iat: 1000,
      exp: 2000,
    }))
  }

  #[dps_backend_db_test]
  async fn test_authorize_with_held_permission_succeeds() {
    let role_id = create_test_role_with_databases(&databases, "admin", &["can_list_users"]).await;
    let user = create_test_user_with_databases(&databases, "admin", role_id).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let result = AuthorizePermissionService::run(
      &mut main_conn,
      &session_for(user.id),
      &create_test_dps_config(),
      &["can_list_users"],
    )
    .await;

    assert!(result.is_ok());
    assert_eq!(result.unwrap().id, user.id);
  }

  #[dps_backend_db_test]
  async fn test_authorize_is_admin_bypasses_permission_check() {
    let role_id = create_test_role_with_databases(&databases, "admin", &["is_admin"]).await;
    let user = create_test_user_with_databases(&databases, "admin", role_id).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let result = AuthorizePermissionService::run(
      &mut main_conn,
      &session_for(user.id),
      &create_test_dps_config(),
      &["can_delete_site"],
    )
    .await;

    assert!(result.is_ok());
    assert_eq!(result.unwrap().id, user.id);
  }

  #[dps_backend_db_test]
  async fn test_authorize_without_any_permission_is_forbidden() {
    let role_id = create_test_role_with_databases(&databases, "user", &[]).await;
    let user = create_test_user_with_databases(&databases, "user", role_id).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let result = AuthorizePermissionService::run(
      &mut main_conn,
      &session_for(user.id),
      &create_test_dps_config(),
      &["can_list_users", "can_manage_roles"],
    )
    .await;

    assert!(matches!(result, Err(PermissionError::Forbidden)));
  }

  #[dps_backend_db_test]
  async fn test_authorize_matches_any_of_the_permissions() {
    let role_id =
      create_test_role_with_databases(&databases, "role_manager", &["can_edit_user_role"]).await;
    let user = create_test_user_with_databases(&databases, "role_manager", role_id).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let result = AuthorizePermissionService::run(
      &mut main_conn,
      &session_for(user.id),
      &create_test_dps_config(),
      &["can_manage_roles", "can_edit_user_role"],
    )
    .await;

    assert!(result.is_ok());
    assert_eq!(result.unwrap().id, user.id);
  }

  #[dps_backend_db_test]
  async fn test_authorize_invalid_permission_does_not_short_circuit() {
    let role_id = create_test_role_with_databases(&databases, "admin", &["is_admin"]).await;
    let user = create_test_user_with_databases(&databases, "admin", role_id).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let result = AuthorizePermissionService::run(
      &mut main_conn,
      &session_for(user.id),
      &create_test_dps_config(),
      &["not_a_real_permission", "can_list_users"],
    )
    .await;

    assert!(result.is_ok());
    assert_eq!(result.unwrap().id, user.id);
  }

  #[dps_backend_db_test]
  async fn test_authorize_without_session_is_not_authenticated() {
    let mut main_conn = main_pool.acquire().await.unwrap();
    let result = AuthorizePermissionService::run(
      &mut main_conn,
      &SessionContext::new(None),
      &create_test_dps_config(),
      &["can_list_users"],
    )
    .await;

    assert!(matches!(result, Err(PermissionError::NotAuthenticated)));
  }
}
