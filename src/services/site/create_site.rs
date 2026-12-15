use crate::models::Site;
use crate::types::http::AddSiteRequest;
use crate::types::SiteError;
use crate::utils::{normalize_optional_text, normalize_protocol};
use average_record::Model;
use sqlx::SqliteConnection;

use super::{is_unique_violation, map_site_error};

pub struct CreateSiteService;

impl CreateSiteService {
  pub async fn run(
    main_conn: &mut SqliteConnection,
    request: AddSiteRequest,
  ) -> Result<Site, SiteError> {
    let slug = request.slug.clone();

    let mut site = Site {
      id: 0,
      created_ts: 0,
      updated_ts: 0,
      slug: request.slug,
      subdomain: request.subdomain.and_then(normalize_optional_text),
      port: request.port,
      protocol: normalize_protocol(request.protocol),
      metadata_json: request.metadata_json,
    };

    site.save(main_conn).await.map_err(|error| {
      if let average_record::Error::Sqlite(sqlx_error) = &error {
        if is_unique_violation(sqlx_error) {
          return SiteError::SlugAlreadyExists(slug);
        }
      }

      map_site_error(error, 0)
    })?;

    Ok(site)
  }
}

#[cfg(test)]
mod tests {
  use dps_backend_test_macros::dps_backend_db_test;
  use std::time::{SystemTime, UNIX_EPOCH};

  use super::*;

  #[dps_backend_db_test]
  async fn test_create_site_success() {
    let mut main_conn = main_pool.acquire().await.unwrap();
    let request = AddSiteRequest {
      slug: "example".to_string(),
      subdomain: Some("  www  ".to_string()),
      port: Some(443),
      protocol: None,
      metadata_json: Some(r#"{"a":1}"#.to_string()),
    };

    let site = CreateSiteService::run(&mut main_conn, request)
      .await
      .unwrap();

    assert_eq!(site.slug, "example");
    assert_eq!(site.protocol, "https");
    assert_eq!(site.subdomain, Some("www".to_string()));
    assert_eq!(site.port, Some(443));
    assert_eq!(site.metadata_json, Some(r#"{"a":1}"#.to_string()));
    assert!(site.created_ts > 0);
    assert_eq!(site.created_ts, site.updated_ts);

    let now_ms = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .unwrap()
      .as_millis() as i64;
    assert!((now_ms - site.created_ts).abs() < 1_000);
  }

  #[dps_backend_db_test]
  async fn test_create_site_normalizes_blank_subdomain_to_none() {
    let mut main_conn = main_pool.acquire().await.unwrap();
    let request = AddSiteRequest {
      slug: "blank-subdomain".to_string(),
      subdomain: Some("   ".to_string()),
      port: None,
      protocol: Some("   ".to_string()),
      metadata_json: None,
    };

    let site = CreateSiteService::run(&mut main_conn, request)
      .await
      .unwrap();

    assert_eq!(site.subdomain, None);
    assert_eq!(site.protocol, "https");
  }

  #[dps_backend_db_test]
  async fn test_create_site_slug_already_exists() {
    let mut main_conn = main_pool.acquire().await.unwrap();
    let data1 = AddSiteRequest {
      slug: "duplicate".to_string(),
      subdomain: None,
      port: None,
      protocol: None,
      metadata_json: None,
    };

    CreateSiteService::run(&mut main_conn, data1).await.unwrap();

    let data2 = AddSiteRequest {
      slug: "duplicate".to_string(),
      subdomain: Some("www".to_string()),
      port: Some(80),
      protocol: Some("http".to_string()),
      metadata_json: None,
    };

    let result = CreateSiteService::run(&mut main_conn, data2).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      SiteError::SlugAlreadyExists(slug) => assert_eq!(slug, "duplicate"),
      _ => panic!("Expected SlugAlreadyExists error"),
    }
  }

  #[dps_backend_db_test]
  async fn test_create_site_invalid_slug() {
    let mut main_conn = main_pool.acquire().await.unwrap();
    let request = AddSiteRequest {
      slug: "ab".to_string(),
      subdomain: None,
      port: None,
      protocol: None,
      metadata_json: None,
    };

    let result = CreateSiteService::run(&mut main_conn, request).await;
    match result.unwrap_err() {
      SiteError::Validation(errors) => {
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].column, "slug");
        assert_eq!(errors[0].code, "slug_too_short");
      }
      other => panic!("Expected Validation error, got {other:?}"),
    }
  }
}
