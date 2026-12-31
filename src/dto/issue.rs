use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize_repr, Deserialize_repr)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[repr(i32)]
pub enum IssueChapterAutomaticType {
    ImageTooSmall = 0,
}

/// 0 is retired (a poster that could not be opened): never reuse it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize_repr, Deserialize_repr)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[repr(i32)]
pub enum IssueSerieAutomaticType {
    PosterMissing = 1,
    PosterTooSmall = 2,
    MissingChapter = 3,
    DescriptionTooShort = 4,
    DescriptionTooLong = 5,
}

impl TryFrom<i32> for IssueChapterAutomaticType {
    type Error = i32;

    /// The wire number; the unknown one is given back.
    fn try_from(number: i32) -> Result<Self, i32> {
        match number {
            0 => Ok(Self::ImageTooSmall),
            _ => Err(number),
        }
    }
}

impl TryFrom<i32> for IssueSerieAutomaticType {
    type Error = i32;

    /// The wire number; the unknown one is given back.
    fn try_from(number: i32) -> Result<Self, i32> {
        match number {
            1 => Ok(Self::PosterMissing),
            2 => Ok(Self::PosterTooSmall),
            3 => Ok(Self::MissingChapter),
            4 => Ok(Self::DescriptionTooShort),
            5 => Ok(Self::DescriptionTooLong),
            _ => Err(number),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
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
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct IssueChapterAutomaticDto {
    #[serde(with = "super::date")]
    pub created_at: DateTime<Utc>,
    pub chapter_id: i64,
    pub problem: IssueChapterAutomaticType,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct IssueSerieAutomaticDto {
    #[serde(with = "super::date")]
    pub created_at: DateTime<Utc>,
    pub serie_id: i64,
    pub problem: IssueSerieAutomaticType,
    /// The chapters a `MissingChapter` is about, in order; empty for another problem, or from an older server.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing_chapters: Vec<ChapterRangeDto>,
}

/// Numbers of chapters that follow each other, both ends included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct ChapterRangeDto {
    pub first: u32,
    pub last: u32,
}

/// A kind of problem users can report, seeded by the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct IssueReportedTypeDto {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct IssueChapterReportedCreateDto {
    pub chapter_id: i64,
    pub problem_id: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct IssueSerieReportedCreateDto {
    pub serie_id: i64,
    pub problem_id: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_issues_use_the_c_sharp_json() {
        let json = r#"{"createdAt":"2026-01-02T03:04:05Z","chapterId":9,"problem":0}"#;
        let issue: IssueChapterAutomaticDto = serde_json::from_str(json).unwrap();
        assert_eq!(issue.problem, IssueChapterAutomaticType::ImageTooSmall);
        let json = r#"{"createdAt":"2026-01-02T03:04:05Z","serieId":7,"problem":5}"#;
        let issue: IssueSerieAutomaticDto = serde_json::from_str(json).unwrap();
        assert_eq!(issue.problem, IssueSerieAutomaticType::DescriptionTooLong);
        assert_eq!(issue.serie_id, 7);
    }

    #[test]
    fn missing_chapters_are_ranges_left_out_when_there_are_none() {
        let json = r#"{"createdAt":"2026-01-02T03:04:05Z","serieId":7,"problem":3}"#;
        let mut issue: IssueSerieAutomaticDto = serde_json::from_str(json).unwrap();
        assert!(issue.missing_chapters.is_empty());
        assert!(!serde_json::to_string(&issue).unwrap().contains("missingChapters"));
        issue.missing_chapters = vec![ChapterRangeDto { first: 7, last: 9 }];
        let json = serde_json::to_value(&issue).unwrap();
        assert_eq!(json["missingChapters"], serde_json::json!([{"first": 7, "last": 9}]));
        assert_eq!(serde_json::from_value::<IssueSerieAutomaticDto>(json).unwrap(), issue);
    }

    #[test]
    fn problems_are_read_from_their_number() {
        assert_eq!(
            IssueSerieAutomaticType::try_from(3),
            Ok(IssueSerieAutomaticType::MissingChapter)
        );
        assert_eq!(IssueSerieAutomaticType::try_from(0), Err(0), "retired");
        assert_eq!(IssueSerieAutomaticType::try_from(6), Err(6));
        assert_eq!(
            IssueChapterAutomaticType::try_from(0),
            Ok(IssueChapterAutomaticType::ImageTooSmall)
        );
        assert_eq!(IssueChapterAutomaticType::try_from(1), Err(1));
    }

    #[test]
    fn creates_are_camel_case() {
        let json = serde_json::to_string(&IssueChapterReportedCreateDto {
            chapter_id: 1,
            problem_id: 2,
        })
        .unwrap();
        assert_eq!(json, r#"{"chapterId":1,"problemId":2}"#);
        let json = serde_json::to_string(&IssueSerieReportedCreateDto {
            serie_id: 1,
            problem_id: 2,
        })
        .unwrap();
        assert_eq!(json, r#"{"serieId":1,"problemId":2}"#);
    }
}
