// The numbers are the wire format and the stored values: never change or reuse one.
use super::feature::FeatureType;
use serde_repr::{Deserialize_repr, Serialize_repr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize_repr, Deserialize_repr)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[repr(i32)]
pub enum Permission {
    ReadPermissions = 1,
    WritePermissions = 2,
    ReadSeries = 11,
    WriteSeries = 12,
    DeleteSeries = 13,
    ReadChapters = 21,
    UploadChapter = 22,
    DeleteChapters = 23,
    ReadUsers = 31,
    WriteUsers = 32,
    DeleteUsers = 33,
    ResetPasswords = 34,
    ReadAllIssues = 41,
    WriteIssues = 42,
    DeleteIssues = 43,
    ReadRanks = 51,
    WriteRanks = 52,
    DeleteRanks = 53,
    SetMyRank = 54,
    ReadServerSettings = 61,
    WriteServerSettings = 62,
    ReadServerStats = 71,
    ReadSelfStats = 72,
    // 81 and 82, once ReadSavePoints and WriteSavePoints, are retired: save points are the owner's alone.
    ReadLibraries = 91,
    WriteLibraries = 92,
    DeleteLibraries = 93,
    WriteChapterRead = 101,
    ReadChapterRead = 102,
    ReadTags = 111,
    WriteTags = 112,
    DeleteTags = 113,
    ReadFeatures = 121,
    // 122, once WriteFeatures, is retired: turning features on and off is the owner's alone.
    ReadPersons = 131,
    WritePersons = 132,
    DeletePersons = 133,
    WritePersonRoles = 141,
    DeletePersonRoles = 142,
    ReadAgeRatings = 151,
    WriteAgeRatings = 152,
    DeleteAgeRatings = 153,
    ReadVolumes = 161,
    WriteVolumes = 162,
    DeleteVolumes = 163,
    ReadMyCategories = 171,
    WriteMyCategories = 172,
}

impl Permission {
    pub const ALL: &[Permission] = &[
        Permission::ReadPermissions,
        Permission::WritePermissions,
        Permission::ReadSeries,
        Permission::WriteSeries,
        Permission::DeleteSeries,
        Permission::ReadChapters,
        Permission::UploadChapter,
        Permission::DeleteChapters,
        Permission::ReadUsers,
        Permission::WriteUsers,
        Permission::DeleteUsers,
        Permission::ResetPasswords,
        Permission::ReadAllIssues,
        Permission::WriteIssues,
        Permission::DeleteIssues,
        Permission::ReadRanks,
        Permission::WriteRanks,
        Permission::DeleteRanks,
        Permission::SetMyRank,
        Permission::ReadServerSettings,
        Permission::WriteServerSettings,
        Permission::ReadServerStats,
        Permission::ReadSelfStats,
        Permission::ReadLibraries,
        Permission::WriteLibraries,
        Permission::DeleteLibraries,
        Permission::WriteChapterRead,
        Permission::ReadChapterRead,
        Permission::ReadTags,
        Permission::WriteTags,
        Permission::DeleteTags,
        Permission::ReadFeatures,
        Permission::ReadPersons,
        Permission::WritePersons,
        Permission::DeletePersons,
        Permission::WritePersonRoles,
        Permission::DeletePersonRoles,
        Permission::ReadAgeRatings,
        Permission::WriteAgeRatings,
        Permission::DeleteAgeRatings,
        Permission::ReadVolumes,
        Permission::WriteVolumes,
        Permission::DeleteVolumes,
        Permission::ReadMyCategories,
        Permission::WriteMyCategories,
    ];

    /// The codes that are no permission any more (ReadSavePoints, WriteSavePoints, WriteFeatures): never reused,
    /// dropped when read.
    pub const RETIRED: &[i32] = &[81, 82, 122];

    pub fn from_code(code: i32) -> Option<Self> {
        Self::ALL.iter().copied().find(|permission| *permission as i32 == code)
    }

    /// The features this permission is about, any of them turning it on; empty for a permission about no feature.
    ///
    /// Not in this table, because the feature gates without a permission of its own: `Banners` (on top of
    /// `ReadSeries` and `UploadChapter`), `RelatedSeries` (on top of `WriteSeries`), `SourcePlugins` (behind the
    /// owner), `SpecialChapters` (on top of the permissions of the chapters), `Persons` as "series carry credits" and `AgeRating` as visibility. Those stay explicit checks.
    pub fn features(self) -> &'static [FeatureType] {
        use Permission::*;
        match self {
            ReadAllIssues | WriteIssues | DeleteIssues => &[FeatureType::AutomaticIssues, FeatureType::ReportedIssues],
            ReadRanks | WriteRanks | DeleteRanks | SetMyRank => &[FeatureType::Ranks],
            ReadPersons | WritePersons | DeletePersons | WritePersonRoles | DeletePersonRoles => {
                &[FeatureType::Persons]
            }
            ReadAgeRatings | WriteAgeRatings | DeleteAgeRatings => &[FeatureType::AgeRating],
            ReadVolumes | WriteVolumes | DeleteVolumes => &[FeatureType::Volumes],
            ReadMyCategories | WriteMyCategories => &[FeatureType::UserCategories],
            _ => &[],
        }
    }

    /// The feature half of a permission check: true when [`features`](Self::features) is empty or any of them is
    /// enabled. Whether the user holds the permission stays with the caller.
    pub fn allowed(self, enabled: impl Fn(FeatureType) -> bool) -> bool {
        let features = self.features();
        features.is_empty() || features.iter().any(|feature| enabled(*feature))
    }
}

#[cfg(test)]
mod tests {
    use super::{FeatureType, Permission};

    fn only(feature: FeatureType) -> impl Fn(FeatureType) -> bool {
        move |other| other == feature
    }

    /// Each permission of the group needs exactly these features: allowed with any one of them, not without.
    fn assert_group(permissions: &[Permission], features: &[FeatureType]) {
        for permission in permissions {
            assert_eq!(permission.features(), features, "{permission:?}");
            assert!(!permission.allowed(|_| false), "{permission:?} with no feature");
            for feature in features {
                assert!(permission.allowed(only(*feature)), "{permission:?} with {feature:?}");
            }
            for other in FeatureType::ALL.iter().filter(|other| !features.contains(other)) {
                assert!(!permission.allowed(only(*other)), "{permission:?} with {other:?}");
            }
        }
    }

    #[test]
    fn issue_permissions_need_either_kind_of_issue() {
        use Permission::*;
        assert_group(
            &[ReadAllIssues, WriteIssues, DeleteIssues],
            &[FeatureType::AutomaticIssues, FeatureType::ReportedIssues],
        );
    }

    #[test]
    fn rank_permissions_need_ranks() {
        use Permission::*;
        assert_group(&[ReadRanks, WriteRanks, DeleteRanks, SetMyRank], &[FeatureType::Ranks]);
    }

    #[test]
    fn person_permissions_need_persons() {
        use Permission::*;
        assert_group(
            &[
                ReadPersons,
                WritePersons,
                DeletePersons,
                WritePersonRoles,
                DeletePersonRoles,
            ],
            &[FeatureType::Persons],
        );
    }

    #[test]
    fn age_rating_permissions_need_age_rating() {
        use Permission::*;
        assert_group(
            &[ReadAgeRatings, WriteAgeRatings, DeleteAgeRatings],
            &[FeatureType::AgeRating],
        );
    }

    #[test]
    fn volume_permissions_need_volumes() {
        use Permission::*;
        assert_group(&[ReadVolumes, WriteVolumes, DeleteVolumes], &[FeatureType::Volumes]);
    }

    #[test]
    fn category_permissions_need_user_categories() {
        use Permission::*;
        assert_group(&[ReadMyCategories, WriteMyCategories], &[FeatureType::UserCategories]);
    }

    #[test]
    fn a_permission_about_no_feature_is_always_allowed() {
        assert!(Permission::ReadSeries.features().is_empty());
        assert!(Permission::ReadSeries.allowed(|_| false));
    }

    #[test]
    fn a_permission_list_is_read_from_numbers() {
        let permissions: Vec<Permission> = serde_json::from_str("[1, 31, 172]").unwrap();
        assert_eq!(
            permissions,
            [
                Permission::ReadPermissions,
                Permission::ReadUsers,
                Permission::WriteMyCategories
            ]
        );
    }
}
