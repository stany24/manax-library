use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use reqwest::Url;

/// A response kept with the ETag the server gave it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CachedResponse {
    pub etag: String,
    pub content: Vec<u8>,
}

/// Where image responses are kept between runs. An entry is only served after the server answered `304 Not Modified`
/// to its ETag, so a stale or foreign entry is never shown. Best effort: an entry that cannot be read or written is
/// missing.
pub trait ResponseCache: Send + Sync {
    fn get(&self, url: &Url) -> Option<CachedResponse>;
    fn set(&self, url: &Url, response: &CachedResponse);
    fn remove(&self, url: &Url);
    /// Forgets every entry; called when the user signs out.
    fn clear(&self);
}

/// Keeps nothing: the default of `ManaxApi::new`.
pub struct NoCache;

impl ResponseCache for NoCache {
    fn get(&self, _: &Url) -> Option<CachedResponse> {
        None
    }

    fn set(&self, _: &Url, _: &CachedResponse) {}

    fn remove(&self, _: &Url) {}

    fn clear(&self) {}
}

/// One file per URL in `directory`, named by a hash of the URL: the ETag length (u32, little endian), the ETag, then
/// the body. Same layout as the C# `FileResponseCache`.
pub struct FileCache {
    directory: PathBuf,
}

const HEADER_LENGTH: usize = size_of::<u32>();

impl FileCache {
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
        }
    }

    fn path_of(&self, url: &Url) -> PathBuf {
        self.directory
            .join(format!("{:032x}", fnv1a_128(url.as_str().as_bytes())))
    }

    fn write(&self, temporary: &Path, response: &CachedResponse) -> io::Result<()> {
        fs::create_dir_all(&self.directory)?;
        let etag_length = u32::try_from(response.etag.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
        let mut file = fs::File::create(temporary)?;
        file.write_all(&etag_length.to_le_bytes())?;
        file.write_all(response.etag.as_bytes())?;
        file.write_all(&response.content)?;
        file.sync_all()
    }
}

impl ResponseCache for FileCache {
    fn get(&self, url: &Url) -> Option<CachedResponse> {
        let mut file = fs::read(self.path_of(url)).ok()?;
        let etag_length = u32::from_le_bytes(file.get(..HEADER_LENGTH)?.try_into().ok()?) as usize;
        let etag = file.get(HEADER_LENGTH..HEADER_LENGTH.checked_add(etag_length)?)?;
        let etag = String::from_utf8(etag.to_vec()).ok()?;
        let content = file.split_off(HEADER_LENGTH + etag_length);
        Some(CachedResponse { etag, content })
    }

    fn set(&self, url: &Url, response: &CachedResponse) {
        static TEMPORARY: AtomicU64 = AtomicU64::new(0);
        let temporary = self.directory.join(format!(
            "{}-{}.tmp",
            std::process::id(),
            TEMPORARY.fetch_add(1, Ordering::Relaxed)
        ));
        // Readers see the old entry or the new one, never half of it.
        let written = self
            .write(&temporary, response)
            .and_then(|()| fs::rename(&temporary, self.path_of(url)));
        if written.is_err() {
            let _ = fs::remove_file(&temporary);
        }
    }

    fn remove(&self, url: &Url) {
        let _ = fs::remove_file(self.path_of(url));
    }

    fn clear(&self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

/// 128-bit FNV-1a: stable across Rust versions, unlike `DefaultHasher`. A collision is harmless, the entry being
/// revalidated by its ETag.
fn fnv1a_128(bytes: &[u8]) -> u128 {
    const OFFSET: u128 = 0x6c62272e07bb014262b821756295c58d;
    const PRIME: u128 = 0x0000000001000000000000000000013b;
    bytes
        .iter()
        .fold(OFFSET, |hash, byte| (hash ^ u128::from(*byte)).wrapping_mul(PRIME))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(path: &str) -> Url {
        Url::parse("http://localhost:5000/").unwrap().join(path).unwrap()
    }

    fn response(etag: &str, content: &[u8]) -> CachedResponse {
        CachedResponse {
            etag: etag.into(),
            content: content.to_vec(),
        }
    }

    #[test]
    fn fnv1a_128_matches_the_reference_vectors() {
        assert_eq!(fnv1a_128(b""), 0x6c62272e07bb014262b821756295c58d);
        assert_eq!(fnv1a_128(b"a"), 0xd228cb696f1a8caf78912b704e4a8964);
    }

    #[test]
    fn file_cache_keeps_removes_and_clears() {
        let folder = tempfile::tempdir().unwrap();
        let cache = FileCache::new(folder.path().join("cache"));
        let poster = url("api/series/1/poster");
        let banner = url("api/series/1/banner");
        assert_eq!(cache.get(&poster), None);

        cache.set(&poster, &response("\"a\"", b"poster"));
        cache.set(&banner, &response("\"b\"", b"banner"));
        assert_eq!(cache.get(&poster), Some(response("\"a\"", b"poster")));

        cache.set(&poster, &response("\"c\"", b"new"));
        assert_eq!(cache.get(&poster), Some(response("\"c\"", b"new")));

        cache.remove(&poster);
        assert_eq!(cache.get(&poster), None);
        assert!(cache.get(&banner).is_some());

        cache.clear();
        assert_eq!(cache.get(&banner), None);
    }

    #[test]
    fn a_truncated_entry_is_missing() {
        let folder = tempfile::tempdir().unwrap();
        let cache = FileCache::new(folder.path());
        let poster = url("api/series/1/poster");
        fs::write(cache.path_of(&poster), [200, 0, 0, 0, b'x']).unwrap();
        assert_eq!(cache.get(&poster), None);
    }
}
