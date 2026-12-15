# Evaluation: replacing the query layer with `average-record`

## Date Created

2026-11-01@13:05

## Last Updated

2026-12-15 — **Slice 4 (cleanup) completed; query-layer migration complete:** removed the empty `src/queries/`
module and `pub mod queries;` export; removed the direct `chrono` dependency and sqlx's `chrono` feature (the
remaining transitive `chrono` use is from dependencies, not this crate); updated `AGENTS.md` database/service/
handler/timestamp rules and README query wording; final clippy/fmt, full test suite, and migration smoke run pass.

2026-12-15 — **Slice 3 (`User`) completed:** `average-record` pin bumped to `tag = "0.7.0"`; `User` now derives
`Model` with `timestamps = "epoch_millis"`, an empty `ModelHooks`, and
`#[model(belongs_to)] pub role: Option<Role>` (default FK `role_id`); the temporary `UserWithRole` wrapper and
`Role::deserialize_permissions` helper are removed. All 10 user query objects are deleted: the three joined reads
use `User::query().includes("role")?` (one `LEFT JOIN`, prefixed `Role` columns, automatic JSON permission decoding),
plain reads use `User::find` / `find query.first`, `CreateUserService` owns the default-role fallback,
`DeleteUserService` uses `find` → `destroy`, and `UpdateUserPasswordService` loads/mutates/saves the model.
`UpdateUserService::run(conn, id, UpdateUserRequest)` owns password confirmation/validation/hashing and username
checks, performs transactional read → mutate → `save_within` with `SQLITE_BUSY_SNAPSHOT` (517) →
`UserError::ConcurrentModification` → `409`, and returns the updated `User` with included `role` for the response.
`UserResponse`/`UserSummaryResponse` use fallible `TryFrom<User>`; `DeleteRoleService` counts users through the
model query. `UserError`/`PermissionError` map `average_record::Error` (including `Error::Validation`/`Error::Json`);
`002_create_users.sql` adds `CHECK (id != 0)`; `schema.sql` and README host-pin docs updated; user service/route
coverage expanded. Slice 4 cleanup remains.

2026-12-15 — **`average-record` `0.7.0` released; R3 resolved.** Named `belongs_to` associations ship via
`#[model(belongs_to)]` and `Query::includes`. `User` declares
`#[model(belongs_to)] pub role: Option<Role>` (default FK `role_id`); the three joined user reads use
`User::query().includes("role")?` (one `LEFT JOIN` with prefixed target columns, automatic `Role` JSON decoding,
and qualified conditions/order_by) instead of a projection model, hand-written join, or N+1 reads. Slice 3 bumped the
pin to `tag = "0.7.0"`.

2026-12-15 — **Slice 2 (`Role`) completed:** `average-record` pin bumped to `tag = "0.6.0"`; `Role` now derives
`Model` with `timestamps = "epoch_millis"` and `#[model(column = "permissions_json", json)] permissions:
Vec<String>`; the manual `Serialize` derive is dropped while `Role::deserialize_permissions` stays for the joined
user queries until Slice 3; all 8 role query objects are deleted (`CreateUserQuery` uses `Role` directly for the
temporary default-role lookup), and the now-unused `GetRoleByNameService` wrapper is removed;
`CreateRoleService`/`UpdateRoleService` receive request DTOs directly; role updates
are transactional with `RoleError::ConcurrentModification` → `409`; `SetDefaultRoleService` flips defaults via
per-row `save_within` in one transaction; `RoleError` maps `average_record::Error` (including `Error::Json`);
`001_create_roles.sql` adds `CHECK (id != 0)`; schema and README host-pin docs updated; role service and route
coverage expanded. `SiteError` maps `Error::Json`. R3 was still TBD for `User` at that point; it is resolved by
`average-record` `0.7.0`.

2026-12-15 — **`average-record` `0.6.0` released; R1 resolved.** Typed JSON columns ship as `#[model(json)]` combined
with the existing `#[model(column = "...")]` mapping. `Model::to_values`, `get_column`, `to_json`, and
`set_timestamps` are now fallible, `primary_key_value` is required, `to_json`/`Serialize` emit decoded JSON values
for JSON columns, and JSON codec failures use the new `Error::Json(String)` variant. The `Changes` object was left
unchanged (`Changes::to_json` still renders JSON columns as raw strings). `Role` keeps
`permissions: Vec<String>` via `#[model(column = "permissions_json", json)]` with no call-site churn. Slice 2 updated
the pin to `tag = "0.6.0"` and added the `Error::Json` arm to `SiteError::from(average_record::Error)`; R3
(`UserWithRole` join strategy) was still TBD for the `User` slice at that point (resolved by `0.7.0`).

2026-12-15 — **Slice 1 (`Site`) completed:** `Site` now derives `average-record::Model` with
`timestamps = "epoch_millis"` and `validator` slug rules; `CreateSiteData`/`UpdateSiteData`,
`ValidateSiteSlugService`, and the site query objects are deleted; services receive request DTOs directly; PATCH is
transactional with `409` on concurrent modification; empty/whitespace `subdomain` normalizes to `NULL`; raw
timestamps and seeds use milliseconds; `003_create_sites.sql` adds `CHECK (id != 0)`; schema and README updated.
`sqlx` now uses `default-features = false` plus `macros` so the default `any` feature no longer creates an
`average-record` `0.5.0` encode ambiguity. `GetAllSitesService` and `DeleteSiteService` were also removed; the list
and delete handlers query/mutate `Site` directly.

2026-12-15 — prerequisite frontend empty-string fix completed: Site forms now send empty text fields instead of
omitting them, parse `port` to a number or explicit `null`, and `UpdateSiteRequest.port` distinguishes absent from
`null`. Protocol normalization moved to `src/utils/normalize_protocol.rs`. **Subdomain policy decided:** empty or
whitespace-only values normalize to `NULL` in the Site services (non-empty values are trimmed); normalization is a
service-boundary responsibility, not a model getter/setter.

2026-11-02 — `average-record` `0.5.0` released (on top of the `0.4.0` timestamp work): the validation layer now uses
`validator`, failures are `{column, code, params}` instead of messages, and `save`/`save_within` run field rules
alongside `validate_custom`. The non-optional PK contract (`0.2.0`) and the relaxed dependencies (`0.3.0`) are
unchanged. The `sqlx` 0.9 upgrade landed here (Phase 1 done). **Rollout revised:** implement `Site` first;
`User`/`Role` stay on their query objects until their own slices. `Site` decisions: annotated model (`validator` slug
rule) with an empty `impl ModelHooks`, `CreateSiteData`/`UpdateSiteData` deleted (services receive
`AddSiteRequest`/`UpdateSiteRequest` directly), and `PATCH` uses a transactional read → mutate → `save_within` that
returns `409` on a concurrent write. **Timestamps:** keep `created_ts`/`updated_ts` as `i64`
epoch **milliseconds**, managed by the library via `#[model(timestamps = "epoch_millis")]`; all write paths and
seeds switch from seconds to ms in the `Site` slice. **Validation:** model field rules are available through the
library's `validator` integration and enforced by `save`; request/DTO validation is deferred to a separate plan
(see §Validation (`average-record` 0.5.0)). **Prerequisite:** fix the Site forms to send empty strings instead of
omitting fields via `|| undefined` before the `Site` migration; see the companion guide.

## Status

**Complete: library prerequisite landed (`0.7.0` in use); `sqlx` 0.9 upgrade done; frontend empty-string
prerequisite done (2026-12-15); Slice 1 (`Site`) done (2026-12-15); Slice 2 (`Role`) done (2026-12-15); Slice 3
(`User`) done (2026-12-15); Slice 4 cleanup done (2026-12-15).** The PK contract is implemented in `average-record`
(from `0.2.0`), dependencies were relaxed in `0.3.0`, configurable epoch-millisecond timestamps landed in `0.4.0`,
validation moved to `validator` with save-time enforcement in `0.5.0`, typed JSON columns plus fallible model value
conversion landed in `0.6.0`, and named `belongs_to` associations with `Query::includes` landed in `0.7.0`;
`dps-backend` runs on `sqlx = "0.9"` and pins `average-record` `tag = "0.7.0"`. All `Site`, `Role`, and `User` model
layers are migrated, all 23 query objects and `src/queries/` are gone, and the direct `chrono` dependency/sqlx
`chrono` feature are removed. Timestamps stay integer `_ts` columns in milliseconds, so there is **no
column/DTO/frontend rename**. **R1 is resolved** (`Role.permissions: Vec<String>` via
`#[model(column = "permissions_json", json)]`, now in use); **R3 is resolved** (`User.role` `belongs_to` association +
`includes("role")`); R6 (request/DTO validation) is deferred to a separate plan, while model validation follows the
library behavior documented in §Validation (`average-record` 0.5.0).

**Companion guide:** [`02-site-dto-model-ergonomics.md`](02-site-dto-model-ergonomics.md) walks through the typed
request DTO → annotated `Site` model → `save()` / `save_within()` flow, including PATCH `Option<Option<T>>`
semantics and the layer boundaries. The service receives the request DTO directly; `CreateSiteData`/`UpdateSiteData`
are deleted.

**Future boundary refactor:** [`03-request-dto-service-boundary.md`](03-request-dto-service-boundary.md) records
the rule for later models: request DTOs as the direct handler → first-level service payload, with `*Data` objects
limited to query objects and eventually removed. The `Site`, `Role`, and `User` slices apply this rule now.

## Summary

The goal is to delete `src/queries/**` (23 hand-written query objects) and let callers (services and the handlers
that read directly) read and write through [`average-record`](https://github.com/dimensionalpocket/average-record)
models instead:

```rust
// before
let user = GetUserByNameQuery::run(main_conn, username).await?;

// after
let user = User::query()
  .where_eq("name", username)?
  .first(main_conn)
  .await?;
```

**Verdict: feasible.** The `sqlx` 0.9 upgrade is already scheduled, and this project is pre-production, so the
timestamp unit can also change (seconds → milliseconds).

**Decision (landed): `average-record` adopts a non-optional primary-key contract — `id: i64`, where `0` always
means "new record".** `Option<i64>` PKs were removed in `0.2.0` and the derive requires an `i64` PK; `0.3.0` relaxed
the dependency constraints (`sqlx = "0.9"`), and `0.4.0` added configurable epoch-millisecond timestamps. Verified
against the repository:

- remote tags contain `0.2.0` through `0.7.0`; `0.4.0` is `feat: configurable timestamps with
  epoch-millisecond support`, `0.5.0` is `feat!: code-based validation errors replace messages`, `0.6.0` is
  `feat!: add typed JSON columns and fallible model value conversion`, and `0.7.0` is
  `feat: add named belongs_to associations with query includes`;
- `Model::primary_key_value() -> i64`, `is_new()` = `primary_key_value() == 0`, `set_primary_key` is required;
- the derive rejects `Option` PKs ("primary key must be a plain `i64` ... `Option<i64>` is no longer supported");
- `find(0)` short-circuits to `None`, `destroy()` on an unsaved record errors;
- Bun was aligned (`isNewRecord`: `record[pk] == null || record[pk] === 0`);
- `rust/README.md` documents the contract and installs with `tag = "0.7.0"`;
- the workspace declares `sqlx = "0.9"` (caret), so this repo can use `sqlx = "0.9"` and share a single resolved
  0.9.x.

That eliminates both the sentinel attribute and the `Option` route from this repo: `User`, `Role`, and `Site`
become derive-only with `id: i64`, and no `require_id()` boundary helper is needed.

Remaining work in this repo:

- **Production:** 38 query-builder call sites across 29 files, three derive-only models, and a one-time
  seconds→milliseconds switch in raw SQL and seeds (no DTO rename), shipped one model at a time (`Site` first).
- **Tests:** 137 query-builder call lines in inline `#[cfg(test)]` modules plus timestamp assertions adjusted to
  milliseconds. No `.id` churn: ids stay `i64`.
- **Recommended shape:** `id: i64` everywhere; `Role.permissions: Vec<String>` mapped with
  `#[model(column = "permissions_json", json)]` (no accessor/call-site churn); `created_ts`/`updated_ts` as epoch
  milliseconds managed by the library (`#[model(timestamps = "epoch_millis")]`); keep `sqlx::migrate!`, don't adopt
  hooks/change tracking, and rely on the library's `validator` integration for any model field rules (request/DTO
  validation is deferred). Estimated effort ≈ 4–6 dev days excluding the `sqlx` upgrade.

## Decision: non-optional primary keys (0 = new)

**Status: implemented in `average-record` `0.2.0`, with dependency constraints relaxed in `0.3.0` and configurable
timestamps added in `0.4.0` (2026-11-02).** This is a **library contract**, not an opt-in attribute. The snippets
below describe the shipped API and remain the reference for how the models behave.

### Trait

```rust
pub trait Model: Sized + Send + 'static {
    const TABLE_NAME: &'static str;
    const PRIMARY_KEY: &'static str = "id";
    // ...

    /// Returns the primary-key value, or `0` for an unsaved record.
    fn primary_key_value(&self) -> i64 {
        Self::COLUMNS
            .iter()
            .position(|column| *column == Self::PRIMARY_KEY)
            .and_then(|index| self.to_values().into_iter().nth(index))
            .and_then(|value| value.as_i64())
            .unwrap_or(0)
    }

    /// Returns `true` when the record has not been persisted yet.
    fn is_new(&self) -> bool {
        self.primary_key_value() == 0
    }

    /// Sets the primary-key value (called after an `INSERT`). Required: no `set_column` fallback.
    fn set_primary_key(&mut self, id: i64);
}
```

- The default `primary_key_value` reads the PK column from `to_values()` and returns `0` when it is missing/null.
- Derived models generate `self.id` and `self.id = id` directly; `Option` PKs are rejected with a clear
  `syn::Error` ("primary key must be `i64`; `0` means new").
- Hand-written models inherit `primary_key_value` from the default (or override it) but **must** implement
  `set_primary_key`; the `set_column` fallback is dropped so id assignment can never silently no-op. `set_column`
  remains only for automatic timestamp management (ISO-8601 or epoch milliseconds).

### Internal call sites updated upstream (done)

| Location | Change |
|---|---|
| `model.rs` `is_new` | `primary_key_value() == 0` (was `.is_none()`) |
| `model.rs:170` `persisted()` | `if self.is_new() { return Ok(None) }`, then use `primary_key_value()` |
| `model.rs:234` `tracked_changes()` | registry key is now `i64`; `load_tracked(TypeId, self.primary_key_value())` |
| `model.rs:247,276` `check_uniqueness*` | add the `AND pk != ?` clause only when `!self.is_new()` |
| `model.rs:328` `save_within_with_options` | unchanged (`is_new`), UPDATE binds `primary_key_value()` |
| `model.rs:385` UPDATE branch | drop the `ok_or_else(..., Record("missing primary key"))` |
| `model.rs:452` `destroy_within_with_options` | `if self.is_new() { return Err(Record("cannot destroy an unsaved record")) }` |
| `Model::find` | `if id == 0 { return Ok(None) }` before querying (shipped) |

### Host obligations (important)

`0` is reserved, so **a schema must never contain a row with PK 0**. If one exists (for example inserted by raw
SQL), the library will load it as an unsaved record: `save()` would INSERT instead of UPDATE, duplicating it.
Relying on convention is exactly the "dangerous option" this decision removes, so enforce it at the database:

- keep `INTEGER PRIMARY KEY AUTOINCREMENT` (auto ids start at 1), never insert explicit ids;
- add `CHECK (id != 0)` to every model table in this project's migrations (pre-production, so a one-line change
  per table in `001`–`003`, plus `schema.sql`);
- the library README documents the contract (done upstream), including the warning that schemas must prevent
  `id = 0`.

`find(conn, 0)` returns `None`, `destroy()` refuses to run, and `save()` treats `0` as new — so no library API can
write `id = 0`.

### Bun parity (done)

Bun was aligned with the contract: a module-level `isNewRecord(record, pk)` returns
`record[pk] == null || record[pk] === 0` and is used by the constructor, `save`, `setTimestamps`, `persisted`,
both uniqueness checks, and `destroy`. Both implementations now agree that `0` is never a persisted id.

### Release (done)

The PK contract shipped in `0.2.0` (`feat!: primary keys are non-optional (0 means new)`). `0.3.0` followed with
relaxed dependency constraints: `sqlx = "0.9"` (caret) instead of `=0.9.0`, plus Bun `^1.1.9`/`^1.4.1`. `0.4.0`
added configurable timestamps (`Timestamps::ISO8601` default, `Timestamps::EPOCH_MILLIS`, custom column names) in
both Rust and Bun. `0.5.0` replaced the validation layer with `validator`, changed validation failures to
`{column, code, params}`, and made `save`/`save_within` run field rules alongside `validate_custom`. `0.6.0` added
typed JSON columns (`#[model(json)]` with existing `#[model(column = "...")]`), decoded JSON output in
`to_json`/`Serialize`, fallible `Model` value conversion (`to_values`, `get_column`, `to_json`, `set_timestamps`
return `Result`, `primary_key_value` required), and `Error::Json(String)`; `Changes` was left unchanged. `0.7.0`
added named `belongs_to` associations (`#[model(belongs_to)]`) with `Query::includes` (one `LEFT JOIN` plus prefixed
target columns, decoded target JSON fields, and qualified structured conditions/order_by).
`dps-backend` pins `tag = "0.7.0"`.

### Rejected alternatives

The options explored before this decision (hand-written impls with `id: i64`; `Option<i64>` + `require_id()`;
separate record structs; the `zero_means_new` flag) are kept in §Appendix: primary-key options considered, for
the rationale. None of them are needed now.

---

## Context (current state)

### Query layer

- All 23 hand-written query objects (`src/queries/{users,roles,sites}/`) have been deleted; `src/queries/` and its
  `pub mod queries;` export are removed. Models/services/handlers read and write through `average-record`.
- `Site`, `Role`, and `User` derive `Model`; `User` `role` association reads use `Query::includes("role")`.
- No raw-SQL statements remain outside migrations/seeds/host test helpers; `DeleteRoleService` counts users through
  `User::query().where_eq("role_id", id)?.count(conn)`.

### Models

| Model | File | Shape | Notes |
|---|---|---|---|
| `User` | `src/models/user.rs` | `id: i64`, `uuid`, `created_ts: i64`, `updated_ts: i64`, `name`, `role_id: i64`, `password_hash`, `metadata_json: Option<String>`, `role: Option<Role>` | derives `Debug, Model, Deserialize`; `timestamps = "epoch_millis"`; `role` is `#[model(belongs_to)]` (non-persisted, populated by `.includes("role")`) |
| `Role` | `src/models/role.rs` | `id: i64`, `name`, `created_ts`, `updated_ts`, `is_default: bool`, `permissions: Vec<String>` | `permissions` mapped with `#[model(column = "permissions_json", json)]`; manual `Serialize` and `deserialize_permissions` helper removed |
| `Site` | `src/models/site.rs` | `id: i64`, `created_ts`, `updated_ts`, `slug`, `subdomain: Option<String>`, `port: Option<i64>`, `protocol`, `metadata_json: Option<String>` | derives `Debug, Model, Validate`; `timestamps = "epoch_millis"`; validator slug rules |
| `UserWithRole` | — | removed | Replaced by `User.role: Option<Role>` populated by `includes("role")`; response DTOs use `TryFrom<User>` |

### Database plumbing that must not break

- Pools: `DpsBackendDatabases` (`src/database/dps_backend_databases.rs`), `MainDatabase`/`SessionDatabase`.
- Migrations: `sqlx::migrate!("./config/databases/main/migrations")` (`src/database/main_database.rs:5`),
  applied versions tracked in `_sqlx_migrations`; custom `revert` uses `migrator.undo(pool, target_version)`
  (`src/database/sqlite_database.rs:151`); `seed` executes dynamically built SQL
  (`sqlite_database.rs:202`); schema dump writes `config/databases/main/schema.sql`.
- Schema details that matter (`config/databases/main/schema.sql`):
  - `users.name TEXT NOT NULL COLLATE NOCASE` (+ `idx_users_name`) — name lookups are **already
    case-insensitive at the column level**; the explicit `COLLATE NOCASE` in
    `GetUserByName{,WithRole}Query` is redundant.
  - `roles.name UNIQUE` (case-sensitive), `uuid` UNIQUE, `role_id ... ON DELETE RESTRICT`.
  - `permissions_json TEXT NOT NULL DEFAULT '[]'`, `metadata_json TEXT` nullable.
- Seeds: `config/databases/main/seeds/*.sql` insert timestamps with `strftime('%s', 'now')`.
- `chrono` is used **only** in `src/queries/` (8 occurrences); nothing else in `src/`, `tests/`, or
  `config/` uses it.
- Tests: `#[dps_backend_db_test]` injects `databases` + `main_pool`; unit tests acquire one connection and
  pass `&mut SqliteConnection`, which is exactly what `average-record` expects.

---

## Prerequisite (already decided): `sqlx` 0.8 → 0.9

This is not part of the feasibility question — it is scheduled regardless. It is called out here only because
it must land **first** (or in lockstep), since `average-record` is built on `sqlx` 0.9 and the two majors'
types cannot cross crates (`sqlx_0_8::SqliteConnection` ≠ `sqlx_0_9::SqliteConnection`). The whole crate,
tests, and the migrate binary must be on 0.9 before any model can accept a connection.

Declare `sqlx = "0.9"` (caret). Since `average-record` (`0.5.0`/`0.6.0`) declares the same caret range, Cargo resolves a
single 0.9.x shared by both; verify with `cargo tree -d`. Do not pin an exact patch here, and do not move to 0.10
independently — that would compile a second copy with incompatible `SqliteConnection`/`SqlitePool` types.

Things to verify while doing it (all inside the already-planned upgrade):

- `query`/`query_as`/`query_scalar` take `impl SqlSafeStr`, so dynamic SQL needs `AssertSqlSafe`
  (`SqliteDatabaseCore::seed`, `sqlite_database.rs:202`; the dynamic UPDATE builders in the query objects are
  deleted by this work).
- `Migrate` trait changes: `sqlx::migrate!`, `Migrator::run`, `Migrator::undo`
  (`sqlite_database.rs:109,151`), `_sqlx_migrations`.
- Feature names (`runtime-tokio-rustls`); SQLite-only builds can drop TLS, and the `chrono` feature can go if
  chrono itself is dropped (see timestamps).
- MSRV 1.94 — `.tool-versions` pins 1.99 ✓. `libsqlite3-sys` range changes affect Docker/CI.

---

## The `average-record` API, as it applies here

Facts verified against `rust/README.md` and sources (`model.rs`, `query.rs`, `error.rs`,
`average-record-derive/src/lib.rs`):

| Concern | Behavior |
|---|---|
| Execution | `Model::query()` returns a builder; terminals (`all`, `first`, `count`, `fetch`, `all_raw`) take `&mut SqliteConnection` — matches the current convention |
| Find/CRUD | `M::find(conn, id)`, `M::all`, `M::first`, `M::count`; writes via `save` / `save_within(tx)` / `destroy*` |
| Where | `where_eq/ne/gt/gte/lt/lte`, `where_in`, `where_not_in`, `where_raw`, `fuzzy_search`; all `AND`-joined |
| Column validation | `where_*` rejects columns not in `M::COLUMNS`; `order_by` also accepts qualified `alias.column` |
| Select/join | `select(fragment)` **appends** to the default `*` (use `select_clear()` first); `join(sql, params)` is raw |
| Ordering | `order_by(col, Direction)`, `order_by_raw(expr, Direction)` |
| Writes | `save` = INSERT (no PK) or full-row `UPDATE ... SET <all COLUMNS> WHERE pk = ?`; owns its own transaction on a bare connection |
| Timestamps | `Model::TIMESTAMPS` configures columns and format: `Timestamps::ISO8601` (default `created_at`/`updated_at` text), `Timestamps::EPOCH_MILLIS` (`created_ts`/`updated_ts` `i64`), `Timestamps::NONE`; custom names via `#[model(timestamps(created = "...", updated = "...", format = "..."))]` |
| JSON columns | `#[model(json)]` (combined with `#[model(column = "...")]` when names differ) stores a typed field as JSON `TEXT`; `Option<T>` maps `None` to SQL `NULL`; `Model::JSON_COLUMNS` drives decoded `to_json`/`Serialize`; codec failures return `Error::Json(String)` |
| Associations (`0.7.0`) | `#[model(belongs_to)]` on `Option<Target>` fields (default FK `{association_name}_{target_pk}`, e.g. `role_id` for `role: Option<Role>`); `Query::includes("role")?` adds a `LEFT JOIN`, prefixed target columns, decoded target JSON fields, and qualifies structured conditions/order_by; association fields are excluded from `COLUMNS`, writes, `to_json`/`Serialize`, and validation |
| Fallible model conversion | `Model::to_values`, `get_column`, `to_json`, and `set_timestamps` return `Result`; `primary_key_value` is required (direct field access). `Changes` is unchanged, so `Changes::to_json` still renders JSON columns as raw strings |
| Errors | `average_record::Error::{Validation(Vec<ValidationError>), Sqlite(sqlx::Error), Io, Migration(String), Record(String), Json(String)}`; `Error: From<sqlx::Error>` (verified in `error.rs`) |
| Extras | `validator` field validation, lifecycle hooks, `check_uniqueness{,_raw}`, change tracking, `#[redacted]`, `to_json(redact) -> Result<Value>`, optional migration CLI |
| Not present | eager loading beyond single-level `belongs_to` (`has_many`/`has_one` etc.), bulk `UPDATE`/`DELETE`, `GROUP BY`, `OR` composition, upsert, `EXISTS` helpers |

### Query-by-query mapping

| Current query object | `average-record` replacement | Friction |
|---|---|---|
| `GetUserByIdQuery` | `User::find(conn, id)` | none |
| `GetUserByUuidQuery` | `User::query().where_eq("uuid", uuid)?.first(conn)` | none |
| `GetUserByNameQuery` | `User::query().where_eq("name", name)?.first(conn)` | none — column is already `COLLATE NOCASE`; drop the explicit collation |
| `GetUserByIdWithRoleQuery` / `ByNameWithRole` / `GetAllUsersWithRolesQuery` | `User::query().includes("role")?...` with `#[model(belongs_to)] role: Option<Role>` | one `LEFT JOIN`, prefixed `Role` columns decoded automatically; no custom projection/hand-written join/N+1 (see §Join reads) |
| `CreateUserQuery` | `User { id: 0, created_ts: 0, updated_ts: 0, .. }.save(conn)` | default-role fallback moves into the service; `save` returns `()`, so the struct carries the new id |
| `UpdateUserQuery` (partial) | load → mutate → `save_within` in a deferred transaction | same pattern as `Site`; concurrent write → `409` (see S1) |
| `UpdateUserPasswordQuery` | load → set hash → `save` | full-row write; `updated_ts` now automatic |
| `DeleteUserByIdQuery` (`bool`) | `find` then `destroy`; `None` → `false` | `destroy` ignores `rows_affected` |
| `GetAllSitesQuery` / `GetSiteByIdQuery` | `Site::query().order_by("id", Asc)?.all(conn)` / `Site::find` | none |
| `CreateSiteQuery` | `Site { id: 0, .. }.save` | protocol default + UNIQUE → `SlugAlreadyExists` stay in the service |
| `UpdateSiteQuery` (partial) | load → mutate → `save_within` in a deferred transaction | concurrent write → `ConcurrentModification` → `409` (see S1) |
| `DeleteSiteQuery` (returns row, `RowNotFound`) | `find` → `destroy` | same |
| `GetAllRolesQuery` / `GetRoleById` / `ByName` / `GetDefaultRole` | `Role::all`, `find`, `where_eq("name", ..)`, `where_eq("is_default", true)?.first` | none — `#[model(column = "permissions_json", json)]` hides the JSON mapping |
| `CreateRoleQuery` | `Role { id: 0, .. }.save` | `permissions` serialized by the derive; UNIQUE name → `RoleNameAlreadyExists` stays in the service; map `Error::Json` |
| `UpdateRoleQuery` (partial) | load → mutate → `save_within` in a deferred transaction | same pattern as `Site`; concurrent write → `409`; map `Error::Json` |
| `DeleteRoleQuery` (returns row, `RowNotFound`) | `find` → `destroy` | same; map `Error::Json` where applicable |
| `SetDefaultRoleQuery` (bulk `UPDATE ... WHERE is_default = TRUE`, in a tx) | load defaults → `save_within(tx)` each, then target | **no bulk update**; N is tiny; map `Error::Json` |

---

## Appendix: primary-key options considered (superseded by the decision above)

> Kept for rationale only. The current design is §Decision: non-optional primary keys (`id: i64`, `0` = new);
> none of the alternatives below are needed anymore. The illustrative models in this appendix predate
> `average-record` `0.4.0` and use ISO timestamp strings; the chosen design uses epoch-millisecond `_ts` columns.

### Why `Option<i64>` was used in `0.1.0`

The PK is optional because `save()` is one method for both create and update, and the *presence of a PK* is
the only signal that distinguishes them (`rust/average-record/src/model.rs`):

```rust
fn is_new(&self) -> bool {
    self.primary_key_value().is_none()
}

// inside save_within_with_options:
let is_new = self.is_new();
// ... INSERT when is_new, UPDATE otherwise
self.set_primary_key(result.last_insert_rowid());   // id is assigned after INSERT
```

So yes: it is Active Record's `new_record?` flag encoded in the type — "this object exists in the database
yet or not". The same signal is reused by:

- `persisted()` / `changes()` / `changed()`, which return `None`/empty for unsaved records,
- `check_uniqueness*`, which omits the `AND pk != ?` self-exclusion for unsaved records,
- `save`'s decision to call `before_create` vs `before_update`,
- `destroy`, which refuses to run without a PK.

Two further consequences worth knowing:

- The **derive macro hard-codes** `Option<i64>`: it generates
  `fn primary_key_value(&self) -> Option<i64> { self.id }` and `self.id = Some(id)`. A non-`Option` field
  simply does not compile, and non-integer PKs are not supported by the derive at all.
- The README explicitly documents hand-written `Model` impls as a first-class alternative ("Without the
  derive macro"), which is the sanctioned escape hatch.

### Approaching it without a library change: hand-written `Model` impl, `id: i64`

No second struct, no DTO changes, no `Option` ripple. `id: i64` treats `0` as "not persisted" (SQLite
`AUTOINCREMENT` ids start at 1 and are never reused, so 0 is a safe sentinel — and nothing in this codebase
inserts an explicit id).

The trick to avoiding the usual repetition is that most of the trait is mechanical or reusable:

```rust
use average_record::{Model, ModelHooks, Result, SqlValue};
use sqlx::{FromRow, Row, sqlite::SqliteRow};

impl Model for User {
  const TABLE_NAME: &'static str = "users";
  const PRIMARY_KEY: &'static str = "id";
  // Needed anyway: the query builder validates where_*/order_by against this list.
  const COLUMNS: &'static [&'static str] = &[
    "id", "uuid", "created_at", "updated_at", "name", "role_id", "password_hash", "metadata_json",
  ];

  // No field-by-field mapping: reuse the existing #[derive(FromRow)].
  // `average_record::Error: From<sqlx::Error>` (verified in error.rs), so this is one line.
  fn from_row(row: &SqliteRow) -> Result<Self> {
    <Self as FromRow>::from_row(row).map_err(Into::into)
  }

  // The only enumerated list besides COLUMNS.
  fn to_values(&self) -> Vec<SqlValue> {
    vec![
      self.id.into(),
      self.uuid.clone().into(),
      self.created_at.clone().into(),
      self.updated_at.clone().into(),
      self.name.clone().into(),
      self.role_id.into(),
      self.password_hash.clone().into(),
      self.metadata_json.clone().into(),
    ]
  }

  // 0 == "new"; `is_new()`'s default already derives from this, so no override needed.
  fn primary_key_value(&self) -> Option<i64> {
    (self.id != 0).then_some(self.id)
  }

  fn set_primary_key(&mut self, id: i64) {
    self.id = id;
  }

  // Enables the library's automatic created_at/updated_at management.
  fn set_column(&mut self, column: &str, value: SqlValue) {
    match column {
      "created_at" => {
        if let Some(text) = value.as_str() {
          self.created_at = text.to_string();
        }
      }
      "updated_at" => {
        if let Some(text) = value.as_str() {
          self.updated_at = text.to_string();
        }
      }
      _ => {}
    }
  }
}

impl ModelHooks for User {}
```

- `from_row`: **zero repetition** — delegates to the `FromRow` derive already on the struct.
- `COLUMNS`: required by the library anyway (it is the whitelist for `where_eq`/`order_by`).
- `to_values`: one line per field, ~8 lines; compiler-checked against the struct.
- `primary_key_value` + `set_primary_key`: the whole `Option` problem, solved in 6 lines.
- `set_column`: turns on automatic timestamps (see next section).
- `Role` uses the same pattern and keeps `permissions: Vec<String>` by serializing it to
  `permissions_json` inside `to_values` and deserializing in `from_row` — the JSON column never leaks into the
  struct or the API. `Role::deserialize_permissions` already exists and is reused.
- Cost: ~30–35 lines per model, in the same file as the struct. No duplicated field definitions anywhere.

Downside: none of the derive's sugar (`#[redacted]`, generated `Serialize`, `to_json`, change tracking).
Those are unused here, and `Serialize` is already derived explicitly.

### Derive with `id: Option<i64>` in `dps-backend` (no library change)

This is the "accommodate the library" route: `User`/`Site` use `#[derive(Model)]`, `Role` stays hand-written
(its JSON column still needs custom mapping), and all three use `Option<i64>` ids so `is_new()` is unambiguous
and no sentinel convention exists.

```rust
#[derive(Model, Debug, Clone, Deserialize)]   // the derive supplies Serialize
#[model(table = "users")]
pub struct User {
  #[model(primary_key)]
  pub id: Option<i64>,
  pub uuid: String,
  pub created_at: String,
  pub updated_at: String,
  pub name: String,
  pub role_id: i64,
  #[redacted]
  pub password_hash: String,
  pub metadata_json: Option<String>,
}
impl ModelHooks for User {}

// src/models/mod.rs — one blanket impl, no per-model code, works for `Role` too.
#[allow(dead_code)]
pub trait RequireId: average_record::Model {
  /// Returns the persisted primary key.
  ///
  /// # Panics
  /// Panics when the record has not been saved or loaded (`primary_key_value()` is `None`).
  #[track_caller]
  fn require_id(&self) -> i64 {
    self
      .primary_key_value()
      .unwrap_or_else(|| panic!("{} record must be persisted", <Self as average_record::Model>::TABLE_NAME))
  }
}
impl<T: average_record::Model> RequireId for T {}
```

Behavior: `Some(7)` → `7`; `None` → panics with e.g. `users record must be persisted` (and `#[track_caller]` points
the panic at the caller). Because it goes through `primary_key_value()`, the same method works for `Option<i64>`
models and for hand-written sentinel models (`id: i64` where `primary_key_value()` returns `None` for `0`) — no
per-model implementation, and no macro involvement.

Two ways to place it:

- **Local now (zero library work):** the blanket `RequireId` trait above, ~10 lines in `src/models/mod.rs`. Call
  sites need `use crate::models::RequireId;`.
- **Upstream (if you're changing the library anyway):** a provided `Model::require_primary_key(&self) -> i64` with
  the same body. It belongs on the trait, not in the macro: a derive-generated inherent method would not cover
  hand-written models (our `Role`), and the derive adds nothing the default body doesn't already have. If both
  exist later, delete the local trait — two in-scope traits with the same method name are ambiguous.

Note this method is only needed for the `Option<i64>` route (rejected). Under the non-optional contract models
expose `id: i64` directly, so nothing is required at the boundary.

Verified cost, measured **after** the query objects are deleted (their 137 call lines disappear anyway):

- **16** non-test `.id` accesses: `src/types/http/responses.rs` (7), `src/test_utils/mod.rs` (2),
  `auth_register.rs` (2), `user_to_session_sub.rs`, `auth_get_current_user.rs`, `auth_login.rs`,
  `create_session.rs`, `delete_roles_id.rs`.
- **~83** test-side `.id` accesses — not ~149: most of the earlier count lived in the query-object tests that
  are being removed. Most convert mechanically (`assert_eq!(user.id, Some(expected))` needs no unwrap).
- ~13 struct literals in tests plus ~10 in `test_utils` gain `Some(...)`.
- `Role`: keep the hand-written impl with `permissions: Vec<String>`, so the **29 non-test + 39 test**
  `permissions` references stay untouched. Splitting to `permissions_json: String` instead would touch all of
  them and is not worth it.
- `Serialize`: drop `#[derive(Serialize)]` on `User`; the generated impl emits column names via
  `to_json(false)`. `serde_json::to_value(user)` still produces a **numeric** `id`, which dps-config's default
  `session_user_to_sub_fn` accepts (`as_u64`, verified in dps-config `src/lib.rs`). A new record serializes
  `"id": null`, which the default correctly rejects.
- REST shapes are unchanged: `Option` never reaches a DTO, so ids stay numbers in JSON.
- Timestamps still work automatically (derive `set_column` handles `String` columns).

Three decisions this route forces:

1. **Persisted-id policy.** Every `id` consumer requires a persisted record, so centralize the invariant in a
   single `require_id()` helper — a blanket `RequireId` trait in `src/models/mod.rs`, or `Model::require_primary_key`
   upstream — and use it in the 7 DTO conversions, the session `sub`, and `delete_roles_id`. Alternatives: make DTO
   ids `Option<i64>` (API allows `"id": null` — not recommended), or make DTO conversion fallible (`TryFrom` + a
   domain error, more code). Optional safety net: `tower-http`'s `CatchPanicLayer` turns a violated invariant into a
   500 instead of a dropped connection.
2. **Uniformity.** Make `Role.id` `Option<i64>` too (hand-written impl) rather than mixing `Option` and a
   sentinel; a mixed convention is the worst outcome.
3. **`Serialize` ownership.** The derive now owns `Serialize` for `User`/`Site`; stop deriving it manually, and
   don't expect `#[redacted]` to apply there (it only affects `to_json(true)`).

#### Where `require_id()` sits in the request workflow

It belongs only at the **outbound boundary** — never in request handling or domain logic. Its job is to discharge
the "this record is persisted" invariant at the one boundary that requires a plain `i64`. The visible effect is
avoiding `"id": null` (or a fabricated `0`) in JSON, but the same guard protects the session subject and the
internal auth result structs, which are not HTTP bodies. In practice that is seven production files:

| Stage | Location | Count | What |
|---|---|---|---|
| Response DTO conversion | `src/types/http/responses.rs` | 7 (one per `From` impl) | `UserRoleResponse`, `UserResponse`, `UserSummaryResponse`, `SiteResponse`, `SiteSummaryResponse`, `RoleResponse`, `RoleSummaryResponse` |
| Auth result assembly | `auth_register.rs:35,42`, `auth_login.rs:33`, `auth_get_current_user.rs:35` | 4 | `RegisterResult.user_id`, `AuthResult.user_id`, `AuthMeResult.user_id`, `UserNotFound(user.id)` |
| Handler response struct | `delete_roles_id.rs:35` | 1 | `RemoveRoleResponse { id }` |
| Session `sub` | `user_to_session_sub.rs:13` | 1 | string `sub` for the session token |
| Logging | `create_session.rs:78` | 1 | `user_id` tracing field |
| Test helpers | `test_utils/mod.rs:162,171,228,237` | 4 | fixture plumbing |

Inbound ids never come from models: handlers read `Path(id): Path<i64>` / request DTOs and pass `i64` down;
services pass `i64` to queries and call `save()` (which assigns the id). So the convention fires **once per
outgoing record**, not per request or per layer:

```
GET /users/{id}      handler(id: i64) -> query -> UserWithRole -> UserResponse::from -> require_id() (1)
GET /auth/me         service -> AuthMeResult { user_id: require_id() } + user_to_session_sub -> require_id()
DELETE /roles/{id}   handler(id: i64) -> service -> Role -> RemoveRoleResponse { id: require_id() }
POST /auth/register  CreateUserService.save() assigns Some(id) -> RegisterResult { user_id: require_id() }
```

Failure mode: the only way to panic is to hand-build a model literal with `id: None` and pass it to a DTO, which
production code never does (services return loaded or just-saved records). Add `#[track_caller]` so a violated
invariant points at the call site; optionally install `tower-http`'s `CatchPanicLayer` so it becomes a 500. If
panics are unacceptable, make the seven DTO impls `TryFrom` and propagate a domain error instead (more code).

Rules to record in `AGENTS.md` when this route is chosen:

- `require_id()` is the only place a model id is unwrapped, and it lives in one place (`src/models/mod.rs`'s
  blanket `RequireId` trait, or `Model::require_primary_key` upstream) — not per model.
- Call it only when building an outbound payload (response DTO, auth result, session `sub`).
- Never call it before `save`; use the inbound `i64` id instead.
- Tests compare `Some(expected)` or unwrap fixtures; they are not part of the convention.
- If the non-optional contract (now decided) had not landed, the calls would have collapsed back to `.id`
  mechanically — which is exactly what the decision does.

Verdict: **viable and cheaper than it first looked** (~99 mechanical sites, no library work, no API change, no
sentinel), but it buys the same derive coverage as the upstream attribute while making `Option` visible in
every consumer and adding a `require_id()` convention. Pick it if you want to freeze `average-record`;
otherwise the upstream attribute is strictly less churn.

### Separate record structs

`src/records/*.rs` with `Option<i64>` + `From<Record> for User`. This is the only approach that genuinely
**repeats definitions**, and it also keeps two representations in sync. Not recommended.

### (Rejected) Adding a `zero_means_new` flag to the derive

> Historical proposal, superseded by §Decision: the contract makes ids non-optional for **all** models, so no flag
> is needed and `Option<i64>` PKs are removed rather than kept.

**`zero_means_new` does not exist in `0.1.0`.** The derive currently accepts only `#[model(table = "...")]`,
`#[model(primary_key)]`, `#[model(column = "...")]`, `#[model(virtual)]`, and `#[redacted]`, and it hard-codes an
`Option<i64>` PK.

The `Option<i64>` is the Rust encoding of Active Record's `new_record?` flag. The Bun implementation gets the
same signal for free — `bun/src/ApplicationRecord.ts:255` does `const isNew = record[pk] == null` — because JS
has `null`/`undefined`. Rust needs a sentinel or a second flag, so **this is a Rust-only ergonomics gap**, and the
natural place to fix it is the derive (the trait already supports hand-written impls; the derive just lacks the
attribute).

Proposed API (additive, no breaking change to existing `Option<i64>` models):

```rust
#[derive(Model)]
#[model(table = "users")]
pub struct User {
  #[model(primary_key, zero_means_new)]
  pub id: i64,
  pub uuid: String,
  pub created_at: String,
  pub updated_at: String,
  // ...
}
```

Generated code:

```rust
fn primary_key_value(&self) -> Option<i64> {
  if self.id == 0 { None } else { Some(self.id) }
}

fn set_primary_key(&mut self, id: i64) {
  self.id = id;
}
```

#### Attribute shape: a fixed-zero flag, not a configurable sentinel

A literal (`new_when = <int>`) would imply that sentinels other than 0 matter. For a SQLite integer PK they do not:
auto-assigned rowids start at 1 and the crate never writes `id = 0`, so `0` is the only usable "unsaved" value.
A configurable literal adds parse surface and invites misuse for no gain.

| Shape | Example | Verdict |
|---|---|---|
| Fixed-zero flag | `#[model(primary_key, zero_means_new)]` | Was the leading option before the contract decision; now moot (no flag needed) |
| Implicit convention (no attribute) | non-`Option` `i64` PK ⇒ `0` means new | Superseded: the contract now applies to every model, and `Option` PKs are removed |
| Configurable sentinel | `#[model(primary_key, new_when = -1)]` | Rejected — no realistic use case |

No escape hatch for `id = 0` remains: under the new contract every model is non-optional, so a schema that needs a
real row with `id = 0` is unsupported and must prevent it (`CHECK (id != 0)`). Note that SQLite *does* allow
explicitly inserting rowid 0, which is exactly why the constraint matters.

Why map the sentinel to `None` instead of changing `is_new`: every internal consumer infers newness from
`primary_key_value()` today — `persisted()` (`model.rs:170`), `changes()` via `persisted`, `check_uniqueness*`
(`model.rs:247,276`, to skip the self-exclusion clause), `tracked_changes()` (`model.rs:234`), and `destroy`
(`model.rs:452`) — while `save` uses `is_new()` (`model.rs:328`), which defaults to
`primary_key_value().is_none()` (`model.rs:81-83`). Mapping `0 → None` makes all of them correct with **no other
source changes**, and leaves the `Option<i64>` path untouched.

Derive implementation sketch (`rust/average-record-derive/src/lib.rs`, ~25 lines):

- Parse a `zero_means_new` flag on the PK field's `#[model(...)]` attributes (alongside `primary_key`).
- Reject it on non-PK fields, reject it on `Option<...>` PKs (`Option` is already new when `None`), and require
  the PK type to be `i64` (clear `syn::Error` when not).
- Generate `primary_key_value`/`set_primary_key` from the two shapes (optional vs sentinel) instead of the
  current unconditional `Option::Some(id)` assignment.

Tests and docs the upstream change needs:

- `rust/average-record/tests/derive.rs`: add an `id: i64` model with `zero_means_new` and cover insert (id assigned
  from `last_insert_rowid`), second `save` updating instead of inserting, `find`, `destroy`, automatic
  timestamps, `COLUMNS`/`to_values` alignment, and `persisted()/changes()` returning "nothing" for an `id == 0`
  record.
- `rust/README.md`: add the attribute to the model-attributes table plus a short "Non-optional primary keys"
  note (`0` is reserved for "unsaved"; auto-assigned rowids start at 1, and migrations should enforce
  `CHECK (id != 0)`).
- `rust/average-record/src/model.rs`: clarify the `primary_key_value`/`is_new` docs.
- `dev/parity-comparison.md`: one row under "Only Rust supports" (Bun needs no change — `null` PK is native).
- Release: a `feat:` commit makes release-please cut `0.2.0` (tags carry no `v` prefix in that repo). Until then,
  `dps-backend` pins a `rev`.

What this **does not** solve (so it doesn't make everything derive-based):

- `Role.permissions: Vec<String>` ↔ `permissions_json` is not covered by the PK flag alone; it is resolved
  separately by `average-record` `0.6.0` (§Making every model derive-only).
- The derive still generates `Serialize`, so `User` must drop its own `#[derive(Serialize)]` (the generated
  output uses column names, which matches today's fields; `serde_json::to_value(user)` in
  `create_session_for_user.rs:11` still yields a numeric `id`, worth an explicit test).
- UUID/composite primary keys remain unsupported (`primary_key_value` returns `i64`; the contract is integer ids
  only); unchanged by this decision.

### Making every model derive-only (the `permissions` JSON column)

**Resolved in `average-record` `0.6.0`:** JSON columns are a first-class derive attribute, so `Role` remains
derive-only and keeps its typed field:

```rust
#[derive(Model, Debug, Clone, Deserialize)]
#[model(table = "roles", timestamps = "epoch_millis")]
pub struct Role {
  #[model(primary_key)]
  pub id: i64,
  pub name: String,
  #[model(column = "permissions_json", json)]
  pub permissions: Vec<String>,
  pub is_default: bool,
  pub created_ts: i64,
  pub updated_ts: i64,
}
```

- `#[model(json)]` is a field flag; combine it with `#[model(column = "...")]` when the Rust field name differs from
  the column (the earlier draft's `#[model(json = "permissions_json")]` syntax shipped as this composable form).
  The derive serializes/deserializes the field with `serde_json` and emits `JSON_COLUMNS`.
- `Option<T>` maps `None` to SQL `NULL` and `Some(value)` to JSON text; a non-`Option` `serde_json::Value::Null`
  stores the text `null`.
- `Model::to_values`, `get_column`, `to_json`, and `set_timestamps` are fallible; `primary_key_value` is required.
  JSON codec failures return `Error::Json(String)` with table/column context (not `Error::Record`).
- `to_json`/derived `Serialize` emit decoded JSON values under the column-name key (`permissions_json`);
  `persisted()`, `Change.before/after`, and `changes()` remain raw `SqlValue` storage values. `Changes` was left
  unchanged in `0.6.0`, so `Changes::to_json` still renders JSON columns as raw strings; no `dps-backend` code
  depends on that.
- No `permissions_json` field rename, no `permissions()`/`set_permissions()` accessors, and no test literal churn.
  `Role::deserialize_permissions` must stay for now because the three joined `users` query objects still use it
  until the `User` slice; remove it in Slice 3 once they no longer construct `Role` manually.
- Rejected alternatives remain historical: raw `permissions_json: String` + accessors (A, ~68 call-site edits) and a
  generic app-owned codec attribute (C).

`average-record` `0.7.0` adds `#[model(belongs_to)]` + `Query::includes`, so `User` gets
`#[model(belongs_to)] pub role: Option<Role>` directly; no `UserWithRoleRow` virtual-field projection model or
hand-written join `Model` is needed. Association fields are non-persisted and excluded from writes, `to_json`, and
`Serialize`; the role's JSON permissions are decoded through `Role`'s prefixed row decoder.

`metadata_json` stays `Option<String>`: the REST contract exposes it as a JSON string, so it needs no transform.

### Decoupling `is_new` from the PK (rejected)

An alternative upstream design is a configurable/predicate form (the rejected `new_when = <value>` above) or a
dedicated `is_new` override, with `primary_key_value()` returning `Some(0)` for unsaved records. That requires
changing all ~6 internal call sites above to branch on `is_new()` and makes `primary_key_value()` lie about an
actual value. Same outcome as the upstream attribute with more surface area — reject.

---

## Timestamps: keep `_ts` columns as epoch milliseconds (`average-record` `0.4.0+`)

`average-record` `0.4.0` added configurable timestamps, so models can keep the existing integer columns and have them
managed automatically:

```rust
#[derive(Model)]
#[model(table = "sites", timestamps = "epoch_millis")]
pub struct Site {
  pub id: i64,
  pub created_ts: i64, // epoch milliseconds; 0 = unset
  pub updated_ts: i64,
  // ...
}
```

Presets: `iso8601` (default: `created_at`/`updated_at` strings), `epoch_millis` (`created_ts`/`updated_ts` `i64`),
`none`. Custom names are available via
`#[model(timestamps(created = "...", updated = "...", format = "epoch_millis"))]`.

### Semantics (verified in `0.4.0`)

- `created_ts`/`updated_ts` are `i64` milliseconds since the Unix epoch (UTC by definition).
- On INSERT, both get the same clock reading; `created_ts` is set only when unset (`0`/`NULL`).
- On UPDATE, only `updated_ts` changes (unless `SaveOptions::skip_updated_at`).
- DDL expectation: `INTEGER NOT NULL DEFAULT 0`; the derive validates that the fields are `i64`/`Option<i64>` and are
  present in `COLUMNS`.
- `0` is never a valid timestamp, mirroring `id = 0`.
- Bun parity exists (`ApplicationRecord.timestamps = Timestamps.epochMillis`), not used by this repo.

### Why epoch milliseconds instead of ISO text

- Keeps the current column names (`created_ts`/`updated_ts`), DTO fields (`createdTs`/`updatedTs`), frontend types,
  and README shapes — no rename churn.
- Values are unambiguous UTC: no timezone/`Z` parsing pitfalls (JS parses a no-`Z` date-time as **local** time).
- Smaller: SQLite stores a millisecond epoch in a 6-byte integer body (seconds fits 4 bytes until 2038), versus 24
  bytes for ISO text. Measured with 500k rows: two ISO columns add ~36.5 bytes/row vs integer ms — ~2.6× file size
  on a narrow table, ~28% on a 100-byte row. Irrelevant at this app's scale, but there is no reason to pay it.
- Integer comparisons are cheaper than text and remain index-friendly.
- Trade-off: less human-readable in the DB; no consumer renders raw timestamps today.

### Switching seconds → milliseconds

Current writes use **seconds** (`chrono::Utc::now().timestamp()`), and seeds use `strftime('%s','now')`. All write
paths move to milliseconds in the `Site` slice, so the API never exposes mixed units:

- query objects: `timestamp()` → `timestamp_millis()` (8 occurrences).
- seeds: `strftime('%s','now')` → `CAST(unixepoch('subsec') * 1000 AS INTEGER)` (bundled SQLite is 3.46.0 via
  `libsqlite3-sys 0.30.1`, so `unixepoch('subsec')` is available; fallback:
  `CAST(strftime('%s','now') AS INTEGER) * 1000`). Both seed files are converted in the `Site` slice.
- columns/schema stay `INTEGER NOT NULL`; add `CHECK (id != 0)` per table; `DEFAULT 0` is optional (the library
  always sets the value).
- dev DBs holding second-based values must be recreated (pre-production); tests use fresh DBs.

### Impact inventory (revised)

| Area | Change |
|---|---|
| Schema | Timestamp columns **stay** `created_ts INTEGER NOT NULL`/`updated_ts INTEGER NOT NULL`; each table gains `CHECK (id != 0)` in its slice (`003` first). Optionally `DEFAULT 0` |
| Migrations history | Editing applied migrations changes their checksum in `_sqlx_migrations`. **Pre-production:** delete/recreate dev DBs at each slice; tests always build fresh temp DBs |
| Seeds | `strftime('%s','now')` → `CAST(unixepoch('subsec') * 1000 AS INTEGER)` (2 files, converted in the `Site` slice) |
| Models | Fields stay `created_ts: i64`/`updated_ts: i64`; add `#[model(timestamps = "epoch_millis")]` per model. No `String` conversion |
| Response DTOs | **No rename**: `created_ts`/`updated_ts` stay `createdTs`/`updatedTs` numbers; only the documented unit becomes milliseconds (25 refs unchanged) |
| Password change | `ChangePasswordResult.updated_ts` unchanged; value becomes ms via the global query change |
| REST contract | README shapes unchanged; document `createdTs`/`updatedTs` as epoch milliseconds (`README.md:74,110-112`) |
| Frontend | **No changes**: types are already `number`; no component reads these values |
| Tests | Numeric assertions stay (`created_ts > 0`, `updated_ts >= ...`). Strict `>` assertions need a small delay (2–5 ms) or should become `>=`; the AGENTS 1-second rule is updated to reflect ms precision |
| Dependencies | `chrono` stays until the query objects are gone (then removed with sqlx's `chrono` feature) |
| Sorting | Integer ordering; `ORDER BY updated_ts` works as before |
| Library | Requires `average-record` `tag = "0.6.0"` (`timestamps = "epoch_millis"`); no ISO formatting involved |

### Rejected alternative: ISO-8601 text timestamps

`created_at`/`updated_at` as `YYYY-MM-DDTHH:MM:SS.mmmZ` strings would be human-readable, and the `Z` is required to
avoid JS/local-time ambiguity (without it, `new Date(...)` parses as local time). But it renames columns and DTO
fields, touches the frontend/docs, costs ~36.5 bytes/row more than integer ms, and buys nothing the API needs.

---

## Incompatibilities

### Design-level (must be decided)

| # | Item | Resolution |
|---|---|---|
| D1 | PK type (`Option<i64>`) | **Decided:** non-optional `id: i64`, `0` = new, enforced by the `average-record` contract (§Decision). No `require_id()`/flag/`Option` route |
| D2 | Timestamp columns | **Decided:** keep `created_ts`/`updated_ts` as `i64` epoch milliseconds via `#[model(timestamps = "epoch_millis")]`; no rename |
| D3 | `UserWithRole` joins | **Resolved (`0.7.0`):** `User` gets `#[model(belongs_to)] role: Option<Role>` and joined reads use `Query::includes("role")`; see §Join reads |
| D4 | Partial updates | **Decided:** see S1 (transactional read-modify-write; `409` on concurrent write) |
| D5 | Error type change | See S5 |

#### Join reads (`UserWithRole`) — RESOLVED (`average-record` `0.7.0`)

`User` declares `#[model(belongs_to)] pub role: Option<Role>`; the default FK is `role_id`, matching the schema.
The three joined queries become model queries with `.includes("role")?`:

```rust
User::query()
  .where_eq("name", name)?
  .includes("role")?
  .first(conn)
```

`includes("role")` emits one `LEFT JOIN roles AS role ON role.id = users.role_id` with prefixed `role__*` columns;
the derive decodes the `Role` target (including its JSON `permissions`) and structured `where_*`/`order_by` columns
are qualified with `users` while includes are active. No projection model, hand-written `Model`, or batched second
query is needed. `user.role == None` means the association was not included (or the FK/row is missing); role-bearing
paths use an included query and treat a missing role as an invariant error. The earlier projection/hand-written/
two-query options are superseded.

### Semantic differences (survivable, but must be decided)

| # | Difference | Impact |
|---|---|---|
| S1 | `save` on an existing record does a **full-row UPDATE** (`SET` every `COLUMNS` entry, PK included) | **Resolved for `PATCH`:** the update service does read → mutate → `save_within` in one deferred transaction. A concurrent writer makes the write fail with `SQLITE_BUSY_SNAPSHOT` (`517`) → `ConcurrentModification` → `409 CONFLICT`, so no lost updates; clients retry. An empty PATCH still bumps `updated_ts`, matching today (the current raw query already updates `updated_ts` on every PATCH). |
| S2 | `save` opens **its own transaction** on a bare connection | Fine for the one-connection-per-request model; inside an existing transaction it would nest (SQLite has no nested txs). Multi-write flows must use `save_within(tx)`. |
| S3 | No bulk `UPDATE`/`DELETE` | `SetDefaultRoleQuery`'s bulk flip becomes N `save_within` calls (or a documented raw-SQL escape hatch). `DeleteRoleService`'s `COUNT(*)` becomes `User::query().where_eq("role_id", id)?.count(conn)`. |
| S4 | `destroy` ignores `rows_affected`; no `RowNotFound` | Not-found detection must be an explicit `find` first, so `RoleError::RoleNotFound` / `SiteError::SiteNotFound` / `UserError::UserNotFound` keep their 404 mapping. |
| S5 | Error type changes to `average_record::Error` | Every service error enum holds `sqlx::Error` today, and `ApiError::Database(sqlx::Error)`. Add `From<average_record::Error>` per domain error: `Validation(v)` → a structured validation error (`400`) that preserves `column`/`code`/`params`; `Sqlite(e)` → `DatabaseError(e)`; `Record(msg)` → 500 (usually a programmer error, e.g. unknown column). Rewrite matches on `sqlx::Error::RowNotFound` (`src/services/role/delete_role.rs:26`) and on `Error::Database(db_err)` messages in tests. The final REST envelope for validation errors is deferred with the DTO-validation work. |
| S6 | `select()` appends to `*` | Joined reads must `select_clear()` first, or `SELECT *, users.*, ...` produces duplicate/ambiguous columns. |
| S7 | `where_in` with an empty list renders `IN ()` (invalid SQL) | Guard before calling (not used today; relevant if role batching is introduced). |
| S8 | Column validation is exact-match | `where_eq("u.id", ..)` is rejected; only `order_by` accepts qualified names. Joins/filters on aliases must use `where_raw` / `order_by_raw`, which validate `?` arity strictly. |
| S9 | `Serialize` generated by `#[derive(Model)]` serializes column names and ignores `#[redacted]` | Only applies when the derive is used. `#[redacted] password_hash` affects only `to_json(true)`/`persisted`/`changes`, never `serde_json::to_value(user)` — not a security boundary. |
| S10 | `Role` needs `Clone`/`Debug` retained | Add alongside; the derive does not provide them. |

### Tests, tooling, docs

| Area | Impact |
|---|---|
| Inline unit tests | 137 query-builder call lines inside `#[cfg(test)]` modules are deleted with the query objects; each query's behavior tests must be re-expressed against the model layer (or dropped as duplication once services cover them). Keep success/error coverage (`AGENTS.md` §Testing). |
| `test_utils` | `create_test_*` helpers call `CreateUserQuery`/`CreateRoleQuery`/`GetDefaultRoleQuery`; switch to models/`save`. Raw inserts in tests must produce millisecond timestamps. |
| Integration tests | `tests/route_tests.rs`, `integration_tests.rs`, `database_integration_tests.rs`, `logging_tests.rs`, `session_custom_functions_test.rs` exercise the HTTP surface; affected only by the seconds→milliseconds switch (values are opaque to route tests) and by `User` serialization if the derive is used. |
| Migrations tooling | Keep `sqlx::migrate!` + `_sqlx_migrations`. Do **not** adopt `average-record`'s `Migrator` (different filename convention `{version}_{name}.{up,down}.sql` and `schema_migrations` table; adopting it would re-run migrations on existing DBs). |
| Seeds/schema dump | Seeds rewritten in epoch milliseconds; `seed` needs `AssertSqlSafe` under sqlx 0.9; regenerate `config/databases/main/schema.sql`. |
| `AGENTS.md` | Update the query-layer rule ("create a Query object in `src/queries/`" → use the model layer), the timestamp rule (seconds-since-epoch → epoch **milliseconds**, millisecond precision, and the 1s-sleep requirement), and the project structure section. |
| `README.md` | JSON shapes and the `updatedTs` example. |
| REST surface | No route/status-code/field-name changes; only the timestamp **unit** becomes milliseconds → **no endpoint-table rewrite needed** (the normal final phase is not applicable). |

---

## Remaining decisions and recommendation

**Already decided:** non-optional `id: i64` with `0` = new in `average-record` (§Decision), and all three models
derive-only in the end state (shipped one slice at a time, starting with `Site`). The alternatives below that
explore `Option` ids, `require_id()`, or a sentinel flag are historical (see the appendix).

| # | Decision | Recommendation |
|---|---|---|
| R1 | `Role.permissions` | **Decided / implemented in `average-record` `0.6.0`:** keep `permissions: Vec<String>` and map it with `#[model(column = "permissions_json", json)]`; no accessor/call-site churn. Codec failures use `Error::Json(String)`; `Changes` remains unchanged |
| R2 | Partial updates (`PATCH`) | **Decided:** read → mutate → `save_within` inside one deferred transaction. A concurrent write fails with `SQLITE_BUSY_SNAPSHOT` (extended code `517`) → new `ConcurrentModification` error → `409 CONFLICT`; no row-level version column. `UpdateSiteService` owns the dance (no extra service yet) |
| R3 | Join reads (`UserWithRole`) | **Decided / resolved in `average-record` `0.7.0`:** `User` gets `#[model(belongs_to)] pub role: Option<Role>` (default FK `role_id`); joined reads use `Query::includes("role")?` with one `LEFT JOIN` and prefixed `Role` columns, no projection model or N+1. `UserWithRole` is at most a thin adapter or removed in Slice 3 |
| R4 | Timestamps | **Decided:** keep `created_ts`/`updated_ts` as `i64` epoch milliseconds, managed by the library via `#[model(timestamps = "epoch_millis")]`; all raw writes/seeds switch to ms in the `Site` slice |
| R5 | Migration history | **Decided:** rewrite each table's migration in its model slice (`003` first) and add `CHECK (id != 0)` while there; recreate dev DBs |
| R6 | Request/DTO validation | **Deferred** to a separate plan: whether to use `validator` directly on `src/types/http/requests.rs` and the final `{"error"}` vs `{"error", "errors"}` envelope. Model field rules are enforced by the library's `save` (see §Validation (`average-record` 0.5.0)) |

**Done:** PK contract (`average-record` `0.2.0`), dependency relaxation (`0.3.0`, `sqlx = "0.9"`), configurable
epoch-millisecond timestamps (`0.4.0`), `validator`-based validation with save-time enforcement (`0.5.0`), typed JSON
columns and fallible model value conversion (`0.6.0`, resolving R1), named `belongs_to` associations and `includes`
(`0.7.0`, resolving R3), Bun parity, library pinning (`tag = "0.7.0"`).

**Recommendation:** R1 (`0.6.0`) and R3 (`0.7.0`) are resolved upstream; R2–R5 as above. No raw-SQL escape hatch is
needed for `PATCH` (transactional read-modify-write covers it) or for `DeleteRoleService`'s count (model query); the
only likely raw-SQL case left is `SetDefaultRole`'s bulk flip if per-row `save_within` proves too slow. Hooks and
change tracking remain out of scope. Model field rules can be added per slice and are enforced by `save`;
request/DTO validation is deferred.

### Dependency decisions

| Dependency | Choice | Notes |
|---|---|---|
| `average-record` | **Required**, git-only. Pinned to `tag = "0.7.0"` (PK contract from `0.2.0`, relaxed deps in `0.3.0`, configurable timestamps in `0.4.0`, `validator`-based validation and save-time enforcement in `0.5.0`, typed JSON columns and fallible model value conversion in `0.6.0`, named `belongs_to` associations with `Query::includes` in `0.7.0`). | Declares `sqlx = "0.9"`, so this repo can use `sqlx = "0.9"` and share one resolved 0.9.x. Builds from source; CI needs git access. Brings `validator`, `serde_json`, `thiserror`, `futures-core/util` transitively. `0.6.0` adds `Error::Json(String)`, so exhaustive `From<average_record::Error>` matches must add an arm (`SiteError`/`RoleError` already do); `0.7.0` adds `BELONGS_TO`/`includes` with no new required error variant. |
| `sqlx` | Upgrade to `0.9` (caret) | Same 0.9.x range as `average-record`; do not pin an exact version and do not jump to 0.10 independently (second copy, incompatible types). Use `default-features = false` with `runtime-tokio`, `sqlite`, `chrono`, `uuid`, `migrate`, and `macros`; the default `any` feature creates an encode ambiguity in `average-record` `0.5.0`–`0.7.0`. Drop the `chrono` feature if `chrono` goes. |
| `chrono` | **Removed** (Slice 4; was only used by `src/queries/`) | Timestamps come from the library. |
| `validator` | **Direct dependency required for the `Site` slice** | Add `validator = { version = "0.21", features = ["derive"] }`; `average-record` already pulls it in, but model annotations and `#[derive(Validate)]` need it directly. |
| average-record migration CLI (`cli` feature) | **Do not use** | We keep `sqlx::migrate!` + `dps-backend-migrate`. |

---

## Rollout order (revised 2026-11-02): `Site` first, two architectures coexist

The original outline was "all timestamps, then all models". It is now sliced **per model**, so each commit ships
one model and leaves the rest of the query layer untouched and green:

0. **Prerequisite — frontend empty-string fix (before Slice 1) — DONE (2026-12-15):** updated `SitesNew.vue` and
   `SitesEdit.vue` to send `subdomain.value` / `protocol.value` instead of `|| undefined`; parsed `port` in the form
   (empty -> JSON `null`, otherwise require a valid integer); normalized empty/whitespace `protocol` to `"https"` in
   the backend. The frontend fix and the `Option<Option<i64>>` change to `UpdateSiteRequest` landed together, so
   `null` clears and absence leaves unchanged. `subdomain` now reaches the backend as `""`; the completed `Site`
   slice normalizes empty/whitespace values to `NULL` in the service. `metadataJson` is not yet editable.
1. **Slice 1 — `Site`** (first) — **DONE (2026-12-15):** rewrite only `003_create_sites.sql` (+ `.down.sql`) to add `CHECK (id != 0)` (the
   timestamp columns stay `created_ts`/`updated_ts INTEGER`); switch **all** raw timestamp writes and seeds from
   seconds to milliseconds in this slice; convert `Site` to `#[derive(Model)]` with `timestamps = "epoch_millis"`
   and `validator` annotations for slug; delete `CreateSiteData`/`UpdateSiteData` so services take
   `AddSiteRequest`/`UpdateSiteRequest` directly; replace the 5 site query objects, the site services, and the 5 site
   handlers (`get_sites_id` calls `Site::find` directly); delete `ValidateSiteSlugService` once the model rule is in
   place; regenerate `schema.sql`; update README (ms units) and site tests. `SiteResponse`/frontend types keep their
   field names.
2. **Slice 2 — `Role`** — **DONE (2026-12-15):** bumped `average-record` to `tag = "0.6.0"`; added the
   `Error::Json(String)` arm to `SiteError::from(average_record::Error)` and updated `README.md` host-pin docs.
   `001_create_roles.sql` gained `CHECK (id != 0)`; `schema.sql` regenerated. `Role` now derives `Model` with
   `timestamps = "epoch_millis"` and `#[model(column = "permissions_json", json)] pub permissions: Vec<String>`
   (manual `Serialize` dropped; `Role::deserialize_permissions` kept until Slice 3 for joined user queries). Deleted
   all 8 role query objects; `CreateRoleService::run(conn, AddRoleRequest)` and
   `UpdateRoleService::run(conn, id, UpdateRoleRequest)` take request DTOs directly; `UpdateRoleService` is
   transactional read → mutate → `save_within` with `SQLITE_BUSY_SNAPSHOT` (517) →
   `RoleError::ConcurrentModification` → `409`; `SetDefaultRoleService` flips defaults via per-row `save_within` in one
   transaction; `RoleError` maps `average_record::Error` including `Error::Json`. Removed the unused
   `GetRoleByNameService` wrapper (its last caller, `CreateRoleService`, now queries `Role` directly). Role
   service/route tests expanded; `test_utils` uses `Role` models/save.
3. **Slice 3 — `User`** — **DONE (2026-12-15):** bumped `average-record` to `tag = "0.7.0"`; `002_create_users.sql`
   gained `CHECK (id != 0)` and `schema.sql` was regenerated. `User` derives `Model` with
   `timestamps = "epoch_millis"` and `#[model(belongs_to)] pub role: Option<Role>`; all 10 user query objects were
   deleted. Joined reads use `User::query().includes("role")?`; `UserWithRole` and
   `Role::deserialize_permissions` were removed, and `UserResponse`/`UserSummaryResponse` use `TryFrom<User>`.
   `CreateUserService` owns the default-role fallback; `UpdateUserService::run(conn, id, UpdateUserRequest)` is
   transactional with `ConcurrentModification` → `409` and returns the updated `User` with included `role`;
   `UpdateUserPasswordService` and `DeleteUserService` use the model directly; `DeleteRoleService` counts through
   `User::query().count`. `UserError`/`PermissionError` map `average_record::Error`; auth services use the associated
   reads; `test_utils` and integration/route tests updated and expanded; README host pin updated to `0.7.0`.
4. **Slice 4 — cleanup** — **DONE (2026-12-15):** removed the empty `src/queries/mod.rs` and `pub mod queries;`,
   dropped the direct `chrono` dependency and sqlx's `chrono` feature, updated `AGENTS.md`/`README.md` query-layer
   wording, and ran final lint/full-test/migration smoke checks.

Coexistence rules while two architectures are live:

- Only the current slice's migration changes (adding `CHECK (id != 0)`); timestamp columns keep their names and
  types throughout. The seconds→milliseconds switch is global in Slice 1, so the API never mixes units.
- Regenerate `config/databases/main/schema.sql` at each slice so the dump reflects the current checks.
- Rewriting a migration changes its checksum in `_sqlx_migrations`: delete/recreate dev DBs at each slice.
  Tests always build fresh temp DBs and are unaffected.
- Query objects only die in the slice that replaces them, so `chrono` stays until the last one (User).
- This is safe because `sites` is a leaf table: no user/role query joins it, and no site code touches users/roles.

## Implementation outline (application side, contingent on approval)

The library prerequisite (`average-record` `0.6.0`) is shipped and the `sqlx` 0.9 upgrade is done, so Phase 1 and
the PK prerequisite below are complete. Timestamp support is available since `0.4.0`, validation is `validator`-based
with save-time enforcement in `0.5.0`, and typed JSON columns plus fallible model conversion landed in `0.6.0`
(resolving R1), so there is no upstream blocker. Remaining phases are all in this repository.

Ordered per `AGENTS.md` (models/queries → services → handlers), each slice tested and green before the next.

### Phase 0 — Spikes (throwaway branch, no merge)

1. Add `average-record = { git = "https://github.com/dimensionalpocket/average-record", tag = "0.6.0", features = ["derive"] }` on top of the already-upgraded sqlx 0.9; declare `sqlx = "0.9"` here too, confirm it compiles, `cargo tree -d` shows a single `sqlx`, and the model shape matches the shipped trait (required `primary_key_value() -> i64`, required `set_primary_key`, `timestamps = "epoch_millis"`, `validator`-based `ValidationError`, `JSON_COLUMNS`/`Error::Json`).
2. Port **only** `Site` as a model (`id: i64`, `created_ts: i64`, `updated_ts: i64`, `timestamps = "epoch_millis"`)
   against the non-optional PK contract and prove the full round-trip: `Site { id: 0, .. }.save(conn)`,
   `Site::find`, query chaining, automatic millisecond timestamps, and `destroy`.
3. Prove the `belongs_to` include for `User` → `Role` (one joined read, prefixed role columns, JSON permissions
   decoded, no `id` collision).
4. Confirm `dps-auth-session`/`dps-config` expose no `sqlx` types.

Exit criteria: a scratch test showing CRUD + join + timestamps through the model layer.

### Phase 1 — `sqlx` 0.9 upgrade (scheduled regardless, may land before this work) — DONE

Completed 2026-11-02:

- `Cargo.toml`: `sqlx = "0.9"`, features `["runtime-tokio", "sqlite", "chrono", "uuid", "migrate"]`
  (the combined `runtime-tokio-rustls` feature was deleted in 0.9; SQLite needs no TLS).
- `AssertSqlSafe` at the four dynamic-SQL call sites: `SqliteDatabaseCore::seed` and the dynamic UPDATE builders in
  `UpdateRoleQuery`, `UpdateSiteQuery`, and `UpdateUserQuery`; `sqlx::query(*command)` in
  `SqliteDatabaseCore::configure_sqlite` (static pragma strings).
- `migrate`/`revert` (`migrate!`, `Migrator::run`, `Migrator::undo`) and `dump_schema_content` verified by
  the existing database tests; `cargo tree -d` shows a single `sqlx 0.9.0`.
- No behavior change; query objects otherwise untouched. All 295 unit tests and every integration suite pass.

### Phase 2 — `CHECK (id != 0)` migrations + seconds→milliseconds, sliced per model

Each slice rewrites **only its own** table's migration (to add the check); the seconds→milliseconds switch is global
and lands with `Site`:

- **2a — `Site` (first):** rewrite `003_create_sites.sql` (+ `.down.sql`) to add a table-level `CHECK (id != 0)`;
  timestamp columns stay `created_ts INTEGER NOT NULL`/`updated_ts INTEGER NOT NULL` (optionally `DEFAULT 0`).
  Switch **all** raw timestamp writes from `chrono::Utc::now().timestamp()` to `timestamp_millis()` and convert both
  seeds to milliseconds (`CAST(unixepoch('subsec') * 1000 AS INTEGER)`, with a fallback expression if needed).
  Regenerate `schema.sql`; update README to document `createdTs`/`updatedTs` as epoch milliseconds; site tests move
  to ms assertions. `SiteResponse` and the frontend types keep their field names.
- **2b — `Role` — DONE (2026-12-15):** rewrote `001_create_roles.sql` (+ `.down.sql`) to add `CHECK (id != 0)`;
  schema regenerated; role seed was already in milliseconds from 2a.
- **2c — `User` — DONE (2026-12-15):** rewrote `002_create_users.sql` to add `CHECK (id != 0)` (its down migration
  remains `DROP TABLE IF EXISTS users`); schema regenerated; the user seed was already in milliseconds from 2a.
  `patch_auth_password.rs` needed no field change (only its value becomes ms via the global switch).

Each rewrite changes migration checksums, so dev DBs must be recreated at that slice. Query objects for a table die
in the same slice as its model; `chrono` is removed with the last one (User).

### Library prerequisite — PK contract, timestamps, validation, JSON columns, associations (DONE upstream, `0.2.0`–`0.7.0`)

No work remains here. The PK contract shipped in `0.2.0` (verified against the repository):
`primary_key_value() -> i64`, `is_new() == 0`, required `set_primary_key`, derive rejection of `Option` PKs,
`find(0) == None`, `destroy()` on an unsaved record errors, tracked-changes key is `i64`, Bun aligned via
`isNewRecord`, README installs with `tag = "0.7.0"`.

`0.3.0` relaxed dependency constraints: `sqlx = "0.9"` (caret) instead of `=0.9.0`, so this repo can depend on
`sqlx = "0.9"` and share a single resolved 0.9.x. Bun also moved to `^1.1.9`/`^1.4.1` (not relevant here).

`0.4.0` added epoch-millisecond timestamps; `0.5.0` replaced the validation layer with `validator`, changed failures
to `{column, code, params}`, and made `save`/`save_within` run field rules plus `validate_custom` inside the write
transaction (see §Validation (`average-record` 0.5.0)).

`0.6.0` added typed JSON columns and fallible model value conversion: `#[model(json)]` (combined with the existing
`#[model(column = "...")]`), `Model::JSON_COLUMNS`, decoded JSON values in `to_json`/derived `Serialize`,
`Model::to_values`/`get_column`/`to_json`/`set_timestamps` returning `Result`, required `primary_key_value`, and
`Error::Json(String)` for JSON codec failures. `Changes` was left unchanged (`Changes::to_json` still renders JSON
columns as raw strings). This resolves R1: `Role.permissions` remains `Vec<String>` with
`#[model(column = "permissions_json", json)]`.

`0.7.0` added named `belongs_to` associations and `Query::includes`: `#[model(belongs_to)]` (default FK
`{association_name}_{target_pk}`, optional `foreign_key = "..."`) declares a non-persisted `Option<Target>` field;
`includes("role")?` adds one `LEFT JOIN` with prefixed target columns, decodes target JSON columns, qualifies
structured conditions/order_by, and excludes association fields from `COLUMNS`/writes/`to_json`/`Serialize`. This
resolves R3: `User.role: Option<Role>` uses `role_id` by default. No upstream blocker remains for any slice.

#### Timestamp support (`0.4.0`, done)

Verified in the `0.4.0` tree:

- `Model::TIMESTAMPS` + presets `Timestamps::ISO8601` (default), `Timestamps::EPOCH_MILLIS`, `Timestamps::NONE`,
  plus custom column names via `#[model(timestamps(created = "...", updated = "...", format = "..."))]`.
- `#[model(timestamps = "epoch_millis")]` uses `created_ts`/`updated_ts` as `i64` milliseconds; `0` means unset.
- On INSERT both columns get the same clock reading; `created_ts` is only set when unset; on UPDATE only
  `updated_ts` changes (unless `SaveOptions::skip_updated_at`).
- DDL expectation: `INTEGER NOT NULL DEFAULT 0`; the derive validates the field type and column membership.
- Bun parity: `ApplicationRecord.timestamps = Timestamps.epochMillis`.

Verification for the slice: save a new `Site` and assert `created_ts > 0`, `created_ts == updated_ts`, both in a
plausible millisecond range (e.g. within a second of `SystemTime::now()`), then update and assert
`updated_ts >= created_ts` and `created_ts` unchanged.

### Phase 3 — Model layer (queries replaced first)

**Precondition (satisfied 2026-12-15):** the frontend empty-string fix from the rollout prerequisite has landed, so
the Site services receive `""` for cleared text fields and `null` for a cleared nullable port instead of losing the
field.

Sub-tasks, each fully tested before the next:

1. `Site` (first slice) — **DONE (2026-12-15):**
   - `src/models/site.rs`: `#[derive(Debug, Model, validator::Validate)]` +
     `#[model(table = "sites", timestamps = "epoch_millis")]`; fields `id: i64`, `created_ts: i64`,
     `updated_ts: i64`, `slug`, `subdomain`, `port`, `protocol`, `metadata_json`. Annotate `slug` with
     `#[validate(custom(function = "validate_site_slug"))]` and move the existing `ValidateSiteSlugService` rules into
     that function (see the companion guide for the full rule body). Add an **empty `impl ModelHooks for Site {}` in
     the same file**; `validate_custom` keeps its default. `sqlx::FromRow` can be dropped once the query objects are
     gone.
   - Delete `CreateSiteData`/`UpdateSiteData` and their `queries::sites` exports. `CreateSiteService` receives
     `AddSiteRequest`; `UpdateSiteService` receives `id` + `UpdateSiteRequest`. Use `Option<Option<T>>` for nullable
     PATCH fields (`subdomain`, `port`, `metadata_json`) so `null` clears and absence leaves unchanged. Normalize
     empty/whitespace `subdomain` values to `None` in the services via `src/utils/normalize_optional_text.rs`.
     Delete `ValidateSiteSlugService` and its tests after the model rule is covered.
   - Replace the 5 site query objects (`create`, `get_all`, `get_by_id`, `update`, `delete`); delete their files and
     the `queries::sites` mod entry.
   - `CreateSiteService`: build `Site { id: 0, created_ts: 0, updated_ts: 0, .. }` from the request DTO, normalize
     an empty/whitespace `protocol` to `"https"` (absent also defaults) and empty/whitespace `subdomain` to `None`,
     `save`, and map the UNIQUE violation from `average_record::Error::Sqlite(e)` (codes `1555`/`2067`).
   - `get_sites`: run `Site::query().order_by("id", Direction::Asc)?.all(conn)` directly; `GetAllSitesService` is
     deleted.
   - `delete_sites_id`: run `Site::find(conn, id)` then `destroy()` directly; `DeleteSiteService` is deleted.
   - `UpdateSiteService`: **transactional read → mutate → save** (see below); return `Result<Site, SiteError>`
     so the handler no longer handles `Option`.
   - Handlers: `get_sites_id` calls `Site::find` directly (mapping `None` → `SiteNotFound`); `post_sites` and
     `patch_sites_id` pass the request DTO directly to the service (no `*Data` construction).
   - Tests: numeric millisecond assertions (`created_ts > 0`, `created_ts == updated_ts` on insert,
     `updated_ts >= created_ts` on update), slug-validator tests moved from `ValidateSiteSlugService`, subdomain
     normalization (empty/whitespace -> `None`, trimming), plus the concurrency test below. A strict `>` needs a
     2–5 ms sleep because the library's clock is millisecond-precision.

   The model:

   ```rust
   use average_record::{Model, ModelHooks};
   use validator::{Validate, ValidationError};

   #[derive(Debug, Model, Validate)]
   #[model(table = "sites", timestamps = "epoch_millis")]
   pub struct Site {
     pub id: i64,
     pub created_ts: i64, // epoch milliseconds; 0 = unset
     pub updated_ts: i64,
     #[validate(custom(function = "validate_site_slug"))]
     pub slug: String,
     pub subdomain: Option<String>,
     pub port: Option<i64>,
     pub protocol: String,
     pub metadata_json: Option<String>,
   }

   impl ModelHooks for Site {}

   fn validate_site_slug(slug: &str) -> Result<(), ValidationError> {
     // Same rules as the old ValidateSiteSlugService; see the companion guide.
     // ...
     Ok(())
   }
   ```

   Creating a record (note `id: 0` and zero timestamps; the library fills them):

   ```rust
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
   site.save(main_conn).await.map_err(|err| {
     if let average_record::Error::Sqlite(sqlx_err) = &err {
       if is_unique_violation(sqlx_err) {
         return SiteError::SlugAlreadyExists(slug);
       }
     }
     map_site_error(err, 0)
   })?;
   Ok(site)
   ```

   (`is_unique_violation` checks `as_database_error().code()` for `"1555"`/`"2067"` and replaces the old inline
   check in `CreateSiteService`. `normalize_protocol` lives in `src/utils/normalize_protocol.rs`: it trims the value
   and maps absent/empty/whitespace to `"https"`; `normalize_optional_text` lives in
   `src/utils/normalize_optional_text.rs`: it trims nullable text and maps empty/whitespace to `None`. See the
   companion guide.)

   The update service (transaction owns read + write):

   ```rust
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
       // `Transaction` derefs to `&mut SqliteConnection` for model reads.
       let mut site = Site::find(tx, id)
         .await?
         .ok_or(SiteError::SiteNotFound(id))?;

       if let Some(slug) = &request.slug {
         let clash = Site::query().where_eq("slug", slug.clone())?.first(tx).await?;
         if clash.is_some_and(|other| other.id != id) {
           return Err(SiteError::SlugAlreadyExists(slug.clone()));
         }
       }

       // Option<Option<T>> still means "explicit NULL"
       if let Some(slug) = request.slug { site.slug = slug; }
       if let Some(subdomain) = request.subdomain {
         site.subdomain = subdomain.and_then(normalize_optional_text);
       }
       if let Some(port) = request.port { site.port = port; }
       if let Some(protocol) = request.protocol { site.protocol = normalize_protocol(Some(protocol)); }
       if let Some(metadata) = request.metadata_json { site.metadata_json = metadata; }

       site.save_within(tx).await.map_err(|err| map_site_error(err, id))?;
       Ok(site)
     }
   }
   ```

   Concurrency behaviour: the deferred transaction takes its read snapshot on `find`; if another connection commits
   before `save_within`, SQLite fails the write with `SQLITE_BUSY_SNAPSHOT` (extended code **517**) instead of
   blocking. Map that to a new `SiteError::ConcurrentModification(i64)` and return **`409 CONFLICT`** from
   `ApiError` (clients retry against fresh data). Code `5` (`SQLITE_BUSY`, busy timeout) can stay a database error.
   No row-level version column is added. No separate service: `UpdateSiteService` owns the dance; extract a shared
   helper only when `Role`/`User` need the same pattern.

   Caveats of this mechanism: SQLite snapshots the **whole database**, so a concurrent commit to any table (not
   just this `sites` row) also triggers `517` — a benign false-positive conflict, and safer than lost updates.
   `BEGIN IMMEDIATE` would serialize writers and never return `409`, so it is not used; the goal here is to detect
   the race, not queue behind it.

   Error plumbing:
   - Add `SiteError::ConcurrentModification(i64)`; `ApiError` maps it to `StatusCode::CONFLICT`. When `Role`/`User`
     adopt the same pattern, promote this to a shared `ConcurrencyError` in `src/types/` instead of duplicating the
     variant per domain.
   - Add `From<average_record::Error> for SiteError`: `Sqlite(e)` → `DatabaseError(e)` (except 517 → concurrent),
     `Validation(errors)` → a structured validation variant that preserves `column`/`code`/`params` and maps to
     `400`, `Record`/`Migration` → `DatabaseError(sqlx::Error::Protocol(...))`,
     `Io(e)` → `DatabaseError(sqlx::Error::Io(e))`.
   - `CreateSiteService`'s UNIQUE check now matches `average_record::Error::Sqlite(e)` before inspecting
     `e.as_database_error()`.

   ```rust
   fn map_site_error(err: average_record::Error, id: i64) -> SiteError {
     match err {
       average_record::Error::Sqlite(sqlx_err) => {
         let concurrent = sqlx_err
           .as_database_error()
           .and_then(|db| db.code())
           .is_some_and(|code| code == "517"); // SQLITE_BUSY_SNAPSHOT
         if concurrent {
           SiteError::ConcurrentModification(id)
         } else {
           SiteError::DatabaseError(sqlx_err)
         }
       }
       average_record::Error::Validation(errors) => SiteError::Validation(errors),
       average_record::Error::Io(io) => SiteError::DatabaseError(sqlx::Error::Io(io)),
       average_record::Error::Record(msg)
       | average_record::Error::Migration(msg)
       | average_record::Error::Json(msg) => {
         SiteError::DatabaseError(sqlx::Error::Protocol(msg))
       }
     }
   }
   ```

   Concurrency test (deterministic): `#[dps_backend_db_test(pool_size = 2)]` — connection A begins a transaction and
   reads the site; connection B updates the same site and commits; A calls `UpdateSiteService::run_in_tx` and must
   get `SiteError::ConcurrentModification(id)` (testing `run()` directly would start its own transaction and could
   serialize instead of racing). Note the default test pool size is **1**, so the attribute argument is required.
   Add `average_record::Error::Json(message)` to `SiteError::from(average_record::Error)` when bumping to `0.6.0`
   (mapped to `SiteError::DatabaseError(sqlx::Error::Protocol(message))` or a dedicated site error if desired).

2. `Role` — **DONE (2026-12-15):** derive-only with `timestamps = "epoch_millis"` and
   `#[model(column = "permissions_json", json)] pub permissions: Vec<String>` (0.6.0 resolves R1; field/DTO shape
   unchanged, manual `Serialize` dropped, `Role::deserialize_permissions` kept until Slice 3 for joined user queries).
   Replaced the 8 role query objects, including `SetDefaultRole` (per-row `save_within` in one transaction); made
   `UpdateRoleService` transactional read → mutate → `save_within` with `SQLITE_BUSY_SNAPSHOT` →
   `RoleError::ConcurrentModification` → `409`, and mapped `average_record::Error` (including `Error::Json`) through
   `RoleError`. Applied the request-DTO boundary from plan `03`.
3. `User` — **DONE (2026-12-15):** `#[derive(Model)]` (`id: i64`, `timestamps = "epoch_millis"`) + `ModelHooks`;
   all 10 user query objects deleted, including the default-role fallback (moved into `CreateUserService`) and
   `DeleteUserByIdQuery` (`find` → `destroy`). `UpdateUserService` takes `UpdateUserRequest` directly, is
   transactional with `SQLITE_BUSY_SNAPSHOT` → `ConcurrentModification` → `409`, and returns the updated `User` with
   included `role`.
4. `UserWithRole` — **DONE (2026-12-15):** removed; `User` declares `#[model(belongs_to)] pub role: Option<Role>` and
   the joined reads use `User::query().includes("role")?` (matching `Role` JSON decoding). `UserWithRole` and
   `Role::deserialize_permissions` are deleted.

Service error mapping (`From<average_record::Error>`) and 404 propagation are established by the `Site` slice and
reused by `Role`/`User` as they become consumers.

### Phase 4 — Remaining services/handlers, then cleanup

- **DONE (2026-12-15):** rewrote the remaining `User` call sites in `src/services/**` and the `get_users.rs`,
  `get_users_id.rs`, `patch_users_id.rs` handlers; moved `DeleteRoleService`'s count into
  `User::query().where_eq("role_id", id)?.count(conn)`; updated the `test_utils` helpers to build `User` models with
  `save`; deleted all `src/queries/users/**` files and the `users` module export.
- **Slice 4 — DONE (2026-12-15):** removed the empty `src/queries/mod.rs` + `pub mod queries;`, removed the direct
  `chrono` dependency and sqlx's `chrono` feature, and updated `AGENTS.md` (query-layer rules, project structure,
  timestamp rule) and `README.md`.
- **Model validation:** add `#[derive(validator::Validate)]` + `#[validate(...)]` only when a slice moves a field
  rule into the model; `save`/`save_within` enforce it inside the write transaction. Request/DTO validation
  (password/confirmation/current password, and the final error envelope) is deferred, so keep the existing
  `Validate*Service` checks until that plan lands.
- Full test pass, linter (`mise exec -- cargo clippy --allow-dirty --fix && mise exec -- cargo fmt`), manual
  smoke run (`run_local_server` + `dps-backend-migrate`).
- README REST endpoint table: **no route changes**, so no rewrite needed.

---

## Upstream opportunities (non-blocking)

### Optimistic concurrency / transactional updates

Question: could the `PATCH` transaction dance live in `average-record`? Yes, in three progressively larger shapes:

1. **Map `SQLITE_BUSY_SNAPSHOT` → `Error::Conflict`** (~10 lines). The library already wraps `sqlx::Error` in
   `Error::Sqlite`; it could inspect `as_database_error().code() == "517"` in `save_within_with_options` and
   return a dedicated `Error::Conflict`. The host still owns the deferred transaction; the library only names the
   failure. *Pros:* tiny and removes code-517 knowledge from every host. *Cons:* still DB-wide snapshot semantics.
2. **`SaveOptions::expected_updated_ts` / `update_if_unchanged`** (row-level optimistic locking). Add
   `expected_updated_ts: Option<i64>` to `SaveOptions`; on UPDATE generate
   `... WHERE pk = ? AND updated_ts = ?` and return `Error::Conflict` when `rows_affected == 0`.
   *Pros:* precise (no false positives from unrelated writes), no transaction needed for the update itself, works
   for any model with the configured timestamp column. *Cons:* the host must carry the version it read (a `PATCH`
   already reads for merging, so this is free); a concurrent delete becomes a conflict too. The current UPDATE
   builder (`model.rs:386-401`) ignores `rows_affected`; adding the predicate/check is small, but the old value must
   be captured before `set_timestamps`.
3. **`Model::update_within(conn, id, closure)`** (the exact dance). Begin deferred tx → `find` → apply closure →
   `save_within` → commit, mapping `517` → `Error::Conflict`. *Pros:* removes boilerplate from every service.
   *Cons:* domain validation (slug uniqueness, password rules) still belongs to the service; the closure needs a
   generic error type to return domain errors, which complicates the signature. Only worth it if several models
   keep the same shape.

**Recommendation:** implement the local `UpdateSiteService` transaction now (no upstream wait); propose (1) + (2)
upstream as a small follow-up and replace the local `run_in_tx` with the library primitive when it ships. Shape (3)
is optional sugar, skipped until a second/third model needs it. Shape (2) is the better long-term design if
row-level conflicts ever matter: no false positives and no transaction held across a client round-trip.

### `Role.permissions` (R1) and join reads (R3)

R1 is resolved by `average-record` `0.6.0`: `Role.permissions` stays `Vec<String>` via
`#[model(column = "permissions_json", json)]`, with decoded JSON output and `Error::Json(String)` codec failures.
R3 is resolved by `average-record` `0.7.0`: `User` declares `#[model(belongs_to)] pub role: Option<Role>` and
joined reads use `User::query().includes("role")?`; no custom projection or second query is needed.

## Validation (`average-record` 0.5.0)

`average-record` 0.5.0 replaced its validation layer with `validator` and made writes validate before
persisting. This plan records the library behavior and what the `Site` slice must account for. Request/DTO
validation is deliberately out of scope here (see §Scope below).

### Library behavior

- Declarative field rules come from `validator`: derive `validator::Validate` alongside `Model` and attach
  `#[validate(...)]` to fields.
- A failure is `ValidationError { column, code, params }`. `column` is the offending column or a dot-joined
  path (`author.name`, `tags.1`); struct-level errors use an empty `column`. `code` is a stable identifier
  (`length`, `required`, `email`, or a custom code), and `params` carries interpolation values. The library
  emits no human-readable text; the host translates.
- `params` never includes the submitted value, so the array can be returned to a client verbatim.
- `validate(conn)` runs field rules and `ModelHooks::validate_custom` on the same connection and returns every
  error (empty means valid).
- `save` / `save_within` run that same validation inside the write transaction before any hook or DML. An
  invalid record is not written and the call returns `Error::Validation(Vec<ValidationError>)`.
  **No explicit `validate(conn)` call is required to enforce field rules.**
- An empty `impl ModelHooks for Site {}` is still valid: `validate_custom` defaults to no errors, while field
  rules (if any) still run.

### Scope in this plan

- **Models:** field rules may be added per model slice. They only apply to annotated fields, and `save`
  enforces them automatically. The `Site` slice **does** move `ValidateSiteSlugService` into the `Site` model as a
  custom `validator` rule; delete the service and its tests once the model rule is covered.
- **Request DTOs:** validation of the HTTP request structs (`src/types/http/requests.rs`) — including whether
  to use `validator` directly for password/confirmation/current-password rules and the final error envelope —
  is deferred to a separate plan. Existing service-level request validation stays unchanged until then.
- **Error mapping:** `average-record` validation errors are structured, but the REST API still returns
  `{"error": "..."}`. Map `Error::Validation` to `400` at the API boundary; do not synthesize per-field
  message text in domain/services. The exact `{"error"}` vs `{"error", "errors"}` contract is part of the
  deferred DTO-validation work, so the `Site` slice only needs a stable `400` mapping.
- **Uniqueness and business rules** stay in services (`*AlreadyExists` → `409`; self-deletion, role in use).
  They are not field validation.

### Current service validators (unchanged until moved)

| Where | Rules | Error / status |
|---|---|---|
| `ValidateSiteSlugService` | non-empty; 3–20 bytes; starts with an ASCII letter; ends with an ASCII alphanumeric; only ASCII alphanumeric/`_`/`-` | **Moved to the `Site` model in the Site slice**; `SiteError::ValidationError(msg)` → 400 until then |
| `ValidateUserNameService` | non-empty; 3–20; Unicode alphanumeric/`_`/`-` | `UserError::ValidationError(msg)` → 400 |
| `ValidateUserPasswordService` | non-empty; 6–128 | `UserError::ValidationError(msg)` → 400 |
| `ValidatePasswordConfirmationService` | both present and equal (or both absent) | `UserError::ValidationError(msg)` → 400 |
| `AuthRegisterService` | `password == password_confirmation` | `UserError::ValidationError` → 400 |
| `CreateRoleService` / `UpdateRoleService` | role name non-empty; every permission in `ROLE_PERMISSIONS` | `RoleError::ValidationError` / `InvalidPermission` → 400 |
| `CreateUserService` / `UpdateUserService` | username uniqueness | `UsernameAlreadyExists` → 409 |
| `CreateSiteService` / `UpdateSiteService` | slug uniqueness | `SlugAlreadyExists` → 409 |

Current response shape (all 400s):

```json
{"error": "Validation error: Slug must be at least 3 characters long"}
```

`ErrorResponse` has only `error: String`.

## Risk register

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| `sqlx` must resolve to one semver-compatible version shared with `average-record` | Low | High | `0.7.0` declares `sqlx = "0.9"`; depend on `sqlx = "0.9"` here and verify `cargo tree -d` shows a single entry (a 0.10 would be a second copy and break type interchange) |
| A dev or production DB already contains a row with `id = 0` | Low | High | Add `CHECK (id != 0)` to the migrations (§Phase 2), document the contract, and never insert explicit ids |
| `average-record` `0.6.0` adds `Error::Json(String)` and fallible model conversion methods | Medium | High | Pin `0.6.0` in Slice 2; add the `Error::Json` arm to `SiteError::from(average_record::Error)` and future `RoleError`/`UserError` conversions; rely on the derive for `Model` methods and run the full suite |
| Library is young (0.7.0, active commits) — API may churn | High | Medium | Confine usage to `src/models/**`; contribute needed features upstream while the surface is small |
| A timestamp is written in seconds while other paths use milliseconds | Low | High | Global switch in Slice 1 (all query objects + both seeds); tests assert ms magnitude (`> 1_700_000_000_000`); grep for `.timestamp()` during cleanup |
| Legacy DB values are in seconds after the switch | Low | Medium | Pre-production: recreate dev DBs; do not ship a conversion migration |
| Concurrent `PATCH` detection relies on SQLite WAL + deferred transactions (`SQLITE_BUSY_SNAPSHOT`, code `517`) | Low | High | `sites` runs on WAL (pool config); deterministic two-connection test with `pool_size = 2`; map `517` → `409`; leave code `5` (busy timeout) as a database error |
| `PATCH` clients must handle `409` by retrying against fresh data | Medium | Low | Document the error in `README.md`; add an `ApiError` mapping test; site PATCH usage in the frontend is minimal |
| Timestamp migration breaks a cached dev DB / checksum mismatch | High | Low | Each slice rewrites only its table's migration (`003` first); recreate dev DBs at that slice; tests use fresh temp DBs |
| API consumers still interpret `createdTs`/`updatedTs` as seconds | Medium | Low | Pre-production; document epoch **milliseconds** in README; no frontend consumer; add a magnitude assertion |
| Strict `updated_ts > created_ts` assertions flake at ms precision | Medium | Low | Use `>=` or a 2–5 ms sleep; update the AGENTS timestamp rule accordingly |
| `save` now runs model field rules; annotated models can reject writes that previously succeeded | Medium | High | Add rules per slice, test both success and `Error::Validation`, and keep the existing service validator until the model rule is covered |
| Validation errors are code-based (`{column, code, params}`) with no human-readable text; clients/tests expecting `{"error"}` text may break | High | Medium | Map `Error::Validation` to `400` at the API boundary, keep the existing message contract until the deferred DTO plan decides the final envelope, and add a route-level contract test |
| `Record(String)`/`Validation`/`Json` errors leak as 500s | Low | Medium | Map `Validation` → 400 per domain error; map `Json` to a database/protocol or domain error as appropriate; log `Record`/`Json` as programmer/data errors |
| Case-insensitive login breaks (relies on redundant `COLLATE NOCASE`) | Low | High | Test that `where_eq("name", "TestUser")` finds `testuser` via the column collation |
| Test churn balloons | Medium | Medium | Phase 3 per-model; delete query-object tests with their code; keep coverage at service level |

---

## Open questions (confirm before implementation)

**Resolved 2026-11-02:** R2 (transactional `PATCH` + `409`), R4 (epoch-millisecond timestamps), and R5 (rewrite
each table's migration in its slice). Model validation behavior is fixed by `average-record` `0.5.0` (`validator`
field rules, save-time enforcement, `{column, code, params}` errors). **Resolved 2026-12-15:** R1 (`Role.permissions`
keeps `Vec<String>` via `#[model(column = "permissions_json", json)]` in `average-record` `0.6.0`; JSON codec
failures use `Error::Json(String)`; `Changes` unchanged). **Resolved 2026-12-15:** R3 (`average-record` `0.7.0`
`#[model(belongs_to)]` on `User.role: Option<Role>` + `Query::includes("role")?` replaces the projection/hand-written/
two-query options). R6 (request/DTO validation) is deferred to a separate plan. There is no upstream blocker for
`User` — `average-record` `0.7.0` supports epoch milliseconds, model validation, typed JSON columns, and belongs_to
includes.

1. ~~**Timestamps** (R4)~~ — **decided:** keep `created_ts`/`updated_ts` as `i64` epoch **milliseconds**, managed by
   the library via `#[model(timestamps = "epoch_millis")]`; switch all raw writes/seeds from seconds to ms in the
   `Site` slice. No column/DTO/frontend rename; ISO text is the rejected alternative (timezone/`Z` pitfalls, larger).
2. ~~**Migration history** (R5)~~ — **decided:** rewrite migrations in place (per table, `003` first), add
   `CHECK (id != 0)`, recreate dev DBs.
3. ~~**Partial updates** (R2)~~ — **decided:** read → mutate → `save_within` in one deferred transaction;
   `SQLITE_BUSY_SNAPSHOT` (517) → `ConcurrentModification` → `409`. A library-level primitive is possible but
   non-blocking; see §Upstream opportunities.
4. ~~**Join reads** (R3)~~ — **decided/implemented in `average-record` `0.7.0`:** `User` gets
   `#[model(belongs_to)] pub role: Option<Role>` (default FK `role_id`); joined reads use
   `User::query().includes("role")?` with one `LEFT JOIN` and prefixed `Role` columns (JSON permissions decoded by
   `Role`'s model), excluding association fields from writes/serialization. No projection model or N+1 query.
5. ~~**`Role.permissions`** (R1)~~ — **decided/implemented in `average-record` `0.6.0`:** keep
   `permissions: Vec<String>` on `Role` with `#[model(column = "permissions_json", json)]`; decoded `to_json`/
   `Serialize`; codec failures return `Error::Json(String)`; `Changes` unchanged. No `permissions_json` field/accessor
   churn.
6. ~~**Library extras**~~ — **answered:** we ignore lifecycle hooks (beyond the empty `ModelHooks` impl),
   change tracking, and `#[redacted]`.
7. **Request/DTO validation** (R6): deferred to a separate plan — whether to use `validator` directly on the HTTP
   request structs and the final `{"error"}` vs `{"error", "errors"}` envelope. Model field rules are available
   through `average-record` `0.7.0` and are adopted per slice only when useful.
