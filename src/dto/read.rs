use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadDto {
    pub chapter_id: i64,
    /// The last page reached, from 0: the chapter is finished at its number of pages minus 1.
    pub page: u32,
    /// When it was reached.
    #[serde(with = "super::date")]
    pub date: DateTime<Utc>,
    pub user_id: i64,
}
