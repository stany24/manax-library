mod cache;
mod error;
mod notifications;
#[cfg(test)]
mod request_tests;

use std::hash::{BuildHasher, RandomState};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use reqwest::header::HeaderValue;
use reqwest::header::{ETAG, IF_NONE_MATCH, RETRY_AFTER};
use reqwest::multipart::{Form, Part};
use reqwest::{Client, Method, RequestBuilder, Response, StatusCode, Url};
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::sync::watch;

pub use cache::{CachedResponse, FileCache, NoCache, ResponseCache};
pub use error::ApiError;

use crate::ErrorCode;
use crate::dto::age_rating::{AgeRatingCreateDto, AgeRatingDto, AgeRatingUpdateDto};
use crate::dto::chapter::{ChapterDto, NewChapterDto, PageSizeDto};
use crate::dto::feature::Feature;
use crate::dto::issue::{
    IssueChapterAutomaticDto, IssueChapterReportedCreateDto, IssueChapterReportedDto, IssueReportedTypeDto,
    IssueSerieAutomaticDto, IssueSerieReportedCreateDto, IssueSerieReportedDto,
};
use crate::dto::library::{LibraryCreateDto, LibraryDto, LibraryUpdateDto};
use crate::dto::permission::Permission;
use crate::dto::person::{PersonCreateDto, PersonDto, PersonUpdateDto};
use crate::dto::person_role::{PersonRoleCreateDto, PersonRoleDto, PersonRoleUpdateDto};
use crate::dto::rank::{RankCreateDto, RankDeletionAction, RankDto, RankUpdateDto, UserRankCreateDto, UserRankDto};
use crate::dto::read::{ContinueReadingDto, ReadCreateDto, ReadDto, SerieProgressDto};
use crate::dto::save_point::{
    DirectoryListingDto, DirectoryRequestDto, SavePointCreateDto, SavePointDeletionDto, SavePointDeletionPreviewDto,
    SavePointDto,
};
use crate::dto::search::Search;
use crate::dto::serie::{SerieCreateDto, SerieDto, SerieRelationDto, SerieUpdateDto};
use crate::dto::serie_link::{SerieLinkCandidateDto, SerieLinkDto};
use crate::dto::setting::SettingsDataDto;
use crate::dto::source::{SerieSourceLinkDto, SourceDefinition, SourcePluginDto};
use crate::dto::stats::{ServerStatsDto, UserStatsDto};
use crate::dto::tag::{TagCreateDto, TagDto, TagUpdateDto};
use crate::dto::user::{
    TokenRefreshRequestDto, UserCreateDto, UserDto, UserLoginDto, UserLoginResultDto, UserPasswordChangeDto,
    UserUpdateDto,
};
use crate::dto::user_category::{UserCategoryCreateDto, UserCategoryDto, UserCategoryUpdateDto};
use crate::dto::volume::{SerieVolumesEditDto, VolumeCreateDto, VolumeDto, VolumeUpdateDto};
use crate::logging::LogName;

const CALL_TIMEOUT: Duration = Duration::from_secs(5);
/// For the calls that walk the files of a save point.
const MEASURE_TIMEOUT: Duration = Duration::from_secs(300);
/// Pages and posters are larger, and the server reads them out of an archive.
const IMAGE_TIMEOUT: Duration = Duration::from_secs(30);
/// A whole chapter: hundreds of MB on a slow link.
const ARCHIVE_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// The most ids `lookup` endpoints take at once.
const LOOKUP_BATCH: usize = 1000;
/// Rate-limited calls wait for the server's Retry-After this many times, when it is short.
const RATE_LIMIT_RETRIES: u32 = 3;
const MAX_RATE_LIMIT_WAIT: Duration = Duration::from_secs(10);
/// An image is sent whole, then checked before the server answers.
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(60);
/// A server busy with the folder of a serie is asked again this many times, after about `BUSY_DELAY`.
const BUSY_RETRIES: u32 = 20;
const BUSY_DELAY: Duration = Duration::from_secs(3);

#[derive(Clone)]
struct Tokens {
    access: String,
    refresh: String,
}

#[derive(Default)]
struct Session {
    tokens: Option<Tokens>,
    /// Moves each time the tokens are replaced, so concurrent rejections refresh only once.
    generation: u64,
}

/// The typed client of the Manax API. Cheap to share behind an `Arc`; every call may run concurrently.
pub struct ManaxApi {
    http: Client,
    base: Url,
    session: RwLock<Session>,
    refreshing: tokio::sync::Mutex<()>,
    /// The refresh token of the session, `None` once it is over. Sent under the session lock, so in the same order.
    refresh_token: watch::Sender<Option<String>>,
    /// Posters and banners, revalidated by ETag. Cleared on sign-out.
    cache: Arc<dyn ResponseCache>,
    /// `BUSY_DELAY`, shorter in tests.
    busy_delay: Duration,
}

impl ManaxApi {
    /// Without a cache: every image is downloaded each time.
    pub fn new(address: &str) -> Result<Self, ApiError> {
        Self::with_cache(address, Arc::new(NoCache))
    }

    /// Keeps posters and banners in `cache`, cleared when the user signs out.
    pub fn with_cache(address: &str, cache: Arc<dyn ResponseCache>) -> Result<Self, ApiError> {
        let address = address.trim();
        let address = if address.contains("://") {
            address.to_owned()
        } else {
            format!("http://{address}")
        };
        let mut base = Url::parse(&address).map_err(|_| ApiError::InvalidAddress)?;
        if !matches!(base.scheme(), "http" | "https") || base.host().is_none() {
            return Err(ApiError::InvalidAddress);
        }
        if !base.path().ends_with('/') {
            base.set_path(&format!("{}/", base.path()));
        }
        let http = Client::builder()
            .pool_idle_timeout(Duration::from_secs(90))
            .build()
            .map_err(ApiError::from)?;
        Ok(Self {
            http,
            base,
            session: RwLock::default(),
            refreshing: tokio::sync::Mutex::new(()),
            refresh_token: watch::Sender::new(None),
            cache,
            busy_delay: BUSY_DELAY,
        })
    }

    /// The server's `host[:port]`, the port left out when it is the scheme's default.
    pub fn authority(&self) -> String {
        let host = self.base.host_str().unwrap_or_default();
        match self.base.port() {
            Some(port) => format!("{host}:{port}"),
            None => host.to_owned(),
        }
    }

    pub fn is_signed_in(&self) -> bool {
        self.session.read().unwrap().tokens.is_some()
    }

    /// Forgets the tokens and clears the cache without telling the server: the session stays open there.
    pub fn sign_out(&self) {
        self.set_tokens(None);
        self.cache.clear();
    }

    /// The refresh token of the current session, for a client remembering it to `resume` later.
    pub fn refresh_token(&self) -> Option<String> {
        self.session
            .read()
            .unwrap()
            .tokens
            .as_ref()
            .map(|tokens| tokens.refresh.clone())
    }

    /// Follows the refresh token: the server replaces it on every refresh, so a client remembering it saves each new
    /// one. `None` once the session is over (signed out, or refused by the server).
    pub fn refresh_token_changes(&self) -> watch::Receiver<Option<String>> {
        self.refresh_token.subscribe()
    }

    /// On a server with no user yet, claims it instead.
    pub async fn login(&self, username: &str, password: &str) -> Result<UserDto, ApiError> {
        self.sign_in("api/auth/login", &credentials(username, password)).await
    }

    /// Whether the server has no user yet, without signing in. `None` when it does not tell.
    pub async fn can_claim(&self) -> Result<Option<bool>, ApiError> {
        let url = self.url("api/auth/claim")?;
        let result = async {
            let response = self.http.get(url.clone()).timeout(CALL_TIMEOUT).send().await?;
            read_json(checked(response).await?).await
        }
        .await;
        match result {
            Ok(claimable) => Ok(Some(claimable)),
            // No such route, or a web page in its place.
            Err(ApiError::Decode(_)) => Ok(None),
            Err(error) if matches!(error.status().map(|status| status.as_u16()), Some(404 | 405)) => Ok(None),
            Err(error) => {
                log_failure(&Method::GET, &url, &error);
                Err(error)
            }
        }
    }

    /// Becomes the owner of a server with no user yet. Refused with `ServerAlreadyClaimed` afterwards.
    pub async fn claim(&self, username: &str, password: &str) -> Result<UserDto, ApiError> {
        self.sign_in("api/auth/claim", &credentials(username, password)).await
    }

    /// Resumes a remembered session on start-up; the server counts it as signing in.
    pub async fn resume(&self, refresh_token: &str) -> Result<UserDto, ApiError> {
        let body = TokenRefreshRequestDto {
            refresh_token: refresh_token.to_owned(),
        };
        self.sign_in("api/auth/resume", &body).await
    }

    /// Ends this session on the server. The tokens are forgotten and the cache cleared even when the call fails.
    pub async fn logout(&self) -> Result<(), ApiError> {
        self.sign_out_at("api/auth/logout").await
    }

    /// Ends every session of the user, on every device. The tokens are forgotten and the cache cleared even when the
    /// call fails.
    pub async fn logout_everywhere(&self) -> Result<(), ApiError> {
        self.sign_out_at("api/auth/logout-everywhere").await
    }

    /// Every session of the user ends; this one goes on with the new tokens the server answers.
    pub async fn change_password(&self, current_password: &str, new_password: &str) -> Result<UserDto, ApiError> {
        let body = UserPasswordChangeDto {
            current_password: current_password.to_owned(),
            new_password: new_password.to_owned(),
        };
        let url = self.url("api/me/password")?;
        let response = self
            .send(&Method::PUT, &url, |http| {
                http.put(url.clone()).json(&body).timeout(CALL_TIMEOUT)
            })
            .await?;
        let result: UserLoginResultDto = read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::PUT, &url, error))?;
        Ok(self.install(result))
    }

    /// The permissions of the signed-in user.
    pub async fn my_permissions(&self) -> Result<Vec<Permission>, ApiError> {
        Ok(known(self.get_json("api/me/permissions").await?))
    }

    /// The ids of every user.
    pub async fn user_ids(&self) -> Result<Vec<i64>, ApiError> {
        self.get_json("api/users").await
    }

    pub async fn user(&self, id: i64) -> Result<UserDto, ApiError> {
        self.get_json(&format!("api/users/{id}")).await
    }

    /// Returns the id of the new user, who gets the default permissions of their role. Refused with
    /// `CannotSetRoleHigherThanSelf` for a role not below the caller's, `UserAlreadyExists` for a taken username.
    pub async fn create_user(&self, user: &UserCreateDto) -> Result<i64, ApiError> {
        let url = self.url("api/users")?;
        let response = self
            .send(&Method::POST, &url, |http| {
                http.post(url.clone()).json(user).timeout(CALL_TIMEOUT)
            })
            .await?;
        read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::POST, &url, error))
    }

    /// Refused with `CannotSetRoleHigherThanSelf` for the caller, a user or a role not below the caller's.
    pub async fn update_user(&self, id: i64, user: &UserUpdateDto) -> Result<(), ApiError> {
        let url = self.url(&format!("api/users/{id}"))?;
        self.send(&Method::PUT, &url, |http| {
            http.put(url.clone()).json(user).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// Gives the user a generated password, returned, and ends every session of theirs.
    pub async fn reset_password(&self, id: i64) -> Result<String, ApiError> {
        let url = self.url(&format!("api/users/{id}/password-reset"))?;
        let response = self
            .send(&Method::POST, &url, |http| http.post(url.clone()).timeout(CALL_TIMEOUT))
            .await?;
        response
            .text()
            .await
            .map_err(ApiError::from)
            .inspect_err(|error| log_failure(&Method::POST, &url, error))
    }

    /// Refused with `CannotDeleteSelf` for the caller, `CannotSetRoleHigherThanSelf` for a user not below them.
    pub async fn delete_user(&self, id: i64) -> Result<(), ApiError> {
        let url = self.url(&format!("api/users/{id}"))?;
        self.send(&Method::DELETE, &url, |http| {
            http.delete(url.clone()).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// Codes that are no permission, such as the retired ones, are left out.
    pub async fn user_permissions(&self, id: i64) -> Result<Vec<Permission>, ApiError> {
        Ok(known(self.get_json(&format!("api/users/{id}/permissions")).await?))
    }

    /// Replaces the permissions of a user; `WritePermissions` is never given this way.
    pub async fn set_user_permissions(&self, id: i64, permissions: &[Permission]) -> Result<(), ApiError> {
        let url = self.url(&format!("api/users/{id}/permissions"))?;
        self.send(&Method::PUT, &url, |http| {
            http.put(url.clone()).json(permissions).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// Every optional feature and whether it is on.
    pub async fn features(&self) -> Result<Vec<Feature>, ApiError> {
        self.get_json("api/features").await
    }

    /// Switches these features; the others are left as they are.
    pub async fn set_features(&self, features: &[Feature]) -> Result<(), ApiError> {
        let url = self.url("api/features")?;
        self.send(&Method::PUT, &url, |http| {
            http.put(url.clone()).json(features).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    pub async fn save_point_ids(&self) -> Result<Vec<i64>, ApiError> {
        self.get_json("api/save-points").await
    }

    pub async fn save_point(&self, id: i64) -> Result<SavePointDto, ApiError> {
        self.get_json(&format!("api/save-points/{id}")).await
    }

    /// The folders in a folder of the server (the owner only), an empty path for the root. Refused with
    /// `SavePointPathDoesNotExist` for one that cannot be read.
    pub async fn directories(&self, path: &str) -> Result<DirectoryListingDto, ApiError> {
        let url = self.url("api/filesystem")?;
        let body = DirectoryRequestDto { path: path.to_owned() };
        let response = self
            .send(&Method::POST, &url, |http| {
                http.post(url.clone()).json(&body).timeout(CALL_TIMEOUT)
            })
            .await?;
        read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::POST, &url, error))
    }

    /// Returns the id of the new save point. Refused with `SavePointPathDoesNotExist`, `SavePointAlreadyExists` or
    /// `SavePointCannotBeNested`.
    pub async fn create_save_point(&self, save_point: &SavePointCreateDto) -> Result<i64, ApiError> {
        self.post_id("api/save-points", save_point).await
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

    /// Every age rating. Refused with `FeatureDisabled` while the `AgeRating` feature is off.
    pub async fn age_ratings(&self) -> Result<Vec<AgeRatingDto>, ApiError> {
        self.get_json("api/age-ratings").await
    }

    /// Returns the id of the new age rating. Refused with `InvalidAgeRatingData` for a blank name or a value below 0.
    pub async fn create_age_rating(&self, rating: &AgeRatingCreateDto) -> Result<i64, ApiError> {
        let url = self.url("api/age-ratings")?;
        let response = self
            .send(&Method::POST, &url, |http| {
                http.post(url.clone()).json(rating).timeout(CALL_TIMEOUT)
            })
            .await?;
        read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::POST, &url, error))
    }

    /// A new value rerates every serie rated through its tags or library. Refused with `InvalidAgeRatingData` for a
    /// blank name or a value below 0.
    pub async fn update_age_rating(&self, id: i64, rating: &AgeRatingUpdateDto) -> Result<(), ApiError> {
        let url = self.url(&format!("api/age-ratings/{id}"))?;
        self.send(&Method::PUT, &url, |http| {
            http.put(url.clone()).json(rating).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// Refused with `AgeRatingInUse` while a user, serie, tag or library has it.
    pub async fn delete_age_rating(&self, id: i64) -> Result<(), ApiError> {
        let url = self.url(&format!("api/age-ratings/{id}"))?;
        self.send(&Method::DELETE, &url, |http| {
            http.delete(url.clone()).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// Every rank. Refused with `FeatureDisabled` while the `Ranks` feature is off.
    pub async fn ranks(&self) -> Result<Vec<RankDto>, ApiError> {
        self.get_json("api/ranks").await
    }

    /// Returns the id of the new rank. Refused with `InvalidRankData` for a blank name, `RankAlreadyExists` when
    /// another rank has the name or the value.
    pub async fn create_rank(&self, rank: &RankCreateDto) -> Result<i64, ApiError> {
        let url = self.url("api/ranks")?;
        let response = self
            .send(&Method::POST, &url, |http| {
                http.post(url.clone()).json(rank).timeout(CALL_TIMEOUT)
            })
            .await?;
        read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::POST, &url, error))
    }

    /// Refused with `RankDoesNotExist`, `InvalidRankData` for a blank name, `RankAlreadyExists` when another rank has
    /// the name or the value.
    pub async fn update_rank(&self, id: i64, rank: &RankUpdateDto) -> Result<(), ApiError> {
        let url = self.url(&format!("api/ranks/{id}"))?;
        self.send(&Method::PUT, &url, |http| {
            http.put(url.clone()).json(rank).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// `action` tells what becomes of the series users gave the rank. Refused with `RankDoesNotExist`, and with
    /// `NoRankToMoveTo` for a move with no rank above or below.
    pub async fn delete_rank(&self, id: i64, action: RankDeletionAction) -> Result<(), ApiError> {
        let url = self.url(&with_query(&format!("api/ranks/{id}"), &[("action", action.as_str())])?)?;
        self.send(&Method::DELETE, &url, |http| {
            http.delete(url.clone()).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// The ranks the signed-in user gave series.
    pub async fn my_ranks(&self) -> Result<Vec<UserRankDto>, ApiError> {
        self.get_json("api/me/ranks").await
    }

    /// Replaces the rank the signed-in user gave the serie, if any.
    pub async fn set_my_rank(&self, rank: &UserRankCreateDto) -> Result<(), ApiError> {
        let url = self.url("api/me/ranks")?;
        self.send(&Method::POST, &url, |http| {
            http.post(url.clone()).json(rank).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// Drops the rank the signed-in user gave the serie; nothing to drop is no error. Refused with
    /// `SerieDoesNotExist` for an unknown or hidden serie.
    pub async fn remove_my_rank(&self, serie_id: i64) -> Result<(), ApiError> {
        let url = self.url(&format!("api/me/ranks/{serie_id}"))?;
        self.send(&Method::DELETE, &url, |http| {
            http.delete(url.clone()).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// The categories of the signed-in user in their order, each with its series in the order they were added.
    pub async fn my_categories(&self) -> Result<Vec<UserCategoryDto>, ApiError> {
        self.get_json("api/me/categories").await
    }

    /// Returns the id of the new category, placed after the others. Refused with `InvalidUserCategoryData` for a
    /// blank or too long name, `UserCategoryAlreadyExists` when the user has one by that name.
    pub async fn create_category(&self, category: &UserCategoryCreateDto) -> Result<i64, ApiError> {
        let url = self.url("api/me/categories")?;
        let response = self
            .send(&Method::POST, &url, |http| {
                http.post(url.clone()).json(category).timeout(CALL_TIMEOUT)
            })
            .await?;
        read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::POST, &url, error))
    }

    /// Renames a category. Refused with `UserCategoryDoesNotExist`, `InvalidUserCategoryData`,
    /// `UserCategoryAlreadyExists`.
    pub async fn update_category(&self, id: i64, category: &UserCategoryUpdateDto) -> Result<(), ApiError> {
        let url = self.url(&format!("api/me/categories/{id}"))?;
        self.send(&Method::PUT, &url, |http| {
            http.put(url.clone()).json(category).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// Deletes a category; its series stay where they are. Refused with `UserCategoryDoesNotExist`.
    pub async fn delete_category(&self, id: i64) -> Result<(), ApiError> {
        let url = self.url(&format!("api/me/categories/{id}"))?;
        self.send(&Method::DELETE, &url, |http| {
            http.delete(url.clone()).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// Orders the categories: the ids of all of them, each once, in their new order. Refused with
    /// `InvalidUserCategoryData` for any other list.
    pub async fn order_categories(&self, ids: &[i64]) -> Result<(), ApiError> {
        let url = self.url("api/me/categories/order")?;
        self.send(&Method::PUT, &url, |http| {
            http.put(url.clone()).json(ids).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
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
        let url = self.url(&format!("api/me/categories/{id}/series/{serie_id}"))?;
        self.send(&Method::DELETE, &url, |http| {
            http.delete(url.clone()).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// The source plugins of the server. Owner only.
    pub async fn source_plugins(&self) -> Result<Vec<SourcePluginDto>, ApiError> {
        self.get_json("api/source-plugins").await
    }

    /// Returns the id of the new plugin. Refused with `InvalidSourcePluginData` for a plugin that does not check,
    /// `SourcePluginAlreadyExists` when one has its key. Owner only.
    pub async fn create_source_plugin(&self, definition: &SourceDefinition) -> Result<i64, ApiError> {
        self.post_id("api/source-plugins", definition).await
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
        let url = self.url("api/libraries")?;
        let response = self
            .send(&Method::POST, &url, |http| {
                http.post(url.clone()).json(library).timeout(CALL_TIMEOUT)
            })
            .await?;
        read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::POST, &url, error))
    }

    /// Refused with `InvalidLibraryData` for a blank name, `LibraryAlreadyExists` when another library has the name.
    pub async fn update_library(&self, id: i64, library: &LibraryUpdateDto) -> Result<(), ApiError> {
        let url = self.url(&format!("api/libraries/{id}"))?;
        self.send(&Method::PUT, &url, |http| {
            http.put(url.clone()).json(library).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// Its series are kept, without a library.
    pub async fn delete_library(&self, id: i64) -> Result<(), ApiError> {
        let url = self.url(&format!("api/libraries/{id}"))?;
        self.send(&Method::DELETE, &url, |http| {
            http.delete(url.clone()).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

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
        let url = self.url("api/tags")?;
        let response = self
            .send(&Method::POST, &url, |http| {
                http.post(url.clone()).json(tag).timeout(CALL_TIMEOUT)
            })
            .await?;
        read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::POST, &url, error))
    }

    /// A new age rating rerates its series. Refused with `InvalidTagData` for a blank name, `TagAlreadyExists` when
    /// another tag has the name.
    pub async fn update_tag(&self, id: i64, tag: &TagUpdateDto) -> Result<(), ApiError> {
        let url = self.url(&format!("api/tags/{id}"))?;
        self.send(&Method::PUT, &url, |http| {
            http.put(url.clone()).json(tag).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// Removes it from every serie, which are rerated.
    pub async fn delete_tag(&self, id: i64) -> Result<(), ApiError> {
        let url = self.url(&format!("api/tags/{id}"))?;
        self.send(&Method::DELETE, &url, |http| {
            http.delete(url.clone()).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// The problems the server found in chapters. `ReadAllIssues` and the `AutomaticIssues` feature.
    pub async fn automatic_chapter_issues(&self) -> Result<Vec<IssueChapterAutomaticDto>, ApiError> {
        self.get_json("api/issues/chapters/automatic").await
    }

    /// The problems the server found in series. `ReadAllIssues` and the `AutomaticIssues` feature.
    pub async fn automatic_serie_issues(&self) -> Result<Vec<IssueSerieAutomaticDto>, ApiError> {
        self.get_json("api/issues/series/automatic").await
    }

    /// The problems users reported on chapters. `ReadAllIssues` and the `ReportedIssues` feature.
    pub async fn reported_chapter_issues(&self) -> Result<Vec<IssueChapterReportedDto>, ApiError> {
        self.get_json("api/issues/chapters/reported").await
    }

    /// The problems users reported on series. `ReadAllIssues` and the `ReportedIssues` feature.
    pub async fn reported_serie_issues(&self) -> Result<Vec<IssueSerieReportedDto>, ApiError> {
        self.get_json("api/issues/series/reported").await
    }

    /// The kinds of problems users can report on chapters.
    pub async fn reported_chapter_issue_types(&self) -> Result<Vec<IssueReportedTypeDto>, ApiError> {
        self.get_json("api/issues/chapters/reported/types").await
    }

    /// The kinds of problems users can report on series.
    pub async fn reported_serie_issue_types(&self) -> Result<Vec<IssueReportedTypeDto>, ApiError> {
        self.get_json("api/issues/series/reported/types").await
    }

    /// Returns the id of the report. Refused with `IssueAlreadyExists` when the caller already reported this problem
    /// on this chapter, `ChapterDoesNotExist` or `IssueDoesNotExist` (unknown type) with 404.
    pub async fn report_chapter_issue(&self, issue: &IssueChapterReportedCreateDto) -> Result<i64, ApiError> {
        let url = self.url("api/issues/chapters/reported")?;
        let response = self
            .send(&Method::POST, &url, |http| {
                http.post(url.clone()).json(issue).timeout(CALL_TIMEOUT)
            })
            .await?;
        read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::POST, &url, error))
    }

    /// Returns the id of the report. Refused with `IssueAlreadyExists` when the caller already reported this problem
    /// on this serie, `SerieDoesNotExist` or `IssueDoesNotExist` (unknown type) with 404.
    pub async fn report_serie_issue(&self, issue: &IssueSerieReportedCreateDto) -> Result<i64, ApiError> {
        let url = self.url("api/issues/series/reported")?;
        let response = self
            .send(&Method::POST, &url, |http| {
                http.post(url.clone()).json(issue).timeout(CALL_TIMEOUT)
            })
            .await?;
        read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::POST, &url, error))
    }

    /// Closes a reported chapter problem. `DeleteIssues`.
    pub async fn close_chapter_issue(&self, id: i64) -> Result<(), ApiError> {
        let url = self.url(&format!("api/issues/chapters/reported/{id}"))?;
        self.send(&Method::DELETE, &url, |http| {
            http.delete(url.clone()).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// Closes a reported serie problem. `DeleteIssues`.
    pub async fn close_serie_issue(&self, id: i64) -> Result<(), ApiError> {
        let url = self.url(&format!("api/issues/series/reported/{id}"))?;
        self.send(&Method::DELETE, &url, |http| {
            http.delete(url.clone()).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// Every person, with their credits on the series the caller may see.
    pub async fn persons(&self) -> Result<Vec<PersonDto>, ApiError> {
        self.get_json("api/persons").await
    }

    /// Returns the id of the new person. Refused with `InvalidPersonData` when the names and pseudonym are all blank,
    /// `PersonAlreadyExists` when another person has the same three.
    pub async fn create_person(&self, person: &PersonCreateDto) -> Result<i64, ApiError> {
        self.post_id("api/persons", person).await
    }

    /// Refused with `InvalidPersonData` when the names and pseudonym are all blank, `PersonAlreadyExists` when another
    /// person has the same three.
    pub async fn update_person(&self, id: i64, person: &PersonUpdateDto) -> Result<(), ApiError> {
        self.put_unit(&format!("api/persons/{id}"), person).await
    }

    /// Removes them from every serie, with their poster.
    pub async fn delete_person(&self, id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/persons/{id}")).await
    }

    pub async fn person_roles(&self) -> Result<Vec<PersonRoleDto>, ApiError> {
        self.get_json("api/person-roles").await
    }

    /// Returns the id of the new person role. Refused with `InvalidPersonRoleData` for a blank name,
    /// `PersonRoleAlreadyExists` when another person role has the name.
    pub async fn create_person_role(&self, role: &PersonRoleCreateDto) -> Result<i64, ApiError> {
        self.post_id("api/person-roles", role).await
    }

    /// Refused with `InvalidPersonRoleData` for a blank name, `PersonRoleAlreadyExists` when another person role has
    /// the name.
    pub async fn update_person_role(&self, id: i64, role: &PersonRoleUpdateDto) -> Result<(), ApiError> {
        self.put_unit(&format!("api/person-roles/{id}"), role).await
    }

    /// Removes the credits given in it from every serie.
    pub async fn delete_person_role(&self, id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/person-roles/{id}")).await
    }

    pub async fn serie_ids(&self) -> Result<Vec<i64>, ApiError> {
        self.get_json("api/series").await
    }

    pub async fn serie(&self, id: i64) -> Result<SerieDto, ApiError> {
        self.get_json(&format!("api/series/{id}")).await
    }

    /// The series of these ids that exist and are visible; unknown ids are left out.
    pub async fn series(&self, ids: &[i64]) -> Result<Vec<SerieDto>, ApiError> {
        self.lookup("api/series/lookup", ids).await
    }

    /// The ids of the visible series passing every filter.
    pub async fn search_series(&self, search: &Search) -> Result<Vec<i64>, ApiError> {
        let url = self.url("api/series/search")?;
        let response = self
            .send(&Method::POST, &url, |http| {
                http.post(url.clone()).json(search).timeout(CALL_TIMEOUT)
            })
            .await?;
        read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::POST, &url, error))
    }

    /// Returns the id of the new serie. Refused with `InvalidSerieData` for a blank title, `NoSavePointAvailable`
    /// without a save point.
    pub async fn create_serie(&self, serie: &SerieCreateDto) -> Result<i64, ApiError> {
        let url = self.url("api/series")?;
        let response = self
            .send(&Method::POST, &url, |http| {
                http.post(url.clone()).json(serie).timeout(CALL_TIMEOUT)
            })
            .await?;
        read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::POST, &url, error))
    }

    /// Refused with `InvalidSerieData` for a blank title or a serie related twice with different types.
    pub async fn update_serie(&self, id: i64, serie: &SerieUpdateDto) -> Result<(), ApiError> {
        let url = self.url(&format!("api/series/{id}"))?;
        self.send(&Method::PUT, &url, |http| {
            http.put(url.clone()).json(serie).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// Replaces the relations of a serie and nothing else. Needs the `RelatedSeries` feature.
    pub async fn set_serie_relations(&self, id: i64, relations: &[SerieRelationDto]) -> Result<(), ApiError> {
        let url = self.url(&format!("api/series/{id}/relations"))?;
        self.send(&Method::PUT, &url, |http| {
            http.put(url.clone()).json(relations).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// Deletes the serie with its folder: chapters, poster and banner. `ServerBusy` while its folder is in use.
    pub async fn delete_serie(&self, id: i64) -> Result<(), ApiError> {
        let url = self.url(&format!("api/series/{id}"))?;
        self.send(&Method::DELETE, &url, |http| {
            http.delete(url.clone()).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// None when the serie has no poster.
    pub async fn serie_poster(&self, id: i64) -> Result<Option<Vec<u8>>, ApiError> {
        self.get_image(&format!("api/series/{id}/poster"), ErrorCode::SerieHasNoPoster)
            .await
    }

    /// None when the serie has no banner.
    pub async fn serie_banner(&self, id: i64) -> Result<Option<Vec<u8>>, ApiError> {
        self.get_image(&format!("api/series/{id}/banner"), ErrorCode::SerieHasNoBanner)
            .await
    }

    /// None when the person has no poster.
    pub async fn person_poster(&self, id: i64) -> Result<Option<Vec<u8>>, ApiError> {
        self.get_image(&format!("api/persons/{id}/poster"), ErrorCode::PersonHasNoPoster)
            .await
    }

    /// Adds a chapter from its cbz, whose pages must match the server settings (`InvalidChapterData`).
    /// `ChapterAlreadyExists` when the serie has this number.
    pub async fn upload_chapter(&self, chapter: &NewChapterDto, archive: &[u8]) -> Result<(), ApiError> {
        self.post_chapter("api/chapters", chapter, archive).await
    }

    /// Replaces the file of the chapter of the serie with this number. `ChapterDoesNotExist` when there is none,
    /// `InvalidChapterData` as [`Self::upload_chapter`].
    pub async fn replace_chapter(&self, chapter: &NewChapterDto, archive: &[u8]) -> Result<(), ApiError> {
        self.post_chapter("api/chapters/replacements", chapter, archive).await
    }

    /// Sets the first poster of a serie: `PosterAlreadyExists` when it has one. `InvalidPosterData` for what is not an
    /// image of at most 20 MB. This and the other uploads are retried while the server is busy.
    pub async fn upload_serie_poster(&self, id: i64, image: &[u8], file_name: &str) -> Result<(), ApiError> {
        self.put_image(&format!("api/series/{id}/poster"), image, file_name, true)
            .await
    }

    /// Sets the poster of a serie, replacing any. `InvalidPosterData` for what is not an image of at most 20 MB.
    pub async fn replace_serie_poster(&self, id: i64, image: &[u8], file_name: &str) -> Result<(), ApiError> {
        self.put_image(&format!("api/series/{id}/poster"), image, file_name, false)
            .await
    }

    /// Sets the first banner of a serie: `BannerAlreadyExists` when it has one. `InvalidBannerData` for what is not an
    /// image of at most 20 MB.
    pub async fn upload_serie_banner(&self, id: i64, image: &[u8], file_name: &str) -> Result<(), ApiError> {
        self.put_image(&format!("api/series/{id}/banner"), image, file_name, true)
            .await
    }

    /// Sets the banner of a serie, replacing any. `InvalidBannerData` for what is not an image of at most 20 MB.
    pub async fn replace_serie_banner(&self, id: i64, image: &[u8], file_name: &str) -> Result<(), ApiError> {
        self.put_image(&format!("api/series/{id}/banner"), image, file_name, false)
            .await
    }

    /// Sets the poster of a person, replacing any. `InvalidPersonPosterData` for what is not an image of at most 20 MB.
    pub async fn set_person_poster(&self, id: i64, image: &[u8], file_name: &str) -> Result<(), ApiError> {
        self.put_image(&format!("api/persons/{id}/poster"), image, file_name, false)
            .await
    }

    /// The ids of the chapters of a serie, by number.
    pub async fn serie_chapter_ids(&self, serie_id: i64) -> Result<Vec<i64>, ApiError> {
        self.get_json(&format!("api/series/{serie_id}/chapters")).await
    }

    /// The numbers of the chapters of a serie, in order.
    pub async fn serie_chapter_numbers(&self, serie_id: i64) -> Result<Vec<u32>, ApiError> {
        self.get_json(&format!("api/series/{serie_id}/chapter-numbers")).await
    }

    /// The reads of the signed-in user in a serie, one per chapter started.
    pub async fn serie_reads(&self, serie_id: i64) -> Result<Vec<ReadDto>, ApiError> {
        self.get_json(&format!("api/series/{serie_id}/reads")).await
    }

    /// Records how far the signed-in user read a chapter. A finished chapter stays as it is.
    pub async fn mark_as_read(&self, read: &ReadCreateDto) -> Result<(), ApiError> {
        self.post_unit("api/me/reads", Some(read)).await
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
    pub async fn continue_reading(&self, count: u32) -> Result<Vec<ContinueReadingDto>, ApiError> {
        self.get_json(&format!("api/me/continue-reading?count={count}")).await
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
        self.post_id("api/volumes", volume).await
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

    /// The ids of every chapter the caller may see.
    pub async fn chapter_ids(&self) -> Result<Vec<i64>, ApiError> {
        self.get_json("api/chapters").await
    }

    pub async fn chapters(&self, ids: &[i64]) -> Result<Vec<ChapterDto>, ApiError> {
        self.lookup("api/chapters/lookup", ids).await
    }

    /// The size of every page, in page order, so a reader can lay a chapter out before any image arrives.
    pub async fn chapter_page_sizes(&self, chapter_id: i64) -> Result<Vec<PageSizeDto>, ApiError> {
        self.get_json(&format!("api/chapters/{chapter_id}/page-sizes")).await
    }

    /// The encoded image of a page, numbered from 0.
    pub async fn chapter_page(&self, chapter_id: i64, number: u32) -> Result<Vec<u8>, ApiError> {
        self.get_bytes(&format!("api/chapters/{chapter_id}/pages/{number}"))
            .await
    }

    /// The cbz of a chapter, whole.
    pub async fn chapter_archive(&self, chapter_id: i64) -> Result<Vec<u8>, ApiError> {
        self.get_bytes_within(&format!("api/chapters/{chapter_id}/archive"), ARCHIVE_TIMEOUT)
            .await
    }

    /// Deletes the chapter and its file. `ServerBusy` while the folder of its serie is in use.
    pub async fn delete_chapter(&self, chapter_id: i64) -> Result<(), ApiError> {
        self.delete_unit(&format!("api/chapters/{chapter_id}")).await
    }

    pub async fn server_settings(&self) -> Result<SettingsDataDto, ApiError> {
        self.get_json("api/settings").await
    }

    /// Refused with `InvalidSettings` when they break a rule of `SettingsDataDto::validate`.
    pub async fn serie_links(&self) -> Result<Vec<SerieLinkDto>, ApiError> {
        self.get_json("api/serie-links").await
    }

    /// Links an upload folder to a serie, or re-points its link. `SerieLinkAlreadyExists` when the folder is linked to
    /// a serie the user may not see.
    pub async fn set_serie_link(&self, link: &SerieLinkDto) -> Result<(), ApiError> {
        self.put_unit("api/serie-links", link).await
    }

    /// `directory` is a path on the uploader's disk, so it goes in the query.
    pub async fn delete_serie_link(&self, directory: &str) -> Result<(), ApiError> {
        self.delete_unit(&with_query("api/serie-links", &[("directory", directory)])?)
            .await
    }

    /// Series the folder could be linked to, best first: by its name and, with `first_chapter`, by which series end
    /// just before it.
    pub async fn serie_link_candidates(
        &self,
        directory: &str,
        first_chapter: Option<u32>,
    ) -> Result<Vec<SerieLinkCandidateDto>, ApiError> {
        let first_chapter = first_chapter.map(|number| number.to_string());
        let mut query = vec![("directory", directory)];
        if let Some(number) = &first_chapter {
            query.push(("firstChapter", number));
        }
        self.get_json(&with_query("api/serie-links/candidates", &query)?).await
    }

    pub async fn set_server_settings(&self, settings: &SettingsDataDto) -> Result<(), ApiError> {
        let url = self.url("api/settings")?;
        self.send(&Method::PUT, &url, |http| {
            http.put(url.clone()).json(settings).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// Posts `body` without a token and installs the tokens answered.
    async fn sign_in(&self, path: &str, body: &impl Serialize) -> Result<UserDto, ApiError> {
        let url = self.url(path)?;
        let result: UserLoginResultDto = async {
            let response = self
                .http
                .post(url.clone())
                .json(body)
                .timeout(CALL_TIMEOUT)
                .send()
                .await?;
            read_json(checked(response).await?).await
        }
        .await
        .inspect_err(|error| log_failure(&Method::POST, &url, error))?;
        Ok(self.install(result))
    }

    async fn sign_out_at(&self, path: &str) -> Result<(), ApiError> {
        let url = self.url(path)?;
        let result = self
            .send(&Method::POST, &url, |http| http.post(url.clone()).timeout(CALL_TIMEOUT))
            .await;
        self.set_tokens(None);
        self.cache.clear();
        result.map(drop)
    }

    fn install(&self, result: UserLoginResultDto) -> UserDto {
        self.set_tokens(Some(Tokens {
            access: result.access_token,
            refresh: result.refresh_token,
        }));
        result.user
    }

    async fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, ApiError> {
        let url = self.url(path)?;
        let response = self
            .send(&Method::GET, &url, |http| http.get(url.clone()).timeout(CALL_TIMEOUT))
            .await?;
        read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::GET, &url, error))
    }

    /// Posts the body, returning the id the server answers with.
    async fn post_id(&self, path: &str, body: &impl Serialize) -> Result<i64, ApiError> {
        let url = self.url(path)?;
        let response = self
            .send(&Method::POST, &url, |http| {
                http.post(url.clone()).json(body).timeout(CALL_TIMEOUT)
            })
            .await?;
        read_json(response)
            .await
            .inspect_err(|error| log_failure(&Method::POST, &url, error))
    }

    async fn post_unit(&self, path: &str, body: Option<&impl Serialize>) -> Result<(), ApiError> {
        let url = self.url(path)?;
        self.send(&Method::POST, &url, |http| {
            let request = http.post(url.clone()).timeout(CALL_TIMEOUT);
            match body {
                Some(body) => request.json(body),
                None => request,
            }
        })
        .await?;
        Ok(())
    }

    async fn put_unit(&self, path: &str, body: &impl Serialize) -> Result<(), ApiError> {
        let url = self.url(path)?;
        self.send(&Method::PUT, &url, |http| {
            http.put(url.clone()).json(body).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    /// Puts the image as the `file` of a form. With `only_when_absent`, the server refuses to replace one.
    async fn put_image(
        &self,
        path: &str,
        image: &[u8],
        file_name: &str,
        only_when_absent: bool,
    ) -> Result<(), ApiError> {
        let url = self.url(path)?;
        self.send_form(&Method::PUT, &url, |http| {
            let part = Part::bytes(image.to_vec()).file_name(file_name.to_owned());
            let request = http
                .put(url.clone())
                .multipart(Form::new().part("file", part))
                .timeout(UPLOAD_TIMEOUT);
            match only_when_absent {
                true => request.header(IF_NONE_MATCH, "*"),
                false => request,
            }
        })
        .await
    }

    /// No timeout: a chapter takes as long as the link needs.
    async fn post_chapter(&self, path: &str, chapter: &NewChapterDto, archive: &[u8]) -> Result<(), ApiError> {
        let url = self.url(path)?;
        self.send_form(&Method::POST, &url, |http| {
            let mut form = Form::new()
                .text("SerieId", chapter.serie_id.to_string())
                .text("Number", chapter.number.to_string());
            if let Some(title) = &chapter.title {
                form = form.text("Title", title.clone());
            }
            if let Some(date) = chapter.creation {
                form = form.text("Creation", date.to_rfc3339());
            }
            if let Some(date) = chapter.last_modification {
                form = form.text("LastModification", date.to_rfc3339());
            }
            let part = Part::bytes(archive.to_vec()).file_name("chapter.cbz");
            http.post(url.clone()).multipart(form.part("file", part))
        })
        .await
    }

    /// Sends a form, again while the server is busy. A form is consumed by its request: built again for each.
    async fn send_form(
        &self,
        method: &Method,
        url: &Url,
        request: impl Fn(&Client) -> RequestBuilder,
    ) -> Result<(), ApiError> {
        let mut retries = 0;
        loop {
            match self.send_authorized(&request).await {
                Err(error) if error.status() == Some(StatusCode::SERVICE_UNAVAILABLE) && retries < BUSY_RETRIES => {
                    retries += 1;
                    tokio::time::sleep(jittered(self.busy_delay)).await;
                }
                result => {
                    return result.map(drop).inspect_err(|error| log_failure(method, url, error));
                }
            }
        }
    }

    async fn delete_unit(&self, path: &str) -> Result<(), ApiError> {
        let url = self.url(path)?;
        self.send(&Method::DELETE, &url, |http| {
            http.delete(url.clone()).timeout(CALL_TIMEOUT)
        })
        .await?;
        Ok(())
    }

    async fn get_bytes(&self, path: &str) -> Result<Vec<u8>, ApiError> {
        self.get_bytes_within(path, IMAGE_TIMEOUT).await
    }

    async fn get_bytes_within(&self, path: &str, timeout: Duration) -> Result<Vec<u8>, ApiError> {
        let url = self.url(path)?;
        let response = self
            .send(&Method::GET, &url, |http| http.get(url.clone()).timeout(timeout))
            .await?;
        let bytes = response
            .bytes()
            .await
            .map_err(ApiError::from)
            .inspect_err(|error| log_failure(&Method::GET, &url, error))?;
        Ok(bytes.to_vec())
    }

    /// An image through the cache, `None` when the server refuses with `missing`. The cached copy is sent back only
    /// after the server's `304` to its ETag; a `404` drops it.
    async fn get_image(&self, path: &str, missing: ErrorCode) -> Result<Option<Vec<u8>>, ApiError> {
        match self.get_cached_bytes(path).await {
            Err(ApiError::Refused { code, .. }) if code == missing => Ok(None),
            result => result.map(Some),
        }
    }

    async fn get_cached_bytes(&self, path: &str) -> Result<Vec<u8>, ApiError> {
        let url = self.url(path)?;
        let cached = self.cache.get(&url);
        let etag = cached
            .as_ref()
            .and_then(|cached| HeaderValue::from_str(&cached.etag).ok());
        let result = self
            .send_authorized(|http| {
                let request = http.get(url.clone()).timeout(IMAGE_TIMEOUT);
                match &etag {
                    Some(etag) => request.header(IF_NONE_MATCH, etag.clone()),
                    None => request,
                }
            })
            .await;
        let response = match result {
            Ok(response) => response,
            Err(error) if error.status() == Some(StatusCode::NOT_MODIFIED) && etag.is_some() => {
                return Ok(cached.map(|cached| cached.content).unwrap_or_default());
            }
            Err(error) => {
                if error.status() == Some(StatusCode::NOT_FOUND) {
                    self.cache.remove(&url);
                }
                log_failure(&Method::GET, &url, &error);
                return Err(error);
            }
        };
        let etag = response
            .headers()
            .get(ETAG)
            .and_then(|etag| etag.to_str().ok())
            .map(str::to_owned);
        let content = response
            .bytes()
            .await
            .map_err(ApiError::from)
            .inspect_err(|error| log_failure(&Method::GET, &url, error))?
            .to_vec();
        if let Some(etag) = etag
            && !content.is_empty()
        {
            let entry = CachedResponse { etag, content };
            self.cache.set(&url, &entry);
            return Ok(entry.content);
        }
        Ok(content)
    }

    async fn lookup<T: DeserializeOwned>(&self, path: &str, ids: &[i64]) -> Result<Vec<T>, ApiError> {
        let url = self.url(path)?;
        let mut all = Vec::with_capacity(ids.len());
        for batch in ids.chunks(LOOKUP_BATCH) {
            let response = self
                .send(&Method::POST, &url, |http| {
                    http.post(url.clone()).json(batch).timeout(CALL_TIMEOUT)
                })
                .await?;
            let batch = read_json::<Vec<T>>(response)
                .await
                .inspect_err(|error| log_failure(&Method::POST, &url, error))?;
            all.extend(batch);
        }
        Ok(all)
    }

    /// Sends with the access token, logging a failure by `method` and the path of `url`. A rejected token is
    /// refreshed once and the request sent again; a short rate limit is waited out.
    async fn send(
        &self,
        method: &Method,
        url: &Url,
        request: impl Fn(&Client) -> RequestBuilder,
    ) -> Result<Response, ApiError> {
        self.send_authorized(request)
            .await
            .inspect_err(|error| log_failure(method, url, error))
    }

    async fn send_authorized(&self, request: impl Fn(&Client) -> RequestBuilder) -> Result<Response, ApiError> {
        let mut rate_limited = 0;
        loop {
            let (token, generation) = self.current_token()?;
            let mut response = request(&self.http).bearer_auth(token).send().await?;

            if response.status() == StatusCode::UNAUTHORIZED {
                let body = response.text().await.unwrap_or_default();
                if ErrorCode::parse_body(&body) != Some(ErrorCode::InvalidToken) {
                    return Err(ApiError::from_body(StatusCode::UNAUTHORIZED, body));
                }
                tracing::info!("access token rejected; refreshing");
                self.refresh_after(generation).await?;
                let (token, _) = self.current_token()?;
                response = request(&self.http).bearer_auth(token).send().await?;
            }

            if response.status() == StatusCode::TOO_MANY_REQUESTS
                && rate_limited < RATE_LIMIT_RETRIES
                && let Some(wait) = retry_after(&response).filter(|wait| *wait <= MAX_RATE_LIMIT_WAIT)
            {
                rate_limited += 1;
                tokio::time::sleep(wait).await;
                continue;
            }
            return checked(response).await;
        }
    }

    /// Renews the tokens rejected at `generation`, unless they were replaced since. Fails when the session is over.
    async fn refresh_after(&self, generation: u64) -> Result<(), ApiError> {
        let _refreshing = self.refreshing.lock().await;
        let refresh = {
            let session = self.session.read().unwrap();
            match &session.tokens {
                Some(_) if session.generation != generation => return Ok(()),
                Some(tokens) => tokens.refresh.clone(),
                None => return Err(ApiError::NotSignedIn),
            }
        };

        let url = self.url("api/auth/refresh")?;
        let result: Result<UserLoginResultDto, ApiError> = async {
            let response = self
                .http
                .post(url.clone())
                .json(&TokenRefreshRequestDto { refresh_token: refresh })
                .timeout(CALL_TIMEOUT)
                .send()
                .await?;
            read_json(checked(response).await?).await
        }
        .await;
        match result {
            Ok(result) => {
                // Signed out or in again meanwhile: the session refreshed is no longer this one's.
                let mut session = self.session.write().unwrap();
                if session.generation == generation {
                    self.replace_tokens(
                        &mut session,
                        Some(Tokens {
                            access: result.access_token,
                            refresh: result.refresh_token,
                        }),
                    );
                }
                Ok(())
            }
            Err(error) => {
                log_failure(&Method::POST, &url, &error);
                if error.is_authentication_lost() {
                    let mut session = self.session.write().unwrap();
                    if session.generation == generation {
                        self.replace_tokens(&mut session, None);
                    }
                }
                Err(error)
            }
        }
    }

    fn current_token(&self) -> Result<(String, u64), ApiError> {
        let session = self.session.read().unwrap();
        let tokens = session.tokens.as_ref().ok_or(ApiError::NotSignedIn)?;
        Ok((tokens.access.clone(), session.generation))
    }

    fn set_tokens(&self, tokens: Option<Tokens>) {
        self.replace_tokens(&mut self.session.write().unwrap(), tokens);
    }

    fn replace_tokens(&self, session: &mut Session, tokens: Option<Tokens>) {
        let refresh = tokens.as_ref().map(|tokens| tokens.refresh.clone());
        session.tokens = tokens;
        session.generation += 1;
        self.refresh_token.send_if_modified(|current| {
            let changed = *current != refresh;
            *current = refresh;
            changed
        });
    }

    fn url(&self, path: &str) -> Result<Url, ApiError> {
        self.base.join(path).map_err(|_| ApiError::InvalidAddress)
    }
}

/// `path` with the pairs encoded as its query.
fn with_query(path: &str, pairs: &[(&str, &str)]) -> Result<String, ApiError> {
    let mut url = Url::parse("http://query.invalid").map_err(|_| ApiError::InvalidAddress)?;
    url.query_pairs_mut().extend_pairs(pairs);
    Ok(format!("{path}?{}", url.query().unwrap_or_default()))
}

/// The server address is left out: the log files are attached to bug reports. The query may name a folder, so it is a
/// `LogName`.
fn log_failure(method: &Method, url: &Url, error: &ApiError) {
    let request = match url.query() {
        Some(query) => format!("{}?{query}", url.path()),
        None => url.path().to_owned(),
    };
    tracing::warn!(%method, path = %LogName::request(request), %error, "call failed");
}

/// The permissions among the codes, the others (retired, or newer than this library) left out.
fn known(codes: Vec<i32>) -> Vec<Permission> {
    codes.into_iter().filter_map(Permission::from_code).collect()
}

fn credentials(username: &str, password: &str) -> UserLoginDto {
    UserLoginDto {
        username: username.to_owned(),
        password: password.to_owned(),
    }
}

async fn checked(response: Response) -> Result<Response, ApiError> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let body = response.text().await.unwrap_or_default();
    Err(ApiError::from_body(status, body))
}

async fn read_json<T: DeserializeOwned>(response: Response) -> Result<T, ApiError> {
    let body = response.bytes().await?;
    serde_json::from_slice(&body).map_err(|error| ApiError::Decode(error.to_string()))
}

/// ±25%, so that clients turned away together do not come back together.
fn jittered(delay: Duration) -> Duration {
    // The keys of a `RandomState` differ from one to the next: enough randomness here.
    let random = RandomState::new().hash_one(0u8) % 501;
    delay.mul_f64(0.75 + random as f64 / 1000.0)
}

fn retry_after(response: &Response) -> Option<Duration> {
    let seconds: u64 = response
        .headers()
        .get(RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(Duration::from_secs(seconds))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio::sync::mpsc;

    use super::{ApiError, CachedResponse, FileCache, ManaxApi, ResponseCache, Tokens};
    use crate::ErrorCode;

    fn tokens(refresh: &str) -> Option<Tokens> {
        Some(Tokens {
            access: "access".into(),
            refresh: refresh.into(),
        })
    }

    #[test]
    fn refresh_token_changes_follow_the_session() {
        let api = ManaxApi::new("localhost").unwrap();
        let mut changes = api.refresh_token_changes();
        assert_eq!(*changes.borrow_and_update(), None);

        api.set_tokens(tokens("first"));
        assert!(changes.has_changed().unwrap());
        assert_eq!(changes.borrow_and_update().as_deref(), Some("first"));

        api.set_tokens(tokens("first"));
        assert!(!changes.has_changed().unwrap(), "the same token is no change");

        api.set_tokens(tokens("second"));
        assert_eq!(changes.borrow_and_update().as_deref(), Some("second"));

        api.sign_out();
        assert_eq!(*changes.borrow_and_update(), None);
    }

    /// Answers each connection with the next of `responses`, sending the `If-None-Match` of each request on.
    async fn image_server(responses: Vec<&'static str>) -> (String, mpsc::UnboundedReceiver<Option<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (sender, receiver) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            for response in responses {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                let mut buffer = [0; 1024];
                while !request.ends_with(b"\r\n\r\n") {
                    let read = stream.read(&mut buffer).await.unwrap();
                    request.extend_from_slice(&buffer[..read]);
                }
                let request = String::from_utf8(request).unwrap();
                let if_none_match = request.lines().find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("if-none-match")
                        .then(|| value.trim().to_owned())
                });
                sender.send(if_none_match).unwrap();
                stream.write_all(response.as_bytes()).await.unwrap();
                stream.shutdown().await.unwrap();
            }
        });
        (address, receiver)
    }

    #[tokio::test]
    async fn images_are_cached_and_revalidated_by_etag() {
        let ok = "HTTP/1.1 200 OK\r\nETag: \"v1\"\r\nContent-Length: 6\r\nConnection: close\r\n\r\nposter";
        let not_modified = "HTTP/1.1 304 Not Modified\r\nETag: \"v1\"\r\nConnection: close\r\n\r\n";
        let not_found = "HTTP/1.1 404 Not Found\r\nContent-Length: 2\r\nConnection: close\r\n\r\n13";
        let (address, mut requests) = image_server(vec![ok, not_modified, not_found, ok]).await;
        let folder = tempfile::tempdir().unwrap();
        let cache = Arc::new(FileCache::new(folder.path()));
        let api = ManaxApi::with_cache(&address, cache.clone()).unwrap();
        api.set_tokens(tokens("refresh"));
        let url = api.url("api/series/1/poster").unwrap();

        // 200 stores.
        assert_eq!(api.serie_poster(1).await.unwrap().as_deref(), Some(&b"poster"[..]));
        assert_eq!(requests.recv().await.unwrap(), None);
        let stored = CachedResponse {
            etag: "\"v1\"".into(),
            content: b"poster".to_vec(),
        };
        assert_eq!(cache.get(&url), Some(stored.clone()));

        // 304 serves the cached bytes.
        cache.set(
            &url,
            &CachedResponse {
                etag: "\"v1\"".into(),
                content: b"cached".to_vec(),
            },
        );
        assert_eq!(api.serie_poster(1).await.unwrap().as_deref(), Some(&b"cached"[..]));
        assert_eq!(requests.recv().await.unwrap().as_deref(), Some("\"v1\""));

        // 404 drops.
        assert_eq!(api.serie_poster(1).await.unwrap(), None, "SerieHasNoPoster");
        assert_eq!(requests.recv().await.unwrap().as_deref(), Some("\"v1\""));
        assert_eq!(cache.get(&url), None);

        // Signing out clears.
        api.serie_poster(1).await.unwrap();
        assert!(cache.get(&url).is_some());
        api.sign_out();
        assert_eq!(cache.get(&url), None);
    }

    /// Answers each connection with the next of `responses` once its whole request is read, sending the request on.
    async fn upload_server(responses: Vec<&'static str>) -> (String, mpsc::UnboundedReceiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (sender, receiver) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            for response in responses {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                let mut buffer = [0; 1024];
                // The closing boundary of the form ends the request.
                while !request.ends_with(b"--\r\n") {
                    let read = stream.read(&mut buffer).await.unwrap();
                    assert!(read > 0, "request cut short");
                    request.extend_from_slice(&buffer[..read]);
                }
                sender.send(String::from_utf8(request).unwrap()).unwrap();
                stream.write_all(response.as_bytes()).await.unwrap();
                stream.shutdown().await.unwrap();
            }
        });
        (address, receiver)
    }

    #[tokio::test]
    async fn uploads_are_retried_while_the_server_is_busy() {
        let busy = "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 2\r\nConnection: close\r\n\r\n21";
        let ok = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let refused = "HTTP/1.1 412 Precondition Failed\r\nContent-Length: 2\r\nConnection: close\r\n\r\n17";
        let (address, mut requests) = upload_server(vec![busy, ok, refused]).await;
        let mut api = ManaxApi::new(&address).unwrap();
        api.busy_delay = Duration::from_millis(1);
        api.set_tokens(tokens("refresh"));

        api.replace_serie_poster(1, b"image", "poster.png").await.unwrap();
        for _ in 0..2 {
            let request = requests.recv().await.unwrap();
            assert!(request.starts_with("PUT /api/series/1/poster "), "{request}");
            assert!(request.contains("name=\"file\"; filename=\"poster.png\""), "{request}");
            assert!(request.contains("\r\n\r\nimage\r\n"), "{request}");
            assert!(!request.contains("if-none-match"), "{request}");
        }

        let error = api.upload_serie_poster(1, b"image", "poster.png").await.unwrap_err();
        assert!(matches!(
            error,
            ApiError::Refused {
                code: ErrorCode::PosterAlreadyExists,
                ..
            }
        ));
        assert!(requests.recv().await.unwrap().contains("if-none-match: *"));
    }

    #[tokio::test]
    async fn chapters_are_sent_with_their_fields_again_while_the_server_is_busy() {
        let busy = "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 3\r\nConnection: close\r\n\r\n161";
        let accepted = "HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let (address, mut requests) = upload_server(vec![busy, accepted]).await;
        let mut api = ManaxApi::new(&address).unwrap();
        api.busy_delay = Duration::from_millis(1);
        api.set_tokens(tokens("refresh"));

        let chapter = crate::dto::chapter::NewChapterDto {
            number: 4,
            serie_id: 7,
            ..Default::default()
        };
        api.upload_chapter(&chapter, b"archive").await.unwrap();
        for _ in 0..2 {
            let request = requests.recv().await.unwrap();
            assert!(request.starts_with("POST /api/chapters "), "{request}");
            assert!(request.contains("name=\"SerieId\"\r\n\r\n7\r\n"), "{request}");
            assert!(request.contains("name=\"Number\"\r\n\r\n4\r\n"), "{request}");
            assert!(!request.contains("Title"), "{request}");
            assert!(request.contains("\r\n\r\narchive\r\n"), "{request}");
        }
    }
}

#[cfg(test)]
mod authority_tests {
    use super::ManaxApi;

    #[test]
    fn authority_names_the_port_only_when_not_the_default() {
        let authority = |address| ManaxApi::new(address).unwrap().authority();
        assert_eq!(authority("http://localhost:5246"), "localhost:5246");
        assert_eq!(authority("https://manga.example:443/base"), "manga.example");
    }
}
