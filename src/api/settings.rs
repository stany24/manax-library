use crate::dto::feature::Feature;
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
}
