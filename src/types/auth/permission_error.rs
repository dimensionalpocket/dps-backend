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

impl From<average_record::Error> for PermissionError {
  fn from(error: average_record::Error) -> Self {
    match error {
      average_record::Error::Sqlite(sqlx_error) => PermissionError::DatabaseError(sqlx_error),
      average_record::Error::Io(io_error) => {
        PermissionError::DatabaseError(sqlx::Error::Io(io_error))
      }
      average_record::Error::Validation(_)
      | average_record::Error::Record(_)
      | average_record::Error::Migration(_)
      | average_record::Error::Json(_) => {
        PermissionError::DatabaseError(sqlx::Error::Protocol(error.to_string()))
      }
    }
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
