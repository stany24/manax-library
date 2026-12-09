use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize_repr, Deserialize_repr)]
#[repr(i32)]
pub enum IssueChapterAutomaticType {
    ImageTooSmall = 0,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize_repr, Deserialize_repr)]
#[repr(i32)]
pub enum IssueSerieAutomaticType {
    PosterCouldNotOpen = 0,
    PosterMissing = 1,
    PosterTooSmall = 2,
    MissingChapter = 3,
    DescriptionTooShort = 4,
    DescriptionTooLong = 5,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueChapterReportedDto {
    pub id: i64,
    #[serde(with = "super::date")]
    pub created_at: DateTime<Utc>,
    /// None when the user who reported it was deleted.
    pub user_id: Option<i64>,
    pub chapter_id: i64,
    pub problem_id: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueSerieReportedDto {
    pub id: i64,
    #[serde(with = "super::date")]
    pub created_at: DateTime<Utc>,
    /// None when the user who reported it was deleted.
    pub user_id: Option<i64>,
    pub serie_id: i64,
    pub problem_id: i64,
}
