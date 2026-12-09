use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonDto {
    pub id: i64,
    pub first_name: String,
    pub last_name: String,
    pub pseudonym: String,
    pub description: String,
    /// The series the person is credited on, each once.
    #[serde(default)]
    pub serie_ids: Vec<i64>,
    /// The credits of the person: a serie appears once per person role they had on it.
    #[serde(default)]
    pub series: Vec<PersonSerieDto>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonSerieDto {
    pub serie_id: i64,
    pub person_role_id: i64,
}
