pub mod create_user;
pub mod delete_user;
pub mod get_user_by_id;
pub mod get_user_by_name;
pub mod update_user;
pub mod update_user_password;
pub mod validate_password_confirmation;
pub mod validate_user_name;
pub mod validate_user_password;

pub use create_user::CreateUserService;
pub use delete_user::DeleteUserService;
pub use get_user_by_id::GetUserByIdService;
pub use get_user_by_name::GetUserByNameService;
pub use update_user::UpdateUserService;
pub use update_user_password::UpdateUserPasswordService;
pub use validate_password_confirmation::ValidatePasswordConfirmationService;
pub use validate_user_name::ValidateUserNameService;
pub use validate_user_password::ValidateUserPasswordService;

use crate::types::UserError;

fn is_concurrent(error: &sqlx::Error) -> bool {
  error
    .as_database_error()
    .and_then(|database_error| database_error.code())
    .is_some_and(|code| code == "517")
}

pub(crate) fn map_user_error(error: average_record::Error, user_id: i64) -> UserError {
  if let average_record::Error::Sqlite(sqlx_error) = &error {
    if is_concurrent(sqlx_error) {
      return UserError::ConcurrentModification(user_id);
    }
  }

  UserError::from(error)
}
