use serde::{Deserialize, Serialize};

/// A category the signed-in user made to sort series in, with the series put in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct UserCategoryDto {
    pub id: i64,
    pub name: String,
    /// The place of the category among those of the user: the categories are ordered by it.
    pub order: i32,
    /// The series of the category, in the order they were added, those the user may not see left out.
    pub serie_ids: Vec<i64>,
}

/// The C# `UserCategoryCreateDto.MaxNameLength`.
pub const MAX_NAME_LENGTH: usize = 50;

/// A missing name takes the C# default (blank), refused as any other blank one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct UserCategoryCreateDto {
    /// Not blank, at most 50 characters, unique among the categories of the user.
    pub name: String,
}

/// A missing name takes the C# default (blank), refused as any other blank one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct UserCategoryUpdateDto {
    /// Not blank, at most 50 characters, unique among the categories of the user.
    pub name: String,
}

fn name_is_valid(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= MAX_NAME_LENGTH
}

impl UserCategoryCreateDto {
    /// The C# `IsValid`: a name that is not blank, at most 50 characters (as sent, before trimming).
    pub fn is_valid(&self) -> bool {
        name_is_valid(&self.name)
    }
}

impl UserCategoryUpdateDto {
    /// The C# `IsValid`: a name that is not blank, at most 50 characters (as sent, before trimming).
    pub fn is_valid(&self) -> bool {
        name_is_valid(&self.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_the_csharp_json() {
        let category = UserCategoryDto {
            id: 1,
            name: "Favourites".into(),
            order: 0,
            serie_ids: vec![3, 2],
        };
        assert_eq!(
            serde_json::to_string(&category).unwrap(),
            r#"{"id":1,"name":"Favourites","order":0,"serieIds":[3,2]}"#
        );
        let create: UserCategoryCreateDto = serde_json::from_str(r#"{"name":"A"}"#).unwrap();
        assert_eq!(create.name, "A");
    }

    #[test]
    fn names_are_not_blank_and_at_most_50_characters() {
        let make = |name: &str| UserCategoryCreateDto { name: name.into() };
        assert!(make("A").is_valid());
        assert!(make(&"é".repeat(50)).is_valid());
        assert!(!make(&"é".repeat(51)).is_valid());
        assert!(!make(" ").is_valid());
        let blank: UserCategoryUpdateDto = serde_json::from_str("{}").unwrap();
        assert!(!blank.is_valid());
    }
}
