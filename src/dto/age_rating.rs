use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgeRatingDto {
    pub id: i64,
    pub name: String,
    /// At least 0, higher for older audiences: a user sees the series rated at most the value of their own age rating.
    pub value: i32,
}
