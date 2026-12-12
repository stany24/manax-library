//! `cargo bench`: what the server and the client do most with the shared contract.

use std::hint::black_box;

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use manax_library::api::{CachedResponse, FileCache, ResponseCache};
use manax_library::chrono::{TimeZone, Utc};
use manax_library::dto::chapter::ChapterDto;
use manax_library::dto::serie::{AlternativeTitleDto, SerieDto, SeriePersonDto, Status};
use manax_library::dto::volume::volume_range;
use manax_library::logging::LogName;
use manax_library::notification::Notification;
use reqwest::Url;

/// The largest lookup the server answers.
const LOOKUP: i64 = 1000;

fn serie(id: i64) -> SerieDto {
    let date = Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5).unwrap();
    SerieDto {
        id,
        persons: (0..3)
            .map(|person_id| SeriePersonDto {
                person_id,
                person_role_id: 1,
            })
            .collect(),
        tag_ids: (0..8).collect(),
        library_id: Some(1),
        title: format!("Serie number {id}"),
        description: "A description long enough to be like a real one. ".repeat(8),
        status: Status::Ongoing,
        creation: date,
        last_modification: date,
        age_rating_id: Some(1),
        is_age_rating_manual: false,
        alternative_titles: vec![AlternativeTitleDto {
            id: 1,
            name: format!("Other name of {id}"),
            language: "en".to_owned(),
        }],
        relations: Vec::new(),
        similar_serie_ids: vec![id + 1, id + 2],
        chapter_count: 42,
    }
}

fn json(criterion: &mut Criterion) {
    let series: Vec<_> = (0..LOOKUP).map(serie).collect();
    let text = serde_json::to_string(&series).unwrap();
    criterion.bench_function("json/write 1000 series", |bencher| {
        bencher.iter(|| serde_json::to_string(black_box(&series)).unwrap())
    });
    criterion.bench_function("json/read 1000 series", |bencher| {
        bencher.iter(|| serde_json::from_str::<Vec<SerieDto>>(black_box(&text)).unwrap())
    });

    // As the C# server writes them: without an offset, the slower path of the date reader.
    let date = "2026-01-02T03:04:05.1234567";
    let chapter = format!(
        r#"{{"id":1,"serieId":2,"number":3,"title":null,"numberOfPages":20,"creation":"{date}","lastModification":"{date}"}}"#
    );
    let chapters = format!("[{}]", vec![chapter; LOOKUP as usize].join(","));
    criterion.bench_function("json/read 1000 chapters, dates without offset", |bencher| {
        bencher.iter(|| serde_json::from_str::<Vec<ChapterDto>>(black_box(&chapters)).unwrap())
    });

    let event = serde_json::to_string(&Notification::SerieUpdated(Box::new(serie(1)))).unwrap();
    criterion.bench_function("json/read a serie event", |bencher| {
        bencher.iter(|| serde_json::from_str::<Notification>(black_box(&event)).unwrap())
    });
}

fn volumes(criterion: &mut Criterion) {
    // In reverse, so the check has to sort them.
    let ranges: Vec<(u32, u32)> = (0..500).rev().map(|volume| (volume * 10, volume * 10 + 9)).collect();
    criterion.bench_function("volumes/check 500 ranges", |bencher| {
        bencher.iter(|| volume_range::check(black_box(&ranges).iter().copied()))
    });
}

fn logging(criterion: &mut Criterion) {
    let path = LogName::path("/srv/manga/save-point/1234/56.cbz");
    criterion.bench_function("logging/anonymize a path", |bencher| {
        bencher.iter(|| black_box(&path).anonymized().len())
    });
}

fn cache(criterion: &mut Criterion) {
    let directory = tempfile::tempdir().unwrap();
    let cache = FileCache::new(directory.path());
    let url = Url::parse("http://localhost:5246/api/series/1/poster").unwrap();
    // About a poster.
    let response = CachedResponse {
        etag: "\"0123456789abcdef\"".to_owned(),
        content: vec![7; 200 * 1024],
    };
    cache.set(&url, &response);
    criterion.bench_function("cache/read a poster", |bencher| {
        bencher.iter(|| cache.get(black_box(&url)).unwrap())
    });
    // Waits for the disk: its time is the disk's more than the code's.
    let mut group = criterion.benchmark_group("cache");
    group.sample_size(10);
    group.bench_function("write a poster", |bencher| {
        bencher.iter_batched(
            || (),
            |()| cache.set(&url, black_box(&response)),
            BatchSize::PerIteration,
        )
    });
    group.finish();
}

criterion_group!(benches, json, volumes, logging, cache);
criterion_main!(benches);
