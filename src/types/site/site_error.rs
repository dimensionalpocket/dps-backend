use crate::types::RoleError;
use std::fmt;

/// Custom error type for site operations
#[derive(Debug)]
pub enum SiteError {
  /// Slug is already in use
  SlugAlreadyExists(String),
  /// Site was modified concurrently before the save completed
  ConcurrentModification(i64),
  /// Database operation failed
  DatabaseError(sqlx::Error),
  /// Input validation failed
  Validation(Vec<average_record::ValidationError>),
  /// Site not found
  SiteNotFound(i64),
  /// Authentication failed
  AuthenticationError(String),
  /// Authorization failed
  AuthorizationError(String),
}

impl fmt::Display for SiteError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      SiteError::SlugAlreadyExists(slug) => {
        write!(f, "Slug '{slug}' is already in use")
      }
      SiteError::ConcurrentModification(id) => {
        write!(f, "Site with ID {id} was modified concurrently")
      }
      SiteError::DatabaseError(err) => write!(f, "Database error: {err}"),
      SiteError::Validation(_) => write!(f, "Validation failed"),
      SiteError::SiteNotFound(id) => write!(f, "Site with ID {id} not found"),
      SiteError::AuthenticationError(msg) => write!(f, "Authentication error: {msg}"),
      SiteError::AuthorizationError(msg) => write!(f, "Authorization error: {msg}"),
    }
  }
}

impl std::error::Error for SiteError {}

impl From<sqlx::Error> for SiteError {
  fn from(err: sqlx::Error) -> Self {
    SiteError::DatabaseError(err)
  }
}

impl From<average_record::Error> for SiteError {
  fn from(error: average_record::Error) -> Self {
    match error {
      average_record::Error::Sqlite(sqlx_error) => SiteError::DatabaseError(sqlx_error),
      average_record::Error::Validation(errors) => SiteError::Validation(errors),
      average_record::Error::Io(io_error) => SiteError::DatabaseError(sqlx::Error::Io(io_error)),
      average_record::Error::Record(message)
      | average_record::Error::Migration(message)
      | average_record::Error::Json(message) => {
        SiteError::DatabaseError(sqlx::Error::Protocol(message))
      }
    }
  }
}

impl From<RoleError> for SiteError {
  fn from(err: RoleError) -> Self {
    match err {
      RoleError::DatabaseError(db_err) => SiteError::DatabaseError(db_err),
      RoleError::AuthenticationError(msg) => SiteError::AuthenticationError(msg),
      RoleError::AuthorizationError(msg) => SiteError::AuthorizationError(msg),
      // Other RoleError variants shouldn't occur in site operations,
      // but we'll handle them as database errors for safety
      _ => SiteError::DatabaseError(sqlx::Error::Protocol(format!("Role error: {err}"))),
    }
  }
}
