use crate::dto::permission::Permission;
use crate::dto::user::{UserCreateDto, UserDto, UserUpdateDto};
use reqwest::Method;

use super::{ApiError, CALL_TIMEOUT, ManaxApi, known, log_failure};

impl ManaxApi {
    /// The ids of every user.
    pub async fn user_ids(&self) -> Result<Vec<i64>, ApiError> {
        self.get_json("api/users").await
    }

    pub async fn user(&self, id: i64) -> Result<UserDto, ApiError> {
        self.get_json(&format!("api/users/{id}")).await
    }

    /// Returns the id of the new user, who gets the default permissions of their role. Refused with
    /// `CannotSetRoleHigherThanSelf` for a role not below the caller's, `UserAlreadyExists` for a taken username.
    pub async fn create_user(&self, user: &UserCreateDto) -> Result<i64, ApiError> {
        self.post_json("api/users", user).await
    }

    /// Refused with `CannotSetRoleHigherThanSelf` for the caller, a user or a role not below the caller's.
    pub async fn update_user(&self, id: i64, user: &UserUpdateDto) -> Result<(), ApiError> {
        self.put_unit(&format!("api/users/{id}"), user).await
    }

    /// Gives the user a generated password, returned, and ends every session of theirs.
    pub async fn reset_password(&self, id: i64) -> Result<String, ApiError> {
        let url = self.url(&format!("api/users/{id}/password-reset"))?;
        let response = self
            .send(&Method::POST, &url, |http| http.post(url.clone()).timeout(CALL_TIMEOUT))
            .await?;
        response
            .text()
            .await
            .map_err(ApiError::from)
            .inspect_err(|error| log_failure(&Method::POST, &url, error))
    }

    /// Refused with `CannotDeleteSelf` for the caller, `CannotSetRoleHigherThanSelf` for a user not below them.
    pub async fn delete_user(&self, id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/users/{id}")).await
    }

    /// Codes that are no permission, such as the retired ones, are left out.
    pub async fn user_permissions(&self, id: i64) -> Result<Vec<Permission>, ApiError> {
        Ok(known(self.get_json(&format!("api/users/{id}/permissions")).await?))
    }

    /// Replaces the permissions of a user; `WritePermissions` is never given this way.
    pub async fn set_user_permissions(&self, id: i64, permissions: &[Permission]) -> Result<(), ApiError> {
        self.put_unit(&format!("api/users/{id}/permissions"), permissions).await
    }
}
