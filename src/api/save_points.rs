use crate::dto::save_point::{
    DirectoryListingDto, DirectoryRequestDto, SavePointCreateDto, SavePointDeletionDto, SavePointDeletionPreviewDto,
    SavePointDto,
};
use reqwest::Method;

use super::{ApiError, MEASURE_TIMEOUT, ManaxApi, log_failure, read_json};

impl ManaxApi {
    pub async fn save_point_ids(&self) -> Result<Vec<i64>, ApiError> {
        self.get_json("api/save-points").await
    }

    pub async fn save_point(&self, id: i64) -> Result<SavePointDto, ApiError> {
        self.get_json(&format!("api/save-points/{id}")).await
    }

    /// The folders in a folder of the server (the owner only), an empty path for the root. Refused with
    /// `SavePointPathDoesNotExist` for one that cannot be read.
    pub async fn directories(&self, path: &str) -> Result<DirectoryListingDto, ApiError> {
        let body = DirectoryRequestDto { path: path.to_owned() };
        self.post_json("api/filesystem", &body).await
    }

    /// Returns the id of the new save point. Refused with `SavePointPathDoesNotExist`, `SavePointAlreadyExists` or
    /// `SavePointCannotBeNested`.
    pub async fn create_save_point(&self, save_point: &SavePointCreateDto) -> Result<i64, ApiError> {
        self.post_json("api/save-points", save_point).await
    }

    /// Starts moving its series to the other save points, after which it is deleted: success means started, the
    /// progress and the outcome are notified. `SavePointDeletionInProgress` while another deletion runs.
    pub async fn delete_save_point(&self, id: i64) -> Result<(), ApiError> {
        let url = self.url(&format!("api/save-points/{id}"))?;
        self.send(&Method::DELETE, &url, |http| {
            // The server measures the series before answering.
            http.delete(url.clone()).timeout(MEASURE_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// What deleting the save point would move, and why it would be refused if it would. Starts nothing.
    pub async fn save_point_deletion_preview(&self, id: i64) -> Result<SavePointDeletionPreviewDto, ApiError> {
        let url = self.url(&format!("api/save-points/{id}/deletion-preview"))?;
        let response = self
            .send(&Method::GET, &url, |http| {
                http.get(url.clone()).timeout(MEASURE_TIMEOUT)
            })
            .await?;
        read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::GET, &url, error))
    }

    /// The deletions running, to catch up on missed notifications.
    pub async fn save_point_deletions(&self) -> Result<Vec<SavePointDeletionDto>, ApiError> {
        self.get_json("api/save-points/deletions").await
    }
}
