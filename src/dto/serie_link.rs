use serde::{Deserialize, Serialize};

/// The longest directory a link can have, in UTF-16 units (the C# `string.Length`).
pub const MAX_DIRECTORY_LENGTH: usize = 255;

/// Which serie the chapters found in a folder of the uploader's disk go to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SerieLinkDto {
    pub directory: String,
    pub serie_id: i64,
}

impl SerieLinkDto {
    pub fn is_valid(&self) -> bool {
        !self.directory.trim().is_empty() && self.directory.encode_utf16().count() <= MAX_DIRECTORY_LENGTH
    }
}

/// A serie an upload folder could be linked to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SerieLinkCandidateDto {
    pub serie_id: i64,
    /// The number of the last chapter of the serie, `None` when it has none.
    pub last_chapter: Option<u32>,
    /// The name of the folder looks like the title or an alternative title of the serie.
    pub matches_name: bool,
    /// The serie ends with the chapter just before the folder's first chapter.
    pub matches_chapter: bool,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_candidate_matches_the_csharp_json() {
        let candidate = SerieLinkCandidateDto {
            serie_id: 3,
            last_chapter: None,
            matches_name: true,
            matches_chapter: false,
        };
        assert_eq!(
            serde_json::to_value(&candidate).unwrap(),
            json!({"serieId": 3, "lastChapter": null, "matchesName": true, "matchesChapter": false})
        );
    }
}
