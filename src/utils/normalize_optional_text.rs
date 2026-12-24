/// Normalizes nullable text by trimming whitespace and mapping empty values
/// to `None`.
pub fn normalize_optional_text(value: String) -> Option<String> {
  let value = value.trim();

  if value.is_empty() {
    None
  } else {
    Some(value.to_string())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn test_normalize_optional_text_empty_returns_none() {
    assert_eq!(normalize_optional_text(String::new()), None);
  }

  #[test]
  fn test_normalize_optional_text_whitespace_returns_none() {
    assert_eq!(normalize_optional_text("   ".to_string()), None);
  }

  #[test]
  fn test_normalize_optional_text_trims_value() {
    assert_eq!(
      normalize_optional_text("  www  ".to_string()),
      Some("www".to_string())
    );
  }
}
