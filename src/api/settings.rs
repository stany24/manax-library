use crate::dto::feature::Feature;
use crate::dto::limits::{PasswordRulesDto, ServerLimitsDto};
use crate::dto::setting::SettingsDataDto;

use super::{ApiError, ManaxApi};

impl ManaxApi {
    /// Every optional feature and whether it is on.
    pub async fn features(&self) -> Result<Vec<Feature>, ApiError> {
        self.get_json("api/features").await
    }

    /// Switches these features; the others are left as they are.
    pub async fn set_features(&self, features: &[Feature]) -> Result<(), ApiError> {
        self.put_unit("api/features", features).await
    }

    pub async fn server_settings(&self) -> Result<SettingsDataDto, ApiError> {
        self.get_json("api/settings").await
    }

    pub async fn set_server_settings(&self, settings: &SettingsDataDto) -> Result<(), ApiError> {
        self.put_unit("api/settings", settings).await
    }

    /// The owner's limits of the server.
    pub async fn server_limits(&self) -> Result<ServerLimitsDto, ApiError> {
        self.get_json("api/limits").await
    }

    /// The owner alone; refused with `InvalidSettings` when they break a rule of `ServerLimitsDto::validate`.
    pub async fn set_server_limits(&self, limits: &ServerLimitsDto) -> Result<(), ApiError> {
        self.put_unit("api/limits", limits).await
    }

    /// What a new password must satisfy.
    pub async fn password_rules(&self) -> Result<PasswordRulesDto, ApiError> {
        self.get_json("api/auth/password-rules").await
    }
}
