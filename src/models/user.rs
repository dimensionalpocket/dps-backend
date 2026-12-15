use super::role::Role;
use average_record::{Model, ModelHooks};
use serde::Deserialize;

#[derive(Debug, Model, Deserialize)]
#[model(table = "users", timestamps = "epoch_millis")]
pub struct User {
  pub id: i64,
  pub uuid: String,
  pub created_ts: i64,
  pub updated_ts: i64,
  pub name: String,
  pub role_id: i64,
  pub password_hash: String,
  pub metadata_json: Option<String>,

  #[model(belongs_to)]
  pub role: Option<Role>,
}

impl ModelHooks for User {}
