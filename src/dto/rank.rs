use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct RankDto {
    pub id: i64,
    /// The place of the rank on the scale: the ranks are ordered by it.
    pub value: i32,
    pub name: String,
}

/// Missing fields take the C# defaults (blank name, 0), refused or not as any other value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct RankCreateDto {
    /// Unique.
    pub value: i32,
    /// Not blank, unique.
    pub name: String,
}

/// Missing fields take the C# defaults (blank name, 0), refused or not as any other value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct RankUpdateDto {
    /// Unique.
    pub value: i32,
    /// Not blank, unique.
    pub name: String,
}

impl RankCreateDto {
    /// The C# `IsValid`: a name that is not blank.
    pub fn is_valid(&self) -> bool {
        !self.name.trim().is_empty()
    }
}

impl RankUpdateDto {
    /// The C# `IsValid`: a name that is not blank.
    pub fn is_valid(&self) -> bool {
        !self.name.trim().is_empty()
    }
}

/// What becomes of the series a deleted rank was given to, by any user. Sent by name in the `action` query.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub enum RankDeletionAction {
    /// Their ranking is dropped.
    #[default]
    Remove,
    /// They move to the rank just above by value.
    MoveAbove,
    /// They move to the rank just below by value.
    MoveBelow,
}

impl RankDeletionAction {
    /// The name the `action` query carries.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Remove => "Remove",
            Self::MoveAbove => "MoveAbove",
            Self::MoveBelow => "MoveBelow",
        }
    }
}

/// The rank a user gave a serie.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct UserRankDto {
    pub user_id: i64,
    pub serie_id: i64,
    pub rank_id: i64,
}

/// Replaces the rank the signed-in user gave the serie, if any.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct UserRankCreateDto {
    pub serie_id: i64,
    pub rank_id: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_csharp_json_with_its_defaults() {
        let create: RankCreateDto = serde_json::from_str(r#"{"value":10,"name":"A"}"#).unwrap();
        assert_eq!(
            create,
            RankCreateDto {
                value: 10,
                name: "A".into()
            }
        );
        let blank: RankUpdateDto = serde_json::from_str("{}").unwrap();
        assert_eq!(blank, RankUpdateDto::default());
        assert!(!blank.is_valid());
        assert!(
            !RankCreateDto {
                value: 1,
                name: " ".into()
            }
            .is_valid()
        );
    }

    #[test]
    fn user_ranks_use_the_csharp_names() {
        let rank = UserRankDto {
            user_id: 1,
            serie_id: 2,
            rank_id: 3,
        };
        assert_eq!(
            serde_json::to_string(&rank).unwrap(),
            r#"{"userId":1,"serieId":2,"rankId":3}"#
        );
        let create: UserRankCreateDto = serde_json::from_str(r#"{"serieId":2,"rankId":3}"#).unwrap();
        assert_eq!((create.serie_id, create.rank_id), (2, 3));
    }

    #[test]
    fn deletion_actions_go_by_name() {
        for action in [
            RankDeletionAction::Remove,
            RankDeletionAction::MoveAbove,
            RankDeletionAction::MoveBelow,
        ] {
            assert_eq!(
                serde_json::to_string(&action).unwrap(),
                format!("\"{}\"", action.as_str())
            );
        }
        assert_eq!(RankDeletionAction::default(), RankDeletionAction::Remove);
    }
}
