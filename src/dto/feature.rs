use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize_repr, Deserialize_repr)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[repr(i32)]
pub enum FeatureType {
    Ranks = 0,
    AutomaticIssues = 1,
    ReportedIssues = 2,
    AgeRating = 3,
    RelatedSeries = 4,
    /// Persons, person roles and the credits of series.
    Persons = 5,
    /// Volumes of series.
    Volumes = 6,
    /// The categories each user sorts series in.
    UserCategories = 7,
    /// Banners of series.
    Banners = 8,
    /// Source plugins and the source entries series were matched to.
    SourcePlugins = 9,
    /// The server's web UI at `/web`.
    WebUi = 10,
    /// Special chapters: the bonus scenes of a volume or a season, apart from the numbered chapters.
    SpecialChapters = 11,
}

impl FeatureType {
    pub const ALL: &[FeatureType] = &[
        FeatureType::Ranks,
        FeatureType::AutomaticIssues,
        FeatureType::ReportedIssues,
        FeatureType::AgeRating,
        FeatureType::RelatedSeries,
        FeatureType::Persons,
        FeatureType::Volumes,
        FeatureType::UserCategories,
        FeatureType::Banners,
        FeatureType::SourcePlugins,
        FeatureType::WebUi,
        FeatureType::SpecialChapters,
    ];

    pub fn from_code(code: i32) -> Option<Self> {
        Self::ALL.iter().copied().find(|feature| *feature as i32 == code)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Feature {
    pub key: FeatureType,
    pub value: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_feature_is_read_from_its_number_and_no_other() {
        for (code, feature) in FeatureType::ALL.iter().enumerate() {
            assert_eq!(FeatureType::from_code(code as i32), Some(*feature));
        }
        assert_eq!(FeatureType::from_code(12), None);
        assert_eq!(FeatureType::from_code(-1), None);
    }

    #[test]
    fn a_feature_is_camel_case_with_a_numbered_key() {
        let feature = Feature {
            key: FeatureType::AgeRating,
            value: true,
        };
        assert_eq!(serde_json::to_string(&feature).unwrap(), r#"{"key":3,"value":true}"#);
    }
}
