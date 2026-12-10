use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// A folder on the server's disks where series are stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavePointDto {
    pub id: i64,
    pub path: String,
    #[serde(with = "super::date")]
    pub creation: DateTime<Utc>,
}

/// A new save point: an absolute path to an existing folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavePointCreateDto {
    pub path: String,
}

/// How far the deletion of a save point went: its series are moved to the other save points first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavePointDeletionDto {
    pub save_point_id: i64,
    pub path: String,
    pub moved_series: i32,
    pub total_series: i32,
}
