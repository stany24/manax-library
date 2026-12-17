//! The owner's settings of the backup server and the state of the copy. What the two servers say to each other is in
//! [`crate::backup`].

use std::fmt;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};

/// How many days deleted and replaced files are kept, unless set otherwise.
pub const DEFAULT_RETENTION_DAYS: u32 = 30;

/// The backup server the main server pushes to. Its key is never read back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct BackupSettingsDto {
    /// Host and port, as `nas.lan:8443`.
    pub address: String,
    /// The SHA-256 of its certificate, as it prints it.
    pub fingerprint: String,
    pub retention_days: u32,
}

/// New settings of the backup server.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct BackupSettingsUpdateDto {
    pub address: String,
    /// None keeps the stored key.
    pub key: Option<String>,
    pub fingerprint: String,
    pub retention_days: u32,
}

impl fmt::Debug for BackupSettingsUpdateDto {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BackupSettingsUpdateDto")
            .field("address", &self.address)
            .field("key", &self.key.as_ref().map(|_| "***"))
            .field("fingerprint", &self.fingerprint)
            .field("retention_days", &self.retention_days)
            .finish()
    }
}

/// Why the copy last failed. The numbers are the wire format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize_repr, Deserialize_repr)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[repr(i32)]
pub enum BackupError {
    Unreachable = 0,
    WrongKey = 1,
    WrongFingerprint = 2,
    WrongVersion = 3,
    NoSpace = 4,
    /// A save point is missing (disk unplugged): its files were skipped.
    SavePointMissing = 5,
    /// Anything else: the server's log tells.
    Other = 6,
}

/// Where the copy stands.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct BackupStatusDto {
    pub reachable: bool,
    /// Since when the copy has failed to reach or work with the backup server, none while reachable. Forgotten when
    /// the main server restarts.
    #[serde(with = "super::date::option")]
    pub unreachable_since: Option<DateTime<Utc>>,
    /// When the backup server last held everything, none if never.
    #[serde(with = "super::date::option")]
    pub last_complete_copy: Option<DateTime<Utc>>,
    /// Changes not yet copied.
    pub pending_changes: u64,
    pub last_error: Option<BackupError>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_settings_json_has_no_key() {
        let settings = BackupSettingsDto {
            address: "nas.lan:8443".into(),
            fingerprint: "ab".into(),
            retention_days: DEFAULT_RETENTION_DAYS,
        };
        assert_eq!(
            serde_json::to_value(&settings).unwrap(),
            json!({"address": "nas.lan:8443", "fingerprint": "ab", "retentionDays": 30})
        );
    }

    #[test]
    fn the_update_json_and_its_hidden_key() {
        let update = BackupSettingsUpdateDto {
            address: "nas.lan:8443".into(),
            key: Some("secret".into()),
            fingerprint: "ab".into(),
            retention_days: 7,
        };
        assert_eq!(
            serde_json::to_value(&update).unwrap(),
            json!({"address": "nas.lan:8443", "key": "secret", "fingerprint": "ab", "retentionDays": 7})
        );
        assert!(!format!("{update:?}").contains("secret"));
    }

    #[test]
    fn the_status_json() {
        let status = BackupStatusDto {
            reachable: true,
            unreachable_since: None,
            last_complete_copy: Some(crate::dto::date::parse("2026-12-16T10:20:30Z").unwrap()),
            pending_changes: 2,
            last_error: Some(BackupError::SavePointMissing),
        };
        let expected = json!({"reachable": true, "unreachableSince": null, "lastCompleteCopy": "2026-12-16T10:20:30Z", "pendingChanges": 2,
            "lastError": 5});
        assert_eq!(serde_json::to_value(&status).unwrap(), expected);
        assert_eq!(serde_json::from_value::<BackupStatusDto>(expected).unwrap(), status);
    }
}
