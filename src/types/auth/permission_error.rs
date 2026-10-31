use crate::types::RoleError;
use std::fmt;

/// Error produced by the authorization services.
#[derive(Debug)]
pub enum PermissionError {
  /// Session is absent, its `sub` cannot be parsed, or the user row no longer exists.
  NotAuthenticated,
  /// Session is valid but the actor lacks every required permission.
  Forbidden,
  DatabaseError(sqlx::Error),
}

impl fmt::Display for PermissionError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      PermissionError::NotAuthenticated => write!(f, "Authentication required"),
      PermissionError::Forbidden => write!(f, "Forbidden"),
      PermissionError::DatabaseError(err) => write!(f, "Database error: {err}"),
    }
  }
}

impl std::error::Error for PermissionError {}

impl From<sqlx::Error> for PermissionError {
  fn from(err: sqlx::Error) -> Self {
    PermissionError::DatabaseError(err)
  }
}

impl From<RoleError> for PermissionError {
  fn from(err: RoleError) -> Self {
    match err {
      RoleError::DatabaseError(error) => PermissionError::DatabaseError(error),
      _ => PermissionError::Forbidden,
    }
  }
}
