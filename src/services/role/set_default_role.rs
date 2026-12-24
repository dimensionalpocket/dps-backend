use crate::models::role::Role;
use crate::types::RoleError;
use average_record::Model;
use sqlx::{Connection, SqliteConnection};

use super::map_role_error;

pub struct SetDefaultRoleService;

impl SetDefaultRoleService {
  pub async fn run(main_conn: &mut SqliteConnection, role_id: i64) -> Result<Role, RoleError> {
    let mut tx = main_conn.begin().await?;

    let mut target = Role::find(&mut tx, role_id)
      .await?
      .ok_or(RoleError::RoleNotFound(role_id))?;

    let default_roles = Role::query()
      .where_eq("is_default", true)?
      .all(&mut tx)
      .await?;

    for mut role in default_roles {
      if role.id == target.id {
        continue;
      }

      role.is_default = false;
      role
        .save_within(&mut tx)
        .await
        .map_err(|error| map_role_error(error, role.id))?;
    }

    target.is_default = true;
    target
      .save_within(&mut tx)
      .await
      .map_err(|error| map_role_error(error, role_id))?;

    tx.commit().await?;
    Ok(target)
  }
}

#[cfg(test)]
mod tests {
  use dps_backend_test_macros::dps_backend_db_test;

  use super::*;
  use crate::services::role::create_role::CreateRoleService;
  use crate::services::role::get_all_roles::GetAllRolesService;
  use crate::services::role::get_role_by_id::GetRoleByIdService;
  use crate::types::http::AddRoleRequest;

  #[dps_backend_db_test]
  async fn test_set_default_role_success() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let request1 = AddRoleRequest {
      name: "role1".to_string(),
      permissions: vec!["can_view_user_self".to_string()],
    };
    let role1 = CreateRoleService::run(&mut main_conn, request1)
      .await
      .unwrap();

    let request2 = AddRoleRequest {
      name: "role2".to_string(),
      permissions: vec!["can_list_users".to_string()],
    };
    let role2 = CreateRoleService::run(&mut main_conn, request2)
      .await
      .unwrap();

    tokio::time::sleep(tokio::time::Duration::from_millis(5)).await;

    let updated_role1 = SetDefaultRoleService::run(&mut main_conn, role1.id)
      .await
      .unwrap();

    assert_eq!(updated_role1.id, role1.id);
    assert_eq!(updated_role1.name, "role1");
    assert!(updated_role1.is_default);
    assert!(updated_role1.updated_ts > role1.updated_ts);

    let default_role = Role::query()
      .where_eq("is_default", true)
      .unwrap()
      .first(&mut *main_conn)
      .await
      .unwrap();
    assert!(default_role.is_some());
    assert_eq!(default_role.unwrap().id, role1.id);

    tokio::time::sleep(tokio::time::Duration::from_millis(5)).await;

    let updated_role2 = SetDefaultRoleService::run(&mut main_conn, role2.id)
      .await
      .unwrap();

    assert_eq!(updated_role2.id, role2.id);
    assert_eq!(updated_role2.name, "role2");
    assert!(updated_role2.is_default);

    let default_role = Role::query()
      .where_eq("is_default", true)
      .unwrap()
      .first(&mut *main_conn)
      .await
      .unwrap();
    assert!(default_role.is_some());
    assert_eq!(default_role.unwrap().id, role2.id);

    let current_role1 = GetRoleByIdService::run(&mut main_conn, role1.id)
      .await
      .unwrap();
    assert!(current_role1.is_some());
    assert!(!current_role1.unwrap().is_default);
  }

  #[dps_backend_db_test]
  async fn test_set_default_role_not_found() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let result = SetDefaultRoleService::run(&mut main_conn, 999).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      RoleError::RoleNotFound(id) => assert_eq!(id, 999),
      _ => panic!("Expected RoleNotFound"),
    }
  }

  #[dps_backend_db_test]
  async fn test_set_default_role_atomic_behavior() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let request1 = AddRoleRequest {
      name: "atomic-role1".to_string(),
      permissions: vec!["can_view_user_self".to_string()],
    };
    CreateRoleService::run(&mut main_conn, request1)
      .await
      .unwrap();

    let request2 = AddRoleRequest {
      name: "atomic-role2".to_string(),
      permissions: vec!["can_list_users".to_string()],
    };
    let role2 = CreateRoleService::run(&mut main_conn, request2)
      .await
      .unwrap();

    let request3 = AddRoleRequest {
      name: "atomic-role3".to_string(),
      permissions: vec!["can_manage_roles".to_string()],
    };
    let role3 = CreateRoleService::run(&mut main_conn, request3)
      .await
      .unwrap();

    SetDefaultRoleService::run(&mut main_conn, role2.id)
      .await
      .unwrap();

    let all_roles = GetAllRolesService::run(&mut main_conn).await.unwrap();
    let default_roles: Vec<_> = all_roles.iter().filter(|r| r.is_default).collect();
    assert_eq!(default_roles.len(), 1);
    assert_eq!(default_roles[0].id, role2.id);

    SetDefaultRoleService::run(&mut main_conn, role3.id)
      .await
      .unwrap();

    let all_roles = GetAllRolesService::run(&mut main_conn).await.unwrap();
    let default_roles: Vec<_> = all_roles.iter().filter(|r| r.is_default).collect();
    assert_eq!(default_roles.len(), 1);
    assert_eq!(default_roles[0].id, role3.id);

    let current_role2 = GetRoleByIdService::run(&mut main_conn, role2.id)
      .await
      .unwrap();
    assert!(current_role2.is_some());
    assert!(!current_role2.unwrap().is_default);
  }
}
