# Evaluation: replacing the query layer with `average-record`

## Date Created

2026-11-01@13:05

## Last Updated

2026-11-02 — `average-record` `0.3.0` released: non-optional PK contract (from `0.2.0`) plus relaxed dependency
constraints (`sqlx = "0.9"` caret instead of `=0.9.0`). Phase 2b is complete upstream; remaining work is
application-side only.

## Status

**Analysis complete; library prerequisite landed.** The PK contract is implemented in `average-record` (from
`0.2.0`) and dependency constraints were relaxed in `0.3.0`. Remaining decisions are listed in §Remaining
decisions; no code changes have been made in this repository yet.

## Summary

The goal is to delete `src/queries/**` (23 hand-written query objects) and let callers (services and the four
handlers that query directly) read and write through [`average-record`](https://github.com/dimensionalpocket/average-record)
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
timestamp format can also change.

**Decision (landed): `average-record` adopts a non-optional primary-key contract — `id: i64`, where `0` always
means "new record".** `Option<i64>` PKs were removed in `0.2.0` and the derive requires an `i64` PK; `0.3.0` then
relaxed the dependency constraints (`sqlx = "0.9"`). Verified against the repository:

- remote tags contain `0.2.0` and `0.3.0`; `0.3.0` is `chore(main): release 0.3.0` on top of
  `feat: relax dependency version constraints for library consumers`;
- `Model::primary_key_value() -> i64`, `is_new()` = `primary_key_value() == 0`, `set_primary_key` is required;
- the derive rejects `Option` PKs ("primary key must be a plain `i64` ... `Option<i64>` is no longer supported");
- `find(0)` short-circuits to `None`, `destroy()` on an unsaved record errors;
- Bun was aligned (`isNewRecord`: `record[pk] == null || record[pk] === 0`);
- `rust/README.md` documents the contract and installs with `tag = "0.3.0"`;
- the workspace declares `sqlx = "0.9"` (caret), so this repo can use `sqlx = "0.9"` and share a single resolved
  0.9.x.

That eliminates both the sentinel attribute and the `Option` route from this repo: `User`, `Role`, and `Site`
become derive-only with `id: i64`, and no `require_id()` boundary helper is needed.

Remaining work in this repo:

- **Production:** 38 query-builder call sites across 29 files, three derive-only models (plus `Role`'s
  `permissions_json: String` accessors), and a cross-cutting timestamp/DTO change (25 references in
  `src/types/http/responses.rs`).
- **Tests:** 137 query-builder call lines in inline `#[cfg(test)]` modules plus the timestamp assertion rewrite.
  No `.id` churn: ids stay `i64`.
- **Recommended shape:** `id: i64` everywhere, `permissions_json: String` + accessors for `Role`, timestamps as
  `created_at`/`updated_at` ISO-8601 strings managed by the library, keep `sqlx::migrate!`, don't adopt
  `garde`/hooks/change tracking. Estimated effort ≈ 4–6 dev days excluding the `sqlx` upgrade.

## Decision: non-optional primary keys (0 = new)

**Status: implemented in `average-record` `0.2.0`, with dependency constraints relaxed in `0.3.0` (2026-11-02).**
This is a **library contract**, not an opt-in attribute. The snippets below describe the shipped API and remain the
reference for how the models behave.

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
  remains only for automatic `created_at`/`updated_at` management.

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
relaxed dependency constraints: `sqlx = "0.9"` (caret) instead of `=0.9.0`, plus Bun `^1.1.9`/`^1.4.1`. `dps-backend`
pins `tag = "0.3.0"`.

### Rejected alternatives

The options explored before this decision (hand-written impls with `id: i64`; `Option<i64>` + `require_id()`;
separate record structs; the `zero_means_new` flag) are kept in §Appendix: primary-key options considered, for
the rationale. None of them are needed now.

---

## Context (current state)

### Query layer

- 23 query objects under `src/queries/{users,roles,sites}/`, one file per action, each a `struct XQuery`
  with a single `pub async fn run(...)` (`AGENTS.md` §Service Layer/Database).
- All take a `&mut SqliteConnection` and return `Result<_, sqlx::Error>`.
- SQL is raw `sqlx::query`/`query_as`; rows map to `src/models/{user,role,site}.rs` via `FromRow`
  (`src/models/user.rs:5`, `src/models/site.rs:3`) or by manual `try_get` when a join/JSON column is involved.
- Production call sites: **38** query-builder call lines across 29 files. Test-side: **137**.
- Four handlers query directly and bypass services: `src/handlers/api/get_users.rs:30`,
  `get_users_id.rs:32`, `get_sites_id.rs:32`, `patch_users_id.rs:50`.
- Three raw-SQL statements still live outside `src/queries/`:
  `src/services/role/delete_role.rs:11` (`SELECT COUNT(*) FROM users WHERE role_id = ?`),
  `src/services/site/update_site.rs:21` (slug uniqueness check), and `src/test_utils/mod.rs` helpers.

### Models

| Model | File | Shape | Notes |
|---|---|---|---|
| `User` | `src/models/user.rs:5` | `id: i64`, `uuid`, `created_ts: i64`, `updated_ts: i64`, `name`, `role_id: i64`, `password_hash`, `metadata_json: Option<String>` | derives `FromRow, Serialize, Deserialize, Debug` |
| `Role` | `src/models/role.rs:28` | `id: i64`, `name`, `created_ts`, `updated_ts`, `is_default: bool`, `permissions: Vec<String>` | `permissions` is **not a column**; stored as `permissions_json TEXT NOT NULL DEFAULT '[]'` |
| `Site` | `src/models/site.rs:3` | `id: i64`, `created_ts`, `updated_ts`, `slug`, `subdomain: Option<String>`, `port: Option<i64>`, `protocol`, `metadata_json: Option<String>` | simplest model |
| `UserWithRole` | `src/models/user.rs:17` | `{ user: User, role: Role }` | produced only by joined queries |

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

Declare `sqlx = "0.9"` (caret). Since `average-record` `0.3.0` declares the same caret range, Cargo resolves a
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
| Timestamps | `set_timestamps` fires only for columns named `created_at`/`updated_at`; values flow through `Model::set_column` (the derive implements it for `String`/`Option<String>` + PK; hand-written impls can implement any arm) |
| Errors | `average_record::Error::{Validation(Vec<ValidationError>), Sqlite(sqlx::Error), Io, Migration(String), Record(String)}`; `Error: From<sqlx::Error>` (verified in `error.rs`) |
| Extras | `garde` field validation, lifecycle hooks, `check_uniqueness{,_raw}`, change tracking, `#[redacted]`, `to_json(redact)`, optional migration CLI |
| Not present | associations/eager loading, bulk `UPDATE`/`DELETE`, `GROUP BY`, `OR` composition, upsert, `EXISTS` helpers |

### Query-by-query mapping

| Current query object | `average-record` replacement | Friction |
|---|---|---|
| `GetUserByIdQuery` | `User::find(conn, id)` | none |
| `GetUserByUuidQuery` | `User::query().where_eq("uuid", uuid)?.first(conn)` | none |
| `GetUserByNameQuery` | `User::query().where_eq("name", name)?.first(conn)` | none — column is already `COLLATE NOCASE`; drop the explicit collation |
| `GetUserByIdWithRoleQuery` / `ByNameWithRole` / `GetAllUsersWithRolesQuery` | projection model + `join`, or `all_raw`, or 2 queries | **design decision**, see §Join reads |
| `CreateUserQuery` | `User { id: 0, created_at: String::new(), .. }.save(conn)` | default-role fallback moves into the service; `save` returns `()`, so the struct carries the new id |
| `UpdateUserQuery` (partial) | load → mutate → `save` | **full-row write**; see S1 |
| `UpdateUserPasswordQuery` | load → set hash → `save` | full-row write; `updated_at` now automatic |
| `DeleteUserByIdQuery` (`bool`) | `find` then `destroy`; `None` → `false` | `destroy` ignores `rows_affected` |
| `GetAllSitesQuery` / `GetSiteByIdQuery` | `Site::all` / `Site::find` | none |
| `CreateSiteQuery` | `Site { id: 0, .. }.save` | protocol default moves to service |
| `UpdateSiteQuery` (partial) | load → mutate → `save` | full-row write |
| `DeleteSiteQuery` (returns row, `RowNotFound`) | `find` → `destroy` | same |
| `GetAllRolesQuery` / `GetRoleById` / `ByName` / `GetDefaultRole` | `Role::all`, `find`, `where_eq("name", ..)`, `where_eq("is_default", true)?.first` | `permissions` JSON mapping (hidden in the impl) |
| `CreateRoleQuery` | `Role { id: 0, .. }.save` | `permissions` serialized in `to_values` |
| `UpdateRoleQuery` (partial) | load → mutate → `save` | full-row write |
| `DeleteRoleQuery` (returns row, `RowNotFound`) | `find` → `destroy` | same |
| `SetDefaultRoleQuery` (bulk `UPDATE ... WHERE is_default = TRUE`, in a tx) | load defaults → `save_within(tx)` each, then target | **no bulk update**; N is tiny |

---

## Appendix: primary-key options considered (superseded by the decision above)

> Kept for rationale only. The current design is §Decision: non-optional primary keys (`id: i64`, `0` = new);
> none of the alternatives below are needed anymore.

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

- `Role.permissions: Vec<String>` ↔ `permissions_json` is not covered by the PK flag; see
  §Making every model derive-only (A: raw field + accessors, B: upstream `json` attribute).
- The derive still generates `Serialize`, so `User` must drop its own `#[derive(Serialize)]` (the generated
  output uses column names, which matches today's fields; `serde_json::to_value(user)` in
  `create_session_for_user.rs:11` still yields a numeric `id`, worth an explicit test).
- UUID/composite primary keys remain unsupported (`primary_key_value` returns `i64`; the contract is integer ids
  only); unchanged by this decision.

Optional (not recommended now): a `#[model(json = "permissions_json")]` attribute would let `Role` be derive-only
too. See the next section — it is cheap on the app side but has a library-side constraint.

### Making every model derive-only (the `permissions` JSON column)

`Role` is the only reason a hand-written `Model` impl would survive this refactor. Its `permissions: Vec<String>`
maps to `permissions_json TEXT`. Two ways to make it derive-compatible.

#### A. Store the column as-is (no library change)

```rust
#[derive(Model, Debug, Clone, Deserialize)]
#[model(table = "roles")]
pub struct Role {
  #[model(primary_key)]
  pub id: i64,
  pub name: String,
  #[model(column = "permissions_json")]
  pub permissions_json: String,
  pub is_default: bool,
  pub created_at: String,
  pub updated_at: String,
}

impl Role {
  pub fn permissions(&self) -> Vec<String> {
    serde_json::from_str(&self.permissions_json).unwrap_or_default()
  }

  pub fn set_permissions(&mut self, permissions: &[String]) {
    self.permissions_json =
      serde_json::to_string(permissions).expect("permissions are always serializable");
  }

  pub fn has_permission(&self, permission: &str) -> bool {
    self.permissions().iter().any(|candidate| candidate == permission)
  }
}
```

- No `Model` impl, no fallibility question, no upstream dependency.
- Cost: rename the field and convert **~68 references** (29 non-test + 39 test outside the query layer; the
  query-layer ones disappear) from `role.permissions` to `role.permissions()`, plus ~11 test struct literals
  (`permissions_json: r#"["x"]"#.into()`) and folding `Role::deserialize_permissions` into `permissions()`.
- Caveat: the derived `Serialize` (unused for `Role`) would emit `permissions_json` as a string; all API
  responses go through manual DTOs, so nothing changes on the wire.

#### B. Add `#[model(json = "permissions_json")]` upstream (zero app churn)

```rust
#[model(json = "permissions_json")]
pub permissions: Vec<String>,
```

The derive serializes in `to_values` and deserializes in `from_row`; the struct and all ~68 call sites stay
untouched, and the attribute is reusable for any future typed JSON column.

**Hidden cost:** `Model::to_values` is currently infallible (`fn to_values(&self) -> Vec<SqlValue>`), so encoding a
JSON column forces a library decision:

- make `to_values` fallible (`-> Result<Vec<SqlValue>>`), which ripples into `get_column`, `set_timestamps`,
  `build_tracked_changes`, `changes`, `save`, and the default `primary_key_value` (~5 call sites + tests); the
  generated `Serialize`/`to_json` cannot propagate errors, so it needs a documented fallback for unencodable
  values;
- or panic on encode failure inside the derive (a landmine for custom `Serialize` impls);
- or restrict the attribute to provably-infallible encodings (not expressible in Rust).

The fallible-`to_values` refactor is the honest option and is still small (~1–2 hours with tests), but it is a
breaking change (fine at 0.2.0) and touches the generated `Serialize`.

#### C. Generic codec attribute (`#[model(with = path)]`)

App-owned `encode`/`decode` functions. Same encode fallibility problem as B, more surface, useful only when several
custom columns appear. Not needed for one field.

**Recommendation:** if the library is already being changed for the PK flag, B is the clean end state — do it with
the `to_values` fallibility refactor. If the library should stay frozen, A reaches "every model derive-only" with
no library risk; the price is ~68 mechanical edits and a less pretty field name.

`UserWithRole` can also use the derive as a read-only projection model with `#[model(virtual)]` role fields, so no
hand-written `Model` impl survives anywhere (writes on it are meaningless by convention).

`metadata_json` stays `Option<String>`: the REST contract exposes it as a JSON string, so it needs no transform.

### Decoupling `is_new` from the PK (rejected)

An alternative upstream design is a configurable/predicate form (the rejected `new_when = <value>` above) or a
dedicated `is_new` override, with `primary_key_value()` returning `Some(0)` for unsaved records. That requires
changing all ~6 internal call sites above to branch on `is_new()` and makes `primary_key_value()` lie about an
actual value. Same outcome as the upstream attribute with more surface area — reject.

---

## Timestamps: switch to `created_at`/`updated_at` ISO-8601 strings (recommended)

Since the project is not in production, changing the column names and types is on the table, and it is the
only way to get the library's timestamp management.

### What the library does

`Model::set_timestamps` runs on every `save`:

- on INSERT, sets `created_at` if it is unset (missing, SQL `NULL`, or empty string),
- always sets `updated_at` (unless `SaveOptions::skip_updated_at`),
- both as `YYYY-MM-DDTHH:MM:SS.mmmZ` (UTC, fixed width, millisecond precision),
- through `Model::set_column`, which the derive implements for `String` fields and which the hand-written
  impls above implement explicitly.

That removes `chrono::Utc::now().timestamp()` from every write path, makes `updated_at` impossible to forget,
and makes `skip_updated_at` meaningful.

### Impact inventory

| Area | Change |
|---|---|
| Schema | `created_ts INTEGER`/`updated_ts INTEGER` → `created_at TEXT NOT NULL`/`updated_at TEXT NOT NULL` in `001_create_roles.sql`, `002_create_users.sql`, `003_create_sites.sql` (and `.down.sql`) |
| Migrations history | Editing applied migrations changes their checksum in `_sqlx_migrations`. **Pre-production:** delete dev DBs and regenerate; **or** add `004_iso_timestamps.sql` with `ALTER TABLE ... RENAME COLUMN` + `UPDATE ... strftime('%Y-%m-%dT%H:%M:%fZ', created_ts, 'unixepoch')` (+ `.down.sql`) to preserve dev data. Recommend rewriting 001–003 in place and adding a note, since tests always build fresh temp DBs |
| Seeds | `strftime('%s','now')` → `strftime('%Y-%m-%dT%H:%M:%fZ','now')` (2 files) |
| Models | `created_ts: i64`/`updated_ts: i64` → `created_at: String`/`updated_at: String` (3 structs) + `set_column` arms |
| Response DTOs | `created_ts`/`updated_ts` → `created_at`/`updated_at` (25 refs in `src/types/http/responses.rs`; `#[serde(rename_all = "camelCase")]` yields `createdAt`/`updatedAt`) |
| Password change | `ChangePasswordResult.updated_ts` → `updated_at` (`src/handlers/api/patch_auth_password.rs:37`) |
| REST contract | README JSON shapes (`README.md:110-112`) and the `updatedTs` row (`README.md:74`) |
| Frontend | `frontend/src/lib/api/types.ts:13-14,36` → `createdAt?: string`, `updatedAt?: string`. No component uses these fields today (type declarations only) |
| Tests | numeric assertions (`created_ts > 0`, `updated_ts >= ...`) become `!created_at.is_empty()` and string ordering. The 1-second sleeps required by `AGENTS.md` can be reduced to a few ms because ISO strings carry milliseconds — but the rule in `AGENTS.md` must be updated first |
| Dependencies | `chrono` can be dropped (only used in `src/queries/`, 8 occurrences) along with sqlx's `chrono` feature |
| Sorting | ISO-8601 UTC with fixed width sorts lexicographically = chronologically, so any future `ORDER BY created_at` works |

### Alternative: keep integer `_ts`

Zero schema/API churn, but timestamps stay fully manual in every write path, `skip_updated_at` is inert, and
`set_timestamps` silently does nothing — a class of bug the library would otherwise prevent. Only choose this
if the `createdTs` numeric contract is worth preserving; nothing in this repo currently depends on it (the
frontend doesn't render the values).

---

## Incompatibilities

### Design-level (must be decided)

| # | Item | Resolution |
|---|---|---|
| D1 | PK type (`Option<i64>`) | **Decided:** non-optional `id: i64`, `0` = new, enforced by the `average-record` contract (§Decision). No `require_id()`/flag/`Option` route |
| D2 | Timestamp columns | Adopt `created_at`/`updated_at` ISO strings (recommended) or keep manual integers |
| D3 | `UserWithRole` joins | See §Join reads |
| D4 | Partial updates | See S1 |
| D5 | Error type change | See S5 |

#### Join reads (`UserWithRole`)

`Query<M>` terminals can only map to a single model, and `SELECT users.*` + `roles.*` collides on `id`/`role_id`.
Options:

1. **Projection model** (recommended): a `UserWithRoleRow` with `#[model(table = "users")]`, persisted user
   columns, and `#[model(virtual)] role_name/role_permissions_json/...`; `select_clear().select("users.*")
   .select("r.name AS role_name")...`, `join("JOIN roles r ON ...", [])`, `order_by_raw("u.name", Asc)`, then
   `UserWithRole::from(row)`. Virtual fields must be `Option<T>` (the derive does `.ok().flatten()`).
   Write paths must never be used on this type.
2. **Hand-written `Model` for `UserWithRole`** with `from_row` doing exactly today's mapping (most faithful,
   slightly more code than 1; consistent with the hand-written style).
3. **Two queries**: `User` + `Role::find` per row → N+1 on `GET /users`; acceptable only with a batched
   `Role::query().where_in("id", ids)` (guard the empty case, which renders `IN ()`).

### Semantic differences (survivable, but must be decided)

| # | Difference | Impact |
|---|---|---|
| S1 | `save` on an existing record does a **full-row UPDATE** (`SET` every `COLUMNS` entry, PK included) | `PATCH` endpoints become read-modify-write: concurrent patches can lose updates (today each statement only touches provided columns). With automatic timestamps, an empty PATCH would also bump `updated_at` (today it is a no-op re-read). Mitigations: accept and document, or keep a raw-SQL partial-update escape hatch in the update services. |
| S2 | `save` opens **its own transaction** on a bare connection | Fine for the one-connection-per-request model; inside an existing transaction it would nest (SQLite has no nested txs). Multi-write flows must use `save_within(tx)`. |
| S3 | No bulk `UPDATE`/`DELETE` | `SetDefaultRoleQuery`'s bulk flip becomes N `save_within` calls (or a documented raw-SQL escape hatch). `DeleteRoleService`'s `COUNT(*)` becomes `User::query().where_eq("role_id", id)?.count(conn)`. |
| S4 | `destroy` ignores `rows_affected`; no `RowNotFound` | Not-found detection must be an explicit `find` first, so `RoleError::RoleNotFound` / `SiteError::SiteNotFound` / `UserError::UserNotFound` keep their 404 mapping. |
| S5 | Error type changes to `average_record::Error` | Every service error enum holds `sqlx::Error` today, and `ApiError::Database(sqlx::Error)`. Add `From<average_record::Error>` per domain error: `Validation(v)` → `ValidationError(msg)`, `Sqlite(e)` → `DatabaseError(e)`, `Record(msg)` → 500 (usually a programmer error, e.g. unknown column). Rewrite matches on `sqlx::Error::RowNotFound` (`src/services/role/delete_role.rs:26`) and on `Error::Database(db_err)` messages in tests. |
| S6 | `select()` appends to `*` | Joined reads must `select_clear()` first, or `SELECT *, users.*, ...` produces duplicate/ambiguous columns. |
| S7 | `where_in` with an empty list renders `IN ()` (invalid SQL) | Guard before calling (not used today; relevant if role batching is introduced). |
| S8 | Column validation is exact-match | `where_eq("u.id", ..)` is rejected; only `order_by` accepts qualified names. Joins/filters on aliases must use `where_raw` / `order_by_raw`, which validate `?` arity strictly. |
| S9 | `Serialize` generated by `#[derive(Model)]` serializes column names and ignores `#[redacted]` | Only applies when the derive is used. `#[redacted] password_hash` affects only `to_json(true)`/`persisted`/`changes`, never `serde_json::to_value(user)` — not a security boundary. |
| S10 | `Role` needs `Clone`/`Debug` retained | Add alongside; the derive does not provide them. |

### Tests, tooling, docs

| Area | Impact |
|---|---|
| Inline unit tests | 137 query-builder call lines inside `#[cfg(test)]` modules are deleted with the query objects; each query's behavior tests must be re-expressed against the model layer (or dropped as duplication once services cover them). Keep success/error coverage (`AGENTS.md` §Testing). |
| `test_utils` | `create_test_*` helpers call `CreateUserQuery`/`CreateRoleQuery`/`GetDefaultRoleQuery`; switch to models/`save`. Raw inserts in tests must produce ISO timestamps. |
| Integration tests | `tests/route_tests.rs`, `integration_tests.rs`, `database_integration_tests.rs`, `logging_tests.rs`, `session_custom_functions_test.rs` exercise the HTTP surface; affected only by the timestamp/DTO rename (and by `User` serialization if the derive is used). |
| Migrations tooling | Keep `sqlx::migrate!` + `_sqlx_migrations`. Do **not** adopt `average-record`'s `Migrator` (different filename convention `{version}_{name}.{up,down}.sql` and `schema_migrations` table; adopting it would re-run migrations on existing DBs). |
| Seeds/schema dump | Seeds rewritten for ISO timestamps; `seed` needs `AssertSqlSafe` under sqlx 0.9; regenerate `config/databases/main/schema.sql`. |
| `AGENTS.md` | Update the query-layer rule ("create a Query object in `src/queries/`" → use the model layer), the timestamp rule (seconds-since-epoch → ISO-8601 UTC strings, and the 1s-sleep requirement), and the project structure section. |
| `README.md` | JSON shapes and the `updatedTs` example. |
| REST surface | No route/status-code changes; the parameter shapes stay the same apart from the timestamp field names → **no endpoint-table rewrite needed** (the normal final phase is not applicable). |

---

## Remaining decisions and recommendation

**Already decided:** non-optional `id: i64` with `0` = new in `average-record` (§Decision), and all three models
derive-only. The alternatives below that explore `Option` ids, `require_id()`, or a sentinel flag are historical
(see the appendix).

| # | Decision | Recommendation |
|---|---|---|
| R1 | `Role.permissions` | Store `permissions_json: String` + `permissions()`/`set_permissions()` (§A); defer the upstream `json` attribute (§B) |
| R2 | Partial updates (`PATCH`) | Accept full-row `save` (read-modify-write) or keep a raw-SQL escape hatch — decide before Phase 4 |
| R3 | Join reads (`UserWithRole`) | Derived read-only projection model with `#[model(virtual)]` fields |
| R4 | Timestamps | Adopt `created_at`/`updated_at` ISO-8601 UTC strings, managed by the library |
| R5 | Migration history | Rewrite `001`–`003` in place (dev DBs recreated) and add `CHECK (id != 0)` while there |

**Done:** PK contract (`average-record` `0.2.0`), dependency relaxation (`0.3.0`, `sqlx = "0.9"`), Bun parity,
library pinning (`tag = "0.3.0"`).

**Recommendation:** R1–R5 as above, using the raw-SQL escape hatch only where semantics genuinely differ (partial
`PATCH`, `SetDefaultRole`'s bulk flip). Do not adopt `garde` validation, lifecycle hooks, change tracking, or
`#[redacted]` — the codebase already has explicit validators (`ValidateUserPasswordService`,
`ValidateSiteSlugService`, …) and a second validation path would duplicate behavior.

### Dependency decisions

| Dependency | Choice | Notes |
|---|---|---|
| `average-record` | **Required**, git-only. Pin `tag = "0.3.0"` (PK contract from `0.2.0`; relaxed deps in `0.3.0`). | Declares `sqlx = "0.9"`, so this repo can use `sqlx = "0.9"` and share one resolved 0.9.x. Builds from source; CI needs git access. Brings `garde`, `serde_json`, `thiserror`, `futures-core/util` transitively. |
| `sqlx` | Upgrade to `0.9` (caret) | Same 0.9.x range as `average-record`; do not pin an exact version and do not jump to 0.10 independently (second copy, incompatible types). Drop TLS features for SQLite-only builds; drop the `chrono` feature if `chrono` goes. |
| `chrono` | **Remove** (only used by `src/queries/`) | Timestamps come from the library. |
| `garde` | **Do not use** | Mandatory dep of `average-record`, but no annotations. |
| average-record migration CLI (`cli` feature) | **Do not use** | We keep `sqlx::migrate!` + `dps-backend-migrate`. |

---

## Implementation outline (application side, contingent on approval)

The library prerequisite (`average-record` `0.3.0`) is shipped, so Phase 2b below is complete. Remaining phases are
all in this repository.

Ordered per `AGENTS.md` (models/queries → services → handlers), each phase tested and green before the next.

### Phase 0 — Spikes (throwaway branch, no merge)

1. Add `average-record = { git = "https://github.com/dimensionalpocket/average-record", tag = "0.3.0", features = ["derive"] }` on top of the already-upgraded sqlx 0.9; declare `sqlx = "0.9"` here too, confirm it compiles, `cargo tree -d` shows a single `sqlx`, and the model shape matches the shipped trait (`primary_key_value() -> i64`, required `set_primary_key`).
2. Port **only** `Site` as a model (`id: i64`, `created_at`/`updated_at: String`) against the non-optional PK
   contract and prove the full round-trip: `Site { id: 0, .. }.save(conn)`, `Site::find`, query chaining, automatic
   timestamps, and `destroy`.
3. Prove the join projection for `UserWithRole` (one joined read, correct role columns, no `id` collision).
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

### Phase 2 — Timestamp migration (one cross-cutting commit)

- Rewrite migrations `001`–`003` (+ `.down.sql`) with `created_at`/`updated_at TEXT NOT NULL`; regenerate
  `schema.sql`; convert seeds to ISO strings; note that dev DBs must be recreated (or use a `004` migration).
- Add `CHECK (id != 0)` to the three tables in the same rewrite so the library's `0` = new contract is enforced by
  the schema, not by convention.
- Update the three model structs (fields only), the response DTOs (25 refs), `patch_auth_password.rs`,
  README, `frontend/src/lib/api/types.ts`, and all timestamp assertions in tests.
- Update the `AGENTS.md` timestamp rule and drop the 1-second-sleep requirement where it was only there to
  separate epoch seconds.
- Queries still raw SQL here, so they must emit ISO strings (temporary `chrono::Utc::now().to_rfc3339_opts`
  or SQLite `strftime`); `chrono` is removed in Phase 4 once the queries are gone.

### Phase 2b — `average-record` non-optional PK contract (DONE upstream, `0.2.0` + `0.3.0`)

No work remains here. Shipped in `0.2.0` (verified against the repository): `primary_key_value() -> i64`,
`is_new() == 0`, required `set_primary_key`, derive rejection of `Option` PKs, `find(0) == None`, `destroy()` on
an unsaved record errors, tracked-changes key is `i64`, Bun aligned via `isNewRecord`, README installs with
`tag = "0.3.0"`.

`0.3.0` relaxed dependency constraints: `sqlx = "0.9"` (caret) instead of `=0.9.0`, so this repo can depend on
`sqlx = "0.9"` and share a single resolved 0.9.x. Bun also moved to `^1.1.9`/`^1.4.1` (not relevant here).

Deferred upstream (not needed): `#[model(json = "...")]` (would require the `to_values -> Result` refactor;
recommendation R1 keeps `Role` on `permissions_json: String`).

### Phase 3 — Model layer (queries replaced first)

Sub-tasks, each fully tested before the next:

1. `Site`: `#[derive(Model)]` (`id: i64`, `created_at`/`updated_at: String`) + `ModelHooks`; replace the 5 site
   query objects; delete their files and `mod` entries.
2. `Role`: derive-only. `#[model(column = "permissions_json")] permissions_json: String` + accessors (§A), or
   `#[model(json = "permissions_json")] permissions: Vec<String>` if the upstream attribute lands later (§B).
   Replace the 8 role query objects, including `SetDefaultRole` (per-row `save_within` in one transaction).
3. `User`: `#[derive(Model)]` (`id: i64`, timestamps) + `ModelHooks`; replace the 10 user query objects, including
   the default-role fallback (moves into `CreateUserService`) and `DeleteUserByIdQuery` (find → destroy).
4. `UserWithRole`: derived read-only projection model with `#[model(virtual)]` role fields, for the three joined
   reads.

Service error mapping (`From<average_record::Error>`) and 404 propagation land here, as services become the
first consumers.

### Phase 4 — Services and handlers, then cleanup

- Rewrite the 38 production call sites in `src/services/**` and the four handlers
  (`get_users.rs`, `get_users_id.rs`, `get_sites_id.rs`, `patch_users_id.rs`).
- Move the two out-of-layer raw SQL checks into model queries (`DeleteRoleService` count,
  `UpdateSiteService` slug uniqueness via `where_raw("slug = ? AND id != ?", ..)`).
- Update `test_utils` helpers to build models; decide S1 explicitly (accept full-row updates or keep a
  partial-update escape hatch).
- Delete `src/queries/**`, remove `chrono`, update `AGENTS.md` (query-layer rules, project structure) and
  `README.md`.
- Full test pass, linter (`mise exec -- cargo clippy --allow-dirty --fix && mise exec -- cargo fmt`), manual
  smoke run (`run_local_server` + `dps-backend-migrate`).
- README REST endpoint table: **no route changes**, so no rewrite needed.

---

## Risk register

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| `sqlx` must resolve to one semver-compatible version shared with `average-record` | Low | High | `0.3.0` declares `sqlx = "0.9"`; depend on `sqlx = "0.9"` here and verify `cargo tree -d` shows a single entry (a 0.10 would be a second copy and break type interchange) |
| A dev or production DB already contains a row with `id = 0` | Low | High | Add `CHECK (id != 0)` to the migrations (§Phase 2), document the contract, and never insert explicit ids |
| `permissions_json` + accessors touch ~68 call sites | Medium | Low | Mechanical rename; do it per-model in Phase 3 with tests |
| Library is young (0.3.0, active commits) — API may churn | High | Medium | Confine usage to `src/models/**`; contribute needed features upstream while the surface is small |
| Full-row updates change `PATCH` semantics / cause lost updates | High | Medium | Decide in Phase 4; keep raw-SQL partial update if needed; regression tests |
| Timestamp migration breaks a cached dev DB / checksum mismatch | High | Low | Recreate dev DBs; or ship `004` instead of editing 001–003 |
| Numeric → ISO timestamp slips through to an API consumer | Low | Medium | Grep DTOs/README/frontend types in Phase 2; integration test asserts the JSON shape |
| `Record(String)`/`Validation` errors leak as 500s | Low | Medium | Map `Validation` → 400 per domain error; log `Record` as programmer error |
| Case-insensitive login breaks (relies on redundant `COLLATE NOCASE`) | Low | High | Test that `where_eq("name", "TestUser")` finds `testuser` via the column collation |
| Test churn balloons | Medium | Medium | Phase 3 per-model; delete query-object tests with their code; keep coverage at service level |

---

## Open questions (confirm before implementation)

1. **Timestamps** (R4): adopt `created_at`/`updated_at` ISO-8601 strings (recommended) or keep integer `_ts`?
2. **Migration history** (R5): rewrite `001`–`003` in place (dev DBs recreated) or add a `004` conversion migration?
3. **Partial updates** (R2): accept full-row `save` semantics for `PATCH`, or keep raw-SQL partial updates?
4. **Join reads** (R3): derived projection model, hand-written join model, or two queries for `UserWithRole`?
5. **`Role.permissions`** (R1): `permissions_json: String` + accessors (recommended, ~68 edits) or the upstream
   `#[model(json = "...")]` attribute (zero app churn, needs the `to_values` fallibility refactor)?
6. **Library extras**: confirm we ignore `garde`, hooks, change tracking, `#[redacted]`, and the migration CLI.
