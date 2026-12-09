use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeDto {
    pub id: i64,
    pub serie_id: i64,
    /// The number of the first chapter of the volume, included.
    pub start_index: u32,
    /// The number of the last chapter of the volume, included. The volumes of a serie never overlap.
    pub end_index: u32,
    pub title: String,
}
