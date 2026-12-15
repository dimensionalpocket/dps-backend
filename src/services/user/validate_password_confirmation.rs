use crate::types::UserError;

pub struct ValidatePasswordConfirmationService;

impl ValidatePasswordConfirmationService {
  /// Collapse `password` / `password_confirmation` into the password to hash.
  ///
  /// Returns `None` when neither is supplied (password unchanged).
  pub fn run(
    password: Option<&str>,
    password_confirmation: Option<&str>,
  ) -> Result<Option<String>, UserError> {
    match (password, password_confirmation) {
      (None, None) => Ok(None),
      (Some(password), Some(confirmation)) if password == confirmation => {
        Ok(Some(password.to_string()))
      }
      (Some(_), None) | (None, Some(_)) => Err(UserError::ValidationError(
        "Password and password confirmation must both be provided".to_string(),
      )),
      (Some(_), Some(_)) => Err(UserError::ValidationError(
        "Password and password confirmation do not match".to_string(),
      )),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn test_both_absent_returns_none() {
    let result = ValidatePasswordConfirmationService::run(None, None);

    assert!(result.is_ok());
    assert_eq!(result.unwrap(), None);
  }

  #[test]
  fn test_matching_password_returns_password() {
    let result = ValidatePasswordConfirmationService::run(Some("secret123"), Some("secret123"));

    assert!(result.is_ok());
    assert_eq!(result.unwrap(), Some("secret123".to_string()));
  }

  #[test]
  fn test_password_only_is_rejected() {
    let result = ValidatePasswordConfirmationService::run(Some("secret123"), None);

    match result {
      Err(UserError::ValidationError(msg)) => assert!(msg.contains("must both be provided")),
      _ => panic!("Expected ValidationError"),
    }
  }

  #[test]
  fn test_confirmation_only_is_rejected() {
    let result = ValidatePasswordConfirmationService::run(None, Some("secret123"));

    match result {
      Err(UserError::ValidationError(msg)) => assert!(msg.contains("must both be provided")),
      _ => panic!("Expected ValidationError"),
    }
  }

  #[test]
  fn test_mismatched_password_is_rejected() {
    let result = ValidatePasswordConfirmationService::run(Some("secret123"), Some("other123"));

    match result {
      Err(UserError::ValidationError(msg)) => assert!(msg.contains("do not match")),
      _ => panic!("Expected ValidationError"),
    }
  }
}
