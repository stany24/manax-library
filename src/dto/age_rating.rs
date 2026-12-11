use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct AgeRatingDto {
    pub id: i64,
    pub name: String,
    /// At least 0, higher for older audiences: a user sees the series rated at most the value of their own age rating.
    pub value: i32,
}

/// Missing fields take the C# defaults (blank name, 0), refused or not as any other value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct AgeRatingCreateDto {
    /// Not blank.
    pub name: String,
    /// At least 0.
    pub value: i32,
}

/// Missing fields take the C# defaults (blank name, 0), refused or not as any other value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct AgeRatingUpdateDto {
    /// Not blank.
    pub name: String,
    /// At least 0. A new value rerates every serie rated through its tags or library.
    pub value: i32,
}

impl AgeRatingCreateDto {
    /// The C# `IsValid`: a name that is not blank, a value of at least 0.
    pub fn is_valid(&self) -> bool {
        is_valid(&self.name, self.value)
    }
}

impl AgeRatingUpdateDto {
    /// The C# `IsValid`: a name that is not blank, a value of at least 0.
    pub fn is_valid(&self) -> bool {
        is_valid(&self.name, self.value)
    }
}

fn is_valid(name: &str, value: i32) -> bool {
    !name.trim().is_empty() && value >= 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_csharp_json_with_its_defaults() {
        let create: AgeRatingCreateDto = serde_json::from_str(r#"{"name":"Teen","value":12}"#).unwrap();
        assert_eq!(
            create,
            AgeRatingCreateDto {
                name: "Teen".into(),
                value: 12
            }
        );
        let update: AgeRatingUpdateDto = serde_json::from_str("{}").unwrap();
        assert_eq!(update, AgeRatingUpdateDto::default());
    }

    #[test]
    fn validity_matches_csharp() {
        let valid = |name: &str, value| {
            AgeRatingCreateDto {
                name: name.into(),
                value,
            }
            .is_valid()
        };
        assert!(valid("Teen", 0));
        assert!(!valid(" ", 12));
        assert!(!valid("Teen", -1));
    }
}
