use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RankDto {
    pub id: i64,
    /// The place of the rank on the scale: the ranks are ordered by it.
    pub value: i32,
    pub name: String,
}
