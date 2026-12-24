use crate::models::{Role, User};
use crate::services::GeneratePasswordHashService;
use crate::types::UserError;
use average_record::Model;
use sqlx::SqliteConnection;
use uuid::Uuid;

use super::{ValidateUserNameService, ValidateUserPasswordService};

pub struct CreateUserService;

impl CreateUserService {
  pub async fn run(
    main_conn: &mut SqliteConnection,
    username: &str,
    password: &str,
  ) -> Result<User, UserError> {
    ValidateUserNameService::run(username)?;
    ValidateUserPasswordService::run(password)?;

    // Check if username already exists
    if let Some(_existing_user) = User::query()
      .where_eq("name", username)?
      .first(&mut *main_conn)
      .await?
    {
      return Err(UserError::UsernameAlreadyExists(username.to_string()));
    }

    // Hash the password
    let password_hash = GeneratePasswordHashService::run(password)?;

    // Generate UUID for the user
    let user_uuid = Uuid::new_v4().to_string();

    // Determine the role_id to use
    let default_role = Role::query()
      .where_eq("is_default", true)?
      .first(&mut *main_conn)
      .await?
      .ok_or(UserError::DatabaseError(sqlx::Error::RowNotFound))?;

    let mut user = User {
      id: 0,
      uuid: user_uuid,
      created_ts: 0,
      updated_ts: 0,
      name: username.to_string(),
      role_id: default_role.id,
      password_hash,
      metadata_json: None,
      role: None,
    };

    user.save(main_conn).await.map_err(UserError::from)?;

    Ok(user)
  }
}

#[cfg(test)]
mod tests {
  use dps_backend_test_macros::dps_backend_db_test;

  use super::*;
  use crate::test_utils::create_test_role_model_with_databases;

  #[dps_backend_db_test]
  async fn test_create_user_success() {
    let role =
      create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true)
        .await;
    let role_id = role.id;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();

    assert_eq!(user.name, "testuser");
    assert!(user.id > 0);
    assert!(!user.uuid.is_empty());
    assert!(user.password_hash.starts_with("$argon2"));
    assert!(user.created_ts > 0);
    assert_eq!(user.created_ts, user.updated_ts);
    assert_eq!(user.role_id, role_id);
    assert!(user.role.is_none());
  }

  #[dps_backend_db_test]
  async fn test_create_user_username_already_exists() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();
    let result = CreateUserService::run(&mut main_conn, "testuser", "password456").await;

    assert!(result.is_err());
    match result.unwrap_err() {
      UserError::UsernameAlreadyExists(username) => assert_eq!(username, "testuser"),
      _ => panic!("Expected UsernameAlreadyExists error"),
    }
  }

  #[dps_backend_db_test]
  async fn test_create_user_case_insensitive_username_check() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();
    let result = CreateUserService::run(&mut main_conn, "TestUser", "password456").await;

    assert!(result.is_err());
    match result.unwrap_err() {
      UserError::UsernameAlreadyExists(username) => assert_eq!(username, "TestUser"),
      _ => panic!("Expected UsernameAlreadyExists error"),
    }
  }

  #[dps_backend_db_test]
  async fn test_create_user_no_default_role_fails() {
    create_test_role_model_with_databases(&databases, "admin", &["is_admin"], false).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let result = CreateUserService::run(&mut main_conn, "testuser", "password123").await;

    assert!(matches!(
      result,
      Err(UserError::DatabaseError(sqlx::Error::RowNotFound))
    ));
  }
}
