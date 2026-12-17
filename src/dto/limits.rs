//! The owner's limits of the server, apart from the settings that everyone who uploads reads.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

pub const SESSION_LIFETIME_DAYS: RangeInclusive<u32> = 1..=365;
pub const MIN_PASSWORD_LENGTH: RangeInclusive<u32> = 8..=128;
pub const CHAPTER_UPLOAD_MB: RangeInclusive<u32> = 50..=500;
pub const CHAPTER_PAGES: RangeInclusive<u32> = 100..=2000;
pub const PAGES_PER_MINUTE: RangeInclusive<u32> = 60..=3000;
pub const LOG_RETENTION_DAYS: RangeInclusive<u32> = 1..=365;
pub const DISK_HEADROOM_MB: RangeInclusive<u32> = 100..=1_000_000;
pub const LOGIN_HISTORY_DAYS: RangeInclusive<u32> = 7..=365;
pub const IMAGE_UPLOAD_MB: RangeInclusive<u32> = 1..=50;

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

impl ServerLimitsDto {
    /// The first rule these limits break.
    pub fn validate(&self) -> Result<(), &'static str> {
        let rules = [
            (
                SESSION_LIFETIME_DAYS,
                self.session_lifetime_days,
                "SessionLifetimeDays must be between 1 and 365.",
            ),
            (
                1..=self.session_lifetime_days,
                self.refresh_idle_days,
                "RefreshIdleDays must be between 1 and SessionLifetimeDays.",
            ),
            (
                MIN_PASSWORD_LENGTH,
                self.min_password_length,
                "MinPasswordLength must be between 8 and 128.",
            ),
            (
                CHAPTER_UPLOAD_MB,
                self.max_chapter_upload_mb,
                "MaxChapterUploadMb must be between 50 and 500.",
            ),
            (
                CHAPTER_PAGES,
                self.max_chapter_pages,
                "MaxChapterPages must be between 100 and 2000.",
            ),
            (
                PAGES_PER_MINUTE,
                self.pages_per_minute,
                "PagesPerMinute must be between 60 and 3000.",
            ),
            (
                LOG_RETENTION_DAYS,
                self.log_retention_days,
                "LogRetentionDays must be between 1 and 365.",
            ),
            (
                DISK_HEADROOM_MB,
                self.disk_headroom_mb,
                "DiskHeadroomMb must be between 100 and 1000000.",
            ),
            (
                LOGIN_HISTORY_DAYS,
                self.login_history_days,
                "LoginHistoryDays must be between 7 and 365.",
            ),
            (
                IMAGE_UPLOAD_MB,
                self.max_image_upload_mb,
                "MaxImageUploadMb must be between 1 and 50.",
            ),
        ];
        match rules.into_iter().find(|(range, value, _)| !range.contains(value)) {
            Some((_, _, rule)) => Err(rule),
            None => Ok(()),
        }
    }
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
    fn defaults_are_valid() {
        assert_eq!(ServerLimitsDto::default().validate(), Ok(()));
    }

    #[test]
    fn a_limit_out_of_its_range_is_rejected() {
        let defaults = ServerLimitsDto::default();
        for limits in [
            ServerLimitsDto {
                session_lifetime_days: 366,
                ..defaults
            },
            ServerLimitsDto {
                refresh_idle_days: 91,
                ..defaults
            },
            ServerLimitsDto {
                min_password_length: 7,
                ..defaults
            },
            ServerLimitsDto {
                max_chapter_upload_mb: 501,
                ..defaults
            },
            ServerLimitsDto {
                max_chapter_pages: 99,
                ..defaults
            },
            ServerLimitsDto {
                pages_per_minute: 0,
                ..defaults
            },
            ServerLimitsDto {
                log_retention_days: 0,
                ..defaults
            },
            ServerLimitsDto {
                disk_headroom_mb: 99,
                ..defaults
            },
            ServerLimitsDto {
                login_history_days: 6,
                ..defaults
            },
            ServerLimitsDto {
                max_image_upload_mb: 51,
                ..defaults
            },
        ] {
            assert!(limits.validate().is_err(), "{limits:?}");
        }
    }
}
