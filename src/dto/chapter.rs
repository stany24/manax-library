use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct ChapterDto {
    /// Unique among all chapters, special ones included: theirs start at [`FIRST_SPECIAL_ID`].
    pub id: i64,
    pub serie_id: i64,
    /// The number of the chapter in its serie, unique in it. `None` for a special chapter, which has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    /// Where a special chapter stands in its serie; `None` for a numbered one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub special: Option<SpecialPlaceDto>,
    /// Always there for a special chapter.
    pub title: Option<String>,
    pub number_of_pages: u32,
    #[serde(with = "super::date")]
    pub creation: DateTime<Utc>,
    #[serde(with = "super::date")]
    pub last_modification: DateTime<Utc>,
}

/// The ids of special chapters start here, those of numbered chapters stay below, so an id alone names a chapter of
/// either kind. Low enough for a 32-bit integer.
pub const FIRST_SPECIAL_ID: i64 = 1 << 30;

/// Whether this is the id of a special chapter.
pub fn is_special(id: i64) -> bool {
    id >= FIRST_SPECIAL_ID
}

/// Where a special chapter stands among the chapters of its serie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SpecialPlaceDto {
    /// The number of the chapter it comes after, which the serie may not have; `None` before the first chapter.
    pub after: Option<u32>,
    /// Its order among the special chapters of the same place.
    pub position: u32,
}

/// The place of a chapter in its serie, ordered as the chapters are read: the special chapters before the first one,
/// then each number followed by its special chapters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChapterPlace {
    number: Option<u32>,
    position: Option<u32>,
}

impl ChapterPlace {
    pub fn numbered(number: u32) -> Self {
        Self {
            number: Some(number),
            position: None,
        }
    }

    pub fn special(place: SpecialPlaceDto) -> Self {
        Self {
            number: place.after,
            position: Some(place.position),
        }
    }

    /// The number that tells the volume of each chapter, `places` being in order: its own, the one it comes after, or
    /// for one before the first chapter the number of that one.
    pub fn volume_numbers(places: &[Self]) -> Vec<u32> {
        let first = places.iter().find_map(|place| place.number).unwrap_or(0);
        places.iter().map(|place| place.number.unwrap_or(first)).collect()
    }
}

impl ChapterDto {
    pub fn place(&self) -> ChapterPlace {
        match self.special {
            Some(place) => ChapterPlace::special(place),
            None => ChapterPlace {
                number: self.number,
                position: None,
            },
        }
    }
}

/// The fields of a special chapter's form, next to the cbz (zip of the pages) sent as `file`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct NewSpecialChapterDto {
    pub serie_id: i64,
    /// The number of the chapter it comes after, `None` before the first; it goes after the special chapters there.
    pub after: Option<u32>,
    /// Not blank: it stands for the number.
    pub title: String,
    /// The dates of a chapter that existed elsewhere, as in [`NewChapterDto`].
    pub creation: Option<DateTime<Utc>>,
    pub last_modification: Option<DateTime<Utc>>,
}

/// The title and place a special chapter takes, its file left as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SpecialChapterUpdateDto {
    /// Not blank: it stands for the number.
    pub title: String,
    /// The number of the chapter it comes after, `None` before the first. A special chapter that moves goes after those
    /// already there.
    pub after: Option<u32>,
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn special(after: Option<u32>, position: u32) -> ChapterPlace {
        ChapterPlace::special(SpecialPlaceDto { after, position })
    }

    #[test]
    fn a_special_chapter_comes_after_its_number_and_before_the_next() {
        let ordered = [
            special(None, 0),
            special(None, 1),
            ChapterPlace::numbered(0),
            ChapterPlace::numbered(12),
            special(Some(12), 0),
            special(Some(12), 1),
            ChapterPlace::numbered(13),
        ];
        assert!(ordered.is_sorted());
    }

    #[test]
    fn a_special_chapter_is_in_the_volume_of_the_chapter_beside_it() {
        let places = [
            special(None, 0),
            ChapterPlace::numbered(1),
            special(Some(1), 0),
            ChapterPlace::numbered(2),
        ];
        assert_eq!(ChapterPlace::volume_numbers(&places), [1, 1, 1, 2]);
        assert_eq!(ChapterPlace::volume_numbers(&places[..1]), [0]);
    }

    #[test]
    fn a_chapter_is_numbered_or_special() {
        let numbered = json!({
            "id": 3, "serieId": 4, "number": 5, "title": null, "numberOfPages": 20,
            "creation": "2026-12-09T10:20:30Z", "lastModification": "2026-12-09T10:20:30Z"
        });
        let special = json!({
            "id": FIRST_SPECIAL_ID, "serieId": 4, "special": {"after": 5, "position": 0}, "title": "Bonus",
            "numberOfPages": 4, "creation": "2026-12-09T10:20:30Z", "lastModification": "2026-12-09T10:20:30Z"
        });
        for json in [&numbered, &special] {
            let chapter: ChapterDto = serde_json::from_value(json.clone()).unwrap();
            assert_eq!(chapter.special.is_some(), is_special(chapter.id));
            assert_eq!(&serde_json::to_value(chapter).unwrap(), json);
        }
    }

    #[test]
    fn special_ids_fit_a_32_bit_integer() {
        assert!(i32::try_from(FIRST_SPECIAL_ID).is_ok());
        assert!(!is_special(FIRST_SPECIAL_ID - 1));
    }
}
