use crate::dto::age_rating::{AgeRatingCreateDto, AgeRatingDto, AgeRatingUpdateDto};
use crate::dto::rank::{RankCreateDto, RankDeletionAction, RankDto, RankUpdateDto, UserRankCreateDto, UserRankDto};

use super::{ApiError, ManaxApi, with_query};

impl ManaxApi {
    /// Every age rating. Refused with `FeatureDisabled` while the `AgeRating` feature is off.
    pub async fn age_ratings(&self) -> Result<Vec<AgeRatingDto>, ApiError> {
        self.get_json("api/age-ratings").await
    }

    /// Returns the id of the new age rating. Refused with `InvalidAgeRatingData` for a blank name or a value below 0.
    pub async fn create_age_rating(&self, rating: &AgeRatingCreateDto) -> Result<i64, ApiError> {
        self.post_json("api/age-ratings", rating).await
    }

    /// A new value rerates every serie rated through its tags or library. Refused with `InvalidAgeRatingData` for a
    /// blank name or a value below 0.
    pub async fn update_age_rating(&self, id: i64, rating: &AgeRatingUpdateDto) -> Result<(), ApiError> {
        self.put_unit(&format!("api/age-ratings/{id}"), rating).await
    }

    /// Refused with `AgeRatingInUse` while a user, serie, tag or library has it.
    pub async fn delete_age_rating(&self, id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/age-ratings/{id}")).await
    }

    /// Every rank. Refused with `FeatureDisabled` while the `Ranks` feature is off.
    pub async fn ranks(&self) -> Result<Vec<RankDto>, ApiError> {
        self.get_json("api/ranks").await
    }

    /// Returns the id of the new rank. Refused with `InvalidRankData` for a blank name, `RankAlreadyExists` when
    /// another rank has the name or the value.
    pub async fn create_rank(&self, rank: &RankCreateDto) -> Result<i64, ApiError> {
        self.post_json("api/ranks", rank).await
    }

    /// Refused with `RankDoesNotExist`, `InvalidRankData` for a blank name, `RankAlreadyExists` when another rank has
    /// the name or the value.
    pub async fn update_rank(&self, id: i64, rank: &RankUpdateDto) -> Result<(), ApiError> {
        self.put_unit(&format!("api/ranks/{id}"), rank).await
    }

    /// `action` tells what becomes of the series users gave the rank. Refused with `RankDoesNotExist`, and with
    /// `NoRankToMoveTo` for a move with no rank above or below.
    pub async fn delete_rank(&self, id: i64, action: RankDeletionAction) -> Result<(), ApiError> {
        self.delete_unit(&with_query(&format!("api/ranks/{id}"), &[("action", action.as_str())])?)
            .await
    }

    /// The ranks the signed-in user gave series.
    pub async fn my_ranks(&self) -> Result<Vec<UserRankDto>, ApiError> {
        self.get_json("api/me/ranks").await
    }

    /// Replaces the rank the signed-in user gave the serie, if any.
    pub async fn set_my_rank(&self, rank: &UserRankCreateDto) -> Result<(), ApiError> {
        self.post_unit("api/me/ranks", Some(rank)).await
    }

    /// Drops the rank the signed-in user gave the serie; nothing to drop is no error. Refused with
    /// `SerieDoesNotExist` for an unknown or hidden serie.
    pub async fn remove_my_rank(&self, serie_id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/me/ranks/{serie_id}")).await
    }
}
