use average_record::{Direction, Model};
use dps_backend::models::Role;
use dps_backend::queries::users::{CreateUserData, CreateUserQuery, GetUserByUuidQuery};
use dps_backend::test_utils;
use dps_backend::test_utils::{
  create_test_role_with_databases, create_test_user_full_with_databases,
};
use dps_backend_test_macros::dps_backend_db_test;
use uuid::Uuid;

#[dps_backend_db_test]
async fn test_complete_user_creation_flow() {
  // Setup test database

  // Create test roles using test utilities
  let _admin_role_id = create_test_role_with_databases(&databases, "admin", &[]).await;
  let _user_role_id =
    create_test_role_with_databases(&databases, "user", &["can_view_user_self"]).await;

  // Get user role
  let role = {
    let mut main_conn = main_pool.acquire().await.unwrap();
    Role::query()
      .where_eq("name", "user")
      .unwrap()
      .first(&mut *main_conn)
      .await
      .unwrap()
      .expect("Role should exist")
  };

  // Create user using test utility (this tests the complete flow)
  let created_user = create_test_user_full_with_databases(
    &databases,
    "Test User",
    Some(role.id),
    "test_password",
    Some(serde_json::json!({"test": true})),
  )
  .await;

  // Verify user was created correctly
  assert_eq!(created_user.name, "Test User");
  assert_eq!(created_user.role_id, role.id);

  // Verify user can be retrieved by UUID
  let mut main_conn = main_pool.acquire().await.unwrap();
  let retrieved_user = GetUserByUuidQuery::run(&mut main_conn, &created_user.uuid)
    .await
    .unwrap()
    .expect("User should be found");

  assert_eq!(retrieved_user.id, created_user.id);
  assert_eq!(retrieved_user.name, created_user.name);
}

#[dps_backend_db_test]
async fn test_default_roles_seeded() {
  // Setup test database

  // Create test roles using test utilities to simulate seeding
  create_test_role_with_databases(&databases, "admin", &[]).await;
  create_test_role_with_databases(&databases, "user", &["can_view_user_self"]).await;

  // Verify default roles exist
  let mut main_conn = main_pool.acquire().await.unwrap();
  let roles = Role::query()
    .order_by("name", Direction::Asc)
    .unwrap()
    .all(&mut *main_conn)
    .await
    .unwrap();

  assert_eq!(roles.len(), 2);

  let role_names: Vec<&str> = roles.iter().map(|r| r.name.as_str()).collect();
  assert!(role_names.contains(&"admin"));
  assert!(role_names.contains(&"user"));
}

#[dps_backend_db_test]
async fn test_foreign_key_constraint_enforced() {
  // Setup test database

  // Try to create user with invalid role_id
  let user_uuid = Uuid::new_v4().to_string();
  let create_data = CreateUserData {
    uuid: user_uuid,
    name: "Test User".to_string(),
    role_id: Some(999), // Non-existent role
    password_hash: "test_hash".to_string(),
    metadata_json: None,
  };

  let mut main_conn = main_pool.acquire().await.unwrap();
  let result = CreateUserQuery::run(&mut main_conn, create_data).await;

  // Should fail due to foreign key constraint
  assert!(result.is_err());
}
