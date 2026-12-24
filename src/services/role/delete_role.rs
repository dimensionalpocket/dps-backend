use crate::models::role::Role;
use crate::models::user::User;
use crate::types::RoleError;
use average_record::Model;
use sqlx::SqliteConnection;

pub struct DeleteRoleService;

impl DeleteRoleService {
  pub async fn run(main_conn: &mut SqliteConnection, role_id: i64) -> Result<Role, RoleError> {
    let mut role = Role::find(&mut *main_conn, role_id)
      .await?
      .ok_or(RoleError::RoleNotFound(role_id))?;

    // First check if any users are using this role
    let user_count = User::query()
      .where_eq("role_id", role_id)?
      .count(&mut *main_conn)
      .await?;

    if user_count > 0 {
      return Err(RoleError::RoleInUse(role_id));
    }

    role.destroy(&mut *main_conn).await?;
    Ok(role)
  }
}

#[cfg(test)]
mod tests {
  use dps_backend_test_macros::dps_backend_db_test;

  use super::*;
  use crate::services::role::create_role::CreateRoleService;
  use crate::services::role::get_role_by_id::GetRoleByIdService;
  use crate::test_utils::create_test_user_with_conn;
  use crate::types::http::AddRoleRequest;

  #[dps_backend_db_test]
  async fn test_delete_role_success() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let request = AddRoleRequest {
      name: "test-delete-role".to_string(),
      permissions: vec!["can_manage_roles".to_string()],
    };
    let role = CreateRoleService::run(&mut main_conn, request)
      .await
      .unwrap();

    let deleted_role = DeleteRoleService::run(&mut main_conn, role.id)
      .await
      .unwrap();

    assert_eq!(deleted_role.id, role.id);
    assert_eq!(deleted_role.name, role.name);
    assert_eq!(deleted_role.created_ts, role.created_ts);
    assert_eq!(deleted_role.updated_ts, role.updated_ts);
    assert_eq!(deleted_role.is_default, role.is_default);

    let result = GetRoleByIdService::run(&mut main_conn, role.id)
      .await
      .unwrap();
    assert!(result.is_none());
  }

  #[dps_backend_db_test]
  async fn test_delete_role_not_found() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let result = DeleteRoleService::run(&mut main_conn, 999).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      RoleError::RoleNotFound(id) => assert_eq!(id, 999),
      _ => panic!("Expected RoleNotFound error"),
    }
  }

  #[dps_backend_db_test]
  async fn test_delete_role_in_use() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let request = AddRoleRequest {
      name: "test-in-use-role".to_string(),
      permissions: vec!["can_manage_roles".to_string()],
    };
    let role = CreateRoleService::run(&mut main_conn, request)
      .await
      .unwrap();

    create_test_user_with_conn(&mut main_conn, "test-user", role.id).await;

    let result = DeleteRoleService::run(&mut main_conn, role.id).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      RoleError::RoleInUse(id) => assert_eq!(id, role.id),
      _ => panic!("Expected RoleInUse"),
    }
  }
}
