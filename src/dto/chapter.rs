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

/// A serie in the order of the chapter it got last (`api/series/latest-chapters`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct LatestChapterDto {
    pub serie_id: i64,
    /// The number of its chapter added last; of chapters added together, the furthest.
    pub number: u32,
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

/// The most chapters whose titles change in one request: each sends an event to every client, and a client with too many
/// waiting is disconnected.
pub const MAX_CHAPTER_TITLES: usize = 100;

/// The title a chapter takes, its file left as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct ChapterTitleDto {
    pub id: i64,
    /// `None` or blank for no title.
    pub title: Option<String>,
}

/// The size of a page image in pixels; 0 when the server could not read it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct PageSizeDto {
    pub width: u32,
    pub height: u32,
}
