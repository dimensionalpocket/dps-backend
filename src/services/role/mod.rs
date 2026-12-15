pub mod authorize_permission;
pub mod check_user_permission;
pub mod create_role;
pub mod delete_role;
pub mod get_all_roles;
pub mod get_role_by_id;
pub mod get_role_permissions;
pub mod set_default_role;
pub mod update_role;

pub use authorize_permission::AuthorizePermissionService;
pub use check_user_permission::CheckUserPermissionService;
pub use create_role::CreateRoleService;
pub use delete_role::DeleteRoleService;
pub use get_all_roles::GetAllRolesService;
pub use get_role_by_id::GetRoleByIdService;
pub use get_role_permissions::GetRolePermissionsService;
pub use set_default_role::SetDefaultRoleService;
pub use update_role::UpdateRoleService;

use crate::types::RoleError;

pub(crate) fn is_unique_violation(error: &sqlx::Error) -> bool {
  error
    .as_database_error()
    .and_then(|database_error| database_error.code())
    .is_some_and(|code| code == "1555" || code == "2067")
}

fn is_concurrent(error: &sqlx::Error) -> bool {
  error
    .as_database_error()
    .and_then(|database_error| database_error.code())
    .is_some_and(|code| code == "517")
}

pub(crate) fn map_role_error(error: average_record::Error, id: i64) -> RoleError {
  if let average_record::Error::Sqlite(sqlx_error) = &error {
    if is_concurrent(sqlx_error) {
      return RoleError::ConcurrentModification(id);
    }
  }

  RoleError::from(error)
}
