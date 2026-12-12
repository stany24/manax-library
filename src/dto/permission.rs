// The numbers are the wire format and the stored values: keep them in step with ManaxLibrary/DTO/User/Permission.cs.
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
    // 81 and 82, the C# ReadSavePoints and WriteSavePoints, are retired: save points are the owner's alone.
    ReadLibraries = 91,
    WriteLibraries = 92,
    DeleteLibraries = 93,
    WriteChapterRead = 101,
    ReadChapterRead = 102,
    ReadTags = 111,
    WriteTags = 112,
    DeleteTags = 113,
    ReadFeatures = 121,
    WriteFeatures = 122,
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
        Permission::WriteFeatures,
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

    /// The codes of the C# server that are no permission here (ReadSavePoints, WriteSavePoints): a C# server sends
    /// them, a C# client may send them back.
    pub const RETIRED: &[i32] = &[81, 82];

    pub fn from_code(code: i32) -> Option<Self> {
        Self::ALL.iter().copied().find(|permission| *permission as i32 == code)
    }
}

#[cfg(test)]
mod tests {
    use super::Permission;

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
