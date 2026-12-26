//! One action on many series at once. Each batch route answers the series it could not change; the others are done.
//! A target that does not exist (category, rank, library, tag, age rating) refuses the whole request, and so does an
//! empty list or one over the route's maximum (`InvalidRequest`).

use serde::{Deserialize, Serialize};

use super::serie::Status;
use crate::ErrorCode;

/// The most series one batch request takes.
pub const MAX_BATCH_SERIES: usize = 100;

/// The most series one batch deletion takes: each one waits for its folder and removes its files.
pub const MAX_BATCH_DELETE: usize = 10;

/// A serie the batch did not change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct BatchFailureDto {
    pub serie_id: i64,
    /// `SerieDoesNotExist` for one unknown or hidden from the caller.
    #[cfg_attr(feature = "openapi", schema(value_type = i32))]
    pub code: ErrorCode,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct BatchResultDto {
    pub failed: Vec<BatchFailureDto>,
}

/// Marks every chapter of the series as read, or as unread, for the signed-in user. The history is left alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SeriesReadDto {
    pub serie_ids: Vec<i64>,
    pub read: bool,
}

/// The library the series move to; no library with `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct LibraryChangeDto {
    pub library_id: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub enum AgeRatingChange {
    /// The highest rating of the tags and library of each serie.
    Automatic,
    /// Rated by hand, as unrated.
    Unrated,
    /// Rated by hand with this rating.
    Rating(i64),
}

/// Changes the same fields of many series; a field left out stays as it is in each.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct SeriesEditDto {
    pub serie_ids: Vec<i64>,
    pub status: Option<Status>,
    pub library: Option<LibraryChangeDto>,
    pub age_rating: Option<AgeRatingChange>,
    pub add_tag_ids: Vec<i64>,
    pub remove_tag_ids: Vec<i64>,
}

impl SeriesEditDto {
    /// Valid when it changes something, and no tag is both added and removed.
    pub fn is_valid(&self) -> bool {
        let changes = self.status.is_some()
            || self.library.is_some()
            || self.age_rating.is_some()
            || !self.add_tag_ids.is_empty()
            || !self.remove_tag_ids.is_empty();
        changes && !self.add_tag_ids.iter().any(|tag| self.remove_tag_ids.contains(tag))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SeriesDeleteDto {
    pub serie_ids: Vec<i64>,
}

/// Puts the series in some of the user's categories and takes them out of others; the rest stay as they are.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct SeriesCategoriesDto {
    pub serie_ids: Vec<i64>,
    pub add_category_ids: Vec<i64>,
    pub remove_category_ids: Vec<i64>,
}

/// Gives the series the signed-in user's rank, or drops theirs with `None`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SeriesRankDto {
    pub serie_ids: Vec<i64>,
    pub rank_id: Option<i64>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_edit_reads_the_json() {
        let edit: SeriesEditDto = serde_json::from_value(json!({
            "serieIds": [1, 2], "library": {"libraryId": null}, "ageRating": {"rating": 3}
        }))
        .unwrap();
        assert_eq!(edit.library, Some(LibraryChangeDto { library_id: None }));
        assert_eq!(edit.age_rating, Some(AgeRatingChange::Rating(3)));
        assert_eq!(edit.status, None);
        assert_eq!(
            serde_json::to_value(AgeRatingChange::Automatic).unwrap(),
            json!("automatic")
        );
    }

    #[test]
    fn an_edit_changes_something_and_does_not_add_what_it_removes() {
        let edit = SeriesEditDto::default();
        assert!(!edit.is_valid());
        let add = SeriesEditDto {
            add_tag_ids: vec![1],
            ..edit.clone()
        };
        assert!(add.is_valid());
        let both = SeriesEditDto {
            remove_tag_ids: vec![1],
            ..add
        };
        assert!(!both.is_valid());
    }

    #[test]
    fn a_failure_writes_the_number_of_its_code() {
        let result = BatchResultDto {
            failed: vec![BatchFailureDto {
                serie_id: 4,
                code: ErrorCode::InvalidRequest,
            }],
        };
        assert_eq!(
            serde_json::to_value(result).unwrap(),
            json!({"failed": [{"serieId": 4, "code": 191}]})
        );
    }
}
