use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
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
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct PersonSerieDto {
    pub serie_id: i64,
    pub person_role_id: i64,
}

/// At least one of the names or the pseudonym is not blank; no other person has the same three.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct PersonCreateDto {
    pub first_name: String,
    pub last_name: String,
    pub pseudonym: String,
    pub description: String,
}

impl PersonCreateDto {
    pub fn is_valid(&self) -> bool {
        has_a_name(&self.first_name, &self.last_name, &self.pseudonym)
    }
}

/// At least one of the names or the pseudonym is not blank; no other person has the same three.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct PersonUpdateDto {
    pub first_name: String,
    pub last_name: String,
    pub pseudonym: String,
    pub description: String,
}

impl PersonUpdateDto {
    pub fn is_valid(&self) -> bool {
        has_a_name(&self.first_name, &self.last_name, &self.pseudonym)
    }
}

fn has_a_name(first_name: &str, last_name: &str, pseudonym: &str) -> bool {
    [first_name, last_name, pseudonym]
        .iter()
        .any(|name| !name.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_the_csharp_json() {
        let create: PersonCreateDto = serde_json::from_str(r#"{"pseudonym":"ONE"}"#).unwrap();
        assert_eq!(create.first_name, "");
        assert!(create.is_valid());
        let update: PersonUpdateDto =
            serde_json::from_str(r#"{"firstName":" ","lastName":"","pseudonym":"\t","description":"x"}"#).unwrap();
        assert!(!update.is_valid());
        assert_eq!(
            serde_json::to_string(&update).unwrap(),
            r#"{"firstName":" ","lastName":"","pseudonym":"\t","description":"x"}"#
        );
        let person: PersonDto = serde_json::from_str(
            r#"{"id":1,"firstName":"a","lastName":"b","pseudonym":"","description":"","serieIds":[2],"series":[{"serieId":2,"personRoleId":3}]}"#,
        )
        .unwrap();
        assert_eq!(
            person.series,
            vec![PersonSerieDto {
                serie_id: 2,
                person_role_id: 3
            }]
        );
    }
}
