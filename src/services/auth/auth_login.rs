use crate::models::User;
use crate::services::CreateSessionService;
use crate::types::SessionError;
use average_record::Model;
use dps_config::DpsConfig;
use sqlx::SqliteConnection;
use tracing::instrument;

use super::types::AuthResult;

pub struct AuthLoginService;

impl AuthLoginService {
  #[instrument(skip(main_conn, config, password), fields(username = %username))]
  pub async fn run(
    main_conn: &mut SqliteConnection,
    username: &str,
    password: &str,
    config: &DpsConfig,
  ) -> Result<AuthResult, SessionError> {
    // Find user by username with role information first
    let user = User::query()
      .where_eq("name", username)
      .map_err(|error| SessionError::DatabaseError(error.to_string()))?
      .includes("role")
      .map_err(|error| SessionError::DatabaseError(error.to_string()))?
      .first(&mut *main_conn)
      .await
      .map_err(|error| SessionError::DatabaseError(error.to_string()))?;

    // Check if user exists
    let user =
      user.ok_or_else(|| SessionError::AuthenticationError("User not found".to_string()))?;
    let role = user
      .role
      .ok_or_else(|| SessionError::AuthenticationError("User not found".to_string()))?;

    // Create session which includes password verification
    let session_token = CreateSessionService::run(main_conn, username, password, config).await?;

    Ok(AuthResult {
      user_id: user.id,
      username: user.name,
      role,
      session_token,
    })
  }
}

#[cfg(test)]
mod tests {
  use dps_backend_test_macros::dps_backend_db_test;

  use super::*;
  use crate::services::CreateUserService;
  use crate::test_utils::{create_test_dps_config, create_test_role_model_with_databases};

  #[dps_backend_db_test]
  async fn test_auth_login_success() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;
    let mut main_conn = main_pool.acquire().await.unwrap();
    CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();
    let config = create_test_dps_config();
    let result = AuthLoginService::run(&mut main_conn, "testuser", "password123", &config).await;

    assert!(result.is_ok());
    let auth_result = result.unwrap();
    assert_eq!(auth_result.username, "testuser");
    assert_eq!(auth_result.role.name, "user");
    assert!(auth_result.role.has_permission("can_view_user_self"));
    assert!(!auth_result.session_token.is_empty());
    assert!(auth_result.user_id > 0);
  }

  #[dps_backend_db_test]
  async fn test_auth_login_case_insensitive_username() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;
    let mut main_conn = main_pool.acquire().await.unwrap();
    CreateUserService::run(&mut main_conn, "TestUser", "password123")
      .await
      .unwrap();
    let config = create_test_dps_config();
    let result = AuthLoginService::run(&mut main_conn, "testuser", "password123", &config).await;

    assert!(result.is_ok());
    let auth_result = result.unwrap();
    assert_eq!(auth_result.username, "TestUser");
    assert_eq!(auth_result.role.name, "user");
  }

  #[dps_backend_db_test]
  async fn test_auth_login_invalid_credentials() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;
    let mut main_conn = main_pool.acquire().await.unwrap();
    CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();
    let config = create_test_dps_config();
    let result = AuthLoginService::run(&mut main_conn, "testuser", "wrongpassword", &config).await;

    assert!(result.is_err());
  }

  #[dps_backend_db_test]
  async fn test_auth_login_user_not_found() {
    let mut main_conn = main_pool.acquire().await.unwrap();
    let config = create_test_dps_config();
    let result = AuthLoginService::run(&mut main_conn, "nonexistent", "password123", &config).await;

    assert!(result.is_err());
  }
}
