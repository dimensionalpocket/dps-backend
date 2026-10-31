# Collapse the Controller Layer into Handlers

Date: 2026-10-31

**Revision note (2026-10-31, after the handler split landed).** The handler split
(`31-split-handlers-into-per-endpoint-files.md`) shipped in a separate session. `src/handlers/` is no
longer five resource modules: it is `api/` (22 REST endpoints), `pages/` (10 Inertia pages), plus
root-level `get_health.rs` and `not_found.rs`. This revision updates every path, handler name, and
phase to match the shipped layout, and narrows the plan's scope to `src/handlers/api/` only.

## Goal

Adopt Rails semantics: **the handler layer is the controller layer**. A handler extracts the request,
authorizes it, and passes data down to one or more services, then renders. `src/controllers/` is not a
controller layer — it is an interactor/use-case layer that duplicates the handler's job while adding a
20-file shell around a repeated authorization preamble.

This plan dissolves `src/controllers/` entirely and redistributes its three genuine contents:

| Content currently in `src/controllers/` | Destination |
|---|---|
| `let mut conn = main_pool.acquire()` | handler (via an `acquire_main_conn` helper in `handlers/api/mod.rs`) |
| `session -> user -> CheckUserPermissionService -> Forbidden` (15 near-identical copies) | two new authz services |
| domain rules (`password`/`passwordConfirmation` matching, role-permission filtering) | new services |

Nothing else in the controllers is substantive; the rest is a `pub struct XController;` + `impl` shell
with one caller each.

**Scope boundary:** only `src/handlers/api/` changes. `src/handlers/pages/`, `src/handlers/get_health.rs`,
and `src/handlers/not_found.rs` never touch a controller (pages render Inertia props, `get_health` and
`not_found` use config only), so they are untouched by this plan.

## Context for a fresh implementation session

Everything below reflects the tree **after** the handler split.

### Current handler layout

```
src/handlers/
  mod.rs                  # pub mod api; pub mod pages; + `pub use api::ApiError`, get_health, not_found
  get_health.rs           # GET /health, root router, outside /{api_path}
  not_found.rs            # root fallback (branches on api_path)
  api/
    mod.rs                # 22 private `mod` decls + `pub use`, private `attach_cookie`
    error.rs              # ApiError (public path: crate::handlers::ApiError)
    get_auth_me.rs        # + 21 more endpoint files
  pages/
    mod.rs                # 10 private `mod` decls + `pub use`, `pub(super) fn render_page`
    get_root.rs           # + 9 more page files
```

- Each endpoint file is `pub async fn <file stem>(...)`; modules are declared privately and re-exported,
  so routes read `get(crate::handlers::api::get_users)` and `get(crate::handlers::pages::get_login)`
  (`src/dps_backend.rs:292-318` for pages, `382-433` for the API router, `321` for `/health`).
- Inside `api/`, sibling imports are relative: `use super::error::ApiError;` and
  `use super::attach_cookie;` (see `src/handlers/api/get_auth_me.rs`, `post_auth_login.rs`).
- **Zero `#[cfg(test)]` under `src/handlers/`** — `grep -rn "cfg(test)" src/handlers/` is empty. All
  handler-level coverage is in `tests/route_tests.rs`.
- Handler bodies are still thin: extraction, one `XController::run(...)` call, one response build.
  Example (`src/handlers/api/get_auth_me.rs`):

  ```rust
  use crate::controllers::auth::AuthMeController;
  // ...
  use super::error::ApiError;

  /// `GET /auth/me`
  #[instrument(skip(state, session))]
  pub async fn get_auth_me(
    State(state): State<AppState>,
    Extension(session): Extension<SessionContext>,
  ) -> Result<Response, ApiError> {
    match AuthMeController::run(&state.databases, session, state.config.as_ref()).await {
      Ok(Some(result)) => Ok(Json(MeResponse::from_auth_me_result(result)).into_response()),
      Ok(None) => Err(ApiError::Unauthorized),
      Err(error) => Err(ApiError::Session(error)),
    }
  }
  ```

- Two handlers already do **not** use a controller: `api/get_server_timestamp.rs` calls
  `GetServerTimestampService::run()` directly, and `api/post_auth_logout.rs` calls
  `GenerateLogoutCookieService::run()` directly. They are the shape this plan generalises.

### Controllers (unchanged by the split)

- `src/controllers/` — 20 modules + 5 `mod.rs`, 5275 lines total. Only **959** of those are non-test
  code; the remaining ~4316 are `#[cfg(test)]` tests, and they are the *only* coverage of these
  workflows.
- Every controller has exactly one caller: one `src/handlers/api/*.rs` file. No controller calls
  another controller. No `src/bin/`, `src/test_utils/`, or `tests/` file references a controller.
- 15 of 20 controllers run the identical authorization block
  (`src/controllers/user/get_user.rs:22-36` is representative):

  ```rust
  let user_id = session_context_sub_to_user_id(&session_context, config)
    .map_err(UserError::AuthenticationError)?;
  let mut main_conn = main_pool.acquire().await.map_err(UserError::DatabaseError)?;
  let user = GetUserByIdQuery::run(&mut main_conn, user_id)
    .await.map_err(UserError::DatabaseError)?
    .ok_or(UserError::AuthenticationError("User not found".to_string()))?;
  let allowed = CheckUserPermissionService::run(&mut main_conn, &user, "can_view_user_details").await?;
  if !allowed { return Err(UserError::AuthorizationError("Forbidden".to_string())); }
  ```

  The five that differ: `get_roles` (OR of two permissions), `get_role_permissions` (needs the *result*
  of a second check to filter output), and `auth_login`/`auth_register`/`auth_me` (no permission check
  at all).

### Supporting facts

- `CheckUserPermissionService::run(&mut conn, &user, permission) -> Result<bool, RoleError>`
  (`src/services/role/check_user_permission.rs`) already implements admin bypass (`is_admin`), role
  lookup, and unknown-permission rejection against `ROLE_PERMISSIONS`. It is the policy primitive; only
  the *composition* around it is missing.
- Precedent for auth-aware services: `AuthGetCurrentUserService::run(&mut conn, &session_context, config)`
  already accepts a `SessionContext` + `&DpsConfig`.
- `DpsBackendDatabases` is `Clone`; `AppState { databases, config, frontend }` is the handler state and
  its fields are public.
- Error mapping lives in `src/handlers/api/error.rs` (`ApiError`), re-exported as
  `crate::handlers::ApiError`. Only **status codes** are asserted in `tests/`
  (`integration_tests.rs:164,176,196,270`, `logging_tests.rs:38`) — no test asserts a 401/403 **body**
  string, so normalizing authz messages is safe.
- `tests/route_tests.rs` has 9 tests and the helpers `create_app()`, `send(app, method, uri, body)`,
  `body_bytes(response)`. It already covers route mounting, the JSON content-type contract, `405`, the
  fallback, and all 10 Inertia pages.
- `tests/integration_tests.rs:22` has a `login(app, username, password)` helper.
- Seeded fixtures (`config/databases/main/seeds/`): an `admin` user (password `Ch4nG3M3!`, verified
  against the stored argon2id hash) whose role is `["is_admin"]`, and a default `user` role holding only
  `can_view_user_self` / `can_update_user_self` / `can_create_email_self` / `can_delete_email_self`,
  none of which gate any endpoint.
- No new dependencies. Everything uses `axum`, `sqlx`, `tokio`, `serde_json` already present.
- Follow root `AGENTS.md` (2-space indent, `mise exec -- cargo ...`, specific imports, no full paths in
  function bodies).

## Design decisions

1. **One request-facing layer.** Handlers are the controllers. `src/controllers/` is deleted and no
   replacement layer is introduced. `AGENTS.md` is amended to match (Phase 0) — its current rules
   ("handlers call **at most a single** controller method", "handlers do NOT contain business logic,
   database access, or session management") exist solely to protect the layer being removed.

2. **Authorization becomes two composable services, not a layer.** `AuthenticateSessionService` resolves
   `SessionContext -> User`; `AuthorizePermissionService` authenticates and then requires at least one
   of N permissions. Both return a new `PermissionError`. Handlers call them like any other service;
   there are 2 implementations instead of 15.

3. **Handlers may call query objects directly for simple reads.** Rails controllers call `User.all` /
   `User.find` — the query layer is the "model". Users list, user-by-id-with-role, and site-by-id are
   read-only and become direct query calls in the handler. Keeping a pass-through *service* for each of
   them would re-create the exact pass-through *controllers* this plan deletes. `GetRoleByIdService`
   already exists and stays as-is. Write paths and multi-step logic stay in services.

4. **Not-found translation stays in the handler.** `GetRoleByIdService` / `GetSiteByIdQuery` /
   `GetUserByIdWithRoleQuery` returning `None` is mapped to `RoleNotFound` / `SiteNotFound` /
   `UserNotFound` in the handler, mirroring Rails' `find` + `RecordNotFound`. This is resource-existence
   handling, not business logic. Note the read layer is inconsistent today — query objects return
   `Result<Option<T>, sqlx::Error>` while some services return `Result<Option<T>, DomainError>` — so
   handlers use `?` for the former (mapped by `ApiError`'s new `From<sqlx::Error>`) and match on the
   latter. Do not unify these contracts in this plan.

5. **Two misfiled domain rules move out of the interactor into services.**
   - `password` / `password_confirmation` matching (`src/controllers/user/update_user.rs:38-55`) becomes
     `ValidatePasswordConfirmationService`, named after its neighbours `ValidateUserNameService` /
     `ValidateUserPasswordService`.
   - Role-permission output filtering (`src/controllers/role/get_role_permissions.rs:63-69`) becomes
     `GetRolePermissionsService`.
   - `self-deletion` (`src/controllers/user/delete_user.rs:38-40`) is an **authorization** rule, not a
     deletion invariant, so it stays in the handler next to the permission guard (Pundit-style policy).
     `DeleteUserService` is untouched.

6. **No existing service signature changes.** `UpdateUserService` keeps returning `User`; the handler
   makes a second call to `GetUserByIdWithRoleQuery` to build the response — exactly the "one or
   multiple services" pattern. This avoids touching the 16 existing `UpdateUserService` tests and the 5
   `UpdateUserPasswordService` tests.

7. **The new connection helper lives in `src/handlers/api/mod.rs`.** `attach_cookie` is already private
   there, and only `api/*` endpoints need a connection. `pages/*`, `get_health.rs`, and `not_found.rs`
   never open one.

8. **Behavior changes that need explicit sign-off** (see "Behavior deltas"):
   - a stale session (valid payload, deleted user) becomes `401` instead of `404`
   - authz failures return constant bodies `{"error":"Authentication required"}` / `{"error":"Forbidden"}`

9. **No new queries.** Every query the guard and the handlers need already exists: `GetUserByIdQuery`,
   `GetUserByIdWithRoleQuery`, `GetAllUsersWithRolesQuery`, `GetRoleByIdQuery`, `GetSiteByIdQuery`.
   Per `AGENTS.md` the phases normally run queries -> services -> controllers -> handlers; here there is
   no queries phase, and the controllers phase becomes the deletion phase, so the order is
   **types/services -> handlers -> controller removal**.

## Behavior deltas

These change observable HTTP behavior. Each is flagged so it can be accepted or rejected during review.

1. **Stale session now returns 401, not 404.** Today `get_users_id`, `delete_users_id`, and
   `patch_users_id` map "session user row missing" to `UserNotFound(id)` -> `404`. After this plan every
   handler uses `AuthenticateSessionService`, which returns `PermissionError::NotAuthenticated` -> `401`.
   A path-`{id}` that does not exist still returns `404`.
   Tests affected: `test_get_user_details_nonexistent_session_user`,
   `test_delete_user_nonexistent_session_user`,
   `test_update_user_with_permission_check_session_user_not_found`.
2. **Constant authz bodies.** `403` bodies shrink from `"Authorization error: Forbidden"` (and one
   `"Authorization error: Forbidden: Insufficient permissions"` in `get_role_permissions`) to
   `{"error":"Forbidden"}`. `401` bodies become `{"error":"Authentication required"}`. No test asserts
   these strings.
3. **Unchanged otherwise:** every route path, method, request body, success status, and success body
   stays identical. `GET /sites` remains unauthenticated (README says permission `none`).

## Target handler shape

`src/handlers/api/post_sites.rs` after the migration (name, imports, and body all change; the route
table works unchanged):

```rust
use crate::dps_backend::AppState;
use crate::middleware::session::SessionContext;
use crate::queries::sites::CreateSiteData;
use crate::services::{AuthorizePermissionService, CreateSiteService};
use crate::types::http::{AddSiteRequest, SiteResponse};
use axum::extract::{Extension, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

use super::acquire_main_conn;
use super::error::ApiError;

/// `POST /sites`
#[instrument(skip(state, session, request))]
pub async fn post_sites(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Json(request): Json<AddSiteRequest>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  AuthorizePermissionService::run(
    &mut main_conn,
    &session,
    state.config.as_ref(),
    &["can_create_site"],
  )
  .await?;

  let create_data = CreateSiteData {
    slug: request.slug,
    subdomain: request.subdomain,
    port: request.port,
    protocol: request.protocol,
    metadata_json: request.metadata_json,
  };

  let site = CreateSiteService::run(&mut main_conn, create_data).await?;

  Ok((StatusCode::CREATED, Json(SiteResponse::from(site))).into_response())
}
```

## Handler inventory (the complete migration list)

All 22 files live in `src/handlers/api/`. "Controller removed" is what currently runs inside that file.

| File / function | Controller removed | Guard (`AuthorizePermissionService`) | Service / query calls | Notes |
|---|---|---|---|---|
| `post_auth_register` | `AuthRegisterController` | — | `AuthRegisterService`, `GenerateSessionCookieService` | no authz |
| `post_auth_login` | `AuthLoginController` | — | `AuthLoginService`, `GenerateSessionCookieService` | keeps `AuthenticationError -> 401 InvalidCredentials` mapping |
| `post_auth_logout` | — | — | already service-only | unchanged |
| `patch_auth_password` | `AuthChangePasswordController` | `AuthenticateSessionService` | `UpdateUserPasswordService` | no permission check today; keep it that way |
| `get_auth_me` | `AuthMeController` | — | `AuthGetCurrentUserService` | keeps `None -> ApiError::Unauthorized`; acquires a conn only when `session.payload.is_some()` |
| `get_server_timestamp` | — | — | already service-only | unchanged |
| `get_users` | `GetUsersController` | `can_list_users` | `GetAllUsersWithRolesQuery` | |
| `get_users_id` | `GetUserController` | `can_view_user_details` | `GetUserByIdWithRoleQuery` | `None -> UserNotFound` |
| `patch_users_id` | `UpdateUserController` | `can_edit_user` | `ValidatePasswordConfirmationService`, `UpdateUserService`, `GetUserByIdWithRoleQuery` | password rule moves down |
| `delete_users_id` | `DeleteUserController` | `can_delete_user` | `DeleteUserService` | self-deletion check in handler; `false -> UserNotFound` |
| `get_roles` | `GetRolesController` | `can_manage_roles` OR `can_edit_user_role` | `GetAllRolesService` | OR semantics |
| `get_roles_id` | `GetRoleController` | `can_manage_roles` | `GetRoleByIdService` | `None -> RoleNotFound` |
| `get_role_permissions` | `GetRolePermissionsController` | `can_manage_roles` | `GetRolePermissionsService` | second check happens inside the service |
| `post_roles` | `AddRoleController` | `can_manage_roles` | `CreateRoleService` with `is_default: false` | |
| `patch_roles_id` | `UpdateRoleController` | `can_manage_roles` | `UpdateRoleService` | |
| `delete_roles_id` | `RemoveRoleController` | `can_manage_roles` | `DeleteRoleService` | |
| `post_roles_id_default` | `SetDefaultRoleController` | `can_manage_roles` | `SetDefaultRoleService` | `POST`, not `PUT` (changed 2026-10-31) |
| `get_sites` | `GetSitesController` | — | `GetAllSitesService` | unchanged (public) |
| `get_sites_id` | `GetSiteController` | `can_view_site_details` | `GetSiteByIdQuery` | `None -> SiteNotFound` |
| `post_sites` | `AddSiteController` | `can_create_site` | `CreateSiteService` | |
| `patch_sites_id` | `UpdateSiteController` | `can_update_site` | `UpdateSiteService` | `Option<Site> -> None = SiteNotFound` |
| `delete_sites_id` | `RemoveSiteController` | `can_delete_site` | `DeleteSiteService` | |

`src/handlers/get_health.rs`, `src/handlers/not_found.rs`, and all 10 `src/handlers/pages/*.rs` files are
out of scope: none of them imports a controller.

---

## Phase 0 — Amend `AGENTS.md` (decision record)

Do this first; every later phase depends on the rule change. The handler-split revision already rewrote
the layout bullets, so the edits below target the **remaining** stale text in the
**Handlers (REST)** section.

Delete these two bullets (they contradict the new role of handlers):

- `- Handlers are thin wrappers that call **at most** a single controller (or service) method`
- `- Handlers handle HTTP-specific concerns (extraction, status codes, headers, error mapping)` together
  with its sub-bullet `  - They do NOT contain business logic, database access, or session management`

Replace them with:

```markdown
- Handlers are the controller layer: they extract the request, authorize it, call **one or more**
  services (and, for simple reads, query objects), and render the response
- Handlers own HTTP concerns (extraction, status codes, headers, `ApiError` mapping) **and** request
  authorization: acquire a single main-database connection with `acquire_main_conn` (from
  `src/handlers/api/mod.rs`), run `AuthorizePermissionService` or `AuthenticateSessionService`, then
  pass `&mut conn` down to the services
- Handlers never contain domain rules. Validation, uniqueness, and multi-step sequencing live in
  services
- Handlers may translate a missing row into a domain not-found error (`ok_or(RoleNotFound(id))`),
  mirroring Rails' `find` -> `RecordNotFound`
```

Fix two bullets the split left stale:

- `- Errors are returned via the ApiError enum in src/handlers/error.rs ...` -> the file is
  `src/handlers/api/error.rs` (re-exported as `crate::handlers::ApiError`)
- The naming bullet `- Handler functions are snake_case verbs matching the REST action (e.g., list,
  show, create, update, remove, login, register, me)` is now wrong (split naming already says the
  function name equals the file stem). Delete it.

Delete the entire **Orchestration Layer** section (`### Orchestration Layer` through the line before
`### Service Layer`).

Expand the **Adding a route** step 2:

```markdown
2. Add the handler in `src/handlers/api/` (REST) or `src/handlers/pages/` (Inertia page), then
   re-export it from that directory's `mod.rs`. REST handlers follow
   extract -> authorize -> service(s) -> respond
```

Leave the existing bullet `- Handler tests are not written yet; they arrive when the controller layer is
removed` in place; this plan is that removal.

---

## Phase 1 — Types and services

No new queries are required (design decision 9). Four new services, no modifications to existing ones.

### 1.1 `PermissionError`

New file `src/types/auth/permission_error.rs` + `src/types/auth/mod.rs`. Register `pub mod auth;` in
`src/types/mod.rs` and re-export `PermissionError` from it, matching how `UserError` / `RoleError` /
`SiteError` are exposed.

```rust
use crate::types::RoleError;
use std::fmt;

/// Error produced by the authorization services.
#[derive(Debug)]
pub enum PermissionError {
  /// Session is absent, its `sub` cannot be parsed, or the user row no longer exists.
  NotAuthenticated,
  /// Session is valid but the actor lacks every required permission.
  Forbidden,
  DatabaseError(sqlx::Error),
}

impl fmt::Display for PermissionError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      PermissionError::NotAuthenticated => write!(f, "Authentication required"),
      PermissionError::Forbidden => write!(f, "Forbidden"),
      PermissionError::DatabaseError(err) => write!(f, "Database error: {err}"),
    }
  }
}

impl std::error::Error for PermissionError {}

impl From<sqlx::Error> for PermissionError {
  fn from(err: sqlx::Error) -> Self {
    PermissionError::DatabaseError(err)
  }
}

impl From<RoleError> for PermissionError {
  fn from(err: RoleError) -> Self {
    match err {
      RoleError::DatabaseError(error) => PermissionError::DatabaseError(error),
      _ => PermissionError::Forbidden,
    }
  }
}
```

The lossy `From<RoleError>` arm mirrors the existing `From<RoleError> for SiteError` in
`src/types/site/site_error.rs`; `CheckUserPermissionService` only ever produces `DatabaseError`.

### 1.2 `AuthenticateSessionService`

New file `src/services/auth/authenticate_session.rs`, exported from `src/services/auth/mod.rs` and
`src/services/mod.rs`.

```rust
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
```

Tests (`#[dps_backend_db_test]`):

- success returns the user whose id matches `sub`
- missing payload -> `NotAuthenticated`
- unparseable `sub` -> `NotAuthenticated`
- payload pointing at a deleted user -> `NotAuthenticated`

### 1.3 `AuthorizePermissionService`

New file `src/services/role/authorize_permission.rs`, exported from `src/services/role/mod.rs` and
`src/services/mod.rs`.

```rust
use crate::middleware::session::SessionContext;
use crate::models::user::User;
use crate::services::AuthenticateSessionService;
use crate::services::CheckUserPermissionService;
use crate::types::PermissionError;
use dps_config::DpsConfig;
use sqlx::SqliteConnection;

pub struct AuthorizePermissionService;

impl AuthorizePermissionService {
  /// Authenticate the session and require at least one of `permissions`.
  ///
  /// Returns the acting user so callers can reuse the same connection for the
  /// service calls that follow.
  pub async fn run(
    main_conn: &mut SqliteConnection,
    session_context: &SessionContext,
    config: &DpsConfig,
    permissions: &[&str],
  ) -> Result<User, PermissionError> {
    let user = AuthenticateSessionService::run(main_conn, session_context, config).await?;

    for permission in permissions {
      if CheckUserPermissionService::run(&mut *main_conn, &user, permission).await? {
        return Ok(user);
      }
    }

    Err(PermissionError::Forbidden)
  }
}
```

Tests:

- single permission held -> `Ok(user)`
- `is_admin` role satisfies any permission -> `Ok(user)`
- all permissions missing -> `Forbidden`
- OR semantics: holds only the second of `["can_manage_roles", "can_edit_user_role"]` -> `Ok`
- one bad permission in the slice does not short-circuit the good one
- missing session -> `NotAuthenticated` (propagated, not `Forbidden`)

### 1.4 `ValidatePasswordConfirmationService`

New file `src/services/user/validate_password_confirmation.rs`.

```rust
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
```

This is the exact logic from `src/controllers/user/update_user.rs:38-55`, moved verbatim. It is a pure
function, so its tests are plain `#[test]`, not `#[dps_backend_db_test]`.

Tests: both absent -> `Ok(None)`; matching -> `Ok(Some(pw))`; password only -> error; confirmation only
-> error; mismatch -> error.

### 1.5 `GetRolePermissionsService`

New file `src/services/role/get_role_permissions.rs`.

```rust
use crate::models::role::ROLE_PERMISSIONS;
use crate::models::user::User;
use crate::services::CheckUserPermissionService;
use crate::types::RoleError;
use sqlx::SqliteConnection;

pub struct GetRolePermissionsService;

impl GetRolePermissionsService {
  /// List assignable role permissions, hiding `is_admin` from actors who may not grant it.
  pub async fn run(
    main_conn: &mut SqliteConnection,
    actor: &User,
  ) -> Result<Vec<String>, RoleError> {
    let can_manage_admin =
      CheckUserPermissionService::run(&mut *main_conn, actor, "can_manage_admin_role_permission")
        .await?;

    let permissions = ROLE_PERMISSIONS
      .iter()
      .filter(|&&permission| can_manage_admin || permission != "is_admin")
      .map(|permission| permission.to_string())
      .collect();

    Ok(permissions)
  }
}
```

Tests: actor with `can_manage_admin_role_permission` sees `is_admin`; actor without it does not; result
order matches `ROLE_PERMISSIONS`; the `is_admin`-less result has exactly `ROLE_PERMISSIONS.len() - 1`
entries.

### Phase 1 gate

`mise exec -- cargo test --quiet` must pass with the controllers still in place (the new services are
additive). Nothing is wired yet.

---

## Phase 2 — Handlers (`src/handlers/api/`)

Each sub-phase is independently testable and must be green before the next.

### 2.1 `ApiError` and the connection helper

`src/handlers/api/error.rs`: add variants, conversions, and `IntoResponse` arms.

```rust
pub enum ApiError {
  Session(SessionError),
  User(UserError),
  Role(RoleError),
  Site(SiteError),
  Permission(PermissionError),
  Database(sqlx::Error),
  InvalidCredentials,
  Unauthorized,
}

impl From<PermissionError> for ApiError {
  fn from(error: PermissionError) -> Self {
    Self::Permission(error)
  }
}

impl From<sqlx::Error> for ApiError {
  fn from(error: sqlx::Error) -> Self {
    Self::Database(error)
  }
}
```

`IntoResponse` arms (add to the existing `match`):

```rust
ApiError::Permission(error) => match error {
  PermissionError::NotAuthenticated => (
    StatusCode::UNAUTHORIZED,
    "Authentication required".to_string(),
  ),
  PermissionError::Forbidden => (StatusCode::FORBIDDEN, "Forbidden".to_string()),
  PermissionError::DatabaseError(_) => (
    StatusCode::INTERNAL_SERVER_ERROR,
    "Internal server error".to_string(),
  ),
},
ApiError::Database(_) => (
  StatusCode::INTERNAL_SERVER_ERROR,
  "Internal server error".to_string(),
),
```

`ApiError::Database` goes through the existing `if status.is_server_error() { tracing::error!(...) }`
block, so the underlying `sqlx` error is logged but never returned.

`src/handlers/api/mod.rs`: add the helper next to `attach_cookie` (both stay private to `api/`, reachable
from the endpoint files as `super::...`):

```rust
use crate::dps_backend::AppState;
use sqlx::pool::PoolConnection;
use sqlx::Sqlite;

/// Acquire a single main-database connection for a handler.
///
/// The same connection is reused for the authorization services and every
/// domain service the handler calls, matching the previous controller behavior.
async fn acquire_main_conn(
  state: &AppState,
) -> Result<PoolConnection<Sqlite>, ApiError> {
  state
    .databases
    .main()
    .acquire()
    .await
    .map_err(ApiError::Database)
}
```

### 2.2 auth (5 files)

| File | Change |
|---|---|
| `post_auth_register.rs` | drop `AuthRegisterController`; acquire a conn, call `AuthRegisterService::run(&mut conn, ...)` then `GenerateSessionCookieService::run(config, ...)` |
| `post_auth_login.rs` | drop `AuthLoginController`; call `AuthLoginService` + `GenerateSessionCookieService` inline. The controller is 6 lines of orchestration over two services — no information is lost |
| `post_auth_logout.rs` | no change (already controller-free) |
| `patch_auth_password.rs` | `AuthenticateSessionService::run(...)` then `UpdateUserPasswordService::run(...)` |
| `get_auth_me.rs` | keep the `None -> ApiError::Unauthorized` special case inline; acquire a conn only inside the `Some` branch |

**Preserve `post_auth_register`'s error mapping exactly.** `AuthRegisterService` returns `UserError`,
but `AuthRegisterController` collapses *every* variant into
`SessionError::AuthenticationError(e.to_string())`, which `ApiError::Session` renders as `401`
(`src/controllers/auth/auth_register.rs:30`). A duplicate username therefore returns `401` today. Keep
that behavior; do not "fix" it to `409` in this plan (Out of scope #4).

Tests: extend `tests/integration_tests.rs` — `/auth/password` without a cookie -> `401`; with a cookie
and a wrong current password -> assert the status the service produces today (do not invent new codes).

### 2.3 users (4 files)

| File | Change |
|---|---|
| `get_users.rs` | `AuthorizePermissionService::run(..., &["can_list_users"])` then `GetAllUsersWithRolesQuery::run` |
| `get_users_id.rs` | guard `can_view_user_details`; `GetUserByIdWithRoleQuery`; `ok_or(UserNotFound(id))` |
| `patch_users_id.rs` | guard `can_edit_user`; `ValidatePasswordConfirmationService::run(request.password.as_deref(), request.password_confirmation.as_deref())?`; `UpdateUserService::run(&mut conn, input.id, update_data, password_to_update)`; then `GetUserByIdWithRoleQuery` for the response body |
| `delete_users_id.rs` | guard `can_delete_user`; `if actor.id == id { return Err(UserError::SelfDeletion) }`; `DeleteUserService::run`; `if !deleted { return Err(UserError::UserNotFound(id)) }` |

`input.id` continues to come from the path, and the guard's `actor` is only used for the self-deletion
check — these handlers no longer call `session_context_sub_to_user_id` directly.

### 2.4 roles (7 files)

| File | Change |
|---|---|
| `get_roles.rs` | guard `&["can_manage_roles", "can_edit_user_role"]`; `GetAllRolesService` |
| `get_roles_id.rs` | guard `can_manage_roles`; `GetRoleByIdService` + `ok_or(RoleNotFound(id))` |
| `get_role_permissions.rs` | guard `can_manage_roles`; `GetRolePermissionsService::run(&mut conn, &actor)` |
| `post_roles.rs` | guard `can_manage_roles`; build `CreateRoleData { is_default: false }`; `CreateRoleService` |
| `patch_roles_id.rs` | guard `can_manage_roles`; `UpdateRoleService` |
| `delete_roles_id.rs` | guard `can_manage_roles`; `DeleteRoleService` |
| `post_roles_id_default.rs` | guard `can_manage_roles`; `SetDefaultRoleService` |

### 2.5 sites (5 files)

| File | Change |
|---|---|
| `get_sites.rs` | `acquire_main_conn` + `GetAllSitesService` (no guard — README says `none`) |
| `get_sites_id.rs` | guard `can_view_site_details`; `GetSiteByIdQuery` + `ok_or(SiteNotFound(id))` |
| `post_sites.rs` | guard `can_create_site`; `CreateSiteService`; `201` |
| `patch_sites_id.rs` | guard `can_update_site`; `UpdateSiteService`; `None -> SiteNotFound(id)` |
| `delete_sites_id.rs` | guard `can_delete_site`; `DeleteSiteService` |

Preserve the existing `Option<Option<T>>` mapping for `PATCH /sites/{id}` (`request.subdomain.map(Some)`)
verbatim — it distinguishes "field absent" from "field set to null".

+ `get_server_timestamp.rs`: no change (already service-only).

### 2.6 Route-level tests in `tests/route_tests.rs`

There is no `#[cfg(test)]` anywhere under `src/handlers/`, and this plan does not add any: authorization
coverage for the new guards goes into `tests/route_tests.rs`, reusing the existing `create_app()` and
`send()` helpers.

Add per resource (users, roles, sites) a table-driven test asserting:

| Case | Actor | Expectation |
|---|---|---|
| no `Cookie` header | — | `401` |
| valid session, no `can_*` permission | user registered via `create_test_user_via_api` | `403` |
| valid session with permission | seeded `admin` user | `2xx` |

The seeded fixtures make this possible with no new test utilities: `create_test_app()` runs
`seed_database()`, which inserts an `admin` user (password `Ch4nG3M3!`, verified against the stored
argon2id hash) with role `["is_admin"]`, plus a default `user` role holding only the unenforced `*_self`
permissions. So an API-registered user is genuinely forbidden on every guarded route.

Add two helpers next to `send()`:

- `session_cookie(app, username, password) -> String` — POST `/api/auth/login`, take the `set-cookie`
  header, cut at the first `;` (the attribute suffix is not a valid request cookie), return
  `"DpsSession=<token>"`. `tests/integration_tests.rs:22` has the login call to copy.
- `send_with_cookie(app, method, uri, json_body, cookie) -> Response<Body>` — `send()` plus a `Cookie`
  request header.

For cases needing a concrete id (user-by-id, role-by-id, site-by-id, self-deletion `409`), read the
actor's own id from `/api/auth/me` after login, or use `999` for the not-found variants. Self-deletion
needs no extra fixture: admin deleting its own id -> `409`.

Keep `test_wrong_method_returns_405` and the fallback tests green: this plan changes no route or method.

### Phase 2 gate

`mise exec -- cargo test --quiet` green. Controllers still exist and are now unused by handlers (that is
expected; Phase 3 deletes them).

---

## Phase 3 — Remove `src/controllers/` and migrate its tests

### 3.1 Delete

- `src/controllers/` (all 20 modules + `auth/mod.rs`, `role/mod.rs`, `site/mod.rs`, `user/mod.rs`,
  `src/controllers/mod.rs`)
- `pub mod controllers;` from `src/lib.rs` (line 1)
- every `use crate::controllers::...;` — exactly one per controller-backed endpoint file under
  `src/handlers/api/` (**20** of the 22; `post_auth_logout.rs` and `get_server_timestamp.rs` have none).
  Verify with `grep -l "use crate::controllers" src/handlers/api/*.rs | wc -l` -> `20`

### 3.2 Test migration rule

For each test in the deleted modules:

1. **Authorization-shaped** (any `*_unauthenticated`, `*_nonexistent_user`, `*_forbidden`,
   `*_without_permission`, `*_nonexistent_session_user`, `*_session_user_not_found`) — delete without
   replacement. `AuthenticateSessionService` + `AuthorizePermissionService` tests (Phase 1) plus the
   `401`/`403` route tests (Phase 2.6) cover the same ground, and the 15 duplicated quads collapse here.
2. **Domain-shaped** — confirm an equivalent service test exists; if so delete, otherwise move the test
   down to the service.

The domain-shaped tests that need an explicit destination:

| Test (current location) | Destination |
|---|---|
| `add_role::*_{empty_permissions,validation_error,invalid_permission,duplicate_name,all_valid_permissions}` | `CreateRoleService` (9 tests exist — verify coverage, add only what is missing) |
| `get_role_permissions::*_{without_manage_roles,role_manager,admin_manager,admin}` | `GetRolePermissionsService` (new, Phase 1.5) |
| `get_role::*_not_found` | route test (`404`) |
| `get_roles::*_empty_database` | `GetAllRolesService` (already covers empty) |
| `remove_role::*_{role_in_use,returns_deleted_data}` | `DeleteRoleService` (3 tests exist) |
| `set_default_role::*_{atomic_behavior,timestamp_update,not_found}` | `SetDefaultRoleService` (3 tests exist) — keep the >=1s sleep between timestamp reads |
| `update_role::*_{partial_update,invalid_permission,empty_permissions,not_found}` | `UpdateRoleService` (6 tests exist) |
| `delete_user::*_self_deletion_prevented` | route test (`409`), since the rule now lives in the handler |
| `delete_user::*_nonexistent_target` | route test (`404`) |
| `get_user::*_self_access` | route test (actor holds `can_view_user_details`) |
| `update_user::*_password_confirmation_{missing,mismatch,match}` | `ValidatePasswordConfirmationService` (pure tests) |
| `update_user::*_{username_conflict,validation_error,target_user_not_found}` | `UpdateUserService` (16 tests exist) |
| `auth_change_password::*_{wrong_current_password,password_mismatch,invalid_new_password}` | `UpdateUserPasswordService` (5 tests exist) |
| `auth_me::*` | route tests (`200` with cookie, `401` without) |
| `add_site/get_site/remove_site/update_site` domain tests (`site_not_found`, success paths) | `CreateSiteService` / `UpdateSiteService` / `DeleteSiteService` (2/4/2 tests exist), plus route tests for `404` |

### 3.3 Sanity checks before declaring done

- `grep -rn "Controller" src/ tests/` returns nothing (also `README.md` and `AGENTS.md` prose — Phase 4).
- `grep -rn "session_context_sub_to_user_id" src/` shows only `src/utils/` and
  `src/services/auth/authenticate_session.rs`.
- `grep -rn "CheckUserPermissionService::run" src/` shows only
  `src/services/role/{authorize_permission,get_role_permissions}.rs`. Any other hit means a guard
  survived the migration.
- `grep -rn "controllers" src/lib.rs src/handlers/` returns nothing.
- Every file under `src/handlers/api/` still contains exactly one `pub async fn` whose name equals the
  file stem (the split's invariant survives this plan).

---

## Phase 4 — Documentation

1. `README.md` REST endpoint table: paths, methods, request bodies, and success responses are unchanged,
   so the table must not need edits — **verify** it against `src/dps_backend.rs::backend_api_router`. The
   `Permission` column is the one to double-check against the new guard arguments in Phase 2 (especially
   `GET /roles` OR semantics and `GET /role-permissions`).
2. `README.md` has no controller prose to rewrite (it documents pages, not the controller layer). Confirm
   nothing references `src/controllers/`.
3. `AGENTS.md`: confirm Phase 0 landed — the two stale handler bullets and the stale `ApiError` path are
   corrected, the handler-naming bullet is gone, the `Adding a route` step 2 is expanded, and the
   **Orchestration Layer** section is deleted. The bullet
   `- Handler tests are not written yet; they arrive when the controller layer is removed` should be
   replaced by a short note that handler behaviour is covered by `tests/route_tests.rs`.

---

## Phase 5 — Final verification

```bash
mise exec -- cargo test --quiet
mise exec -- cargo test logging --quiet   # no sensitive data in logs
mise exec -- cargo clippy --allow-dirty --fix
mise exec -- cargo fmt
```

Manual smoke check against `mise exec -- cargo run --bin run_local_server`:

- `GET /api/sites` without a cookie -> `200`
- `GET /api/users` without a cookie -> `401 {"error":"Authentication required"}`
- login, then `GET /api/users` with a no-permission role -> `403 {"error":"Forbidden"}`
- login as admin, `GET /api/role-permissions` -> includes `is_admin`
- create a role with `can_manage_roles` + `can_manage_admin_role_permission` via `POST /api/roles` as
  admin, assign it to a second user, log in as that user, `GET /api/role-permissions` -> includes
  `is_admin`; drop `can_manage_admin_role_permission` from the role and retry -> excludes `is_admin`
- `DELETE /api/users/{own id}` -> `409`

---

## Out of scope (observed while planning, worth a separate plan)

1. **Dead permissions.** `can_view_user_self`, `can_update_user_self`, `can_create_email_self`,
   `can_delete_email_self`, `can_view_content`, `can_edit_content`, `can_moderate` are all whitelisted in
   `src/models/role.rs:ROLE_PERMISSIONS` but never enforced anywhere. `test_get_user_details_self_access`
   passes only because the actor holds `can_view_user_details` — there is no self-access path at all.
2. **Unused service.** `GetUserByIdService` has no non-test callers.
3. **Duplicate read paths.** `GET /users/{id}` reads through `GetUserByIdWithRoleQuery`,
   `GET /roles/{id}` reads through the `GetRoleByIdService` wrapper, and `GET /sites/{id}` reads
   `GetSiteByIdQuery` directly. After this migration all three are handler-level reads but still use
   three shapes; a follow-up could decide whether simple reads bypass services at all, or whether every
   read gets a service.
4. **Registration error codes are flattened.** `POST /auth/register` returns `401` for a duplicate
   username or an invalid password, because `AuthRegisterController` maps every `UserError` to
   `SessionError::AuthenticationError`. Preserved by this plan; a follow-up should return `409`/`400` with
   the original `UserError` so `ApiError::User` can map it correctly.
5. **`get_health` and `not_found` sit outside `api/`.** They are mounted on the root router
   (`/{api_path}` is nested separately), so the split left them at `src/handlers/`. That is correct today;
   revisit only if the root router gains more handlers.
