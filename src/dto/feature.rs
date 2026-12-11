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
}

impl FeatureType {
    pub const ALL: &[FeatureType] = &[
        FeatureType::Ranks,
        FeatureType::AutomaticIssues,
        FeatureType::ReportedIssues,
        FeatureType::AgeRating,
        FeatureType::RelatedSeries,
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
        assert_eq!(FeatureType::from_code(5), None);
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
