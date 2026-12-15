use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::chapter::ChapterDto;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct ReadDto {
    pub chapter_id: i64,
    /// The last page reached, from 0: the chapter is finished at its number of pages minus 1.
    pub page: u32,
    /// When it was reached.
    #[serde(with = "super::date")]
    pub date: DateTime<Utc>,
    pub user_id: i64,
}

/// How far the signed-in user read a chapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct ReadCreateDto {
    pub chapter_id: i64,
    /// The page reached, from 0; past the last page is read as the last page.
    pub page: u32,
    /// When the chapter was read, for a read made elsewhere (a migration); `None` (or a later date) is now.
    #[serde(with = "super::date::option", default)]
    pub date: Option<DateTime<Utc>>,
}

/// A serie the user is reading, with the chapter to go on with.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct ContinueReadingDto {
    pub chapter: ChapterDto,
    /// How far the user got in `chapter`, `None` when it was never opened.
    pub read: Option<ReadDto>,
}

/// How far the signed-in user is in a serie they started: its chapters, and how many of them they finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SerieProgressDto {
    pub serie_id: i64,
    pub chapters: u32,
    pub finished: u32,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn serie_progress_matches_the_json() {
        let progress = SerieProgressDto {
            serie_id: 4,
            chapters: 12,
            finished: 9,
        };
        assert_eq!(
            serde_json::to_value(progress).unwrap(),
            json!({"serieId": 4, "chapters": 12, "finished": 9})
        );
    }

    #[test]
    fn read_create_matches_the_json() {
        let read: ReadCreateDto = serde_json::from_value(json!({"chapterId": 3, "page": 7})).unwrap();
        assert_eq!(read.date, None);
        let read: ReadCreateDto =
            serde_json::from_value(json!({"chapterId": 3, "page": 7, "date": "2026-12-09T10:20:30"})).unwrap();
        assert_eq!(
            serde_json::to_value(&read).unwrap(),
            json!({"chapterId": 3, "page": 7, "date": "2026-12-09T10:20:30Z"})
        );
    }
}
