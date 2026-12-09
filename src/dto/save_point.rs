use serde::{Deserialize, Serialize};

/// How far the deletion of a save point went: its series are moved to the other save points first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavePointDeletionDto {
    pub save_point_id: i64,
    pub path: String,
    pub moved_series: i32,
    pub total_series: i32,
}
