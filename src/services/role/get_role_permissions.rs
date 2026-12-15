use crate::models::role::ROLE_PERMISSIONS;
use crate::models::user::User;
use crate::services::CheckUserPermissionService;
use crate::types::RoleError;
use sqlx::SqliteConnection;

pub struct GetRolePermissionsService;

impl GetRolePermissionsService {
  /// List assignable role permissions, hiding `is_admin` from actors who may not grant it.
  pub async fn run(
    main_conn: &mut SqliteConnection,
    actor: &User,
  ) -> Result<Vec<String>, RoleError> {
    let can_manage_admin =
      CheckUserPermissionService::run(&mut *main_conn, actor, "can_manage_admin_role_permission")
        .await?;

    let permissions = ROLE_PERMISSIONS
      .iter()
      .filter(|&&permission| can_manage_admin || permission != "is_admin")
      .map(|permission| permission.to_string())
      .collect();

    Ok(permissions)
  }
}

#[cfg(test)]
mod tests {
  use dps_backend_test_macros::dps_backend_db_test;

  use super::*;
  use crate::test_utils::{create_test_role_with_databases, create_test_user_with_databases};

  #[dps_backend_db_test]
  async fn test_permissions_include_admin_for_permitted_actor() {
    let role_id = create_test_role_with_databases(
      &databases,
      "admin_manager",
      &["can_manage_admin_role_permission"],
    )
    .await;
    let actor = create_test_user_with_databases(&databases, "admin_manager", role_id).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let permissions = GetRolePermissionsService::run(&mut main_conn, &actor)
      .await
      .unwrap();

    assert!(permissions.contains(&"is_admin".to_string()));
    assert_eq!(permissions.len(), ROLE_PERMISSIONS.len());
  }

  #[dps_backend_db_test]
  async fn test_permissions_hide_admin_without_permission() {
    let role_id = create_test_role_with_databases(&databases, "role_manager", &[]).await;
    let actor = create_test_user_with_databases(&databases, "role_manager", role_id).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let permissions = GetRolePermissionsService::run(&mut main_conn, &actor)
      .await
      .unwrap();

    assert!(!permissions.contains(&"is_admin".to_string()));
    assert_eq!(permissions.len(), ROLE_PERMISSIONS.len() - 1);
  }

  #[dps_backend_db_test]
  async fn test_permissions_preserve_role_permissions_order() {
    let role_id = create_test_role_with_databases(
      &databases,
      "admin_manager",
      &["can_manage_admin_role_permission"],
    )
    .await;
    let actor = create_test_user_with_databases(&databases, "admin_manager", role_id).await;

    let mut main_conn = main_pool.acquire().await.unwrap();
    let permissions = GetRolePermissionsService::run(&mut main_conn, &actor)
      .await
      .unwrap();

    let expected: Vec<String> = ROLE_PERMISSIONS
      .iter()
      .map(|permission| permission.to_string())
      .collect();
    assert_eq!(permissions, expected);
  }
}
