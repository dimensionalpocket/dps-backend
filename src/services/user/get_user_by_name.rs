use crate::models::User;
use crate::types::UserError;
use average_record::Model;
use sqlx::SqliteConnection;

pub struct GetUserByNameService;

impl GetUserByNameService {
  pub async fn run(
    main_conn: &mut SqliteConnection,
    name: &str,
  ) -> Result<Option<User>, UserError> {
    User::query()
      .where_eq("name", name)?
      .first(main_conn)
      .await
      .map_err(UserError::from)
  }
}

#[cfg(test)]
mod tests {
  use dps_backend_test_macros::dps_backend_db_test;

  use super::*;
  use crate::services::user::create_user::CreateUserService;
  use crate::test_utils::create_test_role_model_with_databases;

  #[dps_backend_db_test]
  async fn test_get_user_by_name_delegates_to_query() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = CreateUserService::run(&mut main_conn, "testuser", "password123")
      .await
      .unwrap();
    let retrieved_user = GetUserByNameService::run(&mut main_conn, "testuser")
      .await
      .unwrap();

    assert!(retrieved_user.is_some());
    let retrieved_user = retrieved_user.unwrap();
    assert_eq!(retrieved_user.id, user.id);
    assert_eq!(retrieved_user.name, user.name);
  }

  #[dps_backend_db_test]
  async fn test_get_user_by_name_case_insensitive() {
    create_test_role_model_with_databases(&databases, "user", &["can_view_user_self"], true).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = CreateUserService::run(&mut main_conn, "TestUser", "password123")
      .await
      .unwrap();
    let retrieved_user = GetUserByNameService::run(&mut main_conn, "testuser")
      .await
      .unwrap();

    assert!(retrieved_user.is_some());
    let retrieved_user = retrieved_user.unwrap();
    assert_eq!(retrieved_user.id, user.id);
    assert_eq!(retrieved_user.name, "TestUser");
  }

  #[dps_backend_db_test]
  async fn test_get_user_by_name_not_found() {
    let mut main_conn = main_pool.acquire().await.unwrap();
    let user = GetUserByNameService::run(&mut main_conn, "nonexistent")
      .await
      .unwrap();
    assert!(user.is_none());
  }
}
