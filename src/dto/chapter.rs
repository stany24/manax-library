use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct ChapterDto {
    pub id: i64,
    pub serie_id: i64,
    /// The number of the chapter in its serie, unique in it.
    pub number: u32,
    pub title: Option<String>,
    pub number_of_pages: u32,
    #[serde(with = "super::date")]
    pub creation: DateTime<Utc>,
    #[serde(with = "super::date")]
    pub last_modification: DateTime<Utc>,
}

/// The fields of an upload's form, next to the cbz (zip of the pages) sent as `file`.
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct NewChapterDto {
    /// The number of the chapter in its serie, unique in it.
    pub number: u32,
    pub serie_id: i64,
    pub title: Option<String>,
    /// The dates of a chapter that existed elsewhere (a migration); none, or a later one, is when the server stores
    /// it. A replacement keeps its creation date unless one is given.
    pub creation: Option<DateTime<Utc>>,
    pub last_modification: Option<DateTime<Utc>>,
}

/// The size of a page image in pixels; 0 when the server could not read it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct PageSizeDto {
    pub width: u32,
    pub height: u32,
}

/// An upload the server accepted but could not turn into a chapter, told to its uploader only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct ChapterUploadFailedDto {
    pub serie_id: i64,
    pub serie_title: String,
    pub number: u32,
}
