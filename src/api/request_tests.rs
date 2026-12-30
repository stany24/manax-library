//! Each call's method, path and JSON body, and how its answer is read, against a server that records the requests.

use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

use super::{ManaxApi, Tokens};
use crate::dto::age_rating::{AgeRatingCreateDto, AgeRatingUpdateDto};
use crate::dto::backup::{BackupSettingsUpdateDto, BackupStatusDto};
use crate::dto::batch::{
    MAX_BATCH_DELETE, SeriesCategoriesDto, SeriesDeleteDto, SeriesEditDto, SeriesRankDto, SeriesReadDto,
};
use crate::dto::chapter::{ChapterTitleDto, LatestChapterDto, SpecialChapterUpdateDto};
use crate::dto::feature::{Feature, FeatureType};
use crate::dto::issue::{IssueChapterReportedCreateDto, IssueSerieReportedCreateDto};
use crate::dto::library::{LibraryCreateDto, LibraryUpdateDto};
use crate::dto::limits::ServerLimitsDto;
use crate::dto::permission::Permission;
use crate::dto::person::PersonCreateDto;
use crate::dto::person_role::PersonRoleCreateDto;
use crate::dto::rank::{RankCreateDto, RankDeletionAction, RankUpdateDto, UserRankCreateDto};
use crate::dto::save_point::{DirectoryRequestDto, SavePointCreateDto};
use crate::dto::search::Search;
use crate::dto::serie::{SerieCreateDto, SerieRelationDto, SerieRelationType, SerieUpdateDto, Status};
use crate::dto::setting::{ArchiveFormat, ImageFormat, SettingsDataDto};
use crate::dto::source::SourceDefinition;
use crate::dto::tag::{TagCreateDto, TagUpdateDto};
use crate::dto::user::{UserCreateDto, UserRole, UserUpdateDto};
use crate::dto::user_category::{UserCategoryCreateDto, UserCategoryUpdateDto};
use crate::dto::volume::VolumeCreateDto;

#[derive(Debug, PartialEq)]
struct Recorded {
    method: String,
    path: String,
    body: Option<Value>,
}

/// Answers every request with 200 and `7` (`[7]` for a search, a listing of `/data` for the file system), recording
/// each.
async fn recording_server() -> (Arc<ManaxApi>, mpsc::UnboundedReceiver<Recorded>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let api = ManaxApi::new(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    api.set_tokens(Some(Tokens {
        access: "access".into(),
        refresh: "refresh".into(),
    }));
    let (sender, receiver) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut buffer = [0; 4096];
            let head_end = loop {
                let read = stream.read(&mut buffer).await.unwrap();
                request.extend_from_slice(&buffer[..read]);
                if let Some(end) = request.windows(4).position(|window| window == b"\r\n\r\n") {
                    break end + 4;
                }
            };
            let head = String::from_utf8(request[..head_end].to_vec()).unwrap();
            let length: usize = head
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse().unwrap())
                })
                .unwrap_or(0);
            while request.len() < head_end + length {
                let read = stream.read(&mut buffer).await.unwrap();
                request.extend_from_slice(&buffer[..read]);
            }
            let mut words = head.split_whitespace();
            let method = words.next().unwrap().to_owned();
            let path = words.next().unwrap().to_owned();
            let body = &request[head_end..head_end + length];
            let answer = match path.as_str() {
                "/api/series/search" => "[7]",
                path if path.ends_with("/batch/delete") => r#"{"failed":[{"serieId":2,"code":11}]}"#,
                path if path.contains("/batch/") || path.ends_with("/series") && path.starts_with("/api/me/") => {
                    r#"{"failed":[]}"#
                }
                path if path.starts_with("/api/me/history?") => "[]",
                path if path.starts_with("/api/series/latest-chapters?") => r#"[{"serieId":3,"number":12}]"#,
                path if path.starts_with("/api/me/continue-reading?") => "[]",
                "/api/filesystem" => r#"{"path":"/data","parent":"/","directories":[]}"#,
                "/api/backup/settings" => "null",
                "/api/backup/status" => {
                    r#"{"reachable":false,"unreachableSince":null,"lastCompleteCopy":null,"pendingChanges":0,"lastError":null}"#
                }
                _ => "7",
            };
            sender
                .send(Recorded {
                    method,
                    path,
                    body: (!body.is_empty()).then(|| serde_json::from_slice(body).unwrap()),
                })
                .unwrap();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                answer.len()
            );
            stream.write_all(response.as_bytes()).await.unwrap();
            stream.shutdown().await.unwrap();
        }
    });
    (Arc::new(api), receiver)
}

fn sent(method: &str, path: &str, body: Option<&impl Serialize>) -> Recorded {
    Recorded {
        method: method.to_owned(),
        path: path.to_owned(),
        body: body.map(|body| serde_json::to_value(body).unwrap()),
    }
}

const NO_BODY: Option<&()> = None;

#[tokio::test]
async fn creations_post_the_body_and_read_the_new_id() {
    let (api, mut requests) = recording_server().await;
    macro_rules! check {
        ($call:expr, $path:expr, $body:expr) => {
            assert_eq!($call.await.unwrap(), 7, "{}", $path);
            assert_eq!(requests.recv().await.unwrap(), sent("POST", $path, Some($body)));
        };
    }

    let user = UserCreateDto {
        role: UserRole::User,
        username: "reader".into(),
        password: "secret".into(),
        age_rating_id: 2,
    };
    check!(api.create_user(&user), "/api/users", &user);
    let save_point = SavePointCreateDto { path: "/data".into() };
    check!(api.create_save_point(&save_point), "/api/save-points", &save_point);
    let rating = AgeRatingCreateDto::default();
    check!(api.create_age_rating(&rating), "/api/age-ratings", &rating);
    let rank = RankCreateDto::default();
    check!(api.create_rank(&rank), "/api/ranks", &rank);
    let category = UserCategoryCreateDto::default();
    check!(api.create_category(&category), "/api/me/categories", &category);
    let plugin = SourceDefinition::parse(
        r#"{"key": "test", "name": "Test", "hosts": ["api.example.org"],
            "search": {"request": {"url": "https://api.example.org/search?q=${query}"},
                       "results": {"path": "results"}, "id": {"path": "id"}, "title": {"path": "title"}},
            "serie": {"request": {"url": "https://api.example.org/series/${id}"}}}"#,
    )
    .unwrap();
    check!(api.create_source_plugin(&plugin), "/api/source-plugins", &plugin);
    let library = LibraryCreateDto {
        name: "Manga".into(),
        age_rating_id: Some(1),
    };
    check!(api.create_library(&library), "/api/libraries", &library);
    let tag = TagCreateDto {
        name: "Action".into(),
        color_argb: -1,
    };
    check!(api.create_tag(&tag), "/api/tags", &tag);
    let chapter_issue = IssueChapterReportedCreateDto {
        chapter_id: 3,
        problem_id: 4,
    };
    check!(
        api.report_chapter_issue(&chapter_issue),
        "/api/issues/chapters/reported",
        &chapter_issue
    );
    let serie_issue = IssueSerieReportedCreateDto {
        serie_id: 3,
        problem_id: 4,
    };
    check!(
        api.report_serie_issue(&serie_issue),
        "/api/issues/series/reported",
        &serie_issue
    );
    let person = PersonCreateDto::default();
    check!(api.create_person(&person), "/api/persons", &person);
    let role = PersonRoleCreateDto { name: "Author".into() };
    check!(api.create_person_role(&role), "/api/person-roles", &role);
    let serie = SerieCreateDto { title: "Title".into() };
    check!(api.create_serie(&serie), "/api/series", &serie);
    let volume = VolumeCreateDto {
        serie_id: 3,
        start_index: 1,
        end_index: 5,
        title: "One".into(),
    };
    check!(api.create_volume(&volume), "/api/volumes", &volume);
}

#[tokio::test]
async fn a_search_posts_the_filters_and_reads_the_ids() {
    let (api, mut requests) = recording_server().await;
    let search = Search {
        query: "one".into(),
        ..Search::default()
    };
    assert_eq!(api.search_series(&search).await.unwrap(), vec![7]);
    assert_eq!(
        requests.recv().await.unwrap(),
        sent("POST", "/api/series/search", Some(&search))
    );
}

#[tokio::test]
async fn posts_without_an_id_send_the_body() {
    let (api, mut requests) = recording_server().await;
    let listing = api.directories("/data").await.unwrap();
    assert_eq!((listing.path.as_str(), listing.parent.as_deref()), ("/data", Some("/")));
    let request = DirectoryRequestDto { path: "/data".into() };
    assert_eq!(
        requests.recv().await.unwrap(),
        sent("POST", "/api/filesystem", Some(&request))
    );
    let rank = UserRankCreateDto {
        serie_id: 3,
        rank_id: 4,
    };
    api.set_my_rank(&rank).await.unwrap();
    assert_eq!(
        requests.recv().await.unwrap(),
        sent("POST", "/api/me/ranks", Some(&rank))
    );
}

#[tokio::test]
async fn batches_post_the_series_and_read_the_failures() {
    let (api, mut requests) = recording_server().await;
    macro_rules! check {
        ($call:expr, $path:expr, $body:expr) => {
            assert!($call.await.unwrap().is_empty(), "{}", $path);
            assert_eq!(requests.recv().await.unwrap(), sent("POST", $path, Some($body)));
        };
    }
    let serie_ids = vec![1, 2];
    check!(
        api.mark_series(&serie_ids, true),
        "/api/me/reads/series",
        &SeriesReadDto {
            serie_ids: serie_ids.clone(),
            read: true,
        }
    );
    let edit = SeriesEditDto {
        serie_ids: serie_ids.clone(),
        add_tag_ids: vec![3],
        ..SeriesEditDto::default()
    };
    check!(api.edit_series(&edit), "/api/series/batch/edit", &edit);
    let categories = SeriesCategoriesDto {
        serie_ids: serie_ids.clone(),
        add_category_ids: vec![3],
        remove_category_ids: vec![4],
    };
    check!(
        api.categorize_series(&categories),
        "/api/me/categories/series",
        &categories
    );
    check!(
        api.rank_series(&serie_ids, None),
        "/api/me/ranks/series",
        &SeriesRankDto {
            serie_ids: serie_ids.clone(),
            rank_id: None,
        }
    );

    // More than the route takes goes in several requests, whose failures are put together.
    let many: Vec<i64> = (0..=MAX_BATCH_DELETE as i64).collect();
    assert_eq!(api.delete_series(&many).await.unwrap().len(), 2);
    for ids in many.chunks(MAX_BATCH_DELETE) {
        let body = SeriesDeleteDto {
            serie_ids: ids.to_vec(),
        };
        assert_eq!(
            requests.recv().await.unwrap(),
            sent("POST", "/api/series/batch/delete", Some(&body))
        );
    }
}

#[tokio::test]
async fn updates_put_the_body() {
    let (api, mut requests) = recording_server().await;
    macro_rules! check {
        ($call:expr, $path:expr, $body:expr) => {
            $call.await.unwrap();
            assert_eq!(requests.recv().await.unwrap(), sent("PUT", $path, Some($body)));
        };
    }

    let user = UserUpdateDto {
        username: "reader".into(),
        role: UserRole::Admin,
        age_rating_id: None,
    };
    check!(api.update_user(5, &user), "/api/users/5", &user);
    let permissions = [Permission::ReadTags];
    check!(
        api.set_user_permissions(5, &permissions),
        "/api/users/5/permissions",
        &permissions
    );
    let titles = [ChapterTitleDto { id: 5, title: None }];
    check!(api.set_chapter_titles(&titles), "/api/chapters/titles", &titles);
    let special = SpecialChapterUpdateDto {
        title: "Bonus".into(),
        after: Some(12),
    };
    check!(
        api.update_special_chapter(1 << 30, &special),
        "/api/chapters/specials/1073741824",
        &special
    );
    let features = [Feature {
        key: FeatureType::Ranks,
        value: true,
    }];
    check!(api.set_features(&features), "/api/features", &features);
    let rating = AgeRatingUpdateDto::default();
    check!(api.update_age_rating(5, &rating), "/api/age-ratings/5", &rating);
    let rank = RankUpdateDto::default();
    check!(api.update_rank(5, &rank), "/api/ranks/5", &rank);
    let category = UserCategoryUpdateDto::default();
    check!(api.update_category(5, &category), "/api/me/categories/5", &category);
    let order = [3_i64, 1, 2];
    check!(api.order_categories(&order), "/api/me/categories/order", &order);
    let library = LibraryUpdateDto {
        name: "Manga".into(),
        age_rating_id: None,
    };
    check!(api.update_library(5, &library), "/api/libraries/5", &library);
    let tag = TagUpdateDto {
        id: 5,
        name: "Action".into(),
        color_argb: 0,
        age_rating_id: Some(1),
    };
    check!(api.update_tag(5, &tag), "/api/tags/5", &tag);
    let relations = vec![SerieRelationDto {
        related_serie_id: 6,
        relation_type: SerieRelationType::Sequel,
    }];
    let serie = SerieUpdateDto {
        title: "Title".into(),
        description: String::new(),
        library_id: None,
        status: Status::Ongoing,
        tag_ids: vec![1],
        persons: Vec::new(),
        age_rating_id: None,
        is_age_rating_manual: false,
        alternative_titles: Vec::new(),
        relations: relations.clone(),
        similar_serie_ids: Vec::new(),
        creation: None,
        last_modification: None,
    };
    check!(api.update_serie(5, &serie), "/api/series/5", &serie);
    check!(
        api.set_serie_relations(5, &relations),
        "/api/series/5/relations",
        &relations
    );
    let settings = SettingsDataDto {
        max_poster_width: 1,
        min_poster_width: 2,
        max_chapter_width: 3,
        min_chapter_width: 4,
        max_description_length: 5,
        min_description_length: 6,
        max_banner_width: 10,
        image_quality: 7,
        poster_quality: 8,
        poster_format: ImageFormat::Webp,
        banner_quality: 9,
        banner_format: ImageFormat::Png,
        image_format: ImageFormat::Jpeg,
        archive_format: ArchiveFormat::Cbz,
    };
    check!(api.set_server_settings(&settings), "/api/settings", &settings);
    let limits = ServerLimitsDto::default();
    check!(api.set_server_limits(&limits), "/api/limits", &limits);
}

#[tokio::test]
async fn deletions_send_no_body() {
    let (api, mut requests) = recording_server().await;
    macro_rules! check {
        ($call:expr, $path:expr) => {
            $call.await.unwrap();
            assert_eq!(requests.recv().await.unwrap(), sent("DELETE", $path, NO_BODY));
        };
    }

    check!(api.delete_user(5), "/api/users/5");
    check!(api.delete_age_rating(5), "/api/age-ratings/5");
    check!(
        api.delete_rank(5, RankDeletionAction::default()),
        &format!("/api/ranks/5?action={}", RankDeletionAction::default().as_str())
    );
    check!(api.remove_my_rank(5), "/api/me/ranks/5");
    check!(api.remove_from_history(5), "/api/me/history/5");
    check!(api.clear_history(), "/api/me/history");
    check!(api.delete_category(5), "/api/me/categories/5");
    check!(api.remove_serie_from_category(5, 6), "/api/me/categories/5/series/6");
    check!(api.delete_library(5), "/api/libraries/5");
    check!(api.delete_tag(5), "/api/tags/5");
    check!(api.close_chapter_issue(5), "/api/issues/chapters/reported/5");
    check!(api.close_serie_issue(5), "/api/issues/series/reported/5");
    check!(api.delete_serie(5), "/api/series/5");
}

#[tokio::test]
async fn the_latest_chapters_are_asked_by_count() {
    let (api, mut requests) = recording_server().await;
    let latest = api.latest_chapters(8, None).await.unwrap();
    assert_eq!(
        latest,
        [LatestChapterDto {
            serie_id: 3,
            number: 12
        }]
    );
    assert_eq!(
        requests.recv().await.unwrap(),
        sent("GET", "/api/series/latest-chapters?count=8", NO_BODY)
    );
    api.latest_chapters(8, Some(12)).await.unwrap();
    assert_eq!(
        requests.recv().await.unwrap(),
        sent("GET", "/api/series/latest-chapters?count=8&maxAgeRating=12", NO_BODY)
    );
}

#[tokio::test]
async fn continue_reading_is_asked_by_count() {
    let (api, mut requests) = recording_server().await;
    for (max_age_rating, path) in [
        (None, "/api/me/continue-reading?count=5"),
        (Some(0), "/api/me/continue-reading?count=5&maxAgeRating=0"),
    ] {
        assert!(api.continue_reading(5, max_age_rating).await.unwrap().is_empty());
        assert_eq!(requests.recv().await.unwrap(), sent("GET", path, NO_BODY));
    }
}

#[tokio::test]
async fn the_history_pages_by_date() {
    let (api, mut requests) = recording_server().await;
    assert!(api.history(20, None).await.unwrap().is_empty());
    assert_eq!(
        requests.recv().await.unwrap(),
        sent("GET", "/api/me/history?count=20", NO_BODY)
    );
    let before = "2026-12-09T10:20:30.123456789Z".parse().unwrap();
    assert!(api.history(20, Some(before)).await.unwrap().is_empty());
    let path = "/api/me/history?count=20&before=2026-12-09T10:20:30.123456789Z";
    assert_eq!(requests.recv().await.unwrap(), sent("GET", path, NO_BODY));
}

#[tokio::test]
async fn the_backup_calls() {
    let (api, mut requests) = recording_server().await;
    let path = "/api/backup/settings";
    assert_eq!(api.backup_settings().await.unwrap(), None);
    assert_eq!(requests.recv().await.unwrap(), sent("GET", path, NO_BODY));
    let update = BackupSettingsUpdateDto {
        address: "nas.lan:8443".into(),
        key: None,
        fingerprint: "ab".into(),
        retention_days: 30,
    };
    api.set_backup_settings(&update).await.unwrap();
    assert_eq!(requests.recv().await.unwrap(), sent("PUT", path, Some(&update)));
    api.remove_backup_settings().await.unwrap();
    assert_eq!(requests.recv().await.unwrap(), sent("DELETE", path, NO_BODY));
    assert_eq!(api.backup_status().await.unwrap(), BackupStatusDto::default());
    assert_eq!(
        requests.recv().await.unwrap(),
        sent("GET", "/api/backup/status", NO_BODY)
    );
}
