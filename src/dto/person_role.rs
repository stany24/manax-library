use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct PersonRoleDto {
    pub id: i64,
    pub name: String,
}

/// Not blank, and no other person role's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct PersonRoleCreateDto {
    pub name: String,
}

impl PersonRoleCreateDto {
    pub fn is_valid(&self) -> bool {
        !self.name.trim().is_empty()
    }
}

/// Not blank, and no other person role's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct PersonRoleUpdateDto {
    pub name: String,
}

impl PersonRoleUpdateDto {
    pub fn is_valid(&self) -> bool {
        !self.name.trim().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_csharp_json() {
        let create: PersonRoleCreateDto = serde_json::from_str(r#"{"name":"author"}"#).unwrap();
        assert!(create.is_valid());
        let update: PersonRoleUpdateDto = serde_json::from_str(r#"{"name":"  "}"#).unwrap();
        assert!(!update.is_valid());
    }
}
