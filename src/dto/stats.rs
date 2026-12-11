use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::rank::RankDto;
use super::read::ReadDto;

/// How many series the signed-in user rated with a rank.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct RankCountDto {
    pub rank: RankDto,
    pub count: i32,
}

/// The reading statistics of the signed-in user, over the series and chapters they may see.
///
/// The C# DTO also writes `seriesRemaining` and `chaptersRemaining` (computed); here they are methods, and the
/// fields are ignored when read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct UserStatsDto {
    pub series_total: i64,
    pub series_completed: i64,
    pub series_in_progress: i64,
    pub chapters_total: i64,
    pub chapters_read: i64,
    /// A duration written `[d.]hh:mm:ss[.fffffff]`. Not computed yet: always `00:00:00`.
    pub reading_time: String,
    pub ranks: Vec<RankCountDto>,
    pub reads: Vec<ReadDto>,
}

impl UserStatsDto {
    pub fn series_remaining(&self) -> i64 {
        self.series_total - self.series_completed - self.series_in_progress
    }

    pub fn chapters_remaining(&self) -> i64 {
        self.chapters_total - self.chapters_read
    }
}

/// The statistics of the whole server.
///
/// The C# DTO also writes `inactiveUsers` (computed); here it is a method.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct ServerStatsDto {
    /// Bytes of the files in the save points: what the library takes, not the size of the disks.
    pub disk_size: i64,
    /// Free bytes on the disks of the save points, each disk counted once.
    pub available_disk_size: i64,
    pub series: i32,
    /// The series of each library by its name, the series in none under `No library`. Libraries hidden from the
    /// caller by their age rating are left out.
    pub series_in_libraries: BTreeMap<String, i32>,
    /// The series no user has read a chapter of, among those the caller may see.
    pub never_read_serie_ids: Vec<i64>,
    pub chapters: i32,
    pub users: i32,
    /// The users who signed in during the last 7 days.
    pub active_users: i32,
}

impl ServerStatsDto {
    pub fn inactive_users(&self) -> i32 {
        self.users - self.active_users
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_csharp_json() {
        let json = r#"{"diskSize":10,"availableDiskSize":5,"series":2,"seriesInLibraries":{"A":1,"No library":1},
            "neverReadSerieIds":[2],"chapters":3,"users":4,"activeUsers":1,"inactiveUsers":3}"#;
        let stats: ServerStatsDto = serde_json::from_str(json).unwrap();
        assert_eq!(stats.series_in_libraries["No library"], 1);
        assert_eq!(stats.inactive_users(), 3);
        let json = r#"{"seriesTotal":3,"seriesCompleted":1,"seriesInProgress":1,"seriesRemaining":1,"chaptersTotal":9,
            "chaptersRead":4,"chaptersRemaining":5,"readingTime":"00:00:00",
            "ranks":[{"rank":{"id":1,"value":2,"name":"Good"},"count":2}],"reads":[]}"#;
        let stats: UserStatsDto = serde_json::from_str(json).unwrap();
        assert_eq!(stats.series_remaining(), 1);
        assert_eq!(stats.chapters_remaining(), 5);
        assert_eq!(stats.ranks[0].count, 2);
    }
}
