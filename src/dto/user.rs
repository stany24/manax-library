use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};

/// Ordered by rank: a user can only manage the users below them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize_repr, Deserialize_repr)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[repr(i32)]
pub enum UserRole {
    User = 1,
    Admin = 2,
    Owner = 3,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct UserDto {
    pub id: i64,
    pub username: String,
    pub role: UserRole,
    pub age_rating_id: i64,
    #[serde(with = "super::date")]
    pub creation: DateTime<Utc>,
    #[serde(with = "super::date::option", default)]
    pub last_login: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct UserCreateDto {
    pub role: UserRole,
    pub username: String,
    pub password: String,
    /// Ignored while the age rating feature is off: the user gets the highest rating.
    pub age_rating_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct UserUpdateDto {
    pub username: String,
    pub role: UserRole,
    /// None, or the age rating feature off: the rating is kept.
    #[serde(default)]
    pub age_rating_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct UserLoginDto {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct UserLoginResultDto {
    pub access_token: String,
    pub refresh_token: String,
    pub user: UserDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct TokenRefreshRequestDto {
    pub refresh_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct UserPasswordChangeDto {
    pub current_password: String,
    pub new_password: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_create_and_update_are_camel_case() {
        let create = UserCreateDto {
            role: UserRole::Admin,
            username: "ann".into(),
            password: "pass".into(),
            age_rating_id: 3,
        };
        assert_eq!(
            serde_json::to_value(create).unwrap(),
            serde_json::json!({ "role": 2, "username": "ann", "password": "pass", "ageRatingId": 3 })
        );
        let update: UserUpdateDto = serde_json::from_str(r#"{"username":"ann","role":1}"#).unwrap();
        assert_eq!(update.role, UserRole::User);
        assert_eq!(update.age_rating_id, None);
    }

    #[test]
    fn password_change_is_camel_case() {
        let change = UserPasswordChangeDto {
            current_password: "old".into(),
            new_password: "new".into(),
        };
        assert_eq!(
            serde_json::to_value(change).unwrap(),
            serde_json::json!({ "currentPassword": "old", "newPassword": "new" })
        );
    }
}
