use chrono::{DateTime, SecondsFormat, Utc};

use crate::dto::history::HistoryEntryDto;

use super::{ApiError, ManaxApi};

impl ManaxApi {
    /// The reading history of the signed-in user, one entry per serie, last read first; the server takes `count` from
    /// 1 to 100. `before` is the date of the last entry already held, for the entries older than it.
    pub async fn history(&self, count: u32, before: Option<DateTime<Utc>>) -> Result<Vec<HistoryEntryDto>, ApiError> {
        let before = before.map_or_else(String::new, |date| {
            // `Z` rather than `+00:00`: a `+` in a query reads as a space.
            format!("&before={}", date.to_rfc3339_opts(SecondsFormat::AutoSi, true))
        });
        self.get_json(&format!("api/me/history?count={count}{before}")).await
    }

    /// Takes a serie out of the history. The time spent on it still counts in the statistics.
    pub async fn remove_from_history(&self, serie_id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/me/history/{serie_id}")).await
    }

    pub async fn clear_history(&self) -> Result<(), ApiError> {
        self.delete_unit("api/me/history").await
    }
}
