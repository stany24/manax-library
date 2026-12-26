//! One action on many series. Each call is cut into requests of at most the route's maximum, and gives the series
//! that were not changed; an error stops at the request that failed, those before it being done.

use reqwest::Method;
use serde::Serialize;

use crate::dto::batch::{
    BatchFailureDto, BatchResultDto, MAX_BATCH_DELETE, MAX_BATCH_SERIES, SeriesCategoriesDto, SeriesDeleteDto,
    SeriesEditDto, SeriesRankDto, SeriesReadDto,
};

use super::{ApiError, BATCH_TIMEOUT, ManaxApi, log_failure, read_json};

impl ManaxApi {
    /// Marks every chapter of the series as read or unread.
    pub async fn mark_series(&self, serie_ids: &[i64], read: bool) -> Result<Vec<BatchFailureDto>, ApiError> {
        self.batch("api/me/reads/series", serie_ids, MAX_BATCH_SERIES, |serie_ids| {
            SeriesReadDto { serie_ids, read }
        })
        .await
    }

    /// Changes fields of the series of `edit`. Refused with `InvalidRequest` when it changes nothing, and with
    /// `LibraryDoesNotExist`, `TagDoesNotExist` or `AgeRatingDoesNotExist` for an unknown target.
    pub async fn edit_series(&self, edit: &SeriesEditDto) -> Result<Vec<BatchFailureDto>, ApiError> {
        self.batch(
            "api/series/batch/edit",
            &edit.serie_ids,
            MAX_BATCH_SERIES,
            |serie_ids| SeriesEditDto {
                serie_ids,
                ..edit.clone()
            },
        )
        .await
    }

    /// Deletes the series with their folders.
    pub async fn delete_series(&self, serie_ids: &[i64]) -> Result<Vec<BatchFailureDto>, ApiError> {
        self.batch("api/series/batch/delete", serie_ids, MAX_BATCH_DELETE, |serie_ids| {
            SeriesDeleteDto { serie_ids }
        })
        .await
    }

    /// Refused with `UserCategoryDoesNotExist`.
    pub async fn categorize_series(&self, change: &SeriesCategoriesDto) -> Result<Vec<BatchFailureDto>, ApiError> {
        self.batch(
            "api/me/categories/series",
            &change.serie_ids,
            MAX_BATCH_SERIES,
            |serie_ids| SeriesCategoriesDto {
                serie_ids,
                ..change.clone()
            },
        )
        .await
    }

    /// Ranks the series, or drops their rank with `None`. Refused with `RankDoesNotExist`.
    pub async fn rank_series(&self, serie_ids: &[i64], rank_id: Option<i64>) -> Result<Vec<BatchFailureDto>, ApiError> {
        self.batch("api/me/ranks/series", serie_ids, MAX_BATCH_SERIES, |serie_ids| {
            SeriesRankDto { serie_ids, rank_id }
        })
        .await
    }

    async fn batch<B: Serialize>(
        &self,
        path: &str,
        serie_ids: &[i64],
        most: usize,
        body: impl Fn(Vec<i64>) -> B,
    ) -> Result<Vec<BatchFailureDto>, ApiError> {
        let url = self.url(path)?;
        let mut failed = Vec::new();
        for ids in serie_ids.chunks(most) {
            let body = body(ids.to_vec());
            let response = self
                .send(&Method::POST, &url, |http| {
                    http.post(url.clone()).json(&body).timeout(BATCH_TIMEOUT)
                })
                .await?;
            let result: BatchResultDto = read_json(response)
                .await
                .inspect_err(|error| log_failure(&Method::POST, &url, error))?;
            failed.extend(result.failed);
        }
        Ok(failed)
    }
}
