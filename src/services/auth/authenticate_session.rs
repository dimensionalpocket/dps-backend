use crate::middleware::session::SessionContext;
use crate::models::user::User;
use crate::queries::users::GetUserByIdQuery;
use crate::types::PermissionError;
use crate::utils::session_context_sub_to_user_id;
use dps_config::DpsConfig;
use sqlx::SqliteConnection;

pub struct AuthenticateSessionService;

impl AuthenticateSessionService {
  /// Resolve the session context into the acting user.
  ///
  /// Returns `NotAuthenticated` when the session is missing, the `sub` cannot be
  /// parsed, or the user row no longer exists.
  pub async fn run(
    main_conn: &mut SqliteConnection,
    session_context: &SessionContext,
    config: &DpsConfig,
  ) -> Result<User, PermissionError> {
    let user_id = session_context_sub_to_user_id(session_context, config)
      .map_err(|_| PermissionError::NotAuthenticated)?;

    GetUserByIdQuery::run(main_conn, user_id)
      .await?
      .ok_or(PermissionError::NotAuthenticated)
  }
}

#[cfg(test)]
mod tests {
  use dps_backend_test_macros::dps_backend_db_test;

  use super::*;
  use crate::middleware::session::SessionContext;
  use crate::test_utils::{
    create_test_dps_config, create_test_role_with_databases, create_test_user_with_databases,
  };
  use dps_auth_session::DpsAuthSessionPayload;

  #[dps_backend_db_test]
  async fn test_authenticate_session_returns_matching_user() {
    let role_id = create_test_role_with_databases(&databases, "user", &[]).await;
    let user = create_test_user_with_databases(&databases, "testuser", role_id).await;

    let session_context = SessionContext::new(Some(DpsAuthSessionPayload {
      sub: user.id.to_string(),
      iat: 1000,
      exp: 2000,
    }));

    let mut main_conn = main_pool.acquire().await.unwrap();
    let result =
      AuthenticateSessionService::run(&mut main_conn, &session_context, &create_test_dps_config())
        .await;

    assert!(result.is_ok());
    let authenticated = result.unwrap();
    assert_eq!(authenticated.id, user.id);
    assert_eq!(authenticated.name, "testuser");
  }

  #[dps_backend_db_test]
  async fn test_authenticate_session_without_payload_is_not_authenticated() {
    let session_context = SessionContext::new(None);

    let mut main_conn = main_pool.acquire().await.unwrap();
    let result =
      AuthenticateSessionService::run(&mut main_conn, &session_context, &create_test_dps_config())
        .await;

    assert!(matches!(result, Err(PermissionError::NotAuthenticated)));
  }

  #[dps_backend_db_test]
  async fn test_authenticate_session_with_unparseable_sub_is_not_authenticated() {
    let session_context = SessionContext::new(Some(DpsAuthSessionPayload {
      sub: "not_a_number".to_string(),
      iat: 1000,
      exp: 2000,
    }));

    let mut main_conn = main_pool.acquire().await.unwrap();
    let result =
      AuthenticateSessionService::run(&mut main_conn, &session_context, &create_test_dps_config())
        .await;

    assert!(matches!(result, Err(PermissionError::NotAuthenticated)));
  }

  #[dps_backend_db_test]
  async fn test_authenticate_session_with_deleted_user_is_not_authenticated() {
    let session_context = SessionContext::new(Some(DpsAuthSessionPayload {
      sub: "999".to_string(),
      iat: 1000,
      exp: 2000,
    }));

    let mut main_conn = main_pool.acquire().await.unwrap();
    let result =
      AuthenticateSessionService::run(&mut main_conn, &session_context, &create_test_dps_config())
        .await;

    assert!(matches!(result, Err(PermissionError::NotAuthenticated)));
  }
}
