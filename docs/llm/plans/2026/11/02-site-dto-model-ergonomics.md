# Guide: typed `Site` DTO → model → `save()`

## Date Created

2026-11-02@16:08

## Last Updated

2026-12-15 — **Slice 1 (`Site`) implemented:** the annotated `Site` model, `validator` slug rules, request-DTO
services, transactional PATCH with `409` concurrency handling, subdomain normalization, and millisecond timestamp
updates are in place. This guide documents the completed reference slice.

2026-12-15 — frontend empty-string prerequisite completed: Site forms send raw strings, empty `port` submits as
`null`, `UpdateSiteRequest.port` distinguishes absent from `null`, and protocol normalization lives in
`src/utils/normalize_protocol.rs`. **Subdomain policy decided:** empty/whitespace `subdomain` normalizes to `None`
(`NULL`) and non-empty values are trimmed during the `Site` service conversion; this is not a model setter.

2026-11-02 — removed the `CreateSiteData` / `UpdateSiteData` service layer. The request DTO is now the service
payload; the annotated `Site` model is assembled directly by the service during the `Site` migration. The frontend
empty-string fix is a prerequisite for that migration.

## Purpose

This guide fixes the ergonomics for the `average-record` refactor using `Site` as the reference slice.
It assumes **models are annotated** with `validator` rules; `save()` / `save_within()` are the canonical
enforcement point for persisted field invariants.

The flow is:

```text
HTTP JSON
  -> typed request DTO         (serde: top-level shape, types, presence)
  -> first-level service       (validates, applies defaults, assembles the model)
  -> Site model                (plain Rust values)
  -> site.save()/save_within() (model field validation + validate_custom + DML)
```

The request DTO is the service payload. **Do not create a second `CreateSiteData` / `UpdateSiteData` layer.** Those
types are removed as part of the `Site` migration to `average-record`; the service assembles `Site` directly from
`AddSiteRequest` / `UpdateSiteRequest`.

[`03-request-dto-service-boundary.md`](03-request-dto-service-boundary.md) generalizes this rule for the other
models: request DTOs go directly to first-level services, and `*Data` objects become query-only until they disappear.

The model is **never** deserialized directly from the request. The service copies allowed fields into the model
explicitly; this is the mass-assignment boundary.

## 1. Typed request DTOs

```rust
// src/types/http/requests.rs
use serde::{Deserialize, Deserializer};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddSiteRequest {
  pub slug: String,
  pub subdomain: Option<String>,
  pub port: Option<i64>,
  pub protocol: Option<String>,
  pub metadata_json: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSiteRequest {
  pub slug: Option<String>,

  // absent => None          (leave unchanged)
  // null   => Some(None)    (clear the column)
  // value  => Some(Some(v)) (set the column)
  #[serde(default, deserialize_with = "double_option")]
  pub subdomain: Option<Option<String>>,

  #[serde(default, deserialize_with = "double_option")]
  pub port: Option<Option<i64>>,

  pub protocol: Option<String>,

  #[serde(default, deserialize_with = "double_option")]
  pub metadata_json: Option<Option<String>>,
}

fn double_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
  D: Deserializer<'de>,
  T: Deserialize<'de>,
{
  Option::<T>::deserialize(deserializer).map(Some)
}
```

Consequences at the HTTP boundary:

- Unknown properties are ignored by serde by default. Use `#[serde(deny_unknown_fields)]` only where silent
  typos are unacceptable.
- Wrong JSON types and missing required fields are rejected by serde before the handler runs.
- For nullable PATCH fields, `null` is distinguishable from “field absent”.
- `slug` and `protocol` use `Option<String>`, so `null` is currently indistinguishable from absent and therefore
  means “leave unchanged”. Use `Option<Option<String>>` for them too if clearing must be supported.

### Prerequisite: frontend empty-string fix (complete)

**Status (2026-12-15):** completed. The forms now send the actual string values, `parsePort` sends `null` for an
empty port, and `UpdateSiteRequest.port` preserves absent vs explicit `null`. Protocol normalization lives in
`src/utils/normalize_protocol.rs`. `subdomain` reaches the backend as `""`; the completed `Site` slice normalizes
empty/whitespace values to `None` (`NULL`) and trims non-empty values.

The original issue was that the Site forms used:

```ts
subdomain.value || undefined
protocol.value || undefined
```

In JavaScript, `"" || undefined` evaluates to `undefined`, and `JSON.stringify` drops `undefined` object
properties. So empty fields are **omitted** from the request instead of being sent as `""`.

This must be fixed **before** the `average-record` Site conversion. The fix is to send the actual string values:

```ts
subdomain.value
protocol.value
```

and let the service interpret them:

- `protocol`: absent means unchanged on PATCH; empty/whitespace means `"https"`;
- `subdomain`: empty/whitespace means `NULL`; non-empty values are trimmed. On PATCH, absent means unchanged and
  explicit `null` also clears to `NULL`;
- `port`: keep the form value as a string, trim it, and parse only when non-empty. Empty means JSON `null` (clear
  the nullable column), not omitted and not `""`. On PATCH, send `null` explicitly; the backend uses
  `Option<Option<i64>>`: absent = unchanged, `null` = clear, number = set. Otherwise require digits, an integer, and
  the backend’s valid range. Never send `""`, `NaN`, or a float. `JSON.stringify(NaN)` becomes `null`, so do not
  rely on it.
- `metadataJson`: if it becomes editable, define its empty-string policy too.

The frontend fix and the `Option<Option<i64>>` update to `UpdateSiteRequest` must land together, or a `null` port
still collapses to “absent” in the current handler.

Do not use field omission as the way to request a default or a clear.

## 2. Annotated model

This requires a direct `validator` dependency (`validator = { version = "0.21", features = ["derive"] }`),
even though `average-record` already pulls it in transitively.

```rust
// src/models/site.rs
use average_record::{Model, ModelHooks};
use validator::{Validate, ValidationError};

#[derive(Debug, Model, Validate)]
#[model(table = "sites", timestamps = "epoch_millis")]
pub struct Site {
  pub id: i64,
  pub created_ts: i64,
  pub updated_ts: i64,

  #[validate(custom(function = "validate_site_slug"))]
  pub slug: String,

  pub subdomain: Option<String>,
  pub port: Option<i64>,
  pub protocol: String,
  pub metadata_json: Option<String>,
}

impl ModelHooks for Site {}

/// Field-level slug rules. `save()` / `save_within()` run this before any DML.
fn validate_site_slug(slug: &str) -> Result<(), ValidationError> {
  if slug.trim().is_empty() {
    return Err(ValidationError::new("slug_required"));
  }

  if slug.len() < 3 {
    return Err(ValidationError::new("slug_too_short"));
  }

  if slug.len() > 20 {
    return Err(ValidationError::new("slug_too_long"));
  }

  if !slug
    .chars()
    .next()
    .is_some_and(|character| character.is_ascii_alphabetic())
  {
    return Err(ValidationError::new("slug_must_start_with_letter"));
  }

  if !slug
    .chars()
    .last()
    .is_some_and(|character| character.is_ascii_alphanumeric())
  {
    return Err(ValidationError::new("slug_must_end_with_alphanumeric"));
  }

  if !slug
    .chars()
    .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
  {
    return Err(ValidationError::new("slug_invalid_characters"));
  }

  Ok(())
}
```

`save()` / `save_within()` validate the final model state. On create that means the values supplied by the
service (including defaults such as `protocol = "https"`); on update it means the existing row after the
requested fields have been merged.

### Normalization lives in the service, not model setters

`average-record` models are plain Rust structs with public fields and no ActiveRecord-style assignment callbacks
(`normalizes`-style setters). `ModelHooks::before_create`/`before_update` run after field validation, and the plan
keeps `ModelHooks` empty. Normalize values in the first-level service before constructing or merging `Site`; the
model stores the normalized final values and field rules validate that state.

Add rules to other persisted fields the same way (for example `#[validate(range(min = 1, max = 65535))]`
on `port`); only annotated fields are checked by `save()`.

Because the model owns the slug rule, `ValidateSiteSlugService` is no longer called by the `Site` services.

## 3. Handlers: DTO → first-level service

```rust
// src/handlers/api/post_sites.rs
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

```rust
// src/handlers/api/patch_sites_id.rs
pub async fn patch_sites_id(
  State(state): State<AppState>,
  Extension(session): Extension<SessionContext>,
  Path(id): Path<i64>,
  Json(request): Json<UpdateSiteRequest>,
) -> Result<Response, ApiError> {
  let mut main_conn = acquire_main_conn(&state).await?;

  AuthorizePermissionService::run(
    &mut main_conn,
    &session,
    state.config.as_ref(),
    &["can_update_site"],
  )
  .await?;

  let site = UpdateSiteService::run(&mut main_conn, id, request).await?;

  Ok(Json(SiteResponse::from(site)).into_response())
}
```

The handler does not convert, validate, or touch model fields. It only authorizes, calls the first-level service
with the request DTO, and renders the response.

## 4. Create service: `AddSiteRequest` → `Site` → `save()`

Both Site services normalize the non-nullable protocol through one helper in
`src/utils/normalize_protocol.rs`:

```rust
pub fn normalize_protocol(protocol: Option<String>) -> String {
  protocol
    .map(|value| value.trim().to_string())
    .filter(|value| !value.is_empty())
    .unwrap_or_else(|| "https".to_string())
}
```

Nullable text is normalized through a sibling helper in `src/utils/normalize_optional_text.rs`:

```rust
pub fn normalize_optional_text(value: String) -> Option<String> {
  let value = value.trim();

  if value.is_empty() {
    None
  } else {
    Some(value.to_string())
  }
}
```

```rust
// src/services/site/create_site.rs
use average_record::Model;
use sqlx::SqliteConnection;

pub struct CreateSiteService;

impl CreateSiteService {
  pub async fn run(
    main_conn: &mut SqliteConnection,
    request: AddSiteRequest,
  ) -> Result<Site, SiteError> {
    let slug = request.slug.clone();

    let mut site = Site {
      id: 0,          // 0 = new record
      created_ts: 0,  // the library fills these on insert
      updated_ts: 0,
      slug: request.slug,
      subdomain: request.subdomain.and_then(normalize_optional_text),
      port: request.port,
      protocol: normalize_protocol(request.protocol),
      metadata_json: request.metadata_json,
    };

    // Runs the annotated field rules and validate_custom(), then INSERTs.
    site.save(main_conn).await.map_err(|error| {
      if let average_record::Error::Sqlite(sqlx_error) = &error {
        if is_unique_violation(sqlx_error) {
          return SiteError::SlugAlreadyExists(slug);
        }
      }

      map_site_error(error, 0)
    })?;

    // save() assigned site.id and the timestamps.
    Ok(site)
  }
}
```

## 5. Update service: `UpdateSiteRequest` → merge → `save_within()`

```rust
// src/services/site/update_site.rs
use average_record::Model;
use sqlx::SqliteConnection;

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

    // None             => leave unchanged
    // Some(value)      => set
    if let Some(slug) = request.slug {
      site.slug = slug;
    }

    // Option<Option<T>>:
    // None             => leave unchanged
    // Some(None)       => set NULL
    // Some(Some(value)) => set value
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

    // Validates the merged final model, then UPDATEs, inside this transaction.
    site
      .save_within(&mut tx)
      .await
      .map_err(|error| map_site_error(error, id))?;

    tx.commit().await?;
    Ok(site)
  }
}
```

Dropping `tx` on an early return rolls back, so a failed slug validation or uniqueness check leaves the row
untouched.

## 6. Error mapping used by both services

`SiteError` needs a structured validation variant so model errors are not flattened into prose:

```rust
// Additions to SiteError:
// Validation(Vec<average_record::ValidationError>),
// ConcurrentModification(i64),
```

```rust
fn is_unique_violation(error: &sqlx::Error) -> bool {
  error
    .as_database_error()
    .and_then(|database_error| database_error.code())
    .is_some_and(|code| code == "1555" || code == "2067")
}

fn is_concurrent(error: &sqlx::Error) -> bool {
  error
    .as_database_error()
    .and_then(|database_error| database_error.code())
    .is_some_and(|code| code == "517") // SQLITE_BUSY_SNAPSHOT
}

fn map_site_error(error: average_record::Error, id: i64) -> SiteError {
  match error {
    average_record::Error::Sqlite(sqlx_error) => {
      if is_concurrent(&sqlx_error) {
        SiteError::ConcurrentModification(id)
      } else {
        SiteError::DatabaseError(sqlx_error)
      }
    }
    average_record::Error::Validation(errors) => SiteError::Validation(errors),
    average_record::Error::Io(io_error) => SiteError::DatabaseError(sqlx::Error::Io(io_error)),
    average_record::Error::Record(message)
    | average_record::Error::Migration(message)
    | average_record::Error::Json(message) => {
      SiteError::DatabaseError(sqlx::Error::Protocol(message))
    }
  }
}
```

## 7. Layer responsibilities

| Layer | Owns | Must not own |
|---|---|---|
| `AddSiteRequest` / `UpdateSiteRequest` | JSON shape, field types, presence/null semantics | Domain rules, database access |
| Handler | Authorization, call the first-level service with the request DTO, response rendering | DTO conversion, model field mutation, request validation, business rules |
| `Site` model + `validator` annotations | Persisted field invariants (`slug`, future `port`, etc.) | Request-only rules (password confirmation), uniqueness |
| `save()` / `save_within()` | Running field rules + `validate_custom`, then DML | Deciding which request fields were present |
| `CreateSiteService` / `UpdateSiteService` | Request validation, field allowlist, defaults, model assembly, uniqueness checks, transaction boundaries | Reimplementing model field-format rules |
| `SiteError` / `ApiError` | Mapping validation, conflict, not-found, and database failures to HTTP | Inventing human-readable text for model errors |

## 8. Practical rules

1. Never call `serde_json::from_value::<Site>(request)`; construct `Site` field by field in the service.
2. Do not create `CreateSiteData` / `UpdateSiteData`; the request DTO is the service payload.
3. Keep model annotations as the single source of truth for persisted field invariants.
4. Keep uniqueness and other DB-dependent checks in services (`SlugAlreadyExists` → `409`).
5. Use `Option<Option<T>>` for nullable PATCH fields (`subdomain`, `port`, `metadataJson`) so explicit `null` is
   distinguishable from absence (`None` = absent/unchanged, `Some(None)` = clear, `Some(Some(v))` = set).
6. For `POST`, missing required fields are a serde error; defaults (such as `protocol = "https"`) are applied
   before `save()` so the model validates the final state.
7. For `PATCH`, load → merge → `save_within()` in one deferred transaction so validation and the update see the
   same snapshot.
8. Ignore unknown DTO fields by default; switch to `deny_unknown_fields` per endpoint if typo detection matters.
9. Serde rejections happen before the handler. If they must use the same `{"error": ...}` / structured
   validation envelope as model errors, add a custom JSON extractor; do not move JSON decoding into services.
10. Never convert an empty string to `undefined` in the frontend payload. `""` is meaningful and must reach the
    service; the service decides whether it means “default”, “clear”, or “invalid”. For `protocol`, empty or
    whitespace means `"https"`; absent means “unchanged” on PATCH. For `subdomain`, empty or whitespace normalizes
    to `NULL` and non-empty values are trimmed. For numeric `port`, send `null` for an empty form value because JSON
    has no empty integer.
