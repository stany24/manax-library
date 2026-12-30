use crate::ErrorCode;
use crate::dto::chapter::LatestChapterDto;
use crate::dto::search::Search;
use crate::dto::serie::{SerieCreateDto, SerieDto, SerieRelationDto, SerieUpdateDto};
use crate::dto::serie_link::{SerieLinkCandidateDto, SerieLinkDto};

use super::{ApiError, ManaxApi, with_max_age_rating, with_query};

impl ManaxApi {
    pub async fn serie_ids(&self) -> Result<Vec<i64>, ApiError> {
        self.get_json("api/series").await
    }

    pub async fn serie(&self, id: i64) -> Result<SerieDto, ApiError> {
        self.get_json(&format!("api/series/{id}")).await
    }

    /// The series of these ids that exist and are visible; unknown ids are left out.
    pub async fn series(&self, ids: &[i64]) -> Result<Vec<SerieDto>, ApiError> {
        self.lookup("api/series/lookup", ids).await
    }

    /// The ids of the visible series passing every filter.
    pub async fn search_series(&self, search: &Search) -> Result<Vec<i64>, ApiError> {
        self.post_json("api/series/search", search).await
    }

    /// The `count` visible series that got a chapter last, the newest first; series without chapters are left out.
    ///
    /// `max_age_rating` is the `value` of an age rating, not its id: series rated above it are left out before the count
    /// applies, unrated ones stay. It only narrows what the user may see, never widens it.
    pub async fn latest_chapters(
        &self,
        count: u32,
        max_age_rating: Option<i32>,
    ) -> Result<Vec<LatestChapterDto>, ApiError> {
        let path = format!("api/series/latest-chapters?count={count}");
        self.get_json(&with_max_age_rating(path, max_age_rating)).await
    }

    /// Returns the id of the new serie. Refused with `InvalidSerieData` for a blank title, `NoSavePointAvailable`
    /// without a save point.
    pub async fn create_serie(&self, serie: &SerieCreateDto) -> Result<i64, ApiError> {
        self.post_json("api/series", serie).await
    }

    /// Refused with `InvalidSerieData` for a blank title or a serie related twice with different types.
    pub async fn update_serie(&self, id: i64, serie: &SerieUpdateDto) -> Result<(), ApiError> {
        self.put_unit(&format!("api/series/{id}"), serie).await
    }

    /// Replaces the relations of a serie and, as [`update_serie`](Self::update_serie) does, their inverses on the
    /// related series; nothing else. Needs the `RelatedSeries` feature.
    pub async fn set_serie_relations(&self, id: i64, relations: &[SerieRelationDto]) -> Result<(), ApiError> {
        self.put_unit(&format!("api/series/{id}/relations"), relations).await
    }

    /// Deletes the serie with its folder: chapters, poster and banner. `ServerBusy` while its folder is in use.
    pub async fn delete_serie(&self, id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/series/{id}")).await
    }

    /// None when the serie has no poster.
    pub async fn serie_poster(&self, id: i64) -> Result<Option<Vec<u8>>, ApiError> {
        self.get_image(&format!("api/series/{id}/poster"), ErrorCode::SerieHasNoPoster)
            .await
    }

    /// None when the serie has no banner.
    pub async fn serie_banner(&self, id: i64) -> Result<Option<Vec<u8>>, ApiError> {
        self.get_image(&format!("api/series/{id}/banner"), ErrorCode::SerieHasNoBanner)
            .await
    }

    /// Sets the first poster of a serie: `PosterAlreadyExists` when it has one. `InvalidPosterData` for what is not an
    /// image of at most 20 MB. This and the other uploads are retried while the server is busy.
    pub async fn upload_serie_poster(&self, id: i64, image: &[u8], file_name: &str) -> Result<(), ApiError> {
        self.put_image(&format!("api/series/{id}/poster"), image, file_name, true)
            .await
    }

    /// Sets the poster of a serie, replacing any. `InvalidPosterData` for what is not an image of at most 20 MB.
    pub async fn replace_serie_poster(&self, id: i64, image: &[u8], file_name: &str) -> Result<(), ApiError> {
        self.put_image(&format!("api/series/{id}/poster"), image, file_name, false)
            .await
    }

    /// Sets the first banner of a serie: `BannerAlreadyExists` when it has one. `InvalidBannerData` for what is not an
    /// image of at most 20 MB.
    pub async fn upload_serie_banner(&self, id: i64, image: &[u8], file_name: &str) -> Result<(), ApiError> {
        self.put_image(&format!("api/series/{id}/banner"), image, file_name, true)
            .await
    }

    /// Sets the banner of a serie, replacing any. `InvalidBannerData` for what is not an image of at most 20 MB.
    pub async fn replace_serie_banner(&self, id: i64, image: &[u8], file_name: &str) -> Result<(), ApiError> {
        self.put_image(&format!("api/series/{id}/banner"), image, file_name, false)
            .await
    }

    /// Refused with `InvalidSettings` when they break a rule of `SettingsDataDto::validate`.
    pub async fn serie_links(&self) -> Result<Vec<SerieLinkDto>, ApiError> {
        self.get_json("api/serie-links").await
    }

    /// Links an upload folder to a serie, or re-points its link. `SerieLinkAlreadyExists` when the folder is linked to
    /// a serie the user may not see.
    pub async fn set_serie_link(&self, link: &SerieLinkDto) -> Result<(), ApiError> {
        self.put_unit("api/serie-links", link).await
    }

    /// `directory` is a path on the uploader's disk, so it goes in the query.
    pub async fn delete_serie_link(&self, directory: &str) -> Result<(), ApiError> {
        self.delete_unit(&with_query("api/serie-links", &[("directory", directory)])?)
            .await
    }

    /// Series the folder could be linked to, best first: by its name and, with `first_chapter`, by which series end
    /// just before it.
    pub async fn serie_link_candidates(
        &self,
        directory: &str,
        first_chapter: Option<u32>,
    ) -> Result<Vec<SerieLinkCandidateDto>, ApiError> {
        let first_chapter = first_chapter.map(|number| number.to_string());
        let mut query = vec![("directory", directory)];
        if let Some(number) = &first_chapter {
            query.push(("firstChapter", number));
        }
        self.get_json(&with_query("api/serie-links/candidates", &query)?).await
    }
}
