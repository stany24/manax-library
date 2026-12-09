use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TagDto {
    pub id: i64,
    pub name: String,
    /// The color as 0xAARRGGBB read as a signed 32-bit integer, so opaque colors are negative.
    pub color_argb: i32,
    pub age_rating_id: Option<i64>,
    #[serde(default)]
    pub serie_ids: Vec<i64>,
}
