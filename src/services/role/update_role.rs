use crate::models::role::{is_valid_role_permission, Role};
use crate::types::http::UpdateRoleRequest;
use crate::types::RoleError;
use average_record::Model;
use sqlx::{Connection, Sqlite, SqliteConnection, Transaction};

use super::map_role_error;

pub struct UpdateRoleService;

impl UpdateRoleService {
  pub async fn run(
    main_conn: &mut SqliteConnection,
    role_id: i64,
    request: UpdateRoleRequest,
  ) -> Result<Role, RoleError> {
    let mut tx = main_conn.begin().await?;
    let role = Self::run_in_tx(&mut tx, role_id, request).await?;
    tx.commit().await?;
    Ok(role)
  }

  // Private so tests can arrange a concurrent writer between the read and the save.
  async fn run_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    role_id: i64,
    request: UpdateRoleRequest,
  ) -> Result<Role, RoleError> {
    // Validate permissions if provided
    if let Some(ref permissions) = request.permissions {
      for permission in permissions {
        if !is_valid_role_permission(permission) {
          return Err(RoleError::InvalidPermission(permission.clone()));
        }
      }
    }

    let mut role = Role::find(&mut *tx, role_id)
      .await?
      .ok_or(RoleError::RoleNotFound(role_id))?;

    if let Some(name) = request.name {
      role.name = name;
    }
    if let Some(permissions) = request.permissions {
      role.permissions = permissions;
    }

    role
      .save_within(tx)
      .await
      .map_err(|error| map_role_error(error, role_id))?;

    Ok(role)
  }
}

#[cfg(test)]
mod tests {
  use dps_backend_test_macros::dps_backend_db_test;

  use super::*;
  use crate::models::ROLE_PERMISSIONS;
  use crate::test_utils::create_test_role_model_with_conn;

  #[dps_backend_db_test]
  async fn test_update_role_success() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let role =
      create_test_role_model_with_conn(&mut main_conn, "test-role", &["can_view_user_self"], false)
        .await;
    let role_id = role.id;

    tokio::time::sleep(tokio::time::Duration::from_millis(5)).await;

    let request = UpdateRoleRequest {
      name: Some("updated-role".to_string()),
      permissions: Some(vec![
        "can_edit_user".to_string(),
        "can_delete_user".to_string(),
      ]),
    };

    let updated_role = UpdateRoleService::run(&mut main_conn, role_id, request)
      .await
      .unwrap();

    assert_eq!(updated_role.id, role_id);
    assert_eq!(updated_role.name, "updated-role");
    assert!(updated_role.updated_ts > role.updated_ts);
    assert_eq!(updated_role.created_ts, role.created_ts);
    let permissions = updated_role.permissions;
    assert_eq!(permissions.len(), 2);
    assert!(permissions.contains(&"can_edit_user".to_string()));
    assert!(permissions.contains(&"can_delete_user".to_string()));
  }

  #[dps_backend_db_test]
  async fn test_update_role_partial_update() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let role = create_test_role_model_with_conn(
      &mut main_conn,
      "test-role",
      &["can_view_user_self", "can_list_users"],
      false,
    )
    .await;
    let role_id = role.id;

    let request = UpdateRoleRequest {
      name: Some("partial-updated".to_string()),
      permissions: None,
    };

    let updated_role = UpdateRoleService::run(&mut main_conn, role_id, request)
      .await
      .unwrap();

    assert_eq!(updated_role.id, role_id);
    assert_eq!(updated_role.name, "partial-updated");
    let permissions = updated_role.permissions;
    assert_eq!(permissions.len(), 2);
    assert!(permissions.contains(&"can_view_user_self".to_string()));
    assert!(permissions.contains(&"can_list_users".to_string()));
  }

  #[dps_backend_db_test]
  async fn test_update_role_not_found() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let request = UpdateRoleRequest {
      name: Some("nonexistent".to_string()),
      permissions: None,
    };

    let result = UpdateRoleService::run(&mut main_conn, 999, request).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      RoleError::RoleNotFound(id) => assert_eq!(id, 999),
      _ => panic!("Expected RoleNotFound error"),
    }
  }

  #[dps_backend_db_test]
  async fn test_update_role_invalid_permission() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let role =
      create_test_role_model_with_conn(&mut main_conn, "test-role", &["can_view_user_self"], false)
        .await;
    let role_id = role.id;

    let request = UpdateRoleRequest {
      name: None,
      permissions: Some(vec!["invalid_permission".to_string()]),
    };

    let result = UpdateRoleService::run(&mut main_conn, role_id, request).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      RoleError::InvalidPermission(permission) => assert_eq!(permission, "invalid_permission"),
      _ => panic!("Expected InvalidPermission error"),
    }
  }

  #[dps_backend_db_test]
  async fn test_update_role_empty_permissions() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let role = create_test_role_model_with_conn(
      &mut main_conn,
      "empty-permissions-role",
      &["can_view_user_self"],
      false,
    )
    .await;
    let role_id = role.id;

    let request = UpdateRoleRequest {
      name: None,
      permissions: Some(vec![]),
    };

    let updated_role = UpdateRoleService::run(&mut main_conn, role_id, request)
      .await
      .unwrap();

    assert_eq!(updated_role.id, role_id);
    assert_eq!(updated_role.name, "empty-permissions-role");
    assert_eq!(updated_role.permissions.len(), 0);
  }

  #[dps_backend_db_test]
  async fn test_update_role_empty_request_keeps_values_and_bumps_timestamp() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let role = create_test_role_model_with_conn(
      &mut main_conn,
      "no-changes-role",
      &["can_view_user_self"],
      false,
    )
    .await;

    tokio::time::sleep(tokio::time::Duration::from_millis(5)).await;

    let updated_role = UpdateRoleService::run(
      &mut main_conn,
      role.id,
      UpdateRoleRequest {
        name: None,
        permissions: None,
      },
    )
    .await
    .unwrap();

    assert_eq!(updated_role.id, role.id);
    assert_eq!(updated_role.name, role.name);
    assert_eq!(updated_role.permissions, role.permissions);
    assert!(updated_role.updated_ts > role.updated_ts);
  }

  #[dps_backend_db_test]
  async fn test_update_role_all_valid_permissions() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let role = create_test_role_model_with_conn(
      &mut main_conn,
      "all-permissions-role",
      &["can_view_user_self"],
      false,
    )
    .await;
    let role_id = role.id;

    let all_permissions: Vec<String> = ROLE_PERMISSIONS
      .iter()
      .map(|&perm| perm.to_string())
      .collect();

    let request = UpdateRoleRequest {
      name: Some("all-permissions-updated".to_string()),
      permissions: Some(all_permissions.clone()),
    };

    let updated_role = UpdateRoleService::run(&mut main_conn, role_id, request)
      .await
      .unwrap();

    assert_eq!(updated_role.name, "all-permissions-updated");
    let permissions = updated_role.permissions;
    assert_eq!(permissions.len(), all_permissions.len());

    for permission in &all_permissions {
      assert!(
        permissions.contains(permission),
        "Missing permission: {permission}"
      );
    }
  }

  #[dps_backend_db_test(pool_size = 2)]
  async fn test_update_role_concurrent_modification() {
    let mut conn_a = main_pool.acquire().await.unwrap();
    let mut conn_b = main_pool.acquire().await.unwrap();

    let role = create_test_role_model_with_conn(
      &mut conn_a,
      "concurrent-role",
      &["can_view_user_self"],
      false,
    )
    .await;

    let mut tx = conn_a.begin().await.unwrap();
    let _ = Role::find(&mut *tx, role.id).await.unwrap().unwrap();

    let mut other = Role::find(&mut *conn_b, role.id).await.unwrap().unwrap();
    other.name = "other".to_string();
    other.save(&mut *conn_b).await.unwrap();

    let request = UpdateRoleRequest {
      name: Some("stale".to_string()),
      permissions: None,
    };
    let result = UpdateRoleService::run_in_tx(&mut tx, role.id, request).await;
    assert!(matches!(
      result,
      Err(RoleError::ConcurrentModification(id)) if id == role.id
    ));

    tx.rollback().await.unwrap();
  }
}
