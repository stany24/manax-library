use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

macro_rules! error_codes {
    ($($name:ident = $value:literal,)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[repr(i32)]
        pub enum ErrorCode {
            $($name = $value,)*
        }

        impl ErrorCode {
            pub fn from_code(code: i32) -> Option<Self> {
                match code {
                    $($value => Some(Self::$name),)*
                    _ => None,
                }
            }

            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $(stringify!($name) => Some(Self::$name),)*
                    _ => None,
                }
            }

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$name => stringify!($name),)*
                }
            }
        }
    };
}

impl ErrorCode {
    pub fn code(self) -> i32 {
        self as i32
    }

    /// Reads a refusal body: the server writes the number of the code, a quoted name comes from older auth filters.
    pub fn parse_body(body: &str) -> Option<Self> {
        let body = body.trim();
        let body = body.strip_prefix('"').and_then(|b| b.strip_suffix('"')).unwrap_or(body);
        match body.parse::<i32>() {
            Ok(number) => Self::from_code(number),
            Err(_) => Self::from_name(body),
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl Serialize for ErrorCode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_i32(self.code())
    }
}

impl<'de> Deserialize<'de> for ErrorCode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let code = i32::deserialize(deserializer)?;
        Self::from_code(code).ok_or_else(|| serde::de::Error::custom(format!("unknown error code {code}")))
    }
}

// The numbers are the wire format: never change or reuse one.
error_codes! {
    ChapterDoesNotExist = 1,
    ChapterFileDoesNotExist = 2,
    PageDoesNotExist = 3,
    ChapterAlreadyExists = 4,
    ChapterReplacementAlreadyQueued = 5,
    ChapterUploadAlreadyQueued = 6,
    TooManyChaptersRequested = 7,
    InvalidChapterData = 8,
    SerieDoesNotExist = 11,
    TooManySeriesRequested = 12,
    SerieHasNoPoster = 13,
    SerieHasNoBanner = 14,
    InvalidSerieData = 16,
    PosterAlreadyExists = 17,
    InvalidPosterData = 18,
    BannerAlreadyExists = 19,
    InvalidBannerData = 20,
    UserDoesNotExist = 21,
    InvalidPassword = 22,
    CannotDeleteSelf = 23,
    UserAlreadyExists = 24,
    BadCredentials = 25,
    TooManyLoginAttempts = 26,
    CannotSetRoleHigherThanSelf = 27,
    InvalidPermissionData = 28,
    LibraryDoesNotExist = 31,
    InvalidLibraryData = 32,
    LibraryAlreadyExists = 33,
    TagDoesNotExist = 41,
    InvalidTagData = 43,
    TagAlreadyExists = 44,
    PersonDoesNotExist = 51,
    InvalidPersonData = 52,
    PersonAlreadyExists = 53,
    PersonHasNoPoster = 54,
    InvalidPersonPosterData = 55,
    PersonRoleDoesNotExist = 61,
    InvalidPersonRoleData = 62,
    PersonRoleAlreadyExists = 63,
    RankDoesNotExist = 71,
    InvalidRankData = 72,
    NoRankToMoveTo = 73,
    RankAlreadyExists = 74,
    IssueDoesNotExist = 81,
    IssueAlreadyExists = 82,
    SavePointAlreadyExists = 91,
    NoSavePointAvailable = 92,
    SavePointPathDoesNotExist = 93,
    SavePointDoesNotExist = 94,
    NotEnoughSpaceInSavePoints = 95,
    SavePointDeletionInProgress = 96,
    SavePointCannotBeNested = 97,
    FeatureDisabled = 101,
    InvalidFeatureData = 102,
    InvalidSettings = 111,
    InvalidToken = 122,
    TokenRequired = 123,
    TokenDoesNotHavePermission = 124,
    ServerAlreadyClaimed = 131,
    NotImplemented = 141,
    InvalidAgeRatingData = 151,
    AgeRatingDoesNotExist = 152,
    AgeRatingInUse = 153,
    ServerBusy = 161,
    VolumeDoesNotExist = 171,
    VolumesCannotOverlap = 172,
    InvalidVolumeData = 173,
    InvalidSerieLinkData = 181,
    SerieLinkDoesNotExist = 182,
    SerieLinkAlreadyExists = 183,
    InvalidRequest = 191,
    EndpointDoesNotExist = 192,
    MethodNotAllowed = 193,
    UnsupportedMediaType = 194,
    RequestTooLarge = 195,
    TooManyRequests = 196,
    InternalServerError = 197,
    WebClientHeaderRequired = 198,
    UserCategoryDoesNotExist = 201,
    InvalidUserCategoryData = 202,
    UserCategoryAlreadyExists = 203,
    SourcePluginDoesNotExist = 211,
    InvalidSourcePluginData = 212,
    SourcePluginAlreadyExists = 213,
    InvalidSerieSourceLinkData = 214,
}

#[cfg(test)]
mod tests {
    use super::ErrorCode;

    #[test]
    fn parses_numbers_and_names() {
        assert_eq!(ErrorCode::parse_body("122"), Some(ErrorCode::InvalidToken));
        assert_eq!(
            ErrorCode::parse_body(" \"InvalidToken\" "),
            Some(ErrorCode::InvalidToken)
        );
        assert_eq!(ErrorCode::parse_body("InvalidToken"), Some(ErrorCode::InvalidToken));
        assert_eq!(ErrorCode::parse_body("99999"), None);
        assert_eq!(ErrorCode::parse_body("<html>"), None);
    }

    #[test]
    fn round_trips_as_number() {
        assert_eq!(serde_json::to_string(&ErrorCode::SerieHasNoPoster).unwrap(), "13");
        assert_eq!(
            serde_json::from_str::<ErrorCode>("13").unwrap(),
            ErrorCode::SerieHasNoPoster
        );
    }
}
