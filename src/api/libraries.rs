use crate::dto::library::{LibraryCreateDto, LibraryDto, LibraryUpdateDto};

use super::{ApiError, ManaxApi};

impl ManaxApi {
    /// The ids of the libraries the caller may see.
    pub async fn library_ids(&self) -> Result<Vec<i64>, ApiError> {
        self.get_json("api/libraries").await
    }

    pub async fn library(&self, id: i64) -> Result<LibraryDto, ApiError> {
        self.get_json(&format!("api/libraries/{id}")).await
    }

    /// Returns the id of the new library. Refused with `InvalidLibraryData` for a blank name, `LibraryAlreadyExists`
    /// when another library has the name.
    pub async fn create_library(&self, library: &LibraryCreateDto) -> Result<i64, ApiError> {
        self.post_json("api/libraries", library).await
    }

    /// Refused with `InvalidLibraryData` for a blank name, `LibraryAlreadyExists` when another library has the name.
    pub async fn update_library(&self, id: i64, library: &LibraryUpdateDto) -> Result<(), ApiError> {
        self.put_unit(&format!("api/libraries/{id}"), library).await
    }

    /// Its series are kept, without a library.
    pub async fn delete_library(&self, id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/libraries/{id}")).await
    }
}
