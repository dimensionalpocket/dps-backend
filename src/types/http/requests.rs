use serde::{Deserialize, Deserializer};

fn deserialize_double_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
  D: Deserializer<'de>,
  T: Deserialize<'de>,
{
  Option::<T>::deserialize(deserializer).map(Some)
}

/// Request body for `POST /auth/register`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterRequest {
  pub username: String,
  pub password: String,
  pub password_confirmation: String,
}

/// Request body for `POST /auth/login`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginRequest {
  pub username: String,
  pub password: String,
}

/// Request body for `PATCH /auth/password`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangePasswordRequest {
  pub current_password: String,
  pub new_password: String,
  pub new_password_confirmation: String,
}

/// Request body for `POST /sites`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddSiteRequest {
  pub slug: String,
  pub subdomain: Option<String>,
  pub port: Option<i64>,
  pub protocol: Option<String>,
  pub metadata_json: Option<String>,
}

/// Request body for `PATCH /sites/{id}`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSiteRequest {
  pub slug: Option<String>,
  #[serde(default, deserialize_with = "deserialize_double_option")]
  pub subdomain: Option<Option<String>>,
  #[serde(default, deserialize_with = "deserialize_double_option")]
  pub port: Option<Option<i64>>,
  pub protocol: Option<String>,
  #[serde(default, deserialize_with = "deserialize_double_option")]
  pub metadata_json: Option<Option<String>>,
}

/// Request body for `PATCH /users/{id}`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateUserRequest {
  pub name: Option<String>,
  pub role_id: Option<i64>,
  pub password: Option<String>,
  pub password_confirmation: Option<String>,
  pub metadata_json: Option<String>,
}

/// Request body for `POST /roles`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddRoleRequest {
  pub name: String,
  pub permissions: Vec<String>,
}

/// Request body for `PATCH /roles/{id}`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRoleRequest {
  pub name: Option<String>,
  pub permissions: Option<Vec<String>>,
}

#[cfg(test)]
mod tests {
  use super::UpdateSiteRequest;

  #[test]
  fn test_update_site_request_distinguishes_absent_and_null_nullable_fields() {
    let absent: UpdateSiteRequest = serde_json::from_str(r#"{"slug":"site"}"#).unwrap();
    assert_eq!(absent.subdomain, None);
    assert_eq!(absent.port, None);
    assert_eq!(absent.metadata_json, None);

    let null: UpdateSiteRequest =
      serde_json::from_str(r#"{"subdomain":null,"port":null,"metadataJson":null}"#).unwrap();
    assert_eq!(null.subdomain, Some(None));
    assert_eq!(null.port, Some(None));
    assert_eq!(null.metadata_json, Some(None));

    let value: UpdateSiteRequest =
      serde_json::from_str(r#"{"subdomain":"www","port":8080,"metadataJson":"{\"a\":1}"}"#)
        .unwrap();
    assert_eq!(value.subdomain, Some(Some("www".to_string())));
    assert_eq!(value.port, Some(Some(8080)));
    assert_eq!(value.metadata_json, Some(Some(r#"{"a":1}"#.to_string())));
  }
}
