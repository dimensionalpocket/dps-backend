use crate::models::role::{is_valid_role_permission, Role};
use crate::types::http::AddRoleRequest;
use crate::types::RoleError;
use average_record::Model;
use sqlx::SqliteConnection;

use super::{is_unique_violation, map_role_error};

pub struct CreateRoleService;

impl CreateRoleService {
  pub async fn run(
    main_conn: &mut SqliteConnection,
    request: AddRoleRequest,
  ) -> Result<Role, RoleError> {
    // Validate role name format
    if request.name.trim().is_empty() {
      return Err(RoleError::ValidationError(
        "Role name cannot be empty".to_string(),
      ));
    }

    // Validate all permissions are valid
    for permission in &request.permissions {
      if !is_valid_role_permission(permission) {
        return Err(RoleError::InvalidPermission(permission.clone()));
      }
    }

    let name = request.name.clone();

    // Check if role name already exists before inserting.
    let existing_role = Role::query()
      .where_eq("name", name.clone())?
      .first(&mut *main_conn)
      .await?;

    if existing_role.is_some() {
      return Err(RoleError::RoleNameAlreadyExists(name));
    }

    let mut role = Role {
      id: 0,
      name: request.name,
      created_ts: 0,
      updated_ts: 0,
      is_default: false,
      permissions: request.permissions,
    };

    role.save(main_conn).await.map_err(|error| {
      if let average_record::Error::Sqlite(sqlx_error) = &error {
        if is_unique_violation(sqlx_error) {
          return RoleError::RoleNameAlreadyExists(name.clone());
        }
      }

      map_role_error(error, 0)
    })?;

    Ok(role)
  }
}

#[cfg(test)]
mod tests {
  use dps_backend_test_macros::dps_backend_db_test;

  use super::*;
  use crate::models::ROLE_PERMISSIONS;

  #[dps_backend_db_test]
  async fn test_create_role_success() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let request = AddRoleRequest {
      name: "test_role".to_string(),
      permissions: vec![
        "can_view_user_self".to_string(),
        "can_list_users".to_string(),
      ],
    };

    let role = CreateRoleService::run(&mut main_conn, request)
      .await
      .unwrap();

    assert_eq!(role.name, "test_role");
    assert!(!role.is_default);
    assert!(role.created_ts > 0);
    assert_eq!(role.created_ts, role.updated_ts);

    let permissions = role.permissions;
    assert_eq!(permissions.len(), 2);
    assert!(permissions.contains(&"can_view_user_self".to_string()));
    assert!(permissions.contains(&"can_list_users".to_string()));

    let loaded = Role::find(&mut *main_conn, role.id).await.unwrap().unwrap();
    assert_eq!(loaded.permissions, permissions);
  }

  #[dps_backend_db_test]
  async fn test_create_role_empty_permissions() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let request = AddRoleRequest {
      name: "empty_permissions_role".to_string(),
      permissions: vec![],
    };

    let role = CreateRoleService::run(&mut main_conn, request)
      .await
      .unwrap();

    assert_eq!(role.name, "empty_permissions_role");
    assert!(!role.is_default);
    assert_eq!(role.permissions.len(), 0);
  }

  #[dps_backend_db_test]
  async fn test_create_role_duplicate_name_fails() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let request1 = AddRoleRequest {
      name: "duplicate".to_string(),
      permissions: vec!["can_view_user_self".to_string()],
    };

    CreateRoleService::run(&mut main_conn, request1)
      .await
      .unwrap();

    let request2 = AddRoleRequest {
      name: "duplicate".to_string(),
      permissions: vec!["can_list_users".to_string()],
    };

    let result = CreateRoleService::run(&mut main_conn, request2).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      RoleError::RoleNameAlreadyExists(name) => assert_eq!(name, "duplicate"),
      _ => panic!("Expected RoleNameAlreadyExists error"),
    }
  }

  #[dps_backend_db_test]
  async fn test_create_role_empty_name_fails() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let request = AddRoleRequest {
      name: "".to_string(),
      permissions: vec!["can_view_user_self".to_string()],
    };

    let result = CreateRoleService::run(&mut main_conn, request).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      RoleError::ValidationError(msg) => assert_eq!(msg, "Role name cannot be empty"),
      _ => panic!("Expected ValidationError"),
    }
  }

  #[dps_backend_db_test]
  async fn test_create_role_whitespace_name_fails() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let request = AddRoleRequest {
      name: "   ".to_string(),
      permissions: vec!["can_view_user_self".to_string()],
    };

    let result = CreateRoleService::run(&mut main_conn, request).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      RoleError::ValidationError(msg) => assert_eq!(msg, "Role name cannot be empty"),
      _ => panic!("Expected ValidationError"),
    }
  }

  #[dps_backend_db_test]
  async fn test_create_role_invalid_permission_fails() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let request = AddRoleRequest {
      name: "invalid_permission_role".to_string(),
      permissions: vec!["invalid_permission".to_string()],
    };

    let result = CreateRoleService::run(&mut main_conn, request).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      RoleError::InvalidPermission(permission) => assert_eq!(permission, "invalid_permission"),
      _ => panic!("Expected InvalidPermission error"),
    }
  }

  #[dps_backend_db_test]
  async fn test_create_role_multiple_invalid_permissions_fails() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let request = AddRoleRequest {
      name: "multiple_invalid_role".to_string(),
      permissions: vec![
        "can_view_user_self".to_string(),
        "invalid_permission1".to_string(),
        "invalid_permission2".to_string(),
      ],
    };

    let result = CreateRoleService::run(&mut main_conn, request).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      RoleError::InvalidPermission(permission) => assert_eq!(permission, "invalid_permission1"),
      _ => panic!("Expected InvalidPermission error"),
    }
  }

  #[dps_backend_db_test]
  async fn test_create_role_all_valid_permissions() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let all_permissions: Vec<String> = ROLE_PERMISSIONS
      .iter()
      .map(|&perm| perm.to_string())
      .collect();

    let request = AddRoleRequest {
      name: "all_permissions_role".to_string(),
      permissions: all_permissions.clone(),
    };

    let role = CreateRoleService::run(&mut main_conn, request)
      .await
      .unwrap();

    assert_eq!(role.name, "all_permissions_role");
    assert!(!role.is_default);

    let permissions = role.permissions;
    assert_eq!(permissions.len(), all_permissions.len());

    for permission in &all_permissions {
      assert!(
        permissions.contains(permission),
        "Missing permission: {permission}"
      );
    }
  }

  #[dps_backend_db_test]
  async fn test_create_role_forces_is_default_false() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let request = AddRoleRequest {
      name: "default_test_role".to_string(),
      permissions: vec!["can_view_user_self".to_string()],
    };

    let role = CreateRoleService::run(&mut main_conn, request)
      .await
      .unwrap();

    assert_eq!(role.name, "default_test_role");
    assert!(!role.is_default);
    assert_eq!(role.permissions.len(), 1);
    assert!(role.permissions.contains(&"can_view_user_self".to_string()));
  }
}
