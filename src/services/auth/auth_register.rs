use crate::models::User;
use crate::services::{CreateSessionForUserService, CreateUserService};
use crate::types::UserError;
use average_record::Model;
use dps_config::DpsConfig;
use sqlx::SqliteConnection;
use tracing::instrument;

use super::types::RegisterResult;

pub struct AuthRegisterService;

impl AuthRegisterService {
  #[instrument(
    skip(main_conn, config, password, password_confirmation),
    fields(username = %username)
  )]
  pub async fn run(
    main_conn: &mut SqliteConnection,
    username: &str,
    password: &str,
    password_confirmation: &str,
    config: &DpsConfig,
  ) -> Result<RegisterResult, UserError> {
    // Validate password confirmation matches
    if password != password_confirmation {
      return Err(UserError::ValidationError(
        "Passwords do not match".to_string(),
      ));
    }

    // Create user which includes validation and password hashing
    let user = CreateUserService::run(main_conn, username, password).await?;

    // Get user with role information
    let user_with_role = User::query()
      .where_eq("id", user.id)?
      .includes("role")?
      .first(&mut *main_conn)
      .await?
      .ok_or(UserError::UserNotFound(user.id))?;
    let role = user_with_role
      .role
      .ok_or(UserError::UserNotFound(user.id))?;

    // Create session for the newly created user
    let session_token = CreateSessionForUserService::run(&user, config)
      .map_err(|e| UserError::SessionError(e.to_string()))?;

    Ok(RegisterResult {
      user_id: user.id,
      username: user.name,
      uuid: user.uuid,
      role,
      created_ts: user.created_ts,
      updated_ts: user.updated_ts,
      session_token,
    })
  }
}

#[cfg(test)]
mod tests {
  use dps_backend_test_macros::dps_backend_db_test;

  use super::*;
  use crate::test_utils::{create_test_dps_config, create_test_role_model_with_databases};

  #[dps_backend_db_test]
  async fn test_auth_register_success() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;
    let mut main_conn = main_pool.acquire().await.unwrap();
    let config = create_test_dps_config();

    let result = AuthRegisterService::run(
      &mut main_conn,
      "testuser",
      "password123",
      "password123",
      &config,
    )
    .await
    .unwrap();

    assert_eq!(result.username, "testuser");
    assert_eq!(result.role.name, "user");
    assert!(result.role.has_permission("can_view_user_self"));
    assert!(result.user_id > 0);
    assert!(!result.uuid.is_empty());
    assert!(result.created_ts > 0);
    assert!(!result.session_token.is_empty());
  }

  #[dps_backend_db_test]
  async fn test_auth_register_password_mismatch() {
    let mut main_conn = main_pool.acquire().await.unwrap();
    let config = create_test_dps_config();

    let result = AuthRegisterService::run(
      &mut main_conn,
      "testuser",
      "password123",
      "different123",
      &config,
    )
    .await;

    assert!(matches!(
      result,
      Err(UserError::ValidationError(message)) if message.contains("Passwords do not match")
    ));
  }

  #[dps_backend_db_test]
  async fn test_auth_register_duplicate_username() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;
    let mut main_conn = main_pool.acquire().await.unwrap();
    let config = create_test_dps_config();

    AuthRegisterService::run(
      &mut main_conn,
      "testuser",
      "password123",
      "password123",
      &config,
    )
    .await
    .unwrap();

    let result = AuthRegisterService::run(
      &mut main_conn,
      "testuser",
      "password456",
      "password456",
      &config,
    )
    .await;

    assert!(matches!(
      result,
      Err(UserError::UsernameAlreadyExists(username)) if username == "testuser"
    ));
  }
}
