use crate::dto::backup::{BackupSettingsDto, BackupSettingsUpdateDto, BackupStatusDto};

use super::{ApiError, ManaxApi};

impl ManaxApi {
    /// The backup server (the owner only, as the other backup calls), none when not set.
    pub async fn backup_settings(&self) -> Result<Option<BackupSettingsDto>, ApiError> {
        self.get_json("api/backup/settings").await
    }

    pub async fn set_backup_settings(&self, settings: &BackupSettingsUpdateDto) -> Result<(), ApiError> {
        self.put_unit("api/backup/settings", settings).await
    }

    /// Stops the copy and forgets the key.
    pub async fn remove_backup_settings(&self) -> Result<(), ApiError> {
        self.delete_unit("api/backup/settings").await
    }

    pub async fn backup_status(&self) -> Result<BackupStatusDto, ApiError> {
        self.get_json("api/backup/status").await
    }
}
