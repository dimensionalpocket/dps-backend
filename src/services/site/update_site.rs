use crate::models::Site;
use crate::types::http::UpdateSiteRequest;
use crate::types::SiteError;
use crate::utils::{normalize_optional_text, normalize_protocol};
use average_record::Model;
use sqlx::{Connection, Sqlite, SqliteConnection, Transaction};

use super::map_site_error;

pub struct UpdateSiteService;

impl UpdateSiteService {
  pub async fn run(
    main_conn: &mut SqliteConnection,
    id: i64,
    request: UpdateSiteRequest,
  ) -> Result<Site, SiteError> {
    let mut tx = main_conn.begin().await?;
    let site = Self::run_in_tx(&mut tx, id, request).await?;
    tx.commit().await?;
    Ok(site)
  }

  // Private so tests can arrange a concurrent writer between the read and the save.
  async fn run_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    id: i64,
    request: UpdateSiteRequest,
  ) -> Result<Site, SiteError> {
    let mut site = Site::find(&mut *tx, id)
      .await?
      .ok_or(SiteError::SiteNotFound(id))?;

    if let Some(slug) = &request.slug {
      let clash = Site::query()
        .where_eq("slug", slug.clone())?
        .first(&mut *tx)
        .await?;

      if clash.is_some_and(|other| other.id != id) {
        return Err(SiteError::SlugAlreadyExists(slug.clone()));
      }
    }

    if let Some(slug) = request.slug {
      site.slug = slug;
    }
    if let Some(subdomain) = request.subdomain {
      site.subdomain = subdomain.and_then(normalize_optional_text);
    }
    if let Some(port) = request.port {
      site.port = port;
    }
    if let Some(protocol) = request.protocol {
      site.protocol = normalize_protocol(Some(protocol));
    }
    if let Some(metadata_json) = request.metadata_json {
      site.metadata_json = metadata_json;
    }

    site
      .save_within(tx)
      .await
      .map_err(|error| map_site_error(error, id))?;

    Ok(site)
  }
}

#[cfg(test)]
mod tests {
  use dps_backend_test_macros::dps_backend_db_test;
  use std::time::{SystemTime, UNIX_EPOCH};

  use super::*;
  use crate::services::site::create_site::CreateSiteService;
  use crate::types::http::AddSiteRequest;

  fn update_request(
    slug: Option<String>,
    subdomain: Option<Option<String>>,
    port: Option<Option<i64>>,
    protocol: Option<String>,
    metadata_json: Option<Option<String>>,
  ) -> UpdateSiteRequest {
    UpdateSiteRequest {
      slug,
      subdomain,
      port,
      protocol,
      metadata_json,
    }
  }

  #[dps_backend_db_test]
  async fn test_update_site_success() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let create_request = AddSiteRequest {
      slug: "update-test".to_string(),
      subdomain: Some("www".to_string()),
      port: Some(443),
      protocol: None,
      metadata_json: Some(r#"{"test": true}"#.to_string()),
    };
    let site = CreateSiteService::run(&mut main_conn, create_request)
      .await
      .unwrap();

    tokio::time::sleep(tokio::time::Duration::from_millis(5)).await;

    let request = update_request(
      Some("updated-slug".to_string()),
      Some(None),
      Some(Some(8080)),
      Some("http".to_string()),
      Some(None),
    );

    let updated_site = UpdateSiteService::run(&mut main_conn, site.id, request)
      .await
      .unwrap();

    assert_eq!(updated_site.id, site.id);
    assert_eq!(updated_site.slug, "updated-slug");
    assert_eq!(updated_site.subdomain, None);
    assert_eq!(updated_site.port, Some(8080));
    assert_eq!(updated_site.protocol, "http");
    assert_eq!(updated_site.metadata_json, None);
    assert!(updated_site.updated_ts > site.updated_ts);
    assert_eq!(updated_site.created_ts, site.created_ts);

    let now_ms = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .unwrap()
      .as_millis() as i64;
    assert!((now_ms - updated_site.updated_ts).abs() < 1_000);
  }

  #[dps_backend_db_test]
  async fn test_update_site_normalizes_subdomain() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let create_request = AddSiteRequest {
      slug: "subdomain-test".to_string(),
      subdomain: Some("www".to_string()),
      port: None,
      protocol: None,
      metadata_json: None,
    };
    let site = CreateSiteService::run(&mut main_conn, create_request)
      .await
      .unwrap();

    let cleared = UpdateSiteService::run(
      &mut main_conn,
      site.id,
      update_request(None, Some(Some("   ".to_string())), None, None, None),
    )
    .await
    .unwrap();
    assert_eq!(cleared.subdomain, None);

    let trimmed = UpdateSiteService::run(
      &mut main_conn,
      site.id,
      update_request(None, Some(Some("  api  ".to_string())), None, None, None),
    )
    .await
    .unwrap();
    assert_eq!(trimmed.subdomain, Some("api".to_string()));

    let explicit_null = UpdateSiteService::run(
      &mut main_conn,
      site.id,
      update_request(None, Some(None), None, None, None),
    )
    .await
    .unwrap();
    assert_eq!(explicit_null.subdomain, None);
  }

  #[dps_backend_db_test]
  async fn test_update_site_slug_already_exists() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let data1 = AddSiteRequest {
      slug: "site1".to_string(),
      subdomain: None,
      port: None,
      protocol: None,
      metadata_json: None,
    };
    let data2 = AddSiteRequest {
      slug: "site2".to_string(),
      subdomain: None,
      port: None,
      protocol: None,
      metadata_json: None,
    };

    let site1 = CreateSiteService::run(&mut main_conn, data1).await.unwrap();
    CreateSiteService::run(&mut main_conn, data2).await.unwrap();

    let request = update_request(Some("site2".to_string()), None, None, None, None);

    let result = UpdateSiteService::run(&mut main_conn, site1.id, request).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      SiteError::SlugAlreadyExists(slug) => assert_eq!(slug, "site2"),
      _ => panic!("Expected SlugAlreadyExists error"),
    }
  }

  #[dps_backend_db_test]
  async fn test_update_site_not_found() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let request = update_request(None, None, None, None, None);

    let result = UpdateSiteService::run(&mut main_conn, 999, request).await;
    assert!(result.is_err());
    match result.unwrap_err() {
      SiteError::SiteNotFound(id) => assert_eq!(id, 999),
      _ => panic!("Expected SiteNotFound error"),
    }
  }

  #[dps_backend_db_test]
  async fn test_update_site_invalid_slug() {
    let mut main_conn = main_pool.acquire().await.unwrap();

    let create_request = AddSiteRequest {
      slug: "valid-site".to_string(),
      subdomain: None,
      port: None,
      protocol: None,
      metadata_json: None,
    };
    let site = CreateSiteService::run(&mut main_conn, create_request)
      .await
      .unwrap();

    let request = update_request(Some("ab".to_string()), None, None, None, None);

    let result = UpdateSiteService::run(&mut main_conn, site.id, request).await;
    match result.unwrap_err() {
      SiteError::Validation(errors) => {
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].column, "slug");
        assert_eq!(errors[0].code, "slug_too_short");
      }
      other => panic!("Expected Validation error, got {other:?}"),
    }
  }

  #[dps_backend_db_test(pool_size = 2)]
  async fn test_update_site_concurrent_modification() {
    let mut conn_a = main_pool.acquire().await.unwrap();
    let mut conn_b = main_pool.acquire().await.unwrap();

    let create_request = AddSiteRequest {
      slug: "concurrent-site".to_string(),
      subdomain: None,
      port: None,
      protocol: None,
      metadata_json: None,
    };
    let site = CreateSiteService::run(&mut conn_a, create_request)
      .await
      .unwrap();

    let mut tx = conn_a.begin().await.unwrap();
    let _ = Site::find(&mut *tx, site.id).await.unwrap().unwrap();

    let mut other = Site::find(&mut *conn_b, site.id).await.unwrap().unwrap();
    other.subdomain = Some("other".to_string());
    other.save(&mut *conn_b).await.unwrap();

    let request = update_request(None, Some(Some("stale".to_string())), None, None, None);
    let result = UpdateSiteService::run_in_tx(&mut tx, site.id, request).await;
    assert!(matches!(
      result,
      Err(SiteError::ConcurrentModification(id)) if id == site.id
    ));

    tx.rollback().await.unwrap();
  }
}
