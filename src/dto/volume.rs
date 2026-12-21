use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct VolumeDto {
    pub id: i64,
    pub serie_id: i64,
    /// The number of the first chapter of the volume, included.
    pub start_index: u32,
    /// The number of the last chapter of the volume, included. The volumes of a serie never overlap.
    pub end_index: u32,
    pub title: String,
}

/// The rules on a volume's chapter range, checked by the server and followed by the client's form.
pub mod volume_range {
    use std::ops::Range;

    use crate::ErrorCode;

    /// Chapters in a row under the same volume, or under none.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Run {
        /// Their places in the list of chapters.
        pub chapters: Range<usize>,
        /// The place of their volume in the list of volumes, `None` for chapters no volume holds.
        pub volume: Option<usize>,
    }

    /// The chapters of a serie cut where the volume changes, as a list puts them under headings. `chapters` are their
    /// numbers, ascending; `volumes` the ranges, `(start, end)`, by start and not overlapping. A serie without volumes
    /// is one run.
    pub fn runs(chapters: &[u32], volumes: &[(u32, u32)]) -> Vec<Run> {
        let mut runs: Vec<Run> = Vec::new();
        for (index, &number) in chapters.iter().enumerate() {
            let volume = volumes
                .partition_point(|&(start, _)| start <= number)
                .checked_sub(1)
                .filter(|&place| number <= volumes[place].1);
            match runs.last_mut() {
                Some(run) if run.volume == volume => run.chapters.end = index + 1,
                _ => runs.push(Run {
                    chapters: index..index + 1,
                    volume,
                }),
            }
        }
        runs
    }

    /// Indexes are inclusive on both ends, so a volume always covers at least its start index.
    pub fn is_valid(start_index: u32, end_index: u32) -> bool {
        start_index <= end_index
    }

    pub fn overlaps(first: (u32, u32), second: (u32, u32)) -> bool {
        first.0.max(second.0) <= first.1.min(second.1)
    }

    /// Checks the ranges, `(start, end)`, of every volume of a serie at once, in the order of their start:
    /// `InvalidVolumeData` for an end before its start, `VolumesCannotOverlap` for two overlapping ranges.
    pub fn check(ranges: impl IntoIterator<Item = (u32, u32)>) -> Result<(), ErrorCode> {
        let mut ranges: Vec<_> = ranges.into_iter().collect();
        ranges.sort_unstable_by_key(|&(start, _)| start);
        let mut previous = None;
        for range in ranges {
            if !is_valid(range.0, range.1) {
                return Err(ErrorCode::InvalidVolumeData);
            }
            // Sorted by start, when two ranges overlap, the first one also overlaps the range right after it.
            if previous.is_some_and(|previous| overlaps(previous, range)) {
                return Err(ErrorCode::VolumesCannotOverlap);
            }
            previous = Some(range);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct VolumeCreateDto {
    pub serie_id: i64,
    /// The number of the first chapter of the volume, included.
    pub start_index: u32,
    /// The number of the last chapter of the volume, included: at least `start_index`, and the range may not overlap
    /// another volume of the serie.
    pub end_index: u32,
    #[serde(default)]
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct VolumeUpdateDto {
    /// The number of the first chapter of the volume, included.
    pub start_index: u32,
    /// The number of the last chapter of the volume, included: at least `start_index`, and the range may not overlap
    /// another volume of the serie.
    pub end_index: u32,
    #[serde(default)]
    pub title: String,
}

/// A `None` field keeps what is stored, so a change made to it elsewhere meanwhile is not undone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct VolumeEditDto {
    pub id: i64,
    #[serde(default)]
    pub title: Option<String>,
    /// The number of the first chapter of the volume, included.
    #[serde(default)]
    pub start_index: Option<u32>,
    /// The number of the last chapter of the volume, included.
    #[serde(default)]
    pub end_index: Option<u32>,
}

/// Changes to the volumes of one serie, applied together or not at all. The range rules are checked on the volumes as
/// they end up, so volumes can trade ranges.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SerieVolumesEditDto {
    /// Those already deleted are skipped.
    #[serde(default)]
    pub deleted: Vec<i64>,
    #[serde(default)]
    pub updated: Vec<VolumeEditDto>,
    #[serde(default)]
    pub created: Vec<VolumeUpdateDto>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorCode;

    #[test]
    fn ranges_follow_the_rules() {
        assert!(volume_range::is_valid(3, 3));
        assert!(!volume_range::is_valid(4, 3));
        assert!(volume_range::overlaps((1, 5), (5, 9)));
        assert!(volume_range::overlaps((1, 9), (3, 4)));
        assert!(!volume_range::overlaps((1, 4), (5, 9)));
        assert_eq!(volume_range::check([(5, 9), (1, 4)]), Ok(()));
        assert_eq!(volume_range::check([]), Ok(()));
        assert_eq!(
            volume_range::check([(1, 9), (3, 4), (20, 30)]),
            Err(ErrorCode::VolumesCannotOverlap)
        );
        assert_eq!(volume_range::check([(1, 4), (9, 5)]), Err(ErrorCode::InvalidVolumeData));
    }

    #[test]
    fn chapters_are_cut_where_the_volume_changes() {
        let runs = |chapters: &[u32], volumes: &[(u32, u32)]| -> Vec<_> {
            volume_range::runs(chapters, volumes)
                .into_iter()
                .map(|run| (run.chapters, run.volume))
                .collect()
        };
        assert_eq!(
            runs(&[1, 2, 3, 4, 5, 6], &[(2, 3), (5, 5)]),
            [
                (0..1, None),
                (1..3, Some(0)),
                (3..4, None),
                (4..5, Some(1)),
                (5..6, None)
            ]
        );
        // A volume with no chapter has no run, and chapters on both sides of it are together.
        assert_eq!(runs(&[1, 9], &[(3, 4)]), [(0..2, None)]);
        // Volumes that touch are apart, and missing numbers do not cut a run.
        assert_eq!(runs(&[1, 4, 5], &[(1, 4), (5, 9)]), [(0..2, Some(0)), (2..3, Some(1))]);
        assert_eq!(runs(&[1, 2], &[]), [(0..2, None)]);
        assert_eq!(runs(&[], &[(1, 2)]), []);
    }

    #[test]
    fn reads_the_json() {
        let edit: SerieVolumesEditDto =
            serde_json::from_str(r#"{"updated":[{"id":3,"title":null,"startIndex":5}],"created":[]}"#).unwrap();
        assert!(edit.deleted.is_empty());
        assert_eq!(
            edit.updated,
            [VolumeEditDto {
                id: 3,
                title: None,
                start_index: Some(5),
                end_index: None
            }]
        );
        let create = VolumeCreateDto {
            serie_id: 7,
            start_index: 1,
            end_index: 10,
            title: "Vol. 1".into(),
        };
        assert_eq!(
            serde_json::to_string(&create).unwrap(),
            r#"{"serieId":7,"startIndex":1,"endIndex":10,"title":"Vol. 1"}"#
        );
    }
}
