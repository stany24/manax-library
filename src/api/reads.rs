use crate::dto::read::{ContinueReadingDto, ReadCreateDto, ReadDto, SerieProgressDto};
use crate::dto::stats::{ServerStatsDto, UserStatsDto};
use reqwest::Method;

use super::{ApiError, MEASURE_TIMEOUT, ManaxApi, log_failure, read_json, with_max_age_rating};

impl ManaxApi {
    /// The reads of the signed-in user in a serie, one per chapter started.
    pub async fn serie_reads(&self, serie_id: i64) -> Result<Vec<ReadDto>, ApiError> {
        self.get_json(&format!("api/series/{serie_id}/reads")).await
    }

    /// Records how far the signed-in user read a chapter. A finished chapter stays as it is.
    pub async fn mark_as_read(&self, read: &ReadCreateDto) -> Result<(), ApiError> {
        self.post_unit("api/me/reads", Some(read)).await
    }

    /// Records a read another user made elsewhere (a migration), for the owner alone. A read as far or further is left
    /// as it is, and the history is not touched.
    pub async fn mark_as_read_for(&self, user_id: i64, read: &ReadCreateDto) -> Result<(), ApiError> {
        self.post_unit(&format!("api/users/{user_id}/reads"), Some(read)).await
    }

    /// Finishes every chapter of the serie numbered before this one, leaving finished ones alone.
    pub async fn mark_previous_as_read(&self, chapter_id: i64) -> Result<(), ApiError> {
        self.post_unit(&format!("api/me/reads/before/{chapter_id}"), None::<&()>)
            .await
    }

    pub async fn mark_as_unread(&self, chapter_id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/me/reads/{chapter_id}")).await
    }

    /// The series the signed-in user is reading, last read first; the server takes `count` from 1 to 100.
    ///
    /// `max_age_rating` is the `value` of an age rating, not its id: series rated above it are left out before the count
    /// applies, unrated ones stay. It only narrows what the user may see, never widens it.
    pub async fn continue_reading(
        &self,
        count: u32,
        max_age_rating: Option<i32>,
    ) -> Result<Vec<ContinueReadingDto>, ApiError> {
        let path = format!("api/me/continue-reading?count={count}");
        self.get_json(&with_max_age_rating(path, max_age_rating)).await
    }

    /// How far the signed-in user is in each serie they started.
    pub async fn my_progress(&self) -> Result<Vec<SerieProgressDto>, ApiError> {
        self.get_json("api/me/progress").await
    }

    /// The reading statistics of the signed-in user.
    pub async fn my_stats(&self) -> Result<UserStatsDto, ApiError> {
        self.get_json("api/me/stats").await
    }

    /// The statistics of the whole server. Measuring the save points walks their files, so the call may take long.
    pub async fn server_stats(&self) -> Result<ServerStatsDto, ApiError> {
        let url = self.url("api/stats")?;
        let response = self
            .send(&Method::GET, &url, |http| {
                http.get(url.clone()).timeout(MEASURE_TIMEOUT)
            })
            .await?;
        read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::GET, &url, error))
    }
}
