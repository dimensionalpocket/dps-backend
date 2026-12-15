use average_record::{Model, ModelHooks};
use validator::{Validate, ValidationError};

#[derive(Debug, Model, Validate)]
#[model(table = "sites", timestamps = "epoch_millis")]
pub struct Site {
  pub id: i64,
  pub created_ts: i64,
  pub updated_ts: i64,

  #[validate(custom(function = "validate_site_slug"))]
  pub slug: String,

  pub subdomain: Option<String>,
  pub port: Option<i64>,
  pub protocol: String,
  pub metadata_json: Option<String>,
}

impl ModelHooks for Site {}

/// Field-level slug rules. `save()` / `save_within()` run this before any DML.
fn validate_site_slug(slug: &str) -> Result<(), ValidationError> {
  if slug.trim().is_empty() {
    return Err(ValidationError::new("slug_required"));
  }

  if slug.len() < 3 {
    return Err(ValidationError::new("slug_too_short"));
  }

  if slug.len() > 20 {
    return Err(ValidationError::new("slug_too_long"));
  }

  if !slug
    .chars()
    .next()
    .is_some_and(|character| character.is_ascii_alphabetic())
  {
    return Err(ValidationError::new("slug_must_start_with_letter"));
  }

  if !slug
    .chars()
    .last()
    .is_some_and(|character| character.is_ascii_alphanumeric())
  {
    return Err(ValidationError::new("slug_must_end_with_alphanumeric"));
  }

  if !slug
    .chars()
    .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
  {
    return Err(ValidationError::new("slug_invalid_characters"));
  }

  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  fn assert_slug_error(slug: &str, expected_code: &str) {
    let error = validate_site_slug(slug).unwrap_err();
    assert_eq!(error.code.to_string(), expected_code);
  }

  #[test]
  fn test_validate_slug_empty() {
    assert_slug_error("", "slug_required");
  }

  #[test]
  fn test_validate_slug_whitespace_only() {
    assert_slug_error("   ", "slug_required");
  }

  #[test]
  fn test_validate_slug_too_short() {
    assert_slug_error("ab", "slug_too_short");
  }

  #[test]
  fn test_validate_slug_too_long() {
    assert_slug_error(&"a".repeat(21), "slug_too_long");
  }

  #[test]
  fn test_validate_slug_invalid_start() {
    assert_slug_error("123example", "slug_must_start_with_letter");
  }

  #[test]
  fn test_validate_slug_invalid_end() {
    assert_slug_error("example-", "slug_must_end_with_alphanumeric");
  }

  #[test]
  fn test_validate_slug_invalid_characters() {
    assert_slug_error("test@example", "slug_invalid_characters");
  }

  #[test]
  fn test_validate_slug_valid_cases() {
    assert!(validate_site_slug("example").is_ok());
    assert!(validate_site_slug("test-site-123").is_ok());
    assert!(validate_site_slug("my_site").is_ok());
    assert!(validate_site_slug("abc").is_ok());
    assert!(validate_site_slug("z9x").is_ok());
  }
}
