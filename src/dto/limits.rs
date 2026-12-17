//! The owner's limits of the server, apart from the settings that everyone who uploads reads.

use serde::{Deserialize, Serialize};

use super::bounds::{Bounded, Field, field};

/// A field left out of the JSON takes its default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct ServerLimitsDto {
    /// However often it is refreshed, a session ends this long after its sign-in.
    pub session_lifetime_days: u32,
    /// A session not refreshed for this long ends.
    pub refresh_idle_days: u32,
    /// The fewest characters of a new password.
    pub min_password_length: u32,
    /// The largest chapter upload, form included, in MiB.
    pub max_chapter_upload_mb: u32,
    pub max_chapter_pages: u32,
    /// The chapter pages and archives one address may ask for in a minute.
    pub pages_per_minute: u32,
    /// How many days of log files are kept. Applied when the server starts.
    pub log_retention_days: u32,
    /// Left free, in MiB, on a disk receiving the series of a deleted save point.
    pub disk_headroom_mb: u32,
    /// How many days sign-ins, sign-outs and password changes are kept.
    pub login_history_days: u32,
    /// The largest poster or banner upload, in MiB.
    pub max_image_upload_mb: u32,
}

impl Default for ServerLimitsDto {
    fn default() -> Self {
        Self {
            session_lifetime_days: 90,
            refresh_idle_days: 30,
            min_password_length: 14,
            max_chapter_upload_mb: 300,
            max_chapter_pages: 500,
            pages_per_minute: 300,
            log_retention_days: 30,
            disk_headroom_mb: 100,
            login_history_days: 30,
            max_image_upload_mb: 20,
        }
    }
}

impl Bounded for ServerLimitsDto {
    const FIELDS: &'static [Field<Self>] = &[
        field!(Self, "SessionLifetimeDays", session_lifetime_days, range 1..=365),
        field!(Self, "RefreshIdleDays", refresh_idle_days, at_most session_lifetime_days "SessionLifetimeDays"),
        field!(Self, "MinPasswordLength", min_password_length, range 8..=128),
        field!(Self, "MaxChapterUploadMb", max_chapter_upload_mb, range 50..=500),
        field!(Self, "MaxChapterPages", max_chapter_pages, range 100..=2000),
        field!(Self, "PagesPerMinute", pages_per_minute, range 60..=3000),
        field!(Self, "LogRetentionDays", log_retention_days, range 1..=365),
        field!(Self, "DiskHeadroomMb", disk_headroom_mb, range 100..=1_000_000),
        field!(Self, "LoginHistoryDays", login_history_days, range 7..=365),
        field!(Self, "MaxImageUploadMb", max_image_upload_mb, range 1..=50),
    ];
}

/// What a new password must satisfy, told to anyone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct PasswordRulesDto {
    pub min_length: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bound_holds() {
        crate::dto::bounds::check_table::<ServerLimitsDto>();
    }

    #[test]
    fn the_refresh_idle_days_follow_the_session_lifetime() {
        let limits = ServerLimitsDto {
            session_lifetime_days: 10,
            refresh_idle_days: 11,
            ..ServerLimitsDto::default()
        };
        assert_eq!(limits.validate().unwrap_err().field, "RefreshIdleDays");
        let field = ServerLimitsDto::field("RefreshIdleDays").unwrap();
        assert_eq!(field.range(&limits), 1..=10);
    }

    #[test]
    fn the_message_is_built_from_the_bound() {
        let limits = ServerLimitsDto {
            max_chapter_upload_mb: 501,
            ..ServerLimitsDto::default()
        };
        assert_eq!(
            limits.validate().unwrap_err().to_string(),
            "MaxChapterUploadMb must be between 50 and 500."
        );
    }
}
