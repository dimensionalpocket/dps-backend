use axum::{
  body::{Body, Bytes},
  http::{Request, StatusCode},
  response::Response,
  Router,
};
use dps_backend::test_utils;
use tower::ServiceExt;

async fn create_app() -> Router {
  test_utils::create_test_app().await
}

async fn send(app: &Router, method: &str, uri: &str, json_body: Option<&str>) -> Response<Body> {
  let mut builder = Request::builder().method(method).uri(uri);
  let body = match json_body {
    Some(payload) => {
      builder = builder.header("content-type", "application/json");
      Body::from(payload.to_string())
    }
    None => Body::empty(),
  };
  app
    .clone()
    .oneshot(builder.body(body).unwrap())
    .await
    .unwrap()
}

async fn body_bytes(response: Response<Body>) -> Bytes {
  axum::body::to_bytes(response.into_body(), usize::MAX)
    .await
    .unwrap()
}

async fn session_cookie(app: &Router, username: &str, password: &str) -> String {
  let body = serde_json::json!({ "username": username, "password": password });
  let response = app
    .clone()
    .oneshot(
      Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap(),
    )
    .await
    .unwrap();

  assert_eq!(
    response.status(),
    StatusCode::OK,
    "login failed for {username}"
  );

  let set_cookie = response
    .headers()
    .get("set-cookie")
    .expect("login response missing set-cookie")
    .to_str()
    .unwrap();

  set_cookie.split(';').next().unwrap().to_string()
}

async fn send_with_cookie(
  app: &Router,
  method: &str,
  uri: &str,
  json_body: Option<&str>,
  cookie: &str,
) -> Response<Body> {
  let mut builder = Request::builder()
    .method(method)
    .uri(uri)
    .header("cookie", cookie);
  let body = match json_body {
    Some(payload) => {
      builder = builder.header("content-type", "application/json");
      Body::from(payload.to_string())
    }
    None => Body::empty(),
  };
  app
    .clone()
    .oneshot(builder.body(body).unwrap())
    .await
    .unwrap()
}

#[tokio::test]
async fn test_all_routes_are_mounted() {
  let app = create_app().await;

  let empty_json = Some("{}");
  let cases: &[(&str, &str, Option<&str>)] = &[
    ("GET", "/api/server-timestamp", None),
    ("POST", "/api/auth/register", empty_json),
    ("POST", "/api/auth/login", empty_json),
    ("POST", "/api/auth/logout", None),
    ("PATCH", "/api/auth/password", empty_json),
    ("GET", "/api/auth/me", None),
    ("GET", "/api/sites", None),
    ("GET", "/api/sites/1", None),
    ("POST", "/api/sites", empty_json),
    ("PATCH", "/api/sites/1", empty_json),
    ("DELETE", "/api/sites/1", None),
    ("GET", "/api/users", None),
    ("GET", "/api/users/1", None),
    ("PATCH", "/api/users/1", empty_json),
    ("DELETE", "/api/users/1", None),
    ("GET", "/api/roles", None),
    ("GET", "/api/roles/1", None),
    ("GET", "/api/role-permissions", None),
    ("POST", "/api/roles", empty_json),
    ("PATCH", "/api/roles/1", empty_json),
    ("POST", "/api/roles/1/default", None),
    ("DELETE", "/api/roles/1", None),
  ];

  for (method, uri, body) in cases {
    let response = send(&app, method, uri, *body).await;
    let status = response.status();
    let bytes = body_bytes(response).await;

    assert_ne!(
      status,
      StatusCode::METHOD_NOT_ALLOWED,
      "{method} {uri} returned 405"
    );
    let is_fallback = status == StatusCode::NOT_FOUND && &bytes[..] == b"NOT FOUND";
    assert!(!is_fallback, "{method} {uri} is not mounted");
  }
}

#[tokio::test]
async fn test_json_content_type_contract() {
  let app = create_app().await;

  let response = send(&app, "GET", "/api/server-timestamp", None).await;
  assert_eq!(response.status(), StatusCode::OK);
  assert_eq!(
    response
      .headers()
      .get("content-type")
      .unwrap()
      .to_str()
      .unwrap(),
    "application/json"
  );

  let response = send(&app, "POST", "/api/auth/logout", None).await;
  assert_eq!(response.status(), StatusCode::OK);
  assert_eq!(
    response
      .headers()
      .get("content-type")
      .unwrap()
      .to_str()
      .unwrap(),
    "application/json"
  );
}

#[tokio::test]
async fn test_wrong_method_returns_405() {
  let app = create_app().await;

  let response = send(&app, "GET", "/api/auth/logout", None).await;
  assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn test_unmounted_route_returns_fallback() {
  let app = create_app().await;

  let response = send(&app, "GET", "/api/does-not-exist", None).await;
  assert_eq!(response.status(), StatusCode::NOT_FOUND);
  assert_eq!(&body_bytes(response).await[..], b"NOT FOUND");
}

#[tokio::test]
async fn test_pages_render_html_with_data_page_and_component() {
  let app = create_app().await;

  let cases = [
    ("/", "Home"),
    ("/login", "Auth/Login"),
    ("/register", "Auth/Register"),
    ("/login-success", "Auth/LoginSuccess"),
    ("/password-change", "Auth/PasswordChange"),
    ("/admin", "Admin/Home"),
    ("/admin/users", "Admin/Users"),
    ("/admin/sites", "Admin/Sites"),
    ("/admin/sites/new", "Admin/SitesNew"),
  ];

  for (uri, component) in cases {
    let response = send(&app, "GET", uri, None).await;
    assert_eq!(response.status(), StatusCode::OK, "GET {uri}");
    let body = String::from_utf8(body_bytes(response).await.to_vec()).unwrap();
    assert!(
      body.contains("data-page=\"app\""),
      "GET {uri} missing data-page"
    );
    assert!(
      body.contains(component),
      "GET {uri} missing component {component}"
    );
  }
}

#[tokio::test]
async fn test_login_inertia_json_response() {
  let app = create_app().await;

  let response = app
    .oneshot(
      Request::builder()
        .uri("/login")
        .header("X-Inertia", "true")
        .header("X-Inertia-Version", "dev")
        .body(Body::empty())
        .unwrap(),
    )
    .await
    .unwrap();

  assert_eq!(response.status(), StatusCode::OK);
  assert_eq!(
    response
      .headers()
      .get("content-type")
      .unwrap()
      .to_str()
      .unwrap(),
    "application/json"
  );
  assert!(String::from_utf8(body_bytes(response).await.to_vec())
    .unwrap()
    .contains("\"component\":\"Auth/Login\""));
}

#[tokio::test]
async fn test_admin_sites_edit_passes_id_prop() {
  let app = create_app().await;

  let response = send(&app, "GET", "/admin/sites/7/edit", None).await;
  assert_eq!(response.status(), StatusCode::OK);
  let body = String::from_utf8(body_bytes(response).await.to_vec()).unwrap();
  assert!(body.contains("Admin/SitesEdit"));
  assert!(body.contains("\"id\":7"));
}

#[tokio::test]
async fn test_not_found_api_path_keeps_plain_text() {
  let app = create_app().await;

  let response = send(&app, "GET", "/api/does-not-exist", None).await;
  assert_eq!(response.status(), StatusCode::NOT_FOUND);
  assert_eq!(
    String::from_utf8(body_bytes(response).await.to_vec()).unwrap(),
    "NOT FOUND"
  );
}

#[tokio::test]
async fn test_not_found_non_api_path_renders_error_page() {
  let app = create_app().await;

  let response = send(&app, "GET", "/does-not-exist", None).await;
  assert_eq!(response.status(), StatusCode::NOT_FOUND);
  assert!(String::from_utf8(body_bytes(response).await.to_vec())
    .unwrap()
    .contains("Error"));
}

#[tokio::test]
async fn test_users_routes_require_permission() {
  let app = create_app().await;

  let response = send(&app, "GET", "/api/users", None).await;
  assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

  test_utils::create_test_user_via_api(&app, "no_permission_user", "password123").await;
  let user_cookie = session_cookie(&app, "no_permission_user", "password123").await;
  let response = send_with_cookie(&app, "GET", "/api/users", None, &user_cookie).await;
  assert_eq!(response.status(), StatusCode::FORBIDDEN);

  let admin_cookie = session_cookie(&app, "admin", "Ch4nG3M3!").await;
  let response = send_with_cookie(&app, "GET", "/api/users", None, &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_roles_routes_require_permission() {
  let app = create_app().await;

  let response = send(&app, "GET", "/api/roles", None).await;
  assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

  test_utils::create_test_user_via_api(&app, "no_permission_user", "password123").await;
  let user_cookie = session_cookie(&app, "no_permission_user", "password123").await;
  let response = send_with_cookie(&app, "GET", "/api/roles", None, &user_cookie).await;
  assert_eq!(response.status(), StatusCode::FORBIDDEN);

  let admin_cookie = session_cookie(&app, "admin", "Ch4nG3M3!").await;
  let response = send_with_cookie(&app, "GET", "/api/roles", None, &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::OK);

  let response = send(&app, "GET", "/api/role-permissions", None).await;
  assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

  let response = send_with_cookie(&app, "GET", "/api/role-permissions", None, &user_cookie).await;
  assert_eq!(response.status(), StatusCode::FORBIDDEN);

  let response = send_with_cookie(&app, "GET", "/api/role-permissions", None, &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_sites_routes_require_permission() {
  let app = create_app().await;

  // `GET /sites` stays public.
  let response = send(&app, "GET", "/api/sites", None).await;
  assert_eq!(response.status(), StatusCode::OK);

  let site_body = Some(r#"{"slug":"authz-site"}"#);

  let response = send(&app, "POST", "/api/sites", site_body).await;
  assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

  test_utils::create_test_user_via_api(&app, "no_permission_user", "password123").await;
  let user_cookie = session_cookie(&app, "no_permission_user", "password123").await;
  let response = send_with_cookie(&app, "POST", "/api/sites", site_body, &user_cookie).await;
  assert_eq!(response.status(), StatusCode::FORBIDDEN);

  let admin_cookie = session_cookie(&app, "admin", "Ch4nG3M3!").await;
  let response = send_with_cookie(&app, "POST", "/api/sites", site_body, &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::CREATED);

  let created: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  let site_id = created["id"].as_i64().unwrap();
  let site_uri = format!("/api/sites/{site_id}");

  let response = send(&app, "GET", &site_uri, None).await;
  assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

  let response = send_with_cookie(&app, "GET", &site_uri, None, &user_cookie).await;
  assert_eq!(response.status(), StatusCode::FORBIDDEN);

  let response = send_with_cookie(&app, "GET", &site_uri, None, &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_site_protocol_normalization_and_port_clearing() {
  let app = create_app().await;
  let admin_cookie = session_cookie(&app, "admin", "Ch4nG3M3!").await;

  let response = send_with_cookie(
    &app,
    "POST",
    "/api/sites",
    Some(r#"{"slug":"normalize-site","port":8080,"protocol":"  http  "}"#),
    &admin_cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::CREATED);
  let created: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  assert_eq!(created["protocol"], "http");
  assert_eq!(created["port"].as_i64(), Some(8080));
  let site_id = created["id"].as_i64().unwrap();
  let site_uri = format!("/api/sites/{site_id}");

  let response = send_with_cookie(
    &app,
    "PATCH",
    &site_uri,
    Some(r#"{"slug":"normalize-site-2"}"#),
    &admin_cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::OK);
  let updated: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  assert_eq!(updated["port"].as_i64(), Some(8080));
  assert!(updated["subdomain"].is_null());

  let response = send_with_cookie(
    &app,
    "PATCH",
    &site_uri,
    Some(r#"{"port":null,"protocol":"   "}"#),
    &admin_cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::OK);
  let cleared: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  assert!(cleared["port"].is_null());
  assert_eq!(cleared["protocol"], "https");

  let response = send_with_cookie(
    &app,
    "PATCH",
    &site_uri,
    Some(r#"{"subdomain":"  www  "}"#),
    &admin_cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::OK);
  let trimmed: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  assert_eq!(trimmed["subdomain"], "www");

  let response = send_with_cookie(
    &app,
    "PATCH",
    &site_uri,
    Some(r#"{"subdomain":""}"#),
    &admin_cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::OK);
  let cleared_subdomain: serde_json::Value =
    serde_json::from_slice(&body_bytes(response).await).unwrap();
  assert!(cleared_subdomain["subdomain"].is_null());

  let response = send_with_cookie(
    &app,
    "POST",
    "/api/sites",
    Some(r#"{"slug":"blank-protocol","port":null,"protocol":"   "}"#),
    &admin_cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::CREATED);
  let blank: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  assert!(blank["port"].is_null());
  assert_eq!(blank["protocol"], "https");
}

#[tokio::test]
async fn test_get_sites_returns_sites_ordered_by_id() {
  let app = create_app().await;
  let admin_cookie = session_cookie(&app, "admin", "Ch4nG3M3!").await;

  for slug in ["zeta-site", "alpha-site"] {
    let body = format!(r#"{{"slug":"{slug}"}}"#);
    let response = send_with_cookie(
      &app,
      "POST",
      "/api/sites",
      Some(body.as_str()),
      &admin_cookie,
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
  }

  let response = send(&app, "GET", "/api/sites", None).await;
  assert_eq!(response.status(), StatusCode::OK);
  let sites: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  let sites = sites.as_array().unwrap();
  assert_eq!(sites.len(), 2);
  assert_eq!(sites[0]["slug"], "zeta-site");
  assert_eq!(sites[1]["slug"], "alpha-site");
  assert!(sites[0]["id"].as_i64().unwrap() < sites[1]["id"].as_i64().unwrap());
}

#[tokio::test]
async fn test_delete_site_returns_deleted_site_and_removes_it() {
  let app = create_app().await;
  let admin_cookie = session_cookie(&app, "admin", "Ch4nG3M3!").await;

  let response = send_with_cookie(
    &app,
    "POST",
    "/api/sites",
    Some(
      r#"{"slug":"delete-test","subdomain":"www","port":443,"protocol":"https","metadataJson":"{\"test\":true}"}"#,
    ),
    &admin_cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::CREATED);
  let created: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  let site_id = created["id"].as_i64().unwrap();
  let site_uri = format!("/api/sites/{site_id}");

  let response = send_with_cookie(&app, "DELETE", &site_uri, None, &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::OK);
  let deleted: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  assert_eq!(deleted, created);

  let response = send(&app, "GET", "/api/sites", None).await;
  assert_eq!(response.status(), StatusCode::OK);
  let sites: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  assert_eq!(sites.as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn test_delete_site_not_found() {
  let app = create_app().await;
  let admin_cookie = session_cookie(&app, "admin", "Ch4nG3M3!").await;

  let response = send_with_cookie(&app, "DELETE", "/api/sites/999", None, &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_site_validation_errors_return_bad_request() {
  let app = create_app().await;
  let admin_cookie = session_cookie(&app, "admin", "Ch4nG3M3!").await;

  let response = send_with_cookie(
    &app,
    "POST",
    "/api/sites",
    Some(r#"{"slug":"ab"}"#),
    &admin_cookie,
  )
  .await;

  assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_missing_resources_return_not_found_after_authorization() {
  let app = create_app().await;
  let admin_cookie = session_cookie(&app, "admin", "Ch4nG3M3!").await;

  for uri in ["/api/users/999", "/api/roles/999", "/api/sites/999"] {
    let response = send_with_cookie(&app, "GET", uri, None, &admin_cookie).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND, "GET {uri}");
  }
}

#[tokio::test]
async fn test_self_deletion_returns_conflict() {
  let app = create_app().await;
  let admin_cookie = session_cookie(&app, "admin", "Ch4nG3M3!").await;

  let response = send_with_cookie(&app, "GET", "/api/auth/me", None, &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::OK);
  let me: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  let admin_id = me["user"]["id"].as_i64().unwrap();

  let response = send_with_cookie(
    &app,
    "DELETE",
    &format!("/api/users/{admin_id}"),
    None,
    &admin_cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::CONFLICT);
}

#[tokio::test]
async fn test_password_change_requires_session() {
  let app = create_app().await;

  let body = serde_json::json!({
    "currentPassword": "password123",
    "newPassword": "newpassword123",
    "newPasswordConfirmation": "newpassword123",
  });

  let response = send(&app, "PATCH", "/api/auth/password", Some(&body.to_string())).await;
  assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_password_change_with_wrong_current_password_is_rejected() {
  let app = create_app().await;
  test_utils::create_test_user_via_api(&app, "password_user", "password123").await;
  let cookie = session_cookie(&app, "password_user", "password123").await;

  let body = serde_json::json!({
    "currentPassword": "wrongpassword",
    "newPassword": "newpassword123",
    "newPasswordConfirmation": "newpassword123",
  });

  let response = send_with_cookie(
    &app,
    "PATCH",
    "/api/auth/password",
    Some(&body.to_string()),
    &cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_role_crud_round_trip() {
  let app = create_app().await;
  let admin_cookie = session_cookie(&app, "admin", "Ch4nG3M3!").await;

  let response = send_with_cookie(
    &app,
    "POST",
    "/api/roles",
    Some(r#"{"name":"editor","permissions":["can_create_site","can_update_site"]}"#),
    &admin_cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::CREATED);
  let created: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  assert_eq!(created["name"], "editor");
  assert_eq!(created["isDefault"], false);
  assert_eq!(
    created["permissions"],
    serde_json::json!(["can_create_site", "can_update_site"])
  );
  assert!(created["createdTs"].as_i64().unwrap() > 0);
  let role_id = created["id"].as_i64().unwrap();
  let role_uri = format!("/api/roles/{role_id}");

  let response = send_with_cookie(&app, "GET", &role_uri, None, &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::OK);
  let fetched: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  assert_eq!(fetched, created);

  let response = send_with_cookie(
    &app,
    "PATCH",
    &role_uri,
    Some(r#"{"name":"editor-updated","permissions":[]}"#),
    &admin_cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::OK);
  let updated: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  assert_eq!(updated["name"], "editor-updated");
  assert_eq!(updated["permissions"], serde_json::json!([]));
  assert!(updated["updatedTs"].as_i64().unwrap() >= created["updatedTs"].as_i64().unwrap());

  let response = send_with_cookie(
    &app,
    "POST",
    &format!("{role_uri}/default"),
    None,
    &admin_cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::OK);
  let default_role: serde_json::Value =
    serde_json::from_slice(&body_bytes(response).await).unwrap();
  assert_eq!(default_role["id"], role_id);
  assert_eq!(default_role["isDefault"], true);
  assert_eq!(default_role["permissions"], serde_json::json!([]));

  let response = send_with_cookie(&app, "GET", "/api/roles", None, &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::OK);
  let roles: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  let default_roles: Vec<_> = roles
    .as_array()
    .unwrap()
    .iter()
    .filter(|role| role["isDefault"] == true)
    .collect();
  assert_eq!(default_roles.len(), 1);
  assert_eq!(default_roles[0]["id"], role_id);

  let response = send_with_cookie(&app, "DELETE", &role_uri, None, &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::OK);
  let removed: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  assert_eq!(removed["success"], true);
  assert_eq!(removed["id"], role_id);
  assert_eq!(removed["name"], "editor-updated");

  let response = send_with_cookie(&app, "GET", &role_uri, None, &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_role_validation_conflict_and_not_found_errors() {
  let app = create_app().await;
  let admin_cookie = session_cookie(&app, "admin", "Ch4nG3M3!").await;

  let response = send_with_cookie(
    &app,
    "POST",
    "/api/roles",
    Some(r#"{"name":"","permissions":[]}"#),
    &admin_cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::BAD_REQUEST);

  let response = send_with_cookie(
    &app,
    "POST",
    "/api/roles",
    Some(r#"{"name":"bad-permission","permissions":["not_a_permission"]}"#),
    &admin_cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::BAD_REQUEST);

  let response = send_with_cookie(
    &app,
    "POST",
    "/api/roles",
    Some(r#"{"name":"admin","permissions":[]}"#),
    &admin_cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::CONFLICT);

  let response = send_with_cookie(
    &app,
    "POST",
    "/api/roles",
    Some(r#"{"name":"validation-role","permissions":["can_list_users"]}"#),
    &admin_cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::CREATED);
  let created: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  let role_id = created["id"].as_i64().unwrap();

  let response = send_with_cookie(
    &app,
    "PATCH",
    &format!("/api/roles/{role_id}"),
    Some(r#"{"permissions":["not_a_permission"]}"#),
    &admin_cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::BAD_REQUEST);

  for (method, uri, body) in [
    ("PATCH", "/api/roles/999", Some(r#"{"name":"missing"}"#)),
    ("POST", "/api/roles/999/default", None),
    ("DELETE", "/api/roles/999", None),
  ] {
    let response = send_with_cookie(&app, method, uri, body, &admin_cookie).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND, "{method} {uri}");
  }
}

#[tokio::test]
async fn test_user_crud_round_trip() {
  let app = create_app().await;
  let admin_cookie = session_cookie(&app, "admin", "Ch4nG3M3!").await;

  let response = send(
    &app,
    "POST",
    "/api/auth/register",
    Some(r#"{"username":"managed_user","password":"password123","passwordConfirmation":"password123"}"#),
  )
  .await;
  assert_eq!(response.status(), StatusCode::CREATED);
  let registered: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  assert_eq!(registered["user"]["name"], "managed_user");
  assert_eq!(registered["user"]["role"]["name"], "user");
  assert!(registered["user"]["role"]["permissions"]
    .as_array()
    .unwrap()
    .contains(&serde_json::json!("can_view_user_self")));
  let user_id = registered["user"]["id"].as_i64().unwrap();
  let user_uri = format!("/api/users/{user_id}");

  let response = send_with_cookie(&app, "GET", "/api/roles", None, &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::OK);
  let roles: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  let admin_role_id = roles
    .as_array()
    .unwrap()
    .iter()
    .find(|role| role["name"] == "admin")
    .unwrap()["id"]
    .as_i64()
    .unwrap();

  let response = send_with_cookie(&app, "GET", &user_uri, None, &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::OK);
  let fetched: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  assert_eq!(fetched["id"], user_id);
  assert_eq!(fetched["name"], "managed_user");
  assert_eq!(fetched["role"]["name"], "user");
  assert!(fetched["metadataJson"].is_null());
  assert!(fetched["createdTs"].as_i64().unwrap() > 0);

  let response = send_with_cookie(&app, "GET", "/api/users", None, &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::OK);
  let users: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  let users = users.as_array().unwrap();
  assert_eq!(users.len(), 2);
  assert_eq!(users[0]["name"], "admin");
  let listed_user = users.iter().find(|user| user["id"] == user_id).unwrap();
  assert_eq!(listed_user["role"]["name"], "user");
  assert!(listed_user["role"]["permissions"]
    .as_array()
    .unwrap()
    .contains(&serde_json::json!("can_view_user_self")));

  let patch_body = format!(
    r#"{{"name":"managed_user_renamed","roleId":{admin_role_id},"password":"newpassword123","passwordConfirmation":"newpassword123","metadataJson":"{{\"updated\":true}}"}}"#
  );
  let response = send_with_cookie(&app, "PATCH", &user_uri, Some(&patch_body), &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::OK);
  let updated: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  assert_eq!(updated["id"], user_id);
  assert_eq!(updated["uuid"], fetched["uuid"]);
  assert_eq!(updated["name"], "managed_user_renamed");
  assert_eq!(updated["role"]["name"], "admin");
  assert_eq!(
    updated["role"]["permissions"],
    serde_json::json!(["is_admin"])
  );
  assert_eq!(updated["metadataJson"], r#"{"updated":true}"#);
  assert_eq!(updated["createdTs"], fetched["createdTs"]);
  assert!(updated["updatedTs"].as_i64().unwrap() >= fetched["updatedTs"].as_i64().unwrap());

  let login_body = serde_json::json!({
    "username": "managed_user_renamed",
    "password": "newpassword123",
  });
  let response = send(
    &app,
    "POST",
    "/api/auth/login",
    Some(&login_body.to_string()),
  )
  .await;
  assert_eq!(response.status(), StatusCode::OK);
  let login: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  assert_eq!(login["user"]["role"]["name"], "admin");

  let response = send_with_cookie(&app, "DELETE", &user_uri, None, &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::OK);
  let deleted: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  assert_eq!(deleted["success"], true);

  let response = send_with_cookie(&app, "GET", &user_uri, None, &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_user_validation_conflict_and_not_found_errors() {
  let app = create_app().await;
  let admin_cookie = session_cookie(&app, "admin", "Ch4nG3M3!").await;

  let response = send(
    &app,
    "POST",
    "/api/auth/register",
    Some(
      r#"{"username":"error_user","password":"password123","passwordConfirmation":"password123"}"#,
    ),
  )
  .await;
  assert_eq!(response.status(), StatusCode::CREATED);
  let registered: serde_json::Value = serde_json::from_slice(&body_bytes(response).await).unwrap();
  let user_id = registered["user"]["id"].as_i64().unwrap();
  let user_uri = format!("/api/users/{user_id}");

  for body in [
    r#"{"name":""}"#,
    r#"{"name":"ab"}"#,
    r#"{"password":"short","passwordConfirmation":"short"}"#,
    r#"{"password":"newpassword123","passwordConfirmation":"different123"}"#,
    r#"{"password":"newpassword123"}"#,
  ] {
    let response = send_with_cookie(&app, "PATCH", &user_uri, Some(body), &admin_cookie).await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST, "body: {body}");
  }

  let response = send_with_cookie(
    &app,
    "PATCH",
    &user_uri,
    Some(r#"{"name":"admin"}"#),
    &admin_cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::CONFLICT);

  let response = send_with_cookie(
    &app,
    "PATCH",
    "/api/users/999",
    Some(r#"{"name":"missing"}"#),
    &admin_cookie,
  )
  .await;
  assert_eq!(response.status(), StatusCode::NOT_FOUND);

  let response = send_with_cookie(&app, "DELETE", "/api/users/999", None, &admin_cookie).await;
  assert_eq!(response.status(), StatusCode::NOT_FOUND);
}
