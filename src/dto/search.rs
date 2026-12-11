use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};

use super::serie::Status;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize_repr, Deserialize_repr)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[repr(i32)]
pub enum ReadStatus {
    Unread = 0,
    InProgress = 1,
    /// Every chapter read to its last page.
    Completed = 2,
}

/// The filters a serie must all pass. An `included_` list keeps the series having any of its values, and filters
/// nothing when empty; an `excluded_` list drops the series having any of its values. The ranks and reads are the
/// caller's. A missing field takes its default, which filters nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct Search {
    pub included_libraries: Vec<i64>,
    pub excluded_libraries: Vec<i64>,
    pub included_statuses: Vec<Status>,
    pub excluded_statuses: Vec<Status>,
    pub included_tags: Vec<i64>,
    pub excluded_tags: Vec<i64>,
    pub included_persons: Vec<i64>,
    pub excluded_persons: Vec<i64>,
    pub included_age_ratings: Vec<i64>,
    pub excluded_age_ratings: Vec<i64>,
    pub included_ranks: Vec<i64>,
    pub excluded_ranks: Vec<i64>,
    pub included_read_statuses: Vec<ReadStatus>,
    /// Text found in the title, an alternative title or the description, ignoring the case of ASCII letters and the
    /// spaces around it. Matched literally: no wildcards. Empty filters nothing.
    pub query: String,
    /// The fewest chapters a serie may have, included.
    pub min_chapters: i32,
    /// The most chapters a serie may have, included.
    pub max_chapters: i32,
}

impl Default for Search {
    fn default() -> Self {
        Self {
            included_libraries: Vec::new(),
            excluded_libraries: Vec::new(),
            included_statuses: vec![Status::Cancelled, Status::Ongoing, Status::Completed, Status::Hiatus],
            excluded_statuses: Vec::new(),
            included_tags: Vec::new(),
            excluded_tags: Vec::new(),
            included_persons: Vec::new(),
            excluded_persons: Vec::new(),
            included_age_ratings: Vec::new(),
            excluded_age_ratings: Vec::new(),
            included_ranks: Vec::new(),
            excluded_ranks: Vec::new(),
            included_read_statuses: vec![ReadStatus::Unread, ReadStatus::InProgress, ReadStatus::Completed],
            query: String::new(),
            min_chapters: 0,
            max_chapters: i32::MAX,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_filter_nothing() {
        let search: Search = serde_json::from_str(r#"{"query":"one"}"#).unwrap();
        assert_eq!(search.query, "one");
        assert_eq!(search.included_statuses.len(), 4);
        assert_eq!(search.included_read_statuses.len(), 3);
        assert_eq!(search.max_chapters, i32::MAX);
    }

    #[test]
    fn camel_case_and_numbers() {
        let search = Search {
            included_read_statuses: vec![ReadStatus::InProgress],
            ..Search::default()
        };
        let json = serde_json::to_value(&search).unwrap();
        assert_eq!(json["includedReadStatuses"], serde_json::json!([1]));
        assert_eq!(json["includedStatuses"], serde_json::json!([3, 0, 1, 2]));
        assert_eq!(json["maxChapters"], serde_json::json!(2147483647));
    }
}
