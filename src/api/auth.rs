use crate::dto::permission::Permission;
use crate::dto::user::{TokenRefreshRequestDto, UserDto, UserLoginResultDto, UserPasswordChangeDto};
use reqwest::Method;

use super::{ApiError, CALL_TIMEOUT, ManaxApi, checked, credentials, known, log_failure, read_json};

impl ManaxApi {
    /// On a server with no user yet, claims it instead.
    pub async fn login(&self, username: &str, password: &str) -> Result<UserDto, ApiError> {
        self.sign_in("api/auth/login", &credentials(username, password)).await
    }

    /// Whether the server has no user yet, without signing in. `None` when it does not tell.
    pub async fn can_claim(&self) -> Result<Option<bool>, ApiError> {
        let url = self.url("api/auth/claim")?;
        let result = async {
            let response = self.http.get(url.clone()).timeout(CALL_TIMEOUT).send().await?;
            read_json(checked(response).await?).await
        }
        .await;
        match result {
            Ok(claimable) => Ok(Some(claimable)),
            // No such route, or a web page in its place.
            Err(ApiError::Decode(_)) => Ok(None),
            Err(error) if matches!(error.status().map(|status| status.as_u16()), Some(404 | 405)) => Ok(None),
            Err(error) => {
                log_failure(&Method::GET, &url, &error);
                Err(error)
            }
        }
    }

    /// Becomes the owner of a server with no user yet. Refused with `ServerAlreadyClaimed` afterwards.
    pub async fn claim(&self, username: &str, password: &str) -> Result<UserDto, ApiError> {
        self.sign_in("api/auth/claim", &credentials(username, password)).await
    }

    /// Resumes a remembered session on start-up; the server counts it as signing in.
    pub async fn resume(&self, refresh_token: &str) -> Result<UserDto, ApiError> {
        let body = TokenRefreshRequestDto {
            refresh_token: refresh_token.to_owned(),
        };
        self.sign_in("api/auth/resume", &body).await
    }

    /// Ends this session on the server. The tokens are forgotten and the cache cleared even when the call fails.
    pub async fn logout(&self) -> Result<(), ApiError> {
        self.sign_out_at("api/auth/logout").await
    }

    /// Ends every session of the user, on every device. The tokens are forgotten and the cache cleared even when the
    /// call fails.
    pub async fn logout_everywhere(&self) -> Result<(), ApiError> {
        self.sign_out_at("api/auth/logout-everywhere").await
    }

    /// Every session of the user ends; this one goes on with the new tokens the server answers.
    pub async fn change_password(&self, current_password: &str, new_password: &str) -> Result<UserDto, ApiError> {
        let body = UserPasswordChangeDto {
            current_password: current_password.to_owned(),
            new_password: new_password.to_owned(),
        };
        let url = self.url("api/me/password")?;
        let response = self
            .send(&Method::PUT, &url, |http| {
                http.put(url.clone()).json(&body).timeout(CALL_TIMEOUT)
            })
            .await?;
        let result: UserLoginResultDto = read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::PUT, &url, error))?;
        Ok(self.install(result))
    }

    /// The permissions of the signed-in user.
    pub async fn my_permissions(&self) -> Result<Vec<Permission>, ApiError> {
        Ok(known(self.get_json("api/me/permissions").await?))
    }
}
