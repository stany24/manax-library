use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize_repr, Deserialize_repr)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[repr(i32)]
pub enum ImageFormat {
    Jpeg = 0,
    Png = 1,
    Webp = 2,
}

impl ImageFormat {
    /// The file extension, lowercase and without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpeg",
            Self::Png => "png",
            Self::Webp => "webp",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize_repr, Deserialize_repr)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[repr(i32)]
pub enum ArchiveFormat {
    Cbz = 0,
}

impl ArchiveFormat {
    /// The file extension, lowercase and without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Cbz => "cbz",
        }
    }
}

/// The widest image the server takes, whatever the settings.
pub const MAX_IMAGE_WIDTH: u32 = 8000;

/// The server settings. A field left out of the JSON takes its default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsDataDto {
    /// Wider posters are scaled down to this width, in pixels.
    pub max_poster_width: u32,
    /// Narrower posters raise the issue PosterTooSmall. In pixels.
    pub min_poster_width: u32,
    /// Wider pages of chapters are scaled down to this width, in pixels.
    pub max_chapter_width: u32,
    /// A chapter with a narrower page raises the issue ImageTooSmall. In pixels.
    pub min_chapter_width: u32,
    /// Longer descriptions raise the issue DescriptionTooLong. In characters.
    pub max_description_length: u32,
    /// Shorter descriptions raise the issue DescriptionTooShort. In characters.
    pub min_description_length: u32,
    /// Wider banners are scaled down to this width, in pixels.
    pub max_banner_width: u32,
    /// The quality the pages of chapters are encoded with, from 1 to 100. Ignored by PNG.
    pub image_quality: u32,
    /// The quality posters are encoded with, from 1 to 100. Ignored by PNG.
    pub poster_quality: u32,
    pub poster_format: ImageFormat,
    /// The quality banners are encoded with, from 1 to 100. Ignored by PNG.
    pub banner_quality: u32,
    pub banner_format: ImageFormat,
    /// The format the pages of chapters are stored in.
    pub image_format: ImageFormat,
    /// The format the chapters are stored in.
    pub archive_format: ArchiveFormat,
}

impl Default for SettingsDataDto {
    fn default() -> Self {
        Self {
            max_poster_width: 800,
            min_poster_width: 720,
            max_chapter_width: 800,
            min_chapter_width: 720,
            max_description_length: 1000,
            min_description_length: 100,
            max_banner_width: MAX_IMAGE_WIDTH,
            image_quality: 94,
            poster_quality: 94,
            poster_format: ImageFormat::Webp,
            banner_quality: 94,
            banner_format: ImageFormat::Webp,
            image_format: ImageFormat::Webp,
            archive_format: ArchiveFormat::Cbz,
        }
    }
}

impl SettingsDataDto {
    /// The first rule these settings break.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.max_poster_width < self.min_poster_width {
            return Err("MaxPosterWidth cannot be less than MinPosterWidth.");
        }
        if self.max_chapter_width < self.min_chapter_width {
            return Err("MaxChapterWidth cannot be less than MinChapterWidth.");
        }
        if self.max_description_length < self.min_description_length {
            return Err("MaxDescriptionLength cannot be less than MinDescriptionLength.");
        }
        if !(1..=MAX_IMAGE_WIDTH).contains(&self.max_banner_width) {
            return Err("MaxBannerWidth must be between 1 and 8000.");
        }
        if !(1..=100).contains(&self.image_quality) {
            return Err("ImageQuality must be between 1 and 100.");
        }
        if !(1..=100).contains(&self.poster_quality) {
            return Err("PosterQuality must be between 1 and 100.");
        }
        if !(1..=100).contains(&self.banner_quality) {
            return Err("BannerQuality must be between 1 and 100.");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        assert_eq!(SettingsDataDto::default().validate(), Ok(()));
    }

    #[test]
    fn max_below_min_is_rejected() {
        let defaults = SettingsDataDto::default();
        for settings in [
            SettingsDataDto {
                max_poster_width: 100,
                min_poster_width: 200,
                ..defaults
            },
            SettingsDataDto {
                max_chapter_width: 100,
                min_chapter_width: 200,
                ..defaults
            },
            SettingsDataDto {
                max_description_length: 10,
                min_description_length: 20,
                ..defaults
            },
        ] {
            assert!(settings.validate().is_err(), "{settings:?}");
        }
    }

    #[test]
    fn equal_min_and_max_are_accepted() {
        let settings = SettingsDataDto {
            max_poster_width: 800,
            min_poster_width: 800,
            ..SettingsDataDto::default()
        };
        assert_eq!(settings.validate(), Ok(()));
    }

    #[test]
    fn the_banner_width_stays_within_what_the_server_takes() {
        for (max_banner_width, valid) in [(0, false), (1, true), (8000, true), (8001, false)] {
            let settings = SettingsDataDto {
                max_banner_width,
                ..SettingsDataDto::default()
            };
            assert_eq!(settings.validate().is_ok(), valid, "{max_banner_width}");
        }
    }

    #[test]
    fn every_quality_is_between_1_and_100() {
        let defaults = SettingsDataDto::default();
        for (quality, valid) in [(0, false), (1, true), (100, true), (101, false)] {
            for settings in [
                SettingsDataDto {
                    image_quality: quality,
                    ..defaults
                },
                SettingsDataDto {
                    poster_quality: quality,
                    ..defaults
                },
                SettingsDataDto {
                    banner_quality: quality,
                    ..defaults
                },
            ] {
                assert_eq!(settings.validate().is_ok(), valid, "{settings:?}");
            }
        }
    }

    #[test]
    fn json_matches_the_server() {
        let json = serde_json::to_value(SettingsDataDto::default()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "maxPosterWidth": 800, "minPosterWidth": 720, "maxChapterWidth": 800, "minChapterWidth": 720,
                "maxDescriptionLength": 1000, "minDescriptionLength": 100, "maxBannerWidth": 8000, "imageQuality": 94,
                "posterQuality": 94, "posterFormat": 2, "bannerQuality": 94, "bannerFormat": 2, "imageFormat": 2,
                "archiveFormat": 0
            })
        );
    }

    #[test]
    fn missing_fields_take_their_default() {
        let settings: SettingsDataDto = serde_json::from_str(r#"{"posterQuality": 42, "imageFormat": 1}"#).unwrap();
        assert_eq!(
            settings,
            SettingsDataDto {
                poster_quality: 42,
                image_format: ImageFormat::Png,
                ..SettingsDataDto::default()
            }
        );
    }
}
