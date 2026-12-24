/// Custom error type for role operations
#[derive(Debug)]
pub enum RoleError {
  /// Database operation failed
  DatabaseError(sqlx::Error),
  /// Authentication failed
  AuthenticationError(String),
  /// Authorization failed
  AuthorizationError(String),
  /// Role not found
  RoleNotFound(i64),
  /// Role name already exists
  RoleNameAlreadyExists(String),
  /// Role is in use and cannot be deleted
  RoleInUse(i64),
  /// Role was modified concurrently before the save completed
  ConcurrentModification(i64),
  /// Input validation failed
  ValidationError(String),
  /// Invalid permission string
  InvalidPermission(String),
  /// Model validation failed
  Validation(Vec<average_record::ValidationError>),
}

impl std::fmt::Display for RoleError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      RoleError::DatabaseError(err) => write!(f, "Database error: {err}"),
      RoleError::AuthenticationError(msg) => write!(f, "Authentication error: {msg}"),
      RoleError::AuthorizationError(msg) => write!(f, "Authorization error: {msg}"),
      RoleError::RoleNotFound(id) => write!(f, "Role not found: {id}"),
      RoleError::RoleNameAlreadyExists(name) => write!(f, "Role name already exists: {name}"),
      RoleError::RoleInUse(id) => write!(f, "Role is in use and cannot be deleted: {id}"),
      RoleError::ConcurrentModification(id) => {
        write!(f, "Role with ID {id} was modified concurrently")
      }
      RoleError::ValidationError(msg) => write!(f, "Validation error: {msg}"),
      RoleError::InvalidPermission(permission) => write!(f, "Invalid permission: {permission}"),
      RoleError::Validation(_) => write!(f, "Validation failed"),
    }
  }
}

impl std::error::Error for RoleError {}

impl From<sqlx::Error> for RoleError {
  fn from(err: sqlx::Error) -> Self {
    RoleError::DatabaseError(err)
  }
}

impl From<average_record::Error> for RoleError {
  fn from(error: average_record::Error) -> Self {
    match error {
      average_record::Error::Sqlite(sqlx_error) => RoleError::DatabaseError(sqlx_error),
      average_record::Error::Validation(errors) => RoleError::Validation(errors),
      average_record::Error::Io(io_error) => RoleError::DatabaseError(sqlx::Error::Io(io_error)),
      average_record::Error::Record(message)
      | average_record::Error::Migration(message)
      | average_record::Error::Json(message) => {
        RoleError::DatabaseError(sqlx::Error::Protocol(message))
      }
    }
  }
}
