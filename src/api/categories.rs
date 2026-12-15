use crate::dto::user_category::{UserCategoryCreateDto, UserCategoryDto, UserCategoryUpdateDto};
use reqwest::Method;

use super::{ApiError, CALL_TIMEOUT, ManaxApi};

impl ManaxApi {
    /// The categories of the signed-in user in their order, each with its series in the order they were added.
    pub async fn my_categories(&self) -> Result<Vec<UserCategoryDto>, ApiError> {
        self.get_json("api/me/categories").await
    }

    /// Returns the id of the new category, placed after the others. Refused with `InvalidUserCategoryData` for a
    /// blank or too long name, `UserCategoryAlreadyExists` when the user has one by that name.
    pub async fn create_category(&self, category: &UserCategoryCreateDto) -> Result<i64, ApiError> {
        self.post_json("api/me/categories", category).await
    }

    /// Renames a category. Refused with `UserCategoryDoesNotExist`, `InvalidUserCategoryData`,
    /// `UserCategoryAlreadyExists`.
    pub async fn update_category(&self, id: i64, category: &UserCategoryUpdateDto) -> Result<(), ApiError> {
        self.put_unit(&format!("api/me/categories/{id}"), category).await
    }

    /// Deletes a category; its series stay where they are. Refused with `UserCategoryDoesNotExist`.
    pub async fn delete_category(&self, id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/me/categories/{id}")).await
    }

    /// Orders the categories: the ids of all of them, each once, in their new order. Refused with
    /// `InvalidUserCategoryData` for any other list.
    pub async fn order_categories(&self, ids: &[i64]) -> Result<(), ApiError> {
        self.put_unit("api/me/categories/order", ids).await
    }

    /// Puts a serie in a category; nothing happens when it is in it. Refused with `UserCategoryDoesNotExist` and
    /// `SerieDoesNotExist`.
    pub async fn add_serie_to_category(&self, id: i64, serie_id: i64) -> Result<(), ApiError> {
        let url = self.url(&format!("api/me/categories/{id}/series/{serie_id}"))?;
        self.send(&Method::PUT, &url, |http| http.put(url.clone()).timeout(CALL_TIMEOUT))
            .await?;
        Ok(())
    }

    /// Takes a serie out of a category; nothing happens when it is not in it. Refused with
    /// `UserCategoryDoesNotExist`.
    pub async fn remove_serie_from_category(&self, id: i64, serie_id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/me/categories/{id}/series/{serie_id}"))
            .await
    }
}
