use crate::dto::volume::{SerieVolumesEditDto, VolumeCreateDto, VolumeDto, VolumeUpdateDto};

use super::{ApiError, ManaxApi};

impl ManaxApi {
    /// The volumes of a serie, by first chapter.
    pub async fn serie_volumes(&self, serie_id: i64) -> Result<Vec<VolumeDto>, ApiError> {
        self.get_json(&format!("api/series/{serie_id}/volumes")).await
    }

    /// Deletes, changes and creates volumes of a serie at once, all or nothing. The ranges are checked as the volumes
    /// end up, so volumes can trade ranges: `InvalidVolumeData` for an end before its start, `VolumesCannotOverlap`.
    /// Deleting needs `DeleteVolumes` too.
    pub async fn edit_serie_volumes(&self, serie_id: i64, edit: &SerieVolumesEditDto) -> Result<(), ApiError> {
        self.put_unit(&format!("api/series/{serie_id}/volumes"), edit).await
    }

    pub async fn volume(&self, id: i64) -> Result<VolumeDto, ApiError> {
        self.get_json(&format!("api/volumes/{id}")).await
    }

    /// Returns the id of the new volume. Refused with `InvalidVolumeData` for an end before its start,
    /// `VolumesCannotOverlap` when it overlaps another volume of the serie.
    pub async fn create_volume(&self, volume: &VolumeCreateDto) -> Result<i64, ApiError> {
        self.post_json("api/volumes", volume).await
    }

    /// Refused with `InvalidVolumeData` for an end before its start, `VolumesCannotOverlap` when it overlaps another
    /// volume of the serie.
    pub async fn update_volume(&self, id: i64, volume: &VolumeUpdateDto) -> Result<(), ApiError> {
        self.put_unit(&format!("api/volumes/{id}"), volume).await
    }

    /// Its chapters are kept.
    pub async fn delete_volume(&self, id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/volumes/{id}")).await
    }
}
