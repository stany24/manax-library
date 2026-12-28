use bytes::Bytes;

use crate::dto::chapter::{
    ChapterDto, ChapterTitleDto, NewChapterDto, NewSpecialChapterDto, PageSizeDto, SpecialChapterUpdateDto,
};

use super::{ARCHIVE_TIMEOUT, ApiError, ManaxApi, date_fields};

impl ManaxApi {
    /// Adds a chapter from its cbz, whose pages must match the server settings (`InvalidChapterData`).
    /// `ChapterAlreadyExists` when the serie has this number.
    pub async fn upload_chapter(&self, chapter: &NewChapterDto, archive: impl Into<Bytes>) -> Result<(), ApiError> {
        self.post_chapter("api/chapters", chapter, archive.into()).await
    }

    /// Adds a special chapter from its cbz, whose pages must match the server settings (`InvalidChapterData`, as for a
    /// blank title). `FeatureDisabled` without the `SpecialChapters` feature.
    pub async fn upload_special_chapter(
        &self,
        chapter: &NewSpecialChapterDto,
        archive: impl Into<Bytes>,
    ) -> Result<(), ApiError> {
        let mut fields = vec![
            ("SerieId", chapter.serie_id.to_string()),
            ("Title", chapter.title.clone()),
        ];
        if let Some(after) = chapter.after {
            fields.push(("After", after.to_string()));
        }
        fields.extend(date_fields(chapter.creation, chapter.last_modification));
        self.post_archive("api/chapters/specials", &fields, archive.into())
            .await
    }

    /// Replaces the file of a special chapter, its title and place kept.
    pub async fn replace_special_chapter(&self, chapter_id: i64, archive: impl Into<Bytes>) -> Result<(), ApiError> {
        self.post_archive(
            &format!("api/chapters/specials/{chapter_id}/replacement"),
            &[],
            archive.into(),
        )
        .await
    }

    /// Changes the title and the place of a special chapter. `InvalidChapterData` for a blank title.
    pub async fn update_special_chapter(
        &self,
        chapter_id: i64,
        update: &SpecialChapterUpdateDto,
    ) -> Result<(), ApiError> {
        self.put_unit(&format!("api/chapters/specials/{chapter_id}"), update)
            .await
    }

    /// Replaces the file of the chapter of the serie with this number. `ChapterDoesNotExist` when there is none,
    /// `InvalidChapterData` as [`Self::upload_chapter`].
    pub async fn replace_chapter(&self, chapter: &NewChapterDto, archive: impl Into<Bytes>) -> Result<(), ApiError> {
        self.post_chapter("api/chapters/replacements", chapter, archive.into())
            .await
    }

    /// Changes the titles of at most [`MAX_CHAPTER_TITLES`](crate::dto::chapter::MAX_CHAPTER_TITLES) chapters
    /// (`TooManyChaptersRequested`), nothing else of them. Unknown and hidden ids are left out.
    pub async fn set_chapter_titles(&self, titles: &[ChapterTitleDto]) -> Result<(), ApiError> {
        self.put_unit("api/chapters/titles", titles).await
    }

    /// The ids of the chapters of a serie in order, special ones in their place with the `SpecialChapters` feature.
    pub async fn serie_chapter_ids(&self, serie_id: i64) -> Result<Vec<i64>, ApiError> {
        self.get_json(&format!("api/series/{serie_id}/chapters")).await
    }

    /// The numbers of the chapters of a serie, in order; special chapters have none.
    pub async fn serie_chapter_numbers(&self, serie_id: i64) -> Result<Vec<u32>, ApiError> {
        self.get_json(&format!("api/series/{serie_id}/chapter-numbers")).await
    }

    /// The ids of every chapter the caller may see.
    pub async fn chapter_ids(&self) -> Result<Vec<i64>, ApiError> {
        self.get_json("api/chapters").await
    }

    pub async fn chapters(&self, ids: &[i64]) -> Result<Vec<ChapterDto>, ApiError> {
        self.lookup("api/chapters/lookup", ids).await
    }

    /// The size of every page, in page order, so a reader can lay a chapter out before any image arrives.
    pub async fn chapter_page_sizes(&self, chapter_id: i64) -> Result<Vec<PageSizeDto>, ApiError> {
        self.get_json(&format!("api/chapters/{chapter_id}/page-sizes")).await
    }

    /// The encoded image of a page, numbered from 0.
    pub async fn chapter_page(&self, chapter_id: i64, number: u32) -> Result<Vec<u8>, ApiError> {
        self.get_bytes(&format!("api/chapters/{chapter_id}/pages/{number}"))
            .await
    }

    /// The cbz of a chapter, whole.
    pub async fn chapter_archive(&self, chapter_id: i64) -> Result<Vec<u8>, ApiError> {
        self.get_bytes_within(&format!("api/chapters/{chapter_id}/archive"), ARCHIVE_TIMEOUT)
            .await
    }

    /// Deletes the chapter and its file. `ServerBusy` while the folder of its serie is in use.
    pub async fn delete_chapter(&self, chapter_id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/chapters/{chapter_id}")).await
    }
}
