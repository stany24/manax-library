use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize_repr, Deserialize_repr)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[repr(i32)]
pub enum Status {
    Ongoing = 0,
    Completed = 1,
    Hiatus = 2,
    Cancelled = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize_repr, Deserialize_repr)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[repr(i32)]
pub enum SerieRelationType {
    Prequel = 0,
    Sequel = 1,
    SideStory = 2,
    MainStory = 3,
    SpinOff = 4,
}

impl SerieRelationType {
    /// What this serie can be for the related one. With a single inverse the server stores it on the other serie by
    /// itself; a main story has two, so an editor has to say which.
    pub fn inverses(self) -> &'static [Self] {
        match self {
            Self::Prequel => &[Self::Sequel],
            Self::Sequel => &[Self::Prequel],
            Self::SideStory | Self::SpinOff => &[Self::MainStory],
            Self::MainStory => &[Self::SideStory, Self::SpinOff],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SeriePersonDto {
    pub person_id: i64,
    pub person_role_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct AlternativeTitleDto {
    /// Ignored in a `SerieUpdateDto`: the titles are replaced.
    #[serde(default)]
    pub id: i64,
    pub name: String,
    pub language: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SerieRelationDto {
    /// Read as "the related serie is the `relation_type` of this serie": `Sequel` means it comes after.
    pub related_serie_id: i64,
    pub relation_type: SerieRelationType,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SerieDto {
    pub id: i64,
    /// Empty while the `Persons` feature is off.
    #[serde(default)]
    pub persons: Vec<SeriePersonDto>,
    #[serde(default)]
    pub tag_ids: Vec<i64>,
    pub library_id: Option<i64>,
    pub title: String,
    pub description: String,
    pub status: Status,
    #[serde(with = "super::date")]
    pub creation: DateTime<Utc>,
    #[serde(with = "super::date")]
    pub last_modification: DateTime<Utc>,
    /// None when unrated. Unless `is_age_rating_manual`, the highest rating of its tags and library.
    pub age_rating_id: Option<i64>,
    pub is_age_rating_manual: bool,
    #[serde(default)]
    pub alternative_titles: Vec<AlternativeTitleDto>,
    #[serde(default)]
    pub relations: Vec<SerieRelationDto>,
    #[serde(default)]
    pub similar_serie_ids: Vec<i64>,
    /// Special chapters included, with the `SpecialChapters` feature.
    pub chapter_count: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SerieCreateDto {
    /// Not blank.
    pub title: String,
}

/// Tags and persons are replaced too; alternative titles with a blank name are dropped, the others trimmed. Persons are
/// only changed while the `Persons` feature is on, relations and similar series while the `RelatedSeries` feature is on;
/// links to unknown series are dropped.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SerieUpdateDto {
    /// Not blank.
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub library_id: Option<i64>,
    pub status: Status,
    pub tag_ids: Vec<i64>,
    pub persons: Vec<SeriePersonDto>,
    /// Only read when `is_age_rating_manual`; an unknown id leaves the serie unrated.
    #[serde(default)]
    pub age_rating_id: Option<i64>,
    #[serde(default)]
    pub is_age_rating_manual: bool,
    #[serde(default)]
    pub alternative_titles: Vec<AlternativeTitleDto>,
    /// At most one type per related serie (400 `InvalidSerieData`). The related series get the inverses
    /// ([`SerieRelationType::inverses`]).
    #[serde(default)]
    pub relations: Vec<SerieRelationDto>,
    #[serde(default)]
    pub similar_serie_ids: Vec<i64>,
    /// The dates of a serie that existed elsewhere (a migration). None (or later than now) keeps the stored creation.
    #[serde(with = "super::date::option", default)]
    pub creation: Option<DateTime<Utc>>,
    /// None (or later than now): now.
    #[serde(with = "super::date::option", default)]
    pub last_modification: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use super::SerieRelationType::{MainStory, Prequel, Sequel, SideStory, SpinOff};

    #[test]
    fn an_inverse_leads_back() {
        for relation in [Prequel, Sequel, SideStory, MainStory, SpinOff] {
            for inverse in relation.inverses() {
                assert!(inverse.inverses().contains(&relation), "{relation:?} {inverse:?}");
            }
        }
    }
}
