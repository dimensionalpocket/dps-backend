pub mod create_site;
pub mod update_site;

pub use create_site::CreateSiteService;
pub use update_site::UpdateSiteService;

use crate::types::SiteError;

pub(crate) fn is_unique_violation(error: &sqlx::Error) -> bool {
  error
    .as_database_error()
    .and_then(|database_error| database_error.code())
    .is_some_and(|code| code == "1555" || code == "2067")
}

fn is_concurrent(error: &sqlx::Error) -> bool {
  error
    .as_database_error()
    .and_then(|database_error| database_error.code())
    .is_some_and(|code| code == "517")
}

pub(crate) fn map_site_error(error: average_record::Error, id: i64) -> SiteError {
  if let average_record::Error::Sqlite(sqlx_error) = &error {
    if is_concurrent(sqlx_error) {
      return SiteError::ConcurrentModification(id);
    }
  }

  SiteError::from(error)
}
