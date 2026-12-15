use crate::dto::source::{SerieSourceLinkDto, SourceDefinition, SourcePluginDto};

use super::{ApiError, ManaxApi};

impl ManaxApi {
    /// The source plugins of the server. Owner only.
    pub async fn source_plugins(&self) -> Result<Vec<SourcePluginDto>, ApiError> {
        self.get_json("api/source-plugins").await
    }

    /// Returns the id of the new plugin. Refused with `InvalidSourcePluginData` for a plugin that does not check,
    /// `SourcePluginAlreadyExists` when one has its key. Owner only.
    pub async fn create_source_plugin(&self, definition: &SourceDefinition) -> Result<i64, ApiError> {
        self.post_json("api/source-plugins", definition).await
    }

    /// Replaces a plugin; the series matched with it stay matched. Refused with `SourcePluginDoesNotExist`,
    /// `InvalidSourcePluginData`, `SourcePluginAlreadyExists`. Owner only.
    pub async fn update_source_plugin(&self, id: i64, definition: &SourceDefinition) -> Result<(), ApiError> {
        self.put_unit(&format!("api/source-plugins/{id}"), definition).await
    }

    /// Deletes a plugin and what was matched with it. Refused with `SourcePluginDoesNotExist`. Owner only.
    pub async fn delete_source_plugin(&self, id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/source-plugins/{id}")).await
    }

    /// The source entries the series the caller may see were matched to with a plugin. Owner only.
    pub async fn source_links(&self, plugin_id: i64) -> Result<Vec<SerieSourceLinkDto>, ApiError> {
        self.get_json(&format!("api/source-plugins/{plugin_id}/links")).await
    }

    /// Matches a serie to a source entry, replacing its match. Refused with `SourcePluginDoesNotExist`,
    /// `SerieDoesNotExist`, `InvalidSerieSourceLinkData`. Owner only.
    pub async fn set_source_link(&self, plugin_id: i64, link: &SerieSourceLinkDto) -> Result<(), ApiError> {
        self.put_unit(&format!("api/source-plugins/{plugin_id}/links"), link)
            .await
    }

    /// Forgets the match of a serie; nothing happens when it has none. Refused with `SourcePluginDoesNotExist`.
    /// Owner only.
    pub async fn delete_source_link(&self, plugin_id: i64, serie_id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/source-plugins/{plugin_id}/links/{serie_id}"))
            .await
    }
}
