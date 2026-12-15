use crate::dto::tag::{TagCreateDto, TagDto, TagUpdateDto};

use super::{ApiError, ManaxApi};

impl ManaxApi {
    /// The ids of the tags the caller may see.
    pub async fn tag_ids(&self) -> Result<Vec<i64>, ApiError> {
        self.get_json("api/tags").await
    }

    /// With the ids of its series the caller may see.
    pub async fn tag(&self, id: i64) -> Result<TagDto, ApiError> {
        self.get_json(&format!("api/tags/{id}")).await
    }

    /// Returns the id of the new tag, unrated. Refused with `InvalidTagData` for a blank name, `TagAlreadyExists` when
    /// another tag has the name.
    pub async fn create_tag(&self, tag: &TagCreateDto) -> Result<i64, ApiError> {
        self.post_json("api/tags", tag).await
    }

    /// A new age rating rerates its series. Refused with `InvalidTagData` for a blank name, `TagAlreadyExists` when
    /// another tag has the name.
    pub async fn update_tag(&self, id: i64, tag: &TagUpdateDto) -> Result<(), ApiError> {
        self.put_unit(&format!("api/tags/{id}"), tag).await
    }

    /// Removes it from every serie, which are rerated.
    pub async fn delete_tag(&self, id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/tags/{id}")).await
    }
}
