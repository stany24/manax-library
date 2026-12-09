use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryDto {
    pub id: i64,
    pub name: String,
    #[serde(with = "super::date")]
    pub creation: DateTime<Utc>,
    pub age_rating_id: Option<i64>,
}
