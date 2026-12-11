use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct LibraryDto {
    pub id: i64,
    pub name: String,
    #[serde(with = "super::date")]
    pub creation: DateTime<Utc>,
    pub age_rating_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct LibraryCreateDto {
    /// Not blank, and no other library's.
    pub name: String,
    /// An unknown age rating leaves the library unrated.
    pub age_rating_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct LibraryUpdateDto {
    /// Not blank, and no other library's.
    pub name: String,
    /// An unknown age rating leaves the library unrated.
    pub age_rating_id: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_reads_the_csharp_json() {
        let create: LibraryCreateDto = serde_json::from_str(r#"{"name":"Manga","ageRatingId":3}"#).unwrap();
        assert_eq!(create.name, "Manga");
        assert_eq!(create.age_rating_id, Some(3));
        let update: LibraryUpdateDto = serde_json::from_str(r#"{"name":"Manga"}"#).unwrap();
        assert_eq!(update.age_rating_id, None);
        assert_eq!(
            serde_json::to_string(&update).unwrap(),
            r#"{"name":"Manga","ageRatingId":null}"#
        );
    }
}
