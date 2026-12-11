use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct TagDto {
    pub id: i64,
    pub name: String,
    /// The color as 0xAARRGGBB read as a signed 32-bit integer, so opaque colors are negative.
    pub color_argb: i32,
    pub age_rating_id: Option<i64>,
    /// The series the reader may see.
    #[serde(default)]
    pub serie_ids: Vec<i64>,
}

/// A new tag is unrated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct TagCreateDto {
    /// Not blank, and no other tag's.
    pub name: String,
    /// The color as 0xAARRGGBB read as a signed 32-bit integer, so opaque colors are negative.
    pub color_argb: i32,
}

impl TagCreateDto {
    pub fn is_valid(&self) -> bool {
        !self.name.trim().is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct TagUpdateDto {
    /// Sent as in C#; the id of the path is the one updated.
    #[serde(default)]
    pub id: i64,
    /// Not blank, and no other tag's.
    pub name: String,
    /// The color as 0xAARRGGBB read as a signed 32-bit integer, so opaque colors are negative.
    pub color_argb: i32,
    /// None, or an unknown id, for no age rating. A new rating rerates the series of the tag.
    #[serde(default)]
    pub age_rating_id: Option<i64>,
}

impl TagUpdateDto {
    pub fn is_valid(&self) -> bool {
        !self.name.trim().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_the_csharp_json() {
        let create: TagCreateDto = serde_json::from_str(r#"{"name":"Action","colorArgb":-65536}"#).unwrap();
        assert_eq!(create.color_argb, -65536);
        assert!(create.is_valid());
        let update: TagUpdateDto = serde_json::from_str(r#"{"id":4,"name":" ","colorArgb":0}"#).unwrap();
        assert_eq!(update.age_rating_id, None);
        assert!(!update.is_valid());
        assert_eq!(
            serde_json::to_string(&update).unwrap(),
            r#"{"id":4,"name":" ","colorArgb":0,"ageRatingId":null}"#
        );
    }
}
