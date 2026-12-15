use crate::models::User;
use crate::services::GeneratePasswordHashService;
use crate::types::http::UpdateUserRequest;
use crate::types::UserError;
use average_record::Model;
use sqlx::{Connection, Sqlite, SqliteConnection, Transaction};
use tracing::instrument;

use super::{
  map_user_error, ValidatePasswordConfirmationService, ValidateUserNameService,
  ValidateUserPasswordService,
};

pub struct UpdateUserService;

impl UpdateUserService {
  #[instrument(skip(main_conn, request), fields(user_id = %user_id))]
  pub async fn run(
    main_conn: &mut SqliteConnection,
    user_id: i64,
    request: UpdateUserRequest,
  ) -> Result<User, UserError> {
    let password_to_update = ValidatePasswordConfirmationService::run(
      request.password.as_deref(),
      request.password_confirmation.as_deref(),
    )?;

    let mut tx = main_conn.begin().await?;
    let updated_user = Self::run_in_tx(&mut tx, user_id, request, password_to_update).await?;
    tx.commit().await?;
    Ok(updated_user)
  }

  // Private so tests can arrange a concurrent writer between the read and the save.
  async fn run_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
    request: UpdateUserRequest,
    password_to_update: Option<String>,
  ) -> Result<User, UserError> {
    let mut user = User::find(&mut *tx, user_id)
      .await?
      .ok_or(UserError::UserNotFound(user_id))?;

    if let Some(ref name) = request.name {
      ValidateUserNameService::run(name)?;

      if name != &user.name {
        if let Some(_existing_user) = User::query()
          .where_eq("name", name.clone())?
          .first(&mut *tx)
          .await?
        {
          return Err(UserError::UsernameAlreadyExists(name.to_string()));
        }
      }
    }

    let password_hash = match password_to_update {
      Some(password) => {
        ValidateUserPasswordService::run(&password)?;
        Some(GeneratePasswordHashService::run(&password)?)
      }
      None => None,
    };

    if let Some(name) = request.name {
      user.name = name;
    }
    if let Some(role_id) = request.role_id {
      user.role_id = role_id;
    }
    if let Some(password_hash) = password_hash {
      user.password_hash = password_hash;
    }
    if let Some(metadata_json) = request.metadata_json {
      user.metadata_json = Some(metadata_json);
    }

    user
      .save_within(tx)
      .await
      .map_err(|error| map_user_error(error, user_id))?;

    let updated_user = User::query()
      .where_eq("id", user_id)?
      .includes("role")?
      .first(&mut *tx)
      .await?
      .ok_or(UserError::UserNotFound(user_id))?;

    Ok(updated_user)
  }
}

#[cfg(test)]
mod tests {
  use dps_backend_test_macros::dps_backend_db_test;

  use super::*;
  use crate::services::user::create_user::CreateUserService;
  use crate::test_utils::{
    create_test_role_model_with_conn, create_test_role_model_with_databases,
    create_test_role_with_databases, create_test_user_full_with_conn,
  };

  fn update_request(name: Option<&str>) -> UpdateUserRequest {
    UpdateUserRequest {
      name: name.map(|name| name.to_string()),
      role_id: None,
      password: None,
      password_confirmation: None,
      metadata_json: None,
    }
  }

  #[dps_backend_db_test]
  async fn test_update_user_success_name_only() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();

    let result =
      UpdateUserService::run(&mut main_conn, user.id, update_request(Some("newname"))).await;
    assert!(result.is_ok());

    let updated_user = result.unwrap();
    assert_eq!(updated_user.name, "newname");
    assert_eq!(updated_user.role_id, user.role_id);
    assert_eq!(updated_user.password_hash, user.password_hash);
    assert_eq!(updated_user.metadata_json, user.metadata_json);
    assert!(updated_user.updated_ts >= user.updated_ts);
    assert!(updated_user.role.is_some());
  }

  #[dps_backend_db_test]
  async fn test_update_user_success_role_only() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;
    let admin_role_id = create_test_role_with_databases(&databases, "admin", &["is_admin"]).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();

    let request = UpdateUserRequest {
      name: None,
      role_id: Some(admin_role_id),
      password: None,
      password_confirmation: None,
      metadata_json: None,
    };

    let result = UpdateUserService::run(&mut main_conn, user.id, request).await;
    assert!(result.is_ok());

    let updated_user = result.unwrap();
    assert_eq!(updated_user.name, user.name);
    assert_eq!(updated_user.role_id, admin_role_id);
    assert_eq!(updated_user.password_hash, user.password_hash);
    assert_eq!(updated_user.metadata_json, user.metadata_json);
    assert!(updated_user.updated_ts >= user.updated_ts);
    let role = updated_user.role.expect("updated user should include role");
    assert_eq!(role.id, admin_role_id);
    assert_eq!(role.name, "admin");
    assert!(role.permissions.contains(&"is_admin".to_string()));
  }

  #[dps_backend_db_test]
  async fn test_update_user_success_password_only() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();

    let request = UpdateUserRequest {
      name: None,
      role_id: None,
      password: Some("newpassword123".to_string()),
      password_confirmation: Some("newpassword123".to_string()),
      metadata_json: None,
    };

    let result = UpdateUserService::run(&mut main_conn, user.id, request).await;
    assert!(result.is_ok());

    let updated_user = result.unwrap();
    assert_eq!(updated_user.name, user.name);
    assert_eq!(updated_user.role_id, user.role_id);
    assert_ne!(updated_user.password_hash, user.password_hash);
    assert_eq!(updated_user.metadata_json, user.metadata_json);
    assert!(updated_user.updated_ts >= user.updated_ts);
  }

  #[dps_backend_db_test]
  async fn test_update_user_success_metadata_only() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();

    let request = UpdateUserRequest {
      name: None,
      role_id: None,
      password: None,
      password_confirmation: None,
      metadata_json: Some(r#"{"key": "value"}"#.to_string()),
    };

    let result = UpdateUserService::run(&mut main_conn, user.id, request).await;
    assert!(result.is_ok());

    let updated_user = result.unwrap();
    assert_eq!(updated_user.name, user.name);
    assert_eq!(updated_user.role_id, user.role_id);
    assert_eq!(updated_user.password_hash, user.password_hash);
    assert_eq!(
      updated_user.metadata_json,
      Some(r#"{"key": "value"}"#.to_string())
    );
    assert!(updated_user.updated_ts >= user.updated_ts);
  }

  #[dps_backend_db_test]
  async fn test_update_user_preserves_existing_metadata_when_absent() {
    let user_role =
      create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true)
        .await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = create_test_user_full_with_conn(
      &mut main_conn,
      "testuser",
      Some(user_role.id),
      "password123",
      Some(serde_json::json!({"old": "data"})),
    )
    .await;

    let updated_user =
      UpdateUserService::run(&mut main_conn, user.id, update_request(Some("newname")))
        .await
        .unwrap();

    assert_eq!(updated_user.metadata_json, user.metadata_json);
  }

  #[dps_backend_db_test]
  async fn test_update_user_success_multiple_fields() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;
    let admin_role_id = create_test_role_with_databases(&databases, "admin", &["is_admin"]).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();

    let request = UpdateUserRequest {
      name: Some("newname".to_string()),
      role_id: Some(admin_role_id),
      password: Some("newpassword123".to_string()),
      password_confirmation: Some("newpassword123".to_string()),
      metadata_json: Some(r#"{"updated": true}"#.to_string()),
    };

    let result = UpdateUserService::run(&mut main_conn, user.id, request).await;
    assert!(result.is_ok());

    let updated_user = result.unwrap();
    assert_eq!(updated_user.name, "newname");
    assert_eq!(updated_user.role_id, admin_role_id);
    assert_ne!(updated_user.password_hash, user.password_hash);
    assert_eq!(
      updated_user.metadata_json,
      Some(r#"{"updated": true}"#.to_string())
    );
    assert!(updated_user.updated_ts >= user.updated_ts);
    assert_eq!(
      updated_user.role.expect("role should be included").name,
      "admin"
    );
  }

  #[dps_backend_db_test]
  async fn test_update_user_no_updates() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();

    tokio::time::sleep(tokio::time::Duration::from_millis(5)).await;

    let result = UpdateUserService::run(&mut main_conn, user.id, update_request(None)).await;
    assert!(result.is_ok());

    let updated_user = result.unwrap();
    assert_eq!(updated_user.name, user.name);
    assert_eq!(updated_user.role_id, user.role_id);
    assert_eq!(updated_user.password_hash, user.password_hash);
    assert_eq!(updated_user.metadata_json, user.metadata_json);
    assert!(updated_user.updated_ts > user.updated_ts);
  }

  #[dps_backend_db_test]
  async fn test_update_user_user_not_found() {
    let mut main_conn = main_pool.acquire().await.unwrap();
    let result = UpdateUserService::run(&mut main_conn, 999, update_request(Some("newname"))).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      UserError::UserNotFound(user_id) => {
        assert_eq!(user_id, 999);
      }
      _ => panic!("Expected UserNotFound error"),
    }
  }

  #[dps_backend_db_test]
  async fn test_update_user_username_validation_empty() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();

    let result = UpdateUserService::run(&mut main_conn, user.id, update_request(Some(""))).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      UserError::ValidationError(msg) => {
        assert!(msg.contains("Username cannot be empty"));
      }
      _ => panic!("Expected ValidationError"),
    }
  }

  #[dps_backend_db_test]
  async fn test_update_user_username_validation_too_short() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();

    let result = UpdateUserService::run(&mut main_conn, user.id, update_request(Some("ab"))).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      UserError::ValidationError(msg) => {
        assert!(msg.contains("Username must be at least 3 characters long"));
      }
      _ => panic!("Expected ValidationError"),
    }
  }

  #[dps_backend_db_test]
  async fn test_update_user_username_validation_too_long() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();

    let long_name = "a".repeat(21);
    let result =
      UpdateUserService::run(&mut main_conn, user.id, update_request(Some(&long_name))).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      UserError::ValidationError(msg) => {
        assert!(msg.contains("Username cannot be longer than 20 characters"));
      }
      _ => panic!("Expected ValidationError"),
    }
  }

  #[dps_backend_db_test]
  async fn test_update_user_username_validation_invalid_chars() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();

    let result =
      UpdateUserService::run(&mut main_conn, user.id, update_request(Some("test@user"))).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      UserError::ValidationError(msg) => {
        assert!(
          msg.contains("Username can only contain letters, numbers, underscores, and hyphens")
        );
      }
      _ => panic!("Expected ValidationError"),
    }
  }

  #[dps_backend_db_test]
  async fn test_update_user_username_already_exists() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user1 = CreateUserService::run(&mut main_conn, "testuser1", "password123")
      .await
      .unwrap();

    CreateUserService::run(&mut main_conn, "testuser2", "password123")
      .await
      .unwrap();

    let result =
      UpdateUserService::run(&mut main_conn, user1.id, update_request(Some("testuser2"))).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      UserError::UsernameAlreadyExists(username) => {
        assert_eq!(username, "testuser2");
      }
      _ => panic!("Expected UsernameAlreadyExists error"),
    }
  }

  #[dps_backend_db_test]
  async fn test_update_user_password_validation_too_short() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();

    let request = UpdateUserRequest {
      name: None,
      role_id: None,
      password: Some("123".to_string()),
      password_confirmation: Some("123".to_string()),
      metadata_json: None,
    };

    let result = UpdateUserService::run(&mut main_conn, user.id, request).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      UserError::ValidationError(msg) => {
        assert!(msg.contains("Password must be at least 6 characters long"));
      }
      _ => panic!("Expected ValidationError"),
    }
  }

  #[dps_backend_db_test]
  async fn test_update_user_password_validation_too_long() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();

    let long_password = "a".repeat(129);
    let request = UpdateUserRequest {
      name: None,
      role_id: None,
      password: Some(long_password.clone()),
      password_confirmation: Some(long_password),
      metadata_json: None,
    };

    let result = UpdateUserService::run(&mut main_conn, user.id, request).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      UserError::ValidationError(msg) => {
        assert!(msg.contains("Password cannot be longer than 128 characters"));
      }
      _ => panic!("Expected ValidationError"),
    }
  }

  #[dps_backend_db_test]
  async fn test_update_user_password_confirmation_mismatch() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();

    let request = UpdateUserRequest {
      name: None,
      role_id: None,
      password: Some("newpassword123".to_string()),
      password_confirmation: Some("otherpassword123".to_string()),
      metadata_json: None,
    };

    let result = UpdateUserService::run(&mut main_conn, user.id, request).await;
    assert!(matches!(result, Err(UserError::ValidationError(_))));
  }

  #[dps_backend_db_test]
  async fn test_update_user_same_username_no_conflict() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();

    let result =
      UpdateUserService::run(&mut main_conn, user.id, update_request(Some("testuser"))).await;
    assert!(result.is_ok());

    let updated_user = result.unwrap();
    assert_eq!(updated_user.name, "testuser");
  }

  #[dps_backend_db_test(pool_size = 2)]
  async fn test_update_user_concurrent_modification() {
    let mut conn_a = main_pool.acquire().await.unwrap();
    let mut conn_b = main_pool.acquire().await.unwrap();

    create_test_role_model_with_conn(&mut conn_a, "user", &["can_view_user_self"], true).await;
    let user = CreateUserService::run(&mut conn_a, "concurrent-user", "password123")
      .await
      .unwrap();

    let mut tx = conn_a.begin().await.unwrap();
    let _ = User::find(&mut *tx, user.id).await.unwrap().unwrap();

    let mut other = User::find(&mut *conn_b, user.id).await.unwrap().unwrap();
    other.name = "other".to_string();
    other.save(&mut *conn_b).await.unwrap();

    let result =
      UpdateUserService::run_in_tx(&mut tx, user.id, update_request(Some("stale")), None).await;
    assert!(matches!(
      result,
      Err(UserError::ConcurrentModification(id)) if id == user.id
    ));

    tx.rollback().await.unwrap();
  }
}
