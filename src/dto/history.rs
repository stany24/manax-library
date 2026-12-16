use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::chapter::ChapterDto;

/// A serie in the reading history of the signed-in user.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntryDto {
    /// The chapter of the serie read last.
    pub chapter: ChapterDto,
    /// When it was read.
    #[serde(with = "super::date")]
    pub date: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn entry_matches_the_json() {
        let json = json!({
            "chapter": {
                "id": 3, "serieId": 4, "number": 5, "title": null, "numberOfPages": 20,
                "creation": "2026-12-09T10:20:30Z", "lastModification": "2026-12-09T10:20:30Z"
            },
            "date": "2026-12-10T11:00:00Z"
        });
        let entry: HistoryEntryDto = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(serde_json::to_value(entry).unwrap(), json);
    }
}
