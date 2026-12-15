use super::normalize_optional_text;

/// Normalizes an optional protocol value, trimming whitespace and defaulting
/// absent or empty values to `"https"`.
pub fn normalize_protocol(protocol: Option<String>) -> String {
  protocol
    .and_then(normalize_optional_text)
    .unwrap_or_else(|| "https".to_string())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn test_normalize_protocol_defaults_to_https() {
    assert_eq!(normalize_protocol(None), "https");
    assert_eq!(normalize_protocol(Some(String::new())), "https");
    assert_eq!(normalize_protocol(Some("   ".to_string())), "https");
  }

  #[test]
  fn test_normalize_protocol_trims_value() {
    assert_eq!(normalize_protocol(Some(" http ".to_string())), "http");
  }
}
