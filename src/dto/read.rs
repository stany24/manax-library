use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::chapter::ChapterDto;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct ReadDto {
    pub chapter_id: i64,
    /// The last page reached, from 0; [`is_finished`] tells whether it finishes the chapter.
    pub page: u32,
    /// When it was reached.
    #[serde(with = "super::date")]
    pub date: DateTime<Utc>,
    pub user_id: i64,
}

impl ReadDto {
    /// Whether this read finishes its chapter of `number_of_pages` pages ([`is_finished`]).
    pub fn finishes(&self, number_of_pages: u32) -> bool {
        is_finished(self.page, number_of_pages)
    }
}

/// The last page of a chapter, from 0. The reader records the page shown at the top, 0-based, so this is how a
/// finished chapter looks.
pub fn last_page(number_of_pages: u32) -> u32 {
    number_of_pages.saturating_sub(1)
}

/// Whether reaching `page` (from 0) finishes a chapter of `number_of_pages` pages; any page finishes an empty one.
pub fn is_finished(page: u32, number_of_pages: u32) -> bool {
    page >= last_page(number_of_pages)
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
    /// Seconds spent reading since the last report, added to the history.
    #[serde(default)]
    pub seconds: u32,
    /// The chapter was marked or imported, not read: the history is left alone.
    #[serde(default)]
    pub mark: bool,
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
    fn finished_from_the_last_page() {
        assert_eq!(last_page(0), 0);
        assert!(is_finished(0, 0));
        assert!(is_finished(5, 0));
        assert!(is_finished(0, 1));
        assert!(!is_finished(8, 10));
        assert!(is_finished(9, 10));
        assert!(is_finished(12, 10));

        let read = ReadDto {
            chapter_id: 3,
            page: 9,
            date: DateTime::UNIX_EPOCH,
            user_id: 1,
        };
        assert!(read.finishes(10));
        assert!(!read.finishes(11));
    }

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
        assert_eq!((read.date, read.seconds, read.mark), (None, 0, false));
        let read: ReadCreateDto = serde_json::from_value(
            json!({"chapterId": 3, "page": 7, "date": "2026-12-09T10:20:30", "seconds": 90, "mark": true}),
        )
        .unwrap();
        assert_eq!(
            serde_json::to_value(&read).unwrap(),
            json!({"chapterId": 3, "page": 7, "date": "2026-12-09T10:20:30Z", "seconds": 90, "mark": true})
        );
    }
}
