use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::ErrorCode;

/// A folder on the server's disks where series are stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SavePointDto {
    pub id: i64,
    pub path: String,
    #[serde(with = "super::date")]
    pub creation: DateTime<Utc>,
}

/// A new save point: an absolute path to an existing folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SavePointCreateDto {
    pub path: String,
}

/// How far the deletion of a save point went: its series are moved to the other save points first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SavePointDeletionDto {
    pub save_point_id: i64,
    pub path: String,
    pub moved_series: i32,
    pub total_series: i32,
}

/// What deleting a save point would move to the others, checked as the deletion itself checks it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SavePointDeletionPreviewDto {
    pub series_count: i32,
    /// The size in bytes of the files of those series.
    pub size: i64,
    /// Why the deletion would be refused, none when it would start.
    #[cfg_attr(feature = "openapi", schema(value_type = Option<i32>))]
    pub refusal: Option<ErrorCode>,
}

/// The folder of the server to list, to pick a save point. An empty path is the root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct DirectoryRequestDto {
    pub path: String,
}

/// A folder of the server and the folders in it, hidden ones left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct DirectoryListingDto {
    pub path: String,
    /// None for the root.
    pub parent: Option<String>,
    pub directories: Vec<DirectoryDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct DirectoryDto {
    pub name: String,
    pub path: String,
}
