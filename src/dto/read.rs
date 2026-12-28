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

/// The page a chapter opens on, from 0: where the user stopped (`read`, the page reached). One never opened, or
/// finished, starts over.
pub fn start_page(read: Option<u32>, number_of_pages: u32) -> u32 {
    read.filter(|page| !is_finished(*page, number_of_pages)).unwrap_or(0)
}

/// One chapter of a serie as [`reading_position`] sees it: its size and the user's read of it, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChapterProgress {
    pub chapter_id: i64,
    pub number_of_pages: u32,
    /// The page reached (from 0) and when, `None` when the chapter was never opened.
    pub read: Option<(u32, DateTime<Utc>)>,
}

impl ChapterProgress {
    fn finished(&self) -> bool {
        self.read
            .is_some_and(|(page, _)| is_finished(page, self.number_of_pages))
    }
}

/// Where a user is in a serie, by chapter id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadingPosition {
    /// The chapter read last (ties go to the furthest), `None` when the serie was never started.
    pub last_read: Option<i64>,
    /// The chapter to continue with, `None` when every chapter is finished.
    pub next: Option<i64>,
}

/// The one rule for where a user is in a serie. `chapters` are the serie's, in the order of their
/// [place](super::chapter::ChapterPlace): a special chapter is continued with like any other.
///
/// The chapter to continue with is the one read last when it is not finished, else the first unfinished one after
/// it, else the first unfinished one before it. A serie never started continues with its first chapter.
pub fn reading_position(chapters: &[ChapterProgress]) -> ReadingPosition {
    let last = chapters
        .iter()
        .enumerate()
        .filter_map(|(index, chapter)| Some((chapter.read?.1, index)))
        .max()
        .map(|(_, index)| index);
    let (before, from) = chapters.split_at(last.unwrap_or(0));
    ReadingPosition {
        last_read: last.map(|index| chapters[index].chapter_id),
        next: from
            .iter()
            .chain(before)
            .find(|chapter| !chapter.finished())
            .map(|chapter| chapter.chapter_id),
    }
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
    fn a_chapter_opens_where_the_user_stopped() {
        assert_eq!(start_page(None, 10), 0);
        assert_eq!(start_page(Some(4), 10), 4);
        assert_eq!(start_page(Some(9), 10), 0, "finished");
        assert_eq!(start_page(Some(40), 10), 0, "past the end");
        assert_eq!(start_page(Some(0), 0), 0);
    }

    #[test]
    fn reading_position_table() {
        let day = |day: i64| DateTime::UNIX_EPOCH + chrono::Duration::days(day);
        // Chapter ids 1.. by number; each entry: (pages, read as (page, day)).
        type Serie = &'static [(u32, Option<(u32, i64)>)];
        let cases: &[(&str, Serie, Option<i64>, Option<i64>)] = &[
            ("no chapter", &[], None, None),
            ("never started", &[(10, None), (10, None)], None, Some(1)),
            (
                "last read unfinished",
                &[(10, Some((9, 1))), (10, Some((4, 2))), (10, None)],
                Some(2),
                Some(2),
            ),
            (
                "last read finished, later ones left",
                &[(10, Some((9, 1))), (10, Some((9, 2))), (10, None)],
                Some(2),
                Some(3),
            ),
            (
                "finished, only earlier ones left",
                &[(10, Some((3, 1))), (10, None), (10, Some((9, 2)))],
                Some(3),
                Some(1),
            ),
            (
                "finished, later finished, earlier left",
                &[(10, None), (10, Some((9, 2))), (10, Some((9, 1)))],
                Some(2),
                Some(1),
            ),
            ("all finished", &[(10, Some((9, 1))), (10, Some((9, 2)))], Some(2), None),
            (
                "date tie goes to the higher number",
                &[(10, Some((2, 1))), (10, Some((2, 1)))],
                Some(2),
                Some(2),
            ),
            (
                "empty chapter read is finished",
                &[(0, Some((0, 1))), (10, None)],
                Some(1),
                Some(2),
            ),
            (
                "empty chapter unread is not",
                &[(10, Some((9, 1))), (0, None)],
                Some(1),
                Some(2),
            ),
        ];
        for &(name, serie, last_read, next) in cases {
            let chapters: Vec<ChapterProgress> = serie
                .iter()
                .zip(1..)
                .map(|(&(number_of_pages, read), chapter_id)| ChapterProgress {
                    chapter_id,
                    number_of_pages,
                    read: read.map(|(page, date)| (page, day(date))),
                })
                .collect();
            assert_eq!(
                reading_position(&chapters),
                ReadingPosition { last_read, next },
                "{name}"
            );
        }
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
