use tracing::instrument;

/// `GET /health`
#[instrument]
pub async fn get_health() -> &'static str {
  "OK"
}
