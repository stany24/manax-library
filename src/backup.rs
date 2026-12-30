//! What the main server says to the backup server (`manax-backup`): HTTP over TLS, the certificate trusted by its
//! SHA-256 fingerprint. Every request carries `Authorization: Bearer <key>` and [`VERSION_HEADER`].
//!
//! | Request | Body | Answer |
//! |---|---|---|
//! | `GET` [`INVENTORY`] | | [`InventoryDto`] |
//! | `GET` [`UPLOADS`]`/{sha256}` | | [`UploadDto`] |
//! | `PUT` [`FILES`]`?`[`SendFileDto`] | the bytes from `offset` | `204` |
//! | `GET` [`FILES`]`?`[`FileNameDto`] | | the bytes, `Range` honoured |
//! | `DELETE` [`FILES`]`?`[`FileNameDto`] | | `204`, also when not held |
//! | `PUT` [`DATABASE`]`?`[`SendSnapshotDto`] | the bytes from `offset` | `204` |
//! | `GET` [`DATABASE`]`?`[`SnapshotNameDto`] | | the bytes, `Range` honoured |
//! | `PUT` [`RETENTION`] | [`RetentionDto`] | `204` |
//! | `GET` [`RESTORE`]`?`[`SnapshotNameDto`] | | the files as they were then: a list of [`RestoreFileDto`] |
//! | `GET` [`DELETED`]`?`[`DeletedFileNameDto`] | | the bytes, `Range` honoured |
//!
//! The last two are for a restore, which only the backup program asks: an older one answers them `404`, and the main
//! server does not use them, so they did not raise [`PROTOCOL_VERSION`]. Neither did [`SendFileDto::changed`]: an older
//! backup server ignores it, and an older main server leaves it out.
//!
//! Sending resumes: the backup server keeps the bytes of an interrupted send, by the SHA-256 of the whole content, and
//! the sender asks [`UPLOADS`] how many it has to set `offset`. Once `size` bytes are held they are checked against the
//! hash, and only then take the place of the file.
//!
//! Refusals: `400` a name or hash that is not valid, `401` wrong key, `404` not held, `409` `offset` is not what is
//! held, `422` the content does not match its hash (its bytes are dropped), `426` another protocol version, `507` no
//! room left.
//!
//! The queries are flat structs: a flattened number cannot be read from a query string.

#[cfg(feature = "backup-client")]
pub mod client;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::dto::date;

/// Raised by any change that the other side would not understand.
pub const PROTOCOL_VERSION: u32 = 1;
/// The header of [`PROTOCOL_VERSION`], lowercase.
pub const VERSION_HEADER: &str = "x-manax-backup-protocol";

pub const INVENTORY: &str = "/inventory";
pub const UPLOADS: &str = "/uploads";
pub const FILES: &str = "/files";
pub const DATABASE: &str = "/database";
pub const RETENTION: &str = "/retention";
pub const RESTORE: &str = "/restore";
pub const DELETED: &str = "/deleted";

/// Whether this is a SHA-256 as the protocol writes it: 64 lowercase hexadecimal digits. Anything else is refused.
pub fn is_sha256(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// A file of the main server: in a save point, or in its data folder when `save_point` is none.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct FileNameDto {
    pub save_point: Option<i64>,
    /// Relative to that folder, its parts separated by `/`.
    pub path: String,
}

impl FileNameDto {
    /// Whether `path` stays inside its folder. Backup server and restore refuse any other. Says nothing of the links
    /// on disk.
    pub fn is_contained(&self) -> bool {
        !self.path.contains('\0') && self.path.split('/').all(|part| !matches!(part, "" | "." | ".."))
    }
}

/// A file the backup server holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct HeldFileDto {
    #[serde(flatten)]
    pub name: FileNameDto,
    pub size: u64,
    /// When the file was last modified on the main server.
    #[serde(with = "date")]
    pub modified: DateTime<Utc>,
    pub sha256: String,
}

/// A database snapshot the backup server holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SnapshotDto {
    /// When the main server took it; what names it.
    #[serde(with = "date")]
    pub taken: DateTime<Utc>,
    pub size: u64,
    pub sha256: String,
}

/// Everything the backup server holds, unfinished sends left out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct InventoryDto {
    pub files: Vec<HeldFileDto>,
    /// Newest first.
    pub snapshots: Vec<SnapshotDto>,
}

/// How much is held of a send that did not end, `0` for none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct UploadDto {
    pub received: u64,
}

/// The query of a file sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SendFileDto {
    pub save_point: Option<i64>,
    pub path: String,
    /// Of the whole file, not of what is left to send; so is `sha256`.
    pub size: u64,
    #[serde(with = "date")]
    pub modified: DateTime<Utc>,
    /// When the system of the main server saw the file change or be put there. Unlike `modified` nothing sets it, so a
    /// file copied with its own date still tells when it came. None where the system does not say.
    #[serde(default, with = "date::option")]
    pub changed: Option<DateTime<Utc>>,
    pub sha256: String,
    /// Where in the file the body starts.
    pub offset: u64,
}

impl SendFileDto {
    pub fn name(&self) -> FileNameDto {
        FileNameDto {
            save_point: self.save_point,
            path: self.path.clone(),
        }
    }
}

/// The query of a database snapshot sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SendSnapshotDto {
    #[serde(with = "date")]
    pub taken: DateTime<Utc>,
    pub size: u64,
    pub sha256: String,
    pub offset: u64,
}

/// The query of a database snapshot fetched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SnapshotNameDto {
    #[serde(with = "date")]
    pub taken: DateTime<Utc>,
}

/// How long the backup server keeps deleted and replaced files, and old snapshots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct RetentionDto {
    pub days: u32,
}

/// A file to restore: the one held now, or one deleted or replaced since.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct RestoreFileDto {
    #[serde(flatten)]
    pub file: HeldFileDto,
    /// When it was deleted or replaced, which names it under [`DELETED`]; none for a file held now, under [`FILES`].
    #[serde(with = "date::option")]
    pub deleted: Option<DateTime<Utc>>,
}

/// The query of a deleted or replaced file fetched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct DeletedFileNameDto {
    pub save_point: Option<i64>,
    pub path: String,
    #[serde(with = "date")]
    pub deleted: DateTime<Utc>,
}

impl DeletedFileNameDto {
    pub fn name(&self) -> FileNameDto {
        FileNameDto {
            save_point: self.save_point,
            path: self.path.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const HASH: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    fn name(path: &str) -> FileNameDto {
        FileNameDto {
            save_point: Some(3),
            path: path.into(),
        }
    }

    fn date() -> DateTime<Utc> {
        date::parse("2026-12-16T10:20:30.123456789Z").unwrap()
    }

    #[test]
    fn the_inventory_json() {
        let inventory = InventoryDto {
            files: vec![HeldFileDto {
                name: name("Serie/1.cbz"),
                size: 5,
                modified: date(),
                sha256: HASH.into(),
            }],
            snapshots: vec![SnapshotDto {
                taken: date(),
                size: 9,
                sha256: HASH.into(),
            }],
        };
        let expected = json!({
            "files": [{"savePoint": 3, "path": "Serie/1.cbz", "size": 5,
                "modified": "2026-12-16T10:20:30.123456789Z", "sha256": HASH}],
            "snapshots": [{"taken": "2026-12-16T10:20:30.123456789Z", "size": 9, "sha256": HASH}],
        });
        assert_eq!(serde_json::to_value(&inventory).unwrap(), expected);
        assert_eq!(serde_json::from_value::<InventoryDto>(expected).unwrap(), inventory);
    }

    #[test]
    fn the_queries_and_answers_of_a_send() {
        let file = SendFileDto {
            save_point: None,
            path: "persons/4".into(),
            size: 5,
            modified: date(),
            changed: Some(date()),
            sha256: HASH.into(),
            offset: 2,
        };
        let mut sent = json!({"savePoint": null, "path": "persons/4", "size": 5,
            "modified": "2026-12-16T10:20:30.123456789Z", "changed": "2026-12-16T10:20:30.123456789Z", "sha256": HASH,
            "offset": 2});
        assert_eq!(serde_json::to_value(&file).unwrap(), sent);
        // As an older main server sends it.
        sent.as_object_mut().unwrap().remove("changed");
        assert_eq!(serde_json::from_value::<SendFileDto>(sent).unwrap().changed, None);
        assert_eq!(file.name().path, "persons/4");
        let snapshot = SendSnapshotDto {
            taken: date(),
            size: 9,
            sha256: HASH.into(),
            offset: 0,
        };
        assert_eq!(
            serde_json::to_value(&snapshot).unwrap(),
            json!({"taken": "2026-12-16T10:20:30.123456789Z", "size": 9, "sha256": HASH, "offset": 0})
        );
        assert_eq!(
            serde_json::to_value(SnapshotNameDto { taken: date() }).unwrap(),
            json!({"taken": "2026-12-16T10:20:30.123456789Z"})
        );
        assert_eq!(
            serde_json::to_string(&UploadDto { received: 2 }).unwrap(),
            r#"{"received":2}"#
        );
        assert_eq!(
            serde_json::to_string(&RetentionDto { days: 30 }).unwrap(),
            r#"{"days":30}"#
        );
    }

    #[test]
    fn the_json_of_a_restore() {
        let file = RestoreFileDto {
            file: HeldFileDto {
                name: name("Serie/1.cbz"),
                size: 5,
                modified: date(),
                sha256: HASH.into(),
            },
            deleted: Some(date()),
        };
        let expected = json!({"savePoint": 3, "path": "Serie/1.cbz", "size": 5,
            "modified": "2026-12-16T10:20:30.123456789Z", "sha256": HASH, "deleted": "2026-12-16T10:20:30.123456789Z"});
        assert_eq!(serde_json::to_value(&file).unwrap(), expected);
        assert_eq!(serde_json::from_value::<RestoreFileDto>(expected).unwrap(), file);
        let deleted = DeletedFileNameDto {
            save_point: None,
            path: "persons/4".into(),
            deleted: date(),
        };
        assert_eq!(
            serde_json::to_value(&deleted).unwrap(),
            json!({"savePoint": null, "path": "persons/4", "deleted": "2026-12-16T10:20:30.123456789Z"})
        );
        assert_eq!(deleted.name().path, "persons/4");
    }

    #[test]
    fn a_name_that_leaves_its_folder_is_not_contained() {
        for path in ["a", "a/b.cbz", "..a/b..", "a\\..\\b"] {
            assert!(name(path).is_contained(), "{path}");
        }
        for path in ["", "/a", "a/", "a//b", ".", "..", "../a", "a/../b", "a/./b", "a\0"] {
            assert!(!name(path).is_contained(), "{path:?}");
        }
    }

    #[test]
    fn only_64_lowercase_hexadecimal_digits_are_a_hash() {
        assert!(is_sha256(HASH));
        assert!(!is_sha256(&HASH[1..]));
        assert!(!is_sha256(&HASH.to_uppercase()));
        assert!(!is_sha256(&format!("../{}", &HASH[3..])));
    }
}
