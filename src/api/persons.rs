use crate::ErrorCode;
use crate::dto::person::{PersonCreateDto, PersonDto, PersonUpdateDto};
use crate::dto::person_role::{PersonRoleCreateDto, PersonRoleDto, PersonRoleUpdateDto};

use super::{ApiError, ManaxApi};

impl ManaxApi {
    /// Every person, with their credits on the series the caller may see.
    pub async fn persons(&self) -> Result<Vec<PersonDto>, ApiError> {
        self.get_json("api/persons").await
    }

    /// Returns the id of the new person. Refused with `InvalidPersonData` when the names and pseudonym are all blank,
    /// `PersonAlreadyExists` when another person has the same three.
    pub async fn create_person(&self, person: &PersonCreateDto) -> Result<i64, ApiError> {
        self.post_json("api/persons", person).await
    }

    /// Refused with `InvalidPersonData` when the names and pseudonym are all blank, `PersonAlreadyExists` when another
    /// person has the same three.
    pub async fn update_person(&self, id: i64, person: &PersonUpdateDto) -> Result<(), ApiError> {
        self.put_unit(&format!("api/persons/{id}"), person).await
    }

    /// Removes them from every serie, with their poster.
    pub async fn delete_person(&self, id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/persons/{id}")).await
    }

    pub async fn person_roles(&self) -> Result<Vec<PersonRoleDto>, ApiError> {
        self.get_json("api/person-roles").await
    }

    /// Returns the id of the new person role. Refused with `InvalidPersonRoleData` for a blank name,
    /// `PersonRoleAlreadyExists` when another person role has the name.
    pub async fn create_person_role(&self, role: &PersonRoleCreateDto) -> Result<i64, ApiError> {
        self.post_json("api/person-roles", role).await
    }

    /// Refused with `InvalidPersonRoleData` for a blank name, `PersonRoleAlreadyExists` when another person role has
    /// the name.
    pub async fn update_person_role(&self, id: i64, role: &PersonRoleUpdateDto) -> Result<(), ApiError> {
        self.put_unit(&format!("api/person-roles/{id}"), role).await
    }

    /// Removes the credits given in it from every serie.
    pub async fn delete_person_role(&self, id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/person-roles/{id}")).await
    }

    /// None when the person has no poster.
    pub async fn person_poster(&self, id: i64) -> Result<Option<Vec<u8>>, ApiError> {
        self.get_image(&format!("api/persons/{id}/poster"), ErrorCode::PersonHasNoPoster)
            .await
    }

    /// Sets the poster of a person, replacing any. `InvalidPersonPosterData` for what is not an image of at most 20 MB.
    pub async fn set_person_poster(&self, id: i64, image: &[u8], file_name: &str) -> Result<(), ApiError> {
        self.put_image(&format!("api/persons/{id}/poster"), image, file_name, false)
            .await
    }
}
