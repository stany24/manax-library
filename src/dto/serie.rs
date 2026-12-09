use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize_repr, Deserialize_repr)]
#[repr(i32)]
pub enum Status {
    Ongoing = 0,
    Completed = 1,
    Hiatus = 2,
    Cancelled = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize_repr, Deserialize_repr)]
#[repr(i32)]
pub enum SerieRelationType {
    Prequel = 0,
    Sequel = 1,
    SideStory = 2,
    MainStory = 3,
    SpinOff = 4,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriePersonDto {
    pub person_id: i64,
    pub person_role_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlternativeTitleDto {
    pub id: i64,
    pub name: String,
    pub language: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SerieRelationDto {
    pub related_serie_id: i64,
    pub relation_type: SerieRelationType,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SerieDto {
    pub id: i64,
    #[serde(default)]
    pub persons: Vec<SeriePersonDto>,
    #[serde(default)]
    pub tag_ids: Vec<i64>,
    pub library_id: Option<i64>,
    pub title: String,
    pub description: String,
    pub status: Status,
    #[serde(with = "super::date")]
    pub creation: DateTime<Utc>,
    #[serde(with = "super::date")]
    pub last_modification: DateTime<Utc>,
    /// None when unrated. Unless `is_age_rating_manual`, the highest rating of its tags and library.
    pub age_rating_id: Option<i64>,
    pub is_age_rating_manual: bool,
    #[serde(default)]
    pub alternative_titles: Vec<AlternativeTitleDto>,
    #[serde(default)]
    pub relations: Vec<SerieRelationDto>,
    #[serde(default)]
    pub similar_serie_ids: Vec<i64>,
    pub chapter_count: i32,
}
