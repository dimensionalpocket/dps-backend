# Plan: request DTOs as the handler → first-level service payload

## Date Created

2026-11-02@16:32

## Status

**Partially implemented, slice by slice.** This plan records the target boundary between REST handlers, request
DTOs, and services. The `Site` slice in plan `01` adopted the request-DTO-as-service-payload rule, deleted
`CreateSiteData`/`UpdateSiteData`, and completed its `Site` migration on 2026-12-15. The `Role` slice completed
Phase 2 on 2026-12-15: `CreateRoleService`/`UpdateRoleService` take request DTOs directly and
`CreateRoleData`/`UpdateRoleData` are deleted with the role query objects. The `User` slice completed Phase 4 on
2026-12-15: `UpdateUserService` takes `UpdateUserRequest` directly and returns the updated `User` with its included
`role` association, and `UpdateUserData` is deleted with the user query objects. The frontend empty-string
prerequisite described in plan `02` is also complete. Phase 3 (Auth) remains to follow the same pattern.

Related plans:

- [`01-average-record-query-layer-evaluation.md`](01-average-record-query-layer-evaluation.md) — model/query-layer
  replacement.
- [`02-site-dto-model-ergonomics.md`](02-site-dto-model-ergonomics.md) — `Site` guide for request DTO → annotated
  model → `save()`. The `Site` slice adopts this plan’s rule; later models follow the same pattern.

## Summary

Today, several handlers do work that belongs to services: they build `*Data` objects, apply defaults, and run
request validators. The same request fields are then copied again into another struct before reaching the service
or query.

The target is:

```text
HTTP request
  -> handler: extract + authorize + call one first-level service + render response
  -> first-level service: receives the request DTO, validates, builds domain objects, calls lower-level services
  -> lower-level services: receive domain objects/primitives, never HTTP request DTOs
  -> model: save()/save_within() validates persisted invariants
```

`*Data` objects become query-only inputs while the query layer exists. Since query objects are being removed by the
`average-record` migration, those `*Data` types disappear too. Request DTOs become the base payload between a handler
and a first-level service.

“First-level service” is a role, not a naming convention. Do **not** add an `Orchestrator` suffix or a parallel
`*Orchestrator` module. Existing names such as `CreateSiteService`, `UpdateUserService`, and `AuthRegisterService`
remain valid.

## Current state

### Request DTOs

All request DTOs live in `src/types/http/requests.rs`:

| DTO | Fields | Used by |
|---|---|---|
| `RegisterRequest` | `username`, `password`, `password_confirmation` | `post_auth_register` |
| `LoginRequest` | `username`, `password` | `post_auth_login` |
| `ChangePasswordRequest` | `current_password`, `new_password`, `new_password_confirmation` | `patch_auth_password` |
| `AddSiteRequest` | `slug`, `subdomain`, `port`, `protocol`, `metadata_json` | `post_sites` |
| `UpdateSiteRequest` | `slug`, `subdomain`, `port`, `protocol`, `metadata_json` | `patch_sites_id` |
| `UpdateUserRequest` | `name`, `role_id`, `password`, `password_confirmation`, `metadata_json` | `patch_users_id` |
| `AddRoleRequest` | `name`, `permissions` | `post_roles` |
| `UpdateRoleRequest` | `name`, `permissions` | `patch_roles_id` |

### Current handler/service boundary

| Handler | Current call | Current problem |
|---|---|---|
| `post_auth_register` | `AuthRegisterService::run(conn, &request.username, &request.password, &request.password_confirmation, config)` | Handler passes pieces of the DTO as positional arguments. |
| `post_auth_login` | `AuthLoginService::run(conn, &request.username, &request.password, config)` | Handler passes pieces of the DTO as positional arguments. |
| `patch_auth_password` | `UpdateUserPasswordService::run(conn, actor.id, &request.current_password, &request.new_password, &request.new_password_confirmation)` | Handler passes pieces of the DTO as positional arguments. |
| `post_sites` | Builds `CreateSiteData { ... }` then `CreateSiteService::run(conn, data)` | Handler builds a service/query data object. |
| `patch_sites_id` | Builds `UpdateSiteData { ... }` then `UpdateSiteService::run(conn, id, data)` | Handler builds a data object and maps `Option<T>` → `Option<Option<T>>`. |
| `post_roles` | Builds `CreateRoleData { ..., is_default: false }` then `CreateRoleService::run(conn, data)` | Handler applies the `is_default = false` domain rule. |
| `patch_roles_id` | Builds `UpdateRoleData { id, ... }` then `UpdateRoleService::run(conn, id, data)` | Handler builds a data object and duplicates the path ID. |
| `patch_users_id` | Runs `ValidatePasswordConfirmationService`, builds `UpdateUserData`, passes password separately | Handler owns request validation and data construction. |

### Current `*Data` objects

These are currently passed to services and/or queries:

- `CreateSiteData`, `UpdateSiteData`
- `CreateRoleData`, `UpdateRoleData`
- `CreateUserData`, `UpdateUserData`, `UpdateUserPasswordData`

Under the target architecture, `*Data` objects are **query-object inputs only**. They must never be received by a
handler or a lower-level service. They disappear when the query layer disappears.

## Target responsibilities

### Handler

A handler should only:

1. extract path/query/body (`Path`, `Query`, `Json<T>`);
2. acquire the connection;
3. authenticate/authorize per the current `AGENTS.md` rule;
4. call **one domain first-level service** with the request DTO plus any path/context values;
5. render the response, attach cookies/headers, and map domain errors to `ApiError`.

Response helpers (`GenerateSessionCookieService`, `attach_cookie`) and authentication/authorization services remain
handler-side; “one first-level service” refers to the domain operation for the endpoint.

A handler must not:

- construct a `*Data` object;
- validate request fields;
- run `Validate*Service` (including `ValidatePasswordConfirmationService`);
- hash passwords;
- apply defaults such as `protocol = "https"` or `is_default = false`;
- merge PATCH fields into a model;
- call multiple domain services to complete one request.

### First-level service

A first-level service:

1. receives the request DTO directly, plus path/context values such as `id`, the acting user, or `DpsConfig`;
2. runs request-level validation and cross-field checks;
3. applies defaults and normalization;
4. builds the model or other domain objects;
5. calls lower-level services with those domain objects/primitives;
6. returns the domain result and maps library/database errors to its domain error type.

It may be a thin coordinator, but it owns the request-to-domain conversion. It must not pass the request DTO to a
lower-level service.

### Lower-level service

A lower-level service:

- receives domain models, domain value objects, or primitives;
- never receives a request DTO;
- stays single-purpose (`ValidatePasswordConfirmationService`, `GeneratePasswordHashService`, `CreateUserService`,
  `CreateSessionService`, etc.);
- can be reused by HTTP, CLI, tests, jobs, or other services.

### Request DTO

- Request DTOs are the payload from handler to first-level service.
- They may contain transient fields (`password`, `password_confirmation`, `current_password`) that never reach the
  model.
- Path parameters (`id`) and context (`actor`, `config`) are passed separately, not injected into the DTO.
- DTOs stay in `src/types/http/requests.rs` for now. Whether to move them to a neutral module such as
  `src/types/requests/` is an open question (see below).
- Serde remains responsible for JSON shape and field types. Semantic request validation belongs to the first-level
  service.

### Validation ownership

| Layer | Owns |
|---|---|
| `Json<T>` / serde | JSON syntax, object shape, field types, required fields |
| Request DTO annotations (future) | Declarative request-field rules, if adopted |
| First-level service | Cross-field rules (password confirmation), defaults, normalization, authorization-adjacent checks, uniqueness, orchestration |
| Model `save()` / `save_within()` | Persisted field invariants via annotated `validator` rules and `validate_custom` |
| Database | `NOT NULL`, `UNIQUE`, `CHECK`, foreign keys |

Serde rejection still happens before the handler. If it must use the API’s error envelope, that is a custom JSON
extractor concern, not a reason to move JSON decoding into services.

### Logging and secrets

Request DTOs now travel into services and may contain `password`, `password_confirmation`, `current_password`, or
`new_password`.

- `#[instrument(skip(request))]` on every first-level service that receives such a DTO.
- Never `Debug`-log a request DTO or include it in an error message.
- Log only safe identifiers such as `user_id`, `site_id`, or `username` where appropriate.
- Keep the existing password-logging tests green; add a test when a new service starts receiving a secret-bearing
  DTO.

No new dependencies are required for this refactor.

## Target examples

These examples show the end state after the `average-record` model migration. The transition section below covers
the intermediate form where `*Data` objects still feed query objects.

### `Site` create

Handler:

```rust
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

  let site = CreateSiteService::run(&mut main_conn, request).await?;

  Ok((StatusCode::CREATED, Json(SiteResponse::from(site))).into_response())
}
```

First-level service:

```rust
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
      subdomain: request.subdomain,
      port: request.port,
      protocol: request.protocol.unwrap_or_else(|| "https".to_string()),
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
```

`CreateSiteData` is not involved. The `Site` migration replaces the site query objects and deletes
`CreateSiteData`; for a domain that still has query objects, a first-level service may temporarily construct the
corresponding `*Data` object **internally** and pass it to its query. The handler still passes only
`AddSiteRequest`.

### `Site` update

Handler:

```rust
let site = UpdateSiteService::run(&mut main_conn, id, request).await?;
```

First-level service:

```rust
pub struct UpdateSiteService;

impl UpdateSiteService {
  pub async fn run(
    main_conn: &mut SqliteConnection,
    id: i64,
    request: UpdateSiteRequest,
  ) -> Result<Site, SiteError> {
    let mut tx = main_conn.begin().await?;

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
      site.subdomain = subdomain;
    }
    if let Some(port) = request.port {
      site.port = port;
    }
    if let Some(protocol) = request.protocol {
      site.protocol = protocol;
    }
    if let Some(metadata_json) = request.metadata_json {
      site.metadata_json = metadata_json;
    }

    site
      .save_within(&mut tx)
      .await
      .map_err(|error| map_site_error(error, id))?;

    tx.commit().await?;
    Ok(site)
  }
}
```

`UpdateSiteData` is not involved. The `Option<Option<T>>` semantics live in `UpdateSiteRequest`, and the service
applies them.

### `User` update: validation and hashing move into the service

Handler:

```rust
pub async fn patch_users_id(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Path(id): Path<i64>,
  Json(request): Json<UpdateUserRequest>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  AuthorizePermissionService::run(
    &mut main_conn,
    &session,
    state.config.as_ref(),
    &["can_edit_user"],
  )
  .await?;

  let user = UpdateUserService::run(&mut main_conn, id, request).await?;

  Ok(Json(UserResponse::from(user)).into_response())
}
```

`UpdateUserService` returns `UserWithRole` (or a result object containing the updated user and role), so the handler
does not issue a second read query after the mutation:

```rust
pub struct UpdateUserService;

impl UpdateUserService {
  pub async fn run(
    main_conn: &mut SqliteConnection,
    user_id: i64,
    request: UpdateUserRequest,
  ) -> Result<UserWithRole, UserError> {
    let password_to_update = ValidatePasswordConfirmationService::run(
      request.password.as_deref(),
      request.password_confirmation.as_deref(),
    )?;

    let current_user = GetUserByIdQuery::run(main_conn, user_id)
      .await
      .map_err(UserError::DatabaseError)?
      .ok_or(UserError::UserNotFound(user_id))?;

    if let Some(name) = &request.name {
      ValidateUserNameService::run(name)?;

      if name != &current_user.name {
        if let Some(_existing_user) = GetUserByNameQuery::run(main_conn, name).await? {
          return Err(UserError::UsernameAlreadyExists(name.to_string()));
        }
      }
    }

    let password_hash = match password_to_update {
      Some(password) => {
        ValidateUserPasswordService::run(&password)?;
        Some(GeneratePasswordHashService::run(&password)?)
      }
      None => None,
    };

    // Build the updated User here (or call a lower-level service with a domain object).
    // The request DTO stops at this service.
    let updated_user = UpdateUserQuery::run(
      main_conn,
      UpdateUserData {
        id: user_id,
        name: request.name,
        role_id: request.role_id,
        password_hash,
        metadata_json: request.metadata_json.map(Some),
      },
    )
    .await
    .map_err(UserError::DatabaseError)?;

    GetUserByIdWithRoleQuery::run(main_conn, updated_user.id)
      .await
      .map_err(UserError::DatabaseError)?
      .ok_or(UserError::UserNotFound(updated_user.id))
  }
}
```

This is the transitional form while queries still exist: the first-level service constructs `UpdateUserData`
internally. After the `average-record` migration, it constructs/updates the model instead, and `UpdateUserData`
disappears.

### `Role` create: defaults move into the service

Handler:

```rust
let role = CreateRoleService::run(&mut main_conn, request).await?;
```

First-level service:

```rust
pub struct CreateRoleService;

impl CreateRoleService {
  pub async fn run(
    main_conn: &mut SqliteConnection,
    request: AddRoleRequest,
  ) -> Result<Role, RoleError> {
    // Validate name, permissions, uniqueness; apply is_default = false.
    // Build Role (or transitional CreateRoleData) here.
  }
}
```

The handler no longer sets `is_default: false`.

### `Auth` services

First-level auth services receive their request DTOs:

```rust
AuthRegisterService::run(&mut main_conn, request, state.config.as_ref()).await?;
AuthLoginService::run(&mut main_conn, request, state.config.as_ref()).await?;
UpdateUserPasswordService::run(&mut main_conn, actor.id, request).await?;
```

`AuthRegisterService` keeps running the password-confirmation check inside the service. `UpdateUserPasswordService`
keeps validating the current/new password and hashing inside the service. Handlers only authenticate/authorize and
render responses.

## Transition while the query layer still exists

The refactor does not require the query layer to be gone first, but it must not reintroduce `*Data` outside queries.

Allowed during transition:

- first-level service receives the request DTO;
- first-level service constructs a `*Data` object internally;
- first-level service passes that `*Data` object to a query object;
- handlers and lower-level services do not see `*Data`.

Not allowed:

- handler constructs `*Data`;
- lower-level service receives `*Data`;
- request DTO is passed to a query object or model;
- `*Data` survives after its query is deleted.

Preferred order: land this refactor per domain **after or alongside** that domain’s `average-record` slice, so the
first-level service immediately constructs models instead of temporary `*Data` objects.

## Migration phases

No REST routes or response shapes change. No README REST endpoint table update is required.

### Phase 0 — Conventions and inventory

- Decide the request DTO module location (`src/types/http/requests.rs` vs a neutral module).
- Record request-null semantics: use `Option<T>` when `null` means “unchanged/invalid”, and `Option<Option<T>>` when
  `null` must explicitly clear a column. The request DTO owns that distinction; the service applies it.
- Record the handler/service rules in `AGENTS.md`:
  - handlers pass request DTOs to one first-level service;
  - handlers do not build `*Data`, run request validators, hash passwords, or apply domain defaults;
  - `*Data` is query-only during the transition;
  - lower-level services receive domain values, not request DTOs.
- Add or update tests that assert handlers call the first-level service with the request DTO.

### Phase 1 — `Site`

Sub-tasks, services first, handlers last:

1. Change `CreateSiteService::run` to take `AddSiteRequest`; delete `CreateSiteData` and assemble the model
   directly from the request DTO.
2. Change `UpdateSiteService::run` to take `id` + `UpdateSiteRequest`; delete `UpdateSiteData`, apply the request’s
   null semantics, and merge into the loaded model. Use `Option<Option<T>>` in `UpdateSiteRequest` where `null` must
   clear a column; otherwise keep `Option<T>`.
3. Update service unit tests to construct request DTOs.
4. Change `post_sites` and `patch_sites_id` to pass the DTO directly.
5. Remove handler imports of `CreateSiteData`/`UpdateSiteData` and handler field mapping.

### Phase 2 — `Role` — DONE (2026-12-15)

1. `CreateRoleService::run(conn, AddRoleRequest)` moves name/permission validation and `is_default = false` into the
   service.
2. `UpdateRoleService::run(conn, id, UpdateRoleRequest)` removes the handler-built `UpdateRoleData` and duplicate
   `id`.
3. Update tests; handlers pass DTOs directly.

### Phase 3 — Auth

1. `AuthRegisterService::run(conn, RegisterRequest, config)` replaces positional username/password/confirmation
   arguments; the confirmation check stays inside the service.
2. `AuthLoginService::run(conn, LoginRequest, config)` replaces positional username/password arguments.
3. `UpdateUserPasswordService::run(conn, user_id, ChangePasswordRequest)` replaces positional password arguments.
4. Handlers only authenticate/authorize and render responses.

### Phase 4 — `User` — DONE (2026-12-15)

1. `UpdateUserService::run(conn, id, UpdateUserRequest)` owns `ValidatePasswordConfirmationService`, password
   validation/hashing, username checks, and model construction. It returns the updated `User` with its included
   `role` association (`User.role`), so the handler does not run a follow-up read query. (The plan originally named
   `UserWithRole`; `average-record` 0.7.0 `belongs_to` support replaced that wrapper.)
2. `patch_users_id` passes the request DTO directly to `UpdateUserService::run` and renders `TryFrom<User>`;
   `UpdateUserData` and `GetUserByIdWithRoleQuery` are deleted.
3. Update service and route tests.

### Phase 5 — Cleanup

- Delete `*Data` types as their query objects disappear (tracked by the `average-record` plan).
- Remove any remaining `from`/`into` conversions that existed only for handler → service data.
- Verify no handler imports a `*Data` type or a request validator.
- Update `AGENTS.md` service/handler sections.
- No README endpoint-table change.

## Acceptance criteria

- Every mutating handler calls exactly one domain first-level service with the request DTO plus path/context values.
- No handler constructs `*Data`, runs `Validate*Service`, hashes a password, or applies a domain default.
- No handler issues a follow-up read query to assemble the response when the first-level service can return the
  needed result.
- No lower-level service accepts a request DTO or `*Data`.
- `*Data` is defined in query modules and constructed only inside first-level services while queries exist; it is
  deleted with its query.
- Request validation lives in the first-level service; persisted field validation lives in the model.
- Service tests construct request DTOs and cover success/error paths.
- Logging never includes request DTOs that can contain passwords or tokens.
- REST routes, status codes, response shapes, and the README endpoint table are unchanged.

## Risks and trade-offs

| Risk | Impact | Mitigation |
|---|---|---|
| Services depend on `src/types/http/requests.rs` | Layer coupling | Accept explicitly; or move request DTOs to a neutral `src/types/requests/` module later |
| Request DTOs containing passwords enter service logs | Secret leakage | `#[instrument(skip(request))]`, never `Debug`-log request DTOs, keep password logging tests passing |
| First-level services become large “do-everything” services | Hard to maintain | Keep lower-level services single-purpose; first-level service owns only request validation, conversion, orchestration |
| Request validation duplicates model validation | Drift | Define ownership per rule; request rules for transient/cross-field data, model rules for persisted invariants |
| `*Data` removal is blocked by query migration | Temporary duplication | Allow internal construction only inside first-level services; delete with the query |
| Positional service arguments change to DTOs | API churn inside repo | Mechanical per-domain slices with service tests before handler changes |
| Handler tests bypass service behavior | Coverage gaps | Keep route/integration tests for HTTP behavior; add service tests for validation/orchestration |
| Request DTOs mix transport and domain concerns | Future friction | Keep serde attributes and request-only fields in the DTO; do not pass DTOs below the first-level service |

## Open questions

1. Should request DTOs remain in `src/types/http/requests.rs`, or move to a neutral `src/types/requests/` module now
   that services import them?
2. Are request DTOs annotated with `validator` rules and validated at first-level service entry, or do first-level
   services call the existing `Validate*Service` functions? Recommended for now: service calls the existing
   validators; DTO annotations are a separate decision.
3. Should first-level services take request DTOs by value (natural for create/update) or by reference (natural for
   read-only/login)? Recommended: by value for mutating flows, borrowed only when ownership is unnecessary.
4. Do we keep authorization in handlers (current `AGENTS.md` rule), or eventually move it into first-level services?
   This plan assumes authorization stays in handlers.
5. Do any first-level services need to return response DTOs, or do handlers keep rendering response DTOs from
   models/results? Recommended: handlers keep rendering.
6. Should `ChangePasswordRequest` and `UpdateUserRequest` share a password-change value object, or remain separate
   DTOs with separate service entry points? Keep separate until duplication proves painful.

## Non-goals

- No route, status-code, or response-shape changes.
- No new validation library.
- No `Orchestrator` naming or `*Orchestrator` modules.
- No moving authorization out of handlers.
- No bulk/async job API redesign.
- No change to the `average-record` model layer in this plan; query/model migration remains in plan `01`.
