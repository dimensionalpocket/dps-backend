# Split Handlers into One File Per Endpoint

Date: 2026-10-31

## Goal

Give every endpoint its own handler file so a handler stops sharing a module with 4-6 unrelated
endpoints.

- **Fully flat** `src/handlers/` — no per-resource subdirectories.
- **One file per endpoint**, named after its route; the handler function inside carries the same name.
- **No submodules to reason about**: the handler for `GET /users/{id}` is `src/handlers/get_users_id.rs`
  with `pub async fn get_users_id(...)`.
- **No tests are added in this effort.** Handlers currently have none (except `pages.rs`, whose tests are
  relocated, not extended). Tests arrive when the controller layer is removed.

This plan is **independent of the controller-collapse plan**. Controllers stay exactly as they are:
handlers keep calling `XController::run(...)`. Only file layout, function names, and the route table
change.

Convention:

```
<method lowercase>_<path, slashes/braces replaced by underscores>.rs
```

| Endpoint | File | Function |
|---|---|---|
| `GET /auth/me` | `get_auth_me.rs` | `get_auth_me` |
| `POST /auth/register` | `post_auth_register.rs` | `post_auth_register` |
| `GET /users/{id}` | `get_users_id.rs` | `get_users_id` |
| `POST /roles/{id}/default` | `post_roles_id_default.rs` | `post_roles_id_default` |
| `GET /admin/sites/{id}/edit` | `get_admin_sites_id_edit.rs` | `get_admin_sites_id_edit` |
| `GET /role-permissions` | `get_role_permissions.rs` | `get_role_permissions` |
| `GET /login-success` | `get_login_success.rs` | `get_login_success` |
| `GET /` | `get_root.rs` | `get_root` |

One handler is not an endpoint: `pages.rs::not_found` is the router fallback
(`src/dps_backend.rs:321`, `.fallback(...)`), with no method or path. It becomes
`src/handlers/not_found.rs` / `pub async fn not_found` — the only file where the name is not derived
from a route, and the name/stem rule still holds.

Underscores are used in file names because they **are** the module names — no `#[path]` attributes
anywhere. Route paths keep their own hyphens (`/login-success`, `/password-change`,
`/role-permissions`).

### Filename collision check (already performed)

The 33 endpoint names contain **zero duplicates**, so the flat layout is safe:

```
delete_roles_id             delete_sites_id             delete_users_id
get_admin                   get_admin_sites             get_admin_sites_id_edit
get_admin_sites_new         get_admin_users             get_auth_me
get_health                  get_login                   get_login_success
get_password_change         get_register                get_role_permissions
get_roles                   get_roles_id                get_root
get_server_timestamp        get_sites                   get_sites_id
get_users                   get_users_id                patch_auth_password
patch_roles_id              patch_sites_id              patch_users_id
post_auth_login             post_auth_logout            post_auth_register
post_roles                  post_roles_id_default       post_sites
```

None collide with the two existing non-endpoint modules, `mod.rs` and `error.rs`, nor with the router
fallback `not_found`. The prefixes keep
them unambiguous by inspection: `get_sites` / `get_sites_id` / `post_sites` / `patch_sites_id` /
`delete_sites_id` cannot be confused with any other resource, and each name states method + path
explicitly.

## Context for a fresh implementation session

- `src/handlers/` today: `auth.rs` (121), `users.rs` (70), `roles.rs` (131), `sites.rs` (103),
  `system.rs` (18), `pages.rs` (213), `error.rs` (110), `mod.rs` (22, holds `attach_cookie` +
  `pub use error::ApiError;`).
- Handlers are thin: `State(state)` + `Extension(session)` + `Path(id)` + `Json(request)` extraction,
  one `XController::run(...)` call, one response build. That is why 5-7 endpoints share a file.
- `src/handlers/pages.rs` holds the **only** handler tests in the crate (5 tests, all router-based via
  `create_test_app()` + `oneshot`). They are relocated by this plan, not extended.
- Every handler is referenced from `src/dps_backend.rs` (pages at lines 291-311, API at 379-429,
  `/health` at 318) by full path, e.g. `crate::handlers::auth::register`. **Renaming the functions is
  therefore a `dps_backend.rs` edit** — the plan includes it (one line per route, paths unchanged).
- Routes for `/sites`, `/sites/{id}`, `/users/{id}`, `/roles`, `/roles/{id}` use method chaining
  (`.route("/sites", get(..).post(..))`), so one route line can reference two or three handler files.
- `src/handlers/pages.rs` renders Inertia pages through one shared `render_page` helper; 10 handlers use
  it. In a flat layout the helper lives in `src/handlers/mod.rs` next to `attach_cookie` (child modules
  can use a parent's private items).
- `src/handlers/pages.rs` also owns `not_found`, the router fallback wired at
  `src/dps_backend.rs:321` (`.fallback(crate::handlers::pages::not_found)`). It handles API prefixes as
  plain-text `404 NOT FOUND` and everything else as the Inertia `Error` page. It is not a
  method+path endpoint but still needs its own file.
- No new dependencies. No changes to `src/controllers/`, services, queries, DTOs, or `tests/` —
  **except** the relocation of the existing `pages.rs` tests into `tests/route_tests.rs` (Phase 5).

## Design decisions

1. **Flat `src/handlers/`.** The file name already encodes method + path and is globally unique, so a
   subdirectory adds a namespace lookup step ("which module is this endpoint in?") for no benefit.
   35 files in one directory (33 endpoints + `mod.rs` + `error.rs`) is tractable; the portability of
   the name is worth more than the grouping.

2. **Function name equals file name.** `get_auth_me.rs` exports `pub async fn get_auth_me`. This makes
   `src/handlers/` greppable by name, removes the translation step between a semantic verb
   (`register`, `list`, `show`) and its route, and means the filename is the only thing you need to
   remember. The cost is that `list`/`show`/`create`/`update`/`remove` disappear in favour of
   `get_users` / `get_users_id` / `post_users`-style names.

3. **`mod.rs` declares each endpoint module privately and re-exports the handler.**
   ```rust
   mod get_auth_me;
   pub use get_auth_me::get_auth_me;
   ```
   The route table then reads `get(crate::handlers::get_auth_me)` — module and function share a name
   legally (different namespaces), and because the module is private the path is unambiguous to readers.

4. **`src/dps_backend.rs` is updated, route paths are not.** Every route path, method, and chaining order
   stays byte-identical; only the handler paths change from `crate::handlers::auth::register` to
   `crate::handlers::post_auth_register`.

5. **No tests are added.** Handler modules are extracted without `#[cfg(test)]` blocks. The only test
   movement is `pages.rs` -> `tests/route_tests.rs`, with assertions unchanged, because those 5 tests
   already exist and would otherwise be orphaned when `pages.rs` is dissolved.

6. **Shared helpers stay in `src/handlers/mod.rs`.** `attach_cookie` (already there) and `render_page`
   (moved from `pages.rs`). `error.rs` continues to own `ApiError`.

## Target layout

```
src/handlers/
  mod.rs                          # mod/pub use for 33 endpoints, attach_cookie, render_page, ApiError
  error.rs                        # unchanged
  delete_roles_id.rs              #  DELETE /roles/{id}
  delete_sites_id.rs              #  DELETE /sites/{id}
  delete_users_id.rs              #  DELETE /users/{id}
  get_admin.rs                    #  GET /admin
  get_admin_sites.rs              #  GET /admin/sites
  get_admin_sites_id_edit.rs      #  GET /admin/sites/{id}/edit
  get_admin_sites_new.rs          #  GET /admin/sites/new
  get_admin_users.rs              #  GET /admin/users
  get_auth_me.rs                  #  GET /auth/me
  get_health.rs                   #  GET /health
  get_login.rs                    #  GET /login
  get_login_success.rs            #  GET /login-success
  get_password_change.rs          #  GET /password-change
  get_register.rs                 #  GET /register
  get_role_permissions.rs         #  GET /role-permissions
  get_roles.rs                    #  GET /roles
  get_roles_id.rs                 #  GET /roles/{id}
  get_root.rs                     #  GET /
  get_server_timestamp.rs         #  GET /server-timestamp
  get_sites.rs                    #  GET /sites
  get_sites_id.rs                 #  GET /sites/{id}
  get_users.rs                    #  GET /users
  get_users_id.rs                 #  GET /users/{id}
  not_found.rs                    #  router fallback (no method/path)
  patch_auth_password.rs          #  PATCH /auth/password
  patch_roles_id.rs               #  PATCH /roles/{id}
  patch_sites_id.rs               #  PATCH /sites/{id}
  patch_users_id.rs               #  PATCH /users/{id}
  post_auth_login.rs              #  POST /auth/login
  post_auth_logout.rs             #  POST /auth/logout
  post_auth_register.rs           #  POST /auth/register
  post_roles.rs                   #  POST /roles
  post_sites.rs                   #  POST /sites
  post_roles_id_default.rs        #  POST /roles/{id}/default
```

## Endpoint inventory

### system (2)

| Route | File | Function |
|---|---|---|
| `GET /health` | `get_health.rs` | `get_health` |
| `GET /server-timestamp` | `get_server_timestamp.rs` | `get_server_timestamp` |

### auth (5)

| Route | File | Function |
|---|---|---|
| `POST /auth/register` | `post_auth_register.rs` | `post_auth_register` |
| `POST /auth/login` | `post_auth_login.rs` | `post_auth_login` |
| `POST /auth/logout` | `post_auth_logout.rs` | `post_auth_logout` |
| `PATCH /auth/password` | `patch_auth_password.rs` | `patch_auth_password` |
| `GET /auth/me` | `get_auth_me.rs` | `get_auth_me` |

### users (4)

| Route | File | Function |
|---|---|---|
| `GET /users` | `get_users.rs` | `get_users` |
| `GET /users/{id}` | `get_users_id.rs` | `get_users_id` |
| `PATCH /users/{id}` | `patch_users_id.rs` | `patch_users_id` |
| `DELETE /users/{id}` | `delete_users_id.rs` | `delete_users_id` |

### roles (7)

| Route | File | Function |
|---|---|---|
| `GET /roles` | `get_roles.rs` | `get_roles` |
| `GET /roles/{id}` | `get_roles_id.rs` | `get_roles_id` |
| `GET /role-permissions` | `get_role_permissions.rs` | `get_role_permissions` |
| `POST /roles` | `post_roles.rs` | `post_roles` |
| `PATCH /roles/{id}` | `patch_roles_id.rs` | `patch_roles_id` |
| `POST /roles/{id}/default` | `post_roles_id_default.rs` | `post_roles_id_default` |
| `DELETE /roles/{id}` | `delete_roles_id.rs` | `delete_roles_id` |

### sites (5)

| Route | File | Function |
|---|---|---|
| `GET /sites` | `get_sites.rs` | `get_sites` |
| `GET /sites/{id}` | `get_sites_id.rs` | `get_sites_id` |
| `POST /sites` | `post_sites.rs` | `post_sites` |
| `PATCH /sites/{id}` | `patch_sites_id.rs` | `patch_sites_id` |
| `DELETE /sites/{id}` | `delete_sites_id.rs` | `delete_sites_id` |

### pages (10)

| Route | File | Function |
|---|---|---|
| `GET /` | `get_root.rs` | `get_root` |
| `GET /login` | `get_login.rs` | `get_login` |
| `GET /register` | `get_register.rs` | `get_register` |
| `GET /login-success` | `get_login_success.rs` | `get_login_success` |
| `GET /password-change` | `get_password_change.rs` | `get_password_change` |
| `GET /admin` | `get_admin.rs` | `get_admin` |
| `GET /admin/users` | `get_admin_users.rs` | `get_admin_users` |
| `GET /admin/sites` | `get_admin_sites.rs` | `get_admin_sites` |
| `GET /admin/sites/new` | `get_admin_sites_new.rs` | `get_admin_sites_new` |
| `GET /admin/sites/{id}/edit` | `get_admin_sites_id_edit.rs` | `get_admin_sites_id_edit` |

### fallback (1)

| Route | File | Function |
|---|---|---|
| none (`.fallback(...)`) | `not_found.rs` | `not_found` |

---

## Phase 0 — Pilot: `system` (2 files)

The smallest split; it proves the flat layout, the `mod`/`pub use` pattern, and the route-table edit
before 31 more files follow.

### `src/handlers/get_health.rs`

```rust
use tracing::instrument;

/// `GET /health`
#[instrument]
pub async fn get_health() -> &'static str {
  "OK"
}
```

### `src/handlers/get_server_timestamp.rs`

```rust
use crate::services::GetServerTimestampService;
use crate::types::http::TimestampResponse;
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

/// `GET /server-timestamp`
#[instrument]
pub async fn get_server_timestamp() -> Response {
  let timestamp = GetServerTimestampService::run().to_string();
  Json(TimestampResponse { timestamp }).into_response()
}
```

### `src/handlers/mod.rs`

```rust
mod get_health;
mod get_server_timestamp;

pub use get_health::get_health;
pub use get_server_timestamp::get_server_timestamp;

pub mod error;

pub use error::ApiError;

use axum::http::{header, HeaderValue};
use axum::response::Response;

/// Append a `Set-Cookie` header to an already-built response.
pub(crate) fn attach_cookie(mut response: Response, cookie: &str) -> Response {
  // unchanged body
}
```

### `src/dps_backend.rs`

```rust
.route("/health", get(crate::handlers::get_health))                 // was handlers::system::health
.route("/server-timestamp", get(crate::handlers::get_server_timestamp))
```

Delete `src/handlers/system.rs`.

### Phase 0 gate

`mise exec -- cargo test --quiet` green. `tests/route_tests.rs` still passes, which proves both routes
are still mounted.

---

## Phase 1 — `auth` (5 files)

Move each handler body verbatim; only the function name and imports change.

`src/handlers/get_auth_me.rs` as the representative file:

```rust
use crate::controllers::auth::AuthMeController;
use crate::dps_backend::AppState;
use crate::handlers::error::ApiError;
use crate::middleware::session::SessionContext;
use crate::types::http::MeResponse;
use crate::types::SessionError;
use axum::extract::{Extension, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use tracing::instrument;

/// `GET /auth/me`
#[instrument(skip(state, session))]
pub async fn get_auth_me(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
) -> Result<Response, ApiError> {
  // unchanged body (AuthMeController + MeResponse mapping)
}
```

Rename map, all bodies unchanged:

| Old (in `auth.rs`) | New function / file |
|---|---|
| `register` | `post_auth_register` / `post_auth_register.rs` |
| `login` | `post_auth_login` / `post_auth_login.rs` |
| `logout` | `post_auth_logout` / `post_auth_logout.rs` |
| `change_password` | `patch_auth_password` / `patch_auth_password.rs` |
| `me` | `get_auth_me` / `get_auth_me.rs` |

Route table:

```rust
.route("/auth/register", post(crate::handlers::post_auth_register))
.route("/auth/login", post(crate::handlers::post_auth_login))
.route("/auth/logout", post(crate::handlers::post_auth_logout))
.route("/auth/password", patch(crate::handlers::patch_auth_password))
.route("/auth/me", get(crate::handlers::get_auth_me))
```

Delete `src/handlers/auth.rs`.

### Phase 1 gate

`mise exec -- cargo test --quiet` green. `tests/integration_tests.rs` exercises register/login/logout,
so a broken rename fails loudly here.

---

## Phase 2 — `users` (4 files)

| Old (in `users.rs`) | New function / file |
|---|---|
| `list` | `get_users` / `get_users.rs` |
| `show` | `get_users_id` / `get_users_id.rs` |
| `update` | `patch_users_id` / `patch_users_id.rs` |
| `remove` | `delete_users_id` / `delete_users_id.rs` |

Route table:

```rust
.route("/users", get(crate::handlers::get_users))
.route(
  "/users/{id}",
  get(crate::handlers::get_users_id)
    .patch(crate::handlers::patch_users_id)
    .delete(crate::handlers::delete_users_id),
)
```

Delete `src/handlers/users.rs`.

### Phase 2 gate

`mise exec -- cargo test --quiet` green.

---

## Phase 3 — `roles` (7 files)

| Old (in `roles.rs`) | New function / file |
|---|---|
| `list` | `get_roles` / `get_roles.rs` |
| `show` | `get_roles_id` / `get_roles_id.rs` |
| `permissions` | `get_role_permissions` / `get_role_permissions.rs` |
| `create` | `post_roles` / `post_roles.rs` |
| `update` | `patch_roles_id` / `patch_roles_id.rs` |
| `set_default` | `post_roles_id_default` / `post_roles_id_default.rs` |
| `remove` | `delete_roles_id` / `delete_roles_id.rs` |

Route table:

```rust
.route("/roles", get(crate::handlers::get_roles).post(crate::handlers::post_roles))
.route(
  "/roles/{id}",
  get(crate::handlers::get_roles_id)
    .patch(crate::handlers::patch_roles_id)
    .delete(crate::handlers::delete_roles_id),
)
.route("/roles/{id}/default", post(crate::handlers::post_roles_id_default))
.route("/role-permissions", get(crate::handlers::get_role_permissions))
```

Delete `src/handlers/roles.rs`.

### Phase 3 gate

`mise exec -- cargo test --quiet` green.

---

## Phase 4 — `sites` (5 files)

| Old (in `sites.rs`) | New function / file |
|---|---|
| `list` | `get_sites` / `get_sites.rs` |
| `show` | `get_sites_id` / `get_sites_id.rs` |
| `create` | `post_sites` / `post_sites.rs` |
| `update` | `patch_sites_id` / `patch_sites_id.rs` |
| `remove` | `delete_sites_id` / `delete_sites_id.rs` |

Route table:

```rust
.route("/sites", get(crate::handlers::get_sites).post(crate::handlers::post_sites))
.route(
  "/sites/{id}",
  get(crate::handlers::get_sites_id)
    .patch(crate::handlers::patch_sites_id)
    .delete(crate::handlers::delete_sites_id),
)
```

Delete `src/handlers/sites.rs`.

### Phase 4 gate

`mise exec -- cargo test --quiet` green.

---

## Phase 5 — `pages` + fallback (11 files)

Pages need one shared piece: `render_page`, which moves from `src/handlers/pages.rs` into
`src/handlers/mod.rs` (decision 6), body unchanged:

```rust
use crate::dps_backend::AppState;
use axum::response::{Html, IntoResponse, Response};
use inertia_rs::axum::{InertiaError, InertiaRequest};
use inertia_rs::Inertia;
use serde::Serialize;

/// Render an Inertia page using the frontend root document.
fn render_page<T: Serialize>(
  state: &AppState,
  inertia: &InertiaRequest,
  component: &str,
  props: T,
) -> Response {
  // unchanged body
}
```

Representative endpoint file, `src/handlers/get_login.rs`:

```rust
use crate::dps_backend::AppState;
use axum::extract::State;
use axum::response::Response;
use inertia_rs::axum::InertiaRequest;
use tracing::instrument;

use super::render_page;

/// `GET /login`
#[instrument(skip(state, inertia))]
pub async fn get_login(State(state): State<AppState>, inertia: InertiaRequest) -> Response {
  render_page(&state, &inertia, "Auth/Login", serde_json::json!({}))
}
```

Component/prop mapping to preserve exactly:

| File | Component | Props |
|---|---|---|
| `get_root.rs` | `Home` | `{}` |
| `get_login.rs` | `Auth/Login` | `{}` |
| `get_register.rs` | `Auth/Register` | `{}` |
| `get_login_success.rs` | `Auth/LoginSuccess` | `{}` |
| `get_password_change.rs` | `Auth/PasswordChange` | `{}` |
| `get_admin.rs` | `Admin/Home` | `{}` |
| `get_admin_users.rs` | `Admin/Users` | `{}` |
| `get_admin_sites.rs` | `Admin/Sites` | `{}` |
| `get_admin_sites_new.rs` | `Admin/SitesNew` | `{}` |
| `get_admin_sites_id_edit.rs` | `Admin/SitesEdit` | `{id}` from `Path<i64>` |

Route table:

```rust
let pages = Router::new()
  .route("/", get(crate::handlers::get_root))
  .route("/login", get(crate::handlers::get_login))
  .route("/register", get(crate::handlers::get_register))
  .route("/login-success", get(crate::handlers::get_login_success))
  .route("/password-change", get(crate::handlers::get_password_change))
  .route("/admin", get(crate::handlers::get_admin))
  .route("/admin/users", get(crate::handlers::get_admin_users))
  .route("/admin/sites", get(crate::handlers::get_admin_sites))
  .route("/admin/sites/new", get(crate::handlers::get_admin_sites_new))
  .route("/admin/sites/{id}/edit", get(crate::handlers::get_admin_sites_id_edit))
  .layer(VersionLayer::dynamic({ /* unchanged */ }));
```

### 5.1 `src/handlers/not_found.rs`

The router fallback moves out of `pages.rs` unchanged, with only the name normalised to its file stem:

```rust
use crate::dps_backend::AppState;
use axum::extract::State;
use axum::http::{StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use inertia_rs::axum::InertiaRequest;
use tracing::instrument;

use super::render_page;

/// Root fallback: API paths keep the plain-text 404; everything else renders the
/// Inertia `Error` page.
#[instrument(skip(state, inertia))]
pub async fn not_found(
  State(state): State<AppState>,
  uri: Uri,
  inertia: InertiaRequest,
) -> Response {
  // unchanged body
}
```

`src/dps_backend.rs:321` becomes `.fallback(crate::handlers::not_found)`.

### 5.2 Relocate the existing `pages.rs` tests

`src/handlers/pages.rs` contains 5 tests. They already run against the router
(`create_test_app()` + `oneshot`), so move them **verbatim** into `tests/route_tests.rs`:

- `test_pages_render_html_with_data_page_and_component` (loops the 9 static page URIs)
- `test_login_inertia_json_response`
- `test_admin_sites_edit_passes_id_prop`
- `test_not_found_api_path_keeps_plain_text`
- `test_not_found_non_api_path_renders_error_page`

Adapt only the plumbing to the helpers already in that file (`create_app()`, `send()`,
`body_bytes()`); do not change a single assertion. Do **not** add new cases; no handler file gets a
`#[cfg(test)]` block.

Delete `src/handlers/pages.rs` (its 10 endpoint handlers are now in `get_*.rs`, its fallback in
`not_found.rs`, its `render_page` in `mod.rs`, its tests in `tests/route_tests.rs`).

### Phase 5 gate

`mise exec -- cargo test --quiet` green, with the 5 relocated tests running in the `route_tests` binary.

---

## Phase 6 — Cleanup and verification

1. `ls src/handlers` shows exactly 36 entries: `mod.rs`, `error.rs`, the 33 endpoint files, and
   `not_found.rs`. No `auth.rs` / `users.rs` / `roles.rs` / `sites.rs` / `system.rs` / `pages.rs`, no
   subdirectories.
2. `grep -rn "handlers::" src/dps_backend.rs` — every referenced handler is a flat module path
   (`crate::handlers::get_users_id`) and no route path, method, or chaining order changed. Diff the
   route lines specifically: they must match the previous file line-for-line except for the handler
   paths.
3. Each handler file (33 endpoints + `not_found.rs`) contains exactly one `pub async fn`, whose name
   equals the file stem: `get_users_id.rs` -> `get_users_id`, `not_found.rs` -> `not_found`.
4. `grep -rn "cfg(test)" src/handlers/` returns nothing — no tests were added.
5. `README.md` REST endpoint table: routes, methods, request bodies, and permission columns are
   unchanged, so the table must not need edits — verify it against `src/dps_backend.rs` anyway
   (`AGENTS.md` requires this check whenever handlers change).
6. `AGENTS.md`: the "Handlers (REST)" section says handlers live in "one module per resource
   (`auth.rs`, `sites.rs`, ...)". Update it to:
   - `src/handlers/` is flat: one file per endpoint, named `<method>_<path>.rs`
     (e.g. `get_users_id.rs`, `post_auth_register.rs`)
   - the function name equals the file name
   - `mod.rs` declares each endpoint module and re-exports its handler, so routes read
     `get(crate::handlers::get_users)`
   - `mod.rs` also holds `attach_cookie` and `render_page`; `error.rs` holds `ApiError`
   - the router fallback lives in `not_found.rs`
   - handler tests are not written yet (they arrive with the controller removal)
7. Final commands:

   ```bash
   mise exec -- cargo test --quiet
   mise exec -- cargo clippy --allow-dirty --fix
   mise exec -- cargo fmt
   ```

## Risks and mitigations

| Risk | Mitigation |
|---|---|
| Renaming 33 functions breaks the route table | Compile errors point at every stale path; each phase's gate runs the full suite, and `tests/route_tests.rs` asserts every route is still mounted |
| Nothing enforces that a file name matches its route, so `get_users_id.rs` could diverge from `GET /users/{id}` | The Endpoint inventory is the source of truth; Phase 6 step 3 requires name == file stem == route |
| A flat directory of 36 files is harder to browse than 6 grouped ones | Names sort by method then resource (`get_*`, `patch_*`, `post_*`), and the route table lists them in the same shape |
| `pages.rs` tests could be lost in the move | Phase 5.2 lists all 5 by name and forbids assertion changes; the Phase 5 gate runs them in `route_tests` |
| `render_page` moving to `mod.rs` drags Inertia imports into the module root | Only `mod.rs` imports it; endpoint files just `use super::render_page;` |

## Out of scope

- Deleting or changing `src/controllers/` (that is the separate controller-collapse plan).
- Adding handler tests, or moving controller tests up into the endpoint files.
- Any change to routes, DTOs, services, queries, or dependencies.
- Deciding what to do with `pub(crate)` visibility of `attach_cookie` beyond keeping it in `mod.rs`.

---

## Implementation outcome

Implemented on 2026-10-31.

### Shipped as planned

- All 33 endpoints extracted into one file each, with the function name equal to the file stem
  (`get_users_id.rs` -> `pub async fn get_users_id`, `post_roles_id_default.rs` ->
  `pub async fn post_roles_id_default`), plus `not_found.rs` for the router fallback.
- Every route path, method, and chaining order in `src/dps_backend.rs` stayed byte-identical; only the
  handler paths changed.
- `pages.rs` dissolved: its 10 page handlers became endpoint files, its `render_page` helper moved to
  `src/handlers/mod.rs`, its `not_found` became `not_found.rs`, and its 5 tests moved to
  `tests/route_tests.rs` with assertions unchanged.
- `attach_cookie` remained in `src/handlers/mod.rs`; `error.rs` continued to own `ApiError`.
- No handler tests were added (no `#[cfg(test)]` anywhere under `src/handlers/`).

### Deviations

1. **Phase 0's gate could not be green in isolation.** The Phase 0 `mod.rs` snippet declared only
   `get_health` and `get_server_timestamp`, which unregisters `auth` / `users` / `roles` / `sites` /
   `pages` and leaves the crate uncompilable (`E0433: could not find ... in handlers`). The pilot was
   therefore followed by the remaining phases before the suite was run; the single final run covers
   every gate's verification. Nothing else in the phase plan changed.
2. **Stale `pages.rs` references outside the REST table.** Phase 6 step 5 required verifying that the
   README REST endpoint table still matched `src/dps_backend.rs` (it did, no edits needed), but
   `README.md` and `frontend/README.md` also pointed readers at `src/handlers/pages.rs` for page
   handlers. Those four references were updated because this plan made them wrong.

### Follow-up: `src/handlers/` was split into `api/` and `pages/`

After this plan landed, the flat directory was grouped by **contract** rather than by resource. API and
page handlers share no middleware, no session model, no error type, and no response type, so they no
longer sit side by side:

```
src/handlers/
  mod.rs                          # pub mod api; pub mod pages; + root re-exports
  get_health.rs                   #  GET /health (root router, outside /{api_path})
  not_found.rs                    #  root fallback (spans both namespaces)
  api/
    mod.rs                        #  mod/pub use for 22 endpoints, private attach_cookie
    error.rs                      #  ApiError (re-exported as handlers::ApiError)
    delete_roles_id.rs            #  DELETE /roles/{id}
    delete_sites_id.rs            #  DELETE /sites/{id}
    delete_users_id.rs            #  DELETE /users/{id}
    get_auth_me.rs                #  GET /auth/me
    get_role_permissions.rs       #  GET /role-permissions
    get_roles.rs                  #  GET /roles
    get_roles_id.rs               #  GET /roles/{id}
    get_server_timestamp.rs       #  GET /server-timestamp
    get_sites.rs                  #  GET /sites
    get_sites_id.rs               #  GET /sites/{id}
    get_users.rs                  #  GET /users
    get_users_id.rs               #  GET /users/{id}
    patch_auth_password.rs        #  PATCH /auth/password
    patch_roles_id.rs             #  PATCH /roles/{id}
    patch_sites_id.rs             #  PATCH /sites/{id}
    patch_users_id.rs             #  PATCH /users/{id}
    post_auth_login.rs            #  POST /auth/login
    post_auth_logout.rs           #  POST /auth/logout
    post_auth_register.rs         #  POST /auth/register
    post_roles.rs                 #  POST /roles
    post_roles_id_default.rs      #  POST /roles/{id}/default
    post_sites.rs                 #  POST /sites
  pages/
    mod.rs                        #  mod/pub use for 10 pages, pub(super) render_page
    get_admin.rs                  #  GET /admin
    get_admin_sites.rs            #  GET /admin/sites
    get_admin_sites_id_edit.rs    #  GET /admin/sites/{id}/edit
    get_admin_sites_new.rs        #  GET /admin/sites/new
    get_admin_users.rs            #  GET /admin/users
    get_login.rs                  #  GET /login
    get_login_success.rs          #  GET /login-success
    get_password_change.rs        #  GET /password-change
    get_register.rs               #  GET /register
    get_root.rs                   #  GET /
```

38 files total: 33 endpoint files + `not_found.rs` (all still one `pub async fn` each, name == stem),
plus `handlers/mod.rs`, `api/mod.rs`, `api/error.rs`, and `pages/mod.rs`.

Why `pages/` and not `frontend/` or `inertia/`: the crate already uses "frontend" for the Vue app
(`frontend/`) and for asset resolution (`src/frontend/`), so `handlers::frontend` would be a third
meaning; `inertia/` names the mechanism rather than the content. `pages` matches `frontend/src/Pages/`,
the `pages` router local in `build_root`, and the plan-era `pages.rs`.

What the split changed, beyond paths:

| Item | Before | After |
|---|---|---|
| Helper `attach_cookie` | `handlers/mod.rs`, `pub(crate)` | `api/mod.rs`, private (only api handlers use it) |
| Helper `render_page` | `pages.rs` private fn | `pages/mod.rs`, `pub(super)` (also reached by `not_found.rs`) |
| `ApiError` | `handlers/error.rs` | `api/error.rs`, re-exported as `handlers::ApiError` (public path preserved) |
| Handler imports | `crate::handlers::error::ApiError` / `crate::handlers::attach_cookie` | `super::error::ApiError` / `super::attach_cookie` |
| Route table | `crate::handlers::get_users` | `crate::handlers::api::get_users` / `crate::handlers::pages::get_login` |
| `handlers/mod.rs` | module decls + helpers | module decls + `pub use api::ApiError` + root re-exports only |

`get_health.rs` and `not_found.rs` stayed at the root deliberately: the former is mounted on the root
router outside `/{api_path}`, and the latter branches on `api_path` to serve both namespaces.

The split also removes the one collision class the flat layout had: a future page at `/sites`,
`/users`, or `/roles` would have produced `get_sites.rs` / `get_users.rs` / `get_roles.rs` and clashed
with the API handlers of the same names. With the split, both can coexist
(`api/get_sites.rs` and `pages/get_sites.rs`).

### Verification

- `mise exec -- cargo test --quiet` green after the flat split and again after the `api/` / `pages/`
  split (including the 5 relocated tests running in the `route_tests` binary).
- `mise exec -- cargo clippy --allow-dirty --fix` clean; `mise exec -- cargo fmt` applied.
- Invariant check re-run over `api/` and `pages/`: every endpoint file contains exactly one
  `pub async fn`, whose name equals the file stem; `grep -rn "cfg(test)" src/handlers/` returns
  nothing.
- `AGENTS.md`, `README.md`, and `frontend/README.md` describe the final `api/` + `pages/` layout. The
  README REST endpoint table was verified against `src/dps_backend.rs` and needed no changes.

### Effect on this plan's conventions

The naming rules still hold, now scoped per directory: `<method>_<path>.rs` (slashes and `{...}`
replaced by underscores), function name equals file stem, route paths keep their hyphens. The only
translation step added is the namespace: an endpoint under `/{api_path}` lives in `api/`, an Inertia
page lives in `pages/`, and `get_health` / `not_found` live at the `handlers/` root.
