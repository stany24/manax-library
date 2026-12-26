//! Server-to-client events of the push channel.
//!
//! The channel is a plain WebSocket. Each text frame holds one [`Notification`] as JSON, `{"type": "<name>",
//! "payload": <value>}`, where the name is a [`NotificationType`] and the payload the DTO, list or id of that event
//! (none for [`Notification::Connected`]).
//!
//! The connection is authenticated at its handshake only, like any request: the `Authorization: Bearer` header, or
//! for the web app its access cookie with the `X-Manax-Client` header. A client reconnects with a fresh access token
//! whenever the connection drops. The server pings it every [`PING_INTERVAL`]; a side that hears nothing for
//! [`SILENCE_LIMIT`] gives it up, as one that vanished never says so.
//!
//! Events pushed while a client is not connected are lost. The server sends [`Notification::Connected`] first on every
//! connection, the first one and each reconnection alike: on it, a client reloads whatever it shows.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::dto::age_rating::AgeRatingDto;
use crate::dto::chapter::ChapterDto;
use crate::dto::feature::Feature;
use crate::dto::issue::{
    IssueChapterAutomaticType, IssueChapterReportedDto, IssueSerieAutomaticType, IssueSerieReportedDto,
};
use crate::dto::library::LibraryDto;
use crate::dto::permission::Permission;
use crate::dto::person::PersonDto;
use crate::dto::person_role::PersonRoleDto;
use crate::dto::rank::RankDto;
use crate::dto::read::ReadDto;
use crate::dto::save_point::SavePointDeletionDto;
use crate::dto::serie::SerieDto;
use crate::dto::tag::TagDto;
use crate::dto::user::UserDto;
use crate::dto::volume::VolumeDto;

/// The path of the push channel.
pub const PATH: &str = "/notificationHub";

/// How often the server pings each connection.
pub const PING_INTERVAL: Duration = Duration::from_secs(30);
/// Two pings missed: either side gives up a connection it heard nothing from for this long.
pub const SILENCE_LIMIT: Duration = Duration::from_secs(60);

/// The kind of a [`Notification`]. On the wire the name is sent; names and numbers are kept unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(i32)]
pub enum NotificationType {
    PermissionModified = 0,

    LibraryCreated = 10,
    LibraryDeleted = 11,
    LibraryUpdated = 12,

    SerieCreated = 20,
    SerieUpdated = 21,
    SerieDeleted = 22,
    PosterUpdated = 23,
    BannerUpdated = 24,

    RankCreated = 30,
    RankUpdated = 31,
    RankDeleted = 32,

    ChapterAdded = 40,
    ChapterUpdated = 41,
    ChapterRemoved = 42,

    UserCreated = 50,
    UserUpdated = 51,
    UserDeleted = 52,

    ReadCreated = 60,
    ReadDeleted = 61,
    ReadsChanged = 62,

    ReportedChapterIssueCreated = 70,
    ReportedChapterIssueDeleted = 71,
    ReportedSerieIssueCreated = 72,
    ReportedSerieIssueDeleted = 73,
    AutomaticChapterIssuesChanged = 74,
    AutomaticSerieIssuesChanged = 75,

    TagCreated = 80,
    TagUpdated = 81,
    TagDeleted = 82,

    PersonCreated = 90,
    PersonUpdated = 91,
    PersonDeleted = 92,
    PersonPosterUpdated = 93,

    PersonRoleCreated = 100,
    PersonRoleUpdated = 101,
    PersonRoleDeleted = 102,

    FeatureModified = 111,
    Connected = 112,

    AgeRatingCreated = 121,
    AgeRatingUpdated = 122,
    AgeRatingDeleted = 123,

    SavePointDeletionProgress = 130,
    SavePointDeleted = 131,
    SavePointDeletionFailed = 132,

    VolumeCreated = 140,
    VolumeUpdated = 141,
    VolumeDeleted = 142,
}

impl NotificationType {
    /// The numbers of events that exist no more (ChapterUploadFailed, RunningTasks): never reused.
    pub const RETIRED: &[i32] = &[43, 110];

    /// Every one, by number.
    pub const ALL: &[Self] = &[
        Self::PermissionModified,
        Self::LibraryCreated,
        Self::LibraryDeleted,
        Self::LibraryUpdated,
        Self::SerieCreated,
        Self::SerieUpdated,
        Self::SerieDeleted,
        Self::PosterUpdated,
        Self::BannerUpdated,
        Self::RankCreated,
        Self::RankUpdated,
        Self::RankDeleted,
        Self::ChapterAdded,
        Self::ChapterUpdated,
        Self::ChapterRemoved,
        Self::UserCreated,
        Self::UserUpdated,
        Self::UserDeleted,
        Self::ReadCreated,
        Self::ReadDeleted,
        Self::ReadsChanged,
        Self::ReportedChapterIssueCreated,
        Self::ReportedChapterIssueDeleted,
        Self::ReportedSerieIssueCreated,
        Self::ReportedSerieIssueDeleted,
        Self::AutomaticChapterIssuesChanged,
        Self::AutomaticSerieIssuesChanged,
        Self::TagCreated,
        Self::TagUpdated,
        Self::TagDeleted,
        Self::PersonCreated,
        Self::PersonUpdated,
        Self::PersonDeleted,
        Self::PersonPosterUpdated,
        Self::PersonRoleCreated,
        Self::PersonRoleUpdated,
        Self::PersonRoleDeleted,
        Self::FeatureModified,
        Self::Connected,
        Self::AgeRatingCreated,
        Self::AgeRatingUpdated,
        Self::AgeRatingDeleted,
        Self::SavePointDeletionProgress,
        Self::SavePointDeleted,
        Self::SavePointDeletionFailed,
        Self::VolumeCreated,
        Self::VolumeUpdated,
        Self::VolumeDeleted,
    ];
}

/// One event with its payload. Deleted, removed and poster events carry the id only.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum Notification {
    /// The new permissions of the user it is sent to.
    PermissionModified(Vec<Permission>),

    LibraryCreated(LibraryDto),
    LibraryDeleted(i64),
    LibraryUpdated(LibraryDto),

    SerieCreated(Box<SerieDto>),
    SerieUpdated(Box<SerieDto>),
    SerieDeleted(i64),
    PosterUpdated(i64),
    BannerUpdated(i64),

    RankCreated(RankDto),
    RankUpdated(RankDto),
    RankDeleted(i64),

    ChapterAdded(ChapterDto),
    ChapterUpdated(ChapterDto),
    ChapterRemoved(i64),

    UserCreated(UserDto),
    UserUpdated(UserDto),
    UserDeleted(i64),

    ReadCreated(ReadDto),
    /// The id of the chapter.
    ReadDeleted(i64),
    /// Many reads of the user changed at once, in these series: the client loads its reads again.
    ReadsChanged(Vec<i64>),

    ReportedChapterIssueCreated(IssueChapterReportedDto),
    ReportedChapterIssueDeleted(i64),
    ReportedSerieIssueCreated(IssueSerieReportedDto),
    ReportedSerieIssueDeleted(i64),
    AutomaticChapterIssuesChanged(IssueChapterAutomaticType),
    AutomaticSerieIssuesChanged(IssueSerieAutomaticType),

    TagCreated(TagDto),
    TagUpdated(TagDto),
    TagDeleted(i64),

    PersonCreated(PersonDto),
    PersonUpdated(PersonDto),
    PersonDeleted(i64),
    PersonPosterUpdated(i64),

    PersonRoleCreated(PersonRoleDto),
    PersonRoleUpdated(PersonRoleDto),
    PersonRoleDeleted(i64),

    FeatureModified(Feature),
    /// First on every connection: the client resyncs, as what was pushed while it was disconnected is lost.
    Connected,

    AgeRatingCreated(AgeRatingDto),
    AgeRatingUpdated(AgeRatingDto),
    AgeRatingDeleted(i64),

    SavePointDeletionProgress(SavePointDeletionDto),
    SavePointDeleted(SavePointDeletionDto),
    SavePointDeletionFailed(SavePointDeletionDto),

    VolumeCreated(VolumeDto),
    VolumeUpdated(VolumeDto),
    VolumeDeleted(i64),
}

impl Notification {
    pub fn kind(&self) -> NotificationType {
        use NotificationType as T;
        match self {
            Self::PermissionModified(_) => T::PermissionModified,
            Self::LibraryCreated(_) => T::LibraryCreated,
            Self::LibraryDeleted(_) => T::LibraryDeleted,
            Self::LibraryUpdated(_) => T::LibraryUpdated,
            Self::SerieCreated(_) => T::SerieCreated,
            Self::SerieUpdated(_) => T::SerieUpdated,
            Self::SerieDeleted(_) => T::SerieDeleted,
            Self::PosterUpdated(_) => T::PosterUpdated,
            Self::BannerUpdated(_) => T::BannerUpdated,
            Self::RankCreated(_) => T::RankCreated,
            Self::RankUpdated(_) => T::RankUpdated,
            Self::RankDeleted(_) => T::RankDeleted,
            Self::ChapterAdded(_) => T::ChapterAdded,
            Self::ChapterUpdated(_) => T::ChapterUpdated,
            Self::ChapterRemoved(_) => T::ChapterRemoved,
            Self::UserCreated(_) => T::UserCreated,
            Self::UserUpdated(_) => T::UserUpdated,
            Self::UserDeleted(_) => T::UserDeleted,
            Self::ReadCreated(_) => T::ReadCreated,
            Self::ReadDeleted(_) => T::ReadDeleted,
            Self::ReadsChanged(_) => T::ReadsChanged,
            Self::ReportedChapterIssueCreated(_) => T::ReportedChapterIssueCreated,
            Self::ReportedChapterIssueDeleted(_) => T::ReportedChapterIssueDeleted,
            Self::ReportedSerieIssueCreated(_) => T::ReportedSerieIssueCreated,
            Self::ReportedSerieIssueDeleted(_) => T::ReportedSerieIssueDeleted,
            Self::AutomaticChapterIssuesChanged(_) => T::AutomaticChapterIssuesChanged,
            Self::AutomaticSerieIssuesChanged(_) => T::AutomaticSerieIssuesChanged,
            Self::TagCreated(_) => T::TagCreated,
            Self::TagUpdated(_) => T::TagUpdated,
            Self::TagDeleted(_) => T::TagDeleted,
            Self::PersonCreated(_) => T::PersonCreated,
            Self::PersonUpdated(_) => T::PersonUpdated,
            Self::PersonDeleted(_) => T::PersonDeleted,
            Self::PersonPosterUpdated(_) => T::PersonPosterUpdated,
            Self::PersonRoleCreated(_) => T::PersonRoleCreated,
            Self::PersonRoleUpdated(_) => T::PersonRoleUpdated,
            Self::PersonRoleDeleted(_) => T::PersonRoleDeleted,
            Self::FeatureModified(_) => T::FeatureModified,
            Self::Connected => T::Connected,
            Self::AgeRatingCreated(_) => T::AgeRatingCreated,
            Self::AgeRatingUpdated(_) => T::AgeRatingUpdated,
            Self::AgeRatingDeleted(_) => T::AgeRatingDeleted,
            Self::SavePointDeletionProgress(_) => T::SavePointDeletionProgress,
            Self::SavePointDeleted(_) => T::SavePointDeleted,
            Self::SavePointDeletionFailed(_) => T::SavePointDeletionFailed,
            Self::VolumeCreated(_) => T::VolumeCreated,
            Self::VolumeUpdated(_) => T::VolumeUpdated,
            Self::VolumeDeleted(_) => T::VolumeDeleted,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{Notification, NotificationType};

    const DATE: &str = "2026-12-09T10:20:30Z";

    /// Every type, with its number: both are the wire format, keep them unchanged.
    const TYPES: &[(&str, i32)] = &[
        ("PermissionModified", 0),
        ("LibraryCreated", 10),
        ("LibraryDeleted", 11),
        ("LibraryUpdated", 12),
        ("SerieCreated", 20),
        ("SerieUpdated", 21),
        ("SerieDeleted", 22),
        ("PosterUpdated", 23),
        ("BannerUpdated", 24),
        ("RankCreated", 30),
        ("RankUpdated", 31),
        ("RankDeleted", 32),
        ("ChapterAdded", 40),
        ("ChapterUpdated", 41),
        ("ChapterRemoved", 42),
        ("UserCreated", 50),
        ("UserUpdated", 51),
        ("UserDeleted", 52),
        ("ReadCreated", 60),
        ("ReadDeleted", 61),
        ("ReadsChanged", 62),
        ("ReportedChapterIssueCreated", 70),
        ("ReportedChapterIssueDeleted", 71),
        ("ReportedSerieIssueCreated", 72),
        ("ReportedSerieIssueDeleted", 73),
        ("AutomaticChapterIssuesChanged", 74),
        ("AutomaticSerieIssuesChanged", 75),
        ("TagCreated", 80),
        ("TagUpdated", 81),
        ("TagDeleted", 82),
        ("PersonCreated", 90),
        ("PersonUpdated", 91),
        ("PersonDeleted", 92),
        ("PersonPosterUpdated", 93),
        ("PersonRoleCreated", 100),
        ("PersonRoleUpdated", 101),
        ("PersonRoleDeleted", 102),
        ("FeatureModified", 111),
        ("Connected", 112),
        ("AgeRatingCreated", 121),
        ("AgeRatingUpdated", 122),
        ("AgeRatingDeleted", 123),
        ("SavePointDeletionProgress", 130),
        ("SavePointDeleted", 131),
        ("SavePointDeletionFailed", 132),
        ("VolumeCreated", 140),
        ("VolumeUpdated", 141),
        ("VolumeDeleted", 142),
    ];

    /// One payload per type, as the server writes it.
    fn payload(name: &str) -> Value {
        let library = json!({"id": 3, "name": "Manga", "creation": DATE, "ageRatingId": null});
        let serie = json!({
            "id": 7, "persons": [{"personId": 1, "personRoleId": 2}], "tagIds": [4], "libraryId": 3, "title": "T",
            "description": "D", "status": 1, "creation": DATE, "lastModification": DATE, "ageRatingId": 2,
            "isAgeRatingManual": false, "alternativeTitles": [], "relations": [], "similarSerieIds": [],
            "chapterCount": 12
        });
        let rank = json!({"id": 1, "value": 5, "name": "Great"});
        let chapter = json!({
            "id": 9, "serieId": 7, "number": 3, "title": null, "numberOfPages": 20, "creation": DATE,
            "lastModification": DATE
        });
        let user = json!({
            "id": 2, "username": "stan", "role": 3, "ageRatingId": 1, "creation": DATE, "lastLogin": null
        });
        let tag = json!({"id": 4, "name": "Action", "colorArgb": -65536, "ageRatingId": null, "serieIds": [7]});
        let person = json!({
            "id": 1, "firstName": "A", "lastName": "B", "pseudonym": "", "description": "", "serieIds": [7],
            "series": [{"serieId": 7, "personRoleId": 2}]
        });
        let age_rating = json!({"id": 2, "name": "Teen", "value": 13});
        let deletion = json!({"savePointId": 1, "path": "/data", "movedSeries": 2, "totalSeries": 5});
        let volume = json!({"id": 1, "serieId": 7, "startIndex": 1, "endIndex": 10, "title": "Vol. 1"});
        match name {
            "PermissionModified" => json!([1, 2, 11]),
            "LibraryCreated" | "LibraryUpdated" => library,
            "SerieCreated" | "SerieUpdated" => serie,
            "RankCreated" | "RankUpdated" => rank,
            "ChapterAdded" | "ChapterUpdated" => chapter,
            "UserCreated" | "UserUpdated" => user,
            "ReadCreated" => json!({"chapterId": 9, "page": 19, "date": DATE, "userId": 2}),
            "ReportedChapterIssueCreated" => {
                json!({"id": 1, "createdAt": DATE, "userId": null, "chapterId": 9, "problemId": 2})
            }
            "ReportedSerieIssueCreated" => {
                json!({"id": 1, "createdAt": DATE, "userId": 2, "serieId": 7, "problemId": 2})
            }
            "AutomaticChapterIssuesChanged" => json!(0),
            "AutomaticSerieIssuesChanged" => json!(5),
            "ReadsChanged" => json!([7, 8]),
            "TagCreated" | "TagUpdated" => tag,
            "PersonCreated" | "PersonUpdated" => person,
            "PersonRoleCreated" | "PersonRoleUpdated" => json!({"id": 2, "name": "Author"}),
            "FeatureModified" => json!({"key": 3, "value": true}),
            "Connected" => Value::Null,
            "AgeRatingCreated" | "AgeRatingUpdated" => age_rating,
            "SavePointDeletionProgress" | "SavePointDeleted" | "SavePointDeletionFailed" => deletion,
            "VolumeCreated" | "VolumeUpdated" => volume,
            _ => json!(42),
        }
    }

    fn envelope(name: &str) -> Value {
        match payload(name) {
            Value::Null => json!({"type": name}),
            payload => json!({"type": name, "payload": payload}),
        }
    }

    #[test]
    fn every_type_exists_with_its_number() {
        assert_eq!(TYPES.len(), 48);
        let all: Vec<i32> = NotificationType::ALL.iter().map(|kind| *kind as i32).collect();
        assert_eq!(all, TYPES.iter().map(|(_, number)| *number).collect::<Vec<_>>());
        for &(name, number) in TYPES {
            let kind: NotificationType = serde_json::from_value(json!(name)).unwrap();
            assert_eq!(kind as i32, number, "{name}");
            assert_eq!(serde_json::to_value(kind).unwrap(), json!(name));
        }
    }

    #[test]
    fn no_retired_number_is_reused() {
        for &(name, number) in TYPES {
            assert!(!NotificationType::RETIRED.contains(&number), "{name}");
        }
    }

    #[test]
    fn every_envelope_round_trips() {
        for &(name, _) in TYPES {
            let wire = envelope(name);
            let notification: Notification =
                serde_json::from_value(wire.clone()).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(serde_json::to_value(notification.kind()).unwrap(), json!(name));
            assert_eq!(serde_json::to_value(&notification).unwrap(), wire, "{name}");
        }
    }

    #[test]
    fn connected_has_no_payload() {
        assert_eq!(
            serde_json::to_string(&Notification::Connected).unwrap(),
            r#"{"type":"Connected"}"#
        );
        let notification: Notification = serde_json::from_str(r#"{"type":"Connected","payload":null}"#).unwrap();
        assert_eq!(notification.kind(), NotificationType::Connected);
    }

    #[test]
    fn unknown_type_is_an_error() {
        assert!(serde_json::from_str::<Notification>(r#"{"type":"Nope","payload":1}"#).is_err());
    }
}
