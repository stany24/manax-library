//! Log files shared by both apps: `logs.txt` with lines as written, and `anonymized-logs.txt`, the one to attach to
//! a bug report, where every [`LogName`] is replaced by its kind and id, or a keyed digest.

use std::borrow::Cow;
use std::cell::Cell;
use std::fmt;
use std::hash::{BuildHasher, RandomState};
use std::io;
use std::path::Path;
use std::sync::OnceLock;

use tracing::{Event, Subscriber};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::Layer;
use tracing_subscriber::fmt::format::{DefaultFields, Format, Writer};
use tracing_subscriber::fmt::{FmtContext, FormatEvent, FormatFields};
use tracing_subscriber::registry::LookupSpan;

thread_local! {
    // Set by the anonymized file's formatters while they format; the console and logs.txt see the default.
    static ANONYMIZED: Cell<bool> = const { Cell::new(false) };
}

/// A name, or other text telling about the user, in a log line. The console and logs.txt show it as is,
/// anonymized-logs.txt only what it names and its id (`serie12`). Text with no id (a path, an address) gets a digest
/// instead (`path#1f2e3d4c`), the same for the same text until the app restarts, so lines about it can still be
/// matched.
///
/// Pass it to the log macro itself (`info!("{}", name)` or `serie = %name`): turned into a `String` before, it is
/// frozen as plain text in both files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogName {
    kind: Option<Cow<'static, str>>,
    id: Option<i64>,
    text: String,
}

impl LogName {
    pub fn anonymous() -> Self {
        Self {
            kind: None,
            id: None,
            text: "anonymous".into(),
        }
    }

    pub fn of(kind: &'static str, id: i64, name: impl Into<String>) -> Self {
        Self {
            kind: Some(kind.into()),
            id: Some(id),
            text: name.into(),
        }
    }

    pub fn of_text(kind: &'static str, text: impl Into<String>) -> Self {
        Self {
            kind: Some(kind.into()),
            id: None,
            text: text.into(),
        }
    }

    pub fn user(id: i64, name: impl Into<String>) -> Self {
        Self::of("user", id, name)
    }

    /// A name typed at login, which may be no one's.
    pub fn typed_user(name: impl Into<String>) -> Self {
        Self::of_text("user", name)
    }

    pub fn serie(id: i64, title: impl Into<String>) -> Self {
        Self::of("serie", id, title)
    }

    pub fn library(id: i64, name: impl Into<String>) -> Self {
        Self::of("library", id, name)
    }

    pub fn tag(id: i64, name: impl Into<String>) -> Self {
        Self::of("tag", id, name)
    }

    pub fn person(id: i64, name: impl Into<String>) -> Self {
        Self::of("person", id, name)
    }

    pub fn rank(id: i64, name: impl Into<String>) -> Self {
        Self::of("rank", id, name)
    }

    pub fn person_role(id: i64, name: impl Into<String>) -> Self {
        Self::of("personRole", id, name)
    }

    pub fn age_rating(id: i64, name: impl Into<String>) -> Self {
        Self::of("ageRating", id, name)
    }

    pub fn volume(id: i64, title: impl Into<String>) -> Self {
        Self::of("volume", id, title)
    }

    pub fn path(path: impl Into<String>) -> Self {
        Self::of_text("path", path)
    }

    pub fn folder(name: impl Into<String>) -> Self {
        Self::of_text("folder", name)
    }

    pub fn file(name: impl Into<String>) -> Self {
        Self::of_text("file", name)
    }

    pub fn address(address: impl Into<String>) -> Self {
        Self::of_text("address", address)
    }

    pub fn email(email: impl Into<String>) -> Self {
        Self::of_text("email", email)
    }

    /// The path of a request is kept, its query may carry a name: `/api/serie-links?query#1f2e3d4c`.
    pub fn request(path_and_query: impl Into<String>) -> Self {
        let text = path_and_query.into();
        let kind = text
            .split_once('?')
            .map(|(path, _)| Cow::Owned(format!("{path}?query")));
        Self { kind, id: None, text }
    }

    /// What anonymized-logs.txt shows.
    pub fn anonymized(&self) -> Cow<'_, str> {
        match (&self.kind, self.id) {
            (None, _) => Cow::Borrowed(&self.text),
            (Some(kind), Some(id)) => Cow::Owned(format!("{kind}{id}")),
            (Some(kind), None) => Cow::Owned(format!("{kind}#{:08x}", digest(&self.text))),
        }
    }
}

impl fmt::Display for LogName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if ANONYMIZED.get() {
            f.write_str(&self.anonymized())
        } else {
            f.write_str(&self.text)
        }
    }
}

// SipHash keyed at random once per process: stable until restart, not guessable from the text.
fn digest(text: &str) -> u32 {
    static KEY: OnceLock<RandomState> = OnceLock::new();
    (KEY.get_or_init(RandomState::new).hash_one(text) >> 32) as u32
}

// Sets the thread-local mode while it formats, and restores it even on a panic.
struct ModeGuard(bool);

impl ModeGuard {
    fn anonymized() -> Self {
        Self(ANONYMIZED.replace(true))
    }
}

impl Drop for ModeGuard {
    fn drop(&mut self) {
        ANONYMIZED.set(self.0);
    }
}

struct AnonymizedEvent<F>(F);

impl<S, N, F> FormatEvent<S, N> for AnonymizedEvent<F>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
    F: FormatEvent<S, N>,
{
    fn format_event(&self, ctx: &FmtContext<'_, S, N>, writer: Writer<'_>, event: &Event<'_>) -> fmt::Result {
        let _mode = ModeGuard::anonymized();
        self.0.format_event(ctx, writer, event)
    }
}

// Span fields are formatted once when the span opens and cached by formatter type: a type of its own keeps the
// anonymized copy apart from the plain one.
struct AnonymizedFields(DefaultFields);

impl<'w> FormatFields<'w> for AnonymizedFields {
    fn format_fields<R: tracing_subscriber::field::RecordFields>(&self, writer: Writer<'w>, fields: R) -> fmt::Result {
        let _mode = ModeGuard::anonymized();
        self.0.format_fields(writer, fields)
    }
}

/// Writes every line to `logs.txt` and again to `anonymized-logs.txt` with each [`LogName`] anonymized. A file a
/// day, the date added to its name (`logs.2026-12-09.txt`), the last `retained_days` kept. Error messages and
/// third-party lines are written as they are in both.
pub fn log_files<S>(folder: impl AsRef<Path>, retained_days: usize) -> io::Result<impl Layer<S> + Send + Sync>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    let file = |prefix: &str| {
        RollingFileAppender::builder()
            .rotation(Rotation::DAILY)
            .filename_prefix(prefix)
            .filename_suffix("txt")
            .max_log_files(retained_days.max(1))
            .build(folder.as_ref())
            .map_err(io::Error::other)
    };
    let plain = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(file("logs")?);
    let anonymized = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .fmt_fields(AnonymizedFields(DefaultFields::new()))
        .event_format(AnonymizedEvent(Format::default()))
        .with_writer(file("anonymized-logs")?);
    Ok(plain.and_then(anonymized))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracing_subscriber::layer::SubscriberExt;

    fn read(folder: &Path, prefix: &str) -> String {
        let mut text = String::new();
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.file_name().unwrap().to_str().unwrap().starts_with(prefix) {
                text += &std::fs::read_to_string(path).unwrap();
            }
        }
        text
    }

    #[test]
    fn only_the_plain_file_names_the_serie_and_the_path() {
        let folder = tempfile::tempdir().unwrap();
        let subscriber = tracing_subscriber::registry().with(log_files(folder.path(), 30).unwrap());
        tracing::subscriber::with_default(subscriber, || {
            let span = tracing::info_span!("scan", folder = %LogName::folder("Secret Folder"));
            let _entered = span.enter();
            tracing::info!(path = %LogName::path("/srv/manga/One Piece"), "Moved {}", LogName::serie(12, "One Piece"));
            tracing::warn!("third-party line kept");
        });

        let plain = read(folder.path(), "logs.");
        let anonymized = read(folder.path(), "anonymized-logs.");
        assert!(
            plain.contains("Moved One Piece") && plain.contains("/srv/manga/One Piece"),
            "{plain}"
        );
        assert!(plain.contains("Secret Folder"), "{plain}");
        assert!(
            !anonymized.contains("One Piece") && !anonymized.contains("Secret"),
            "{anonymized}"
        );
        assert!(
            anonymized.contains("Moved serie12") && anonymized.contains("path=path#"),
            "{anonymized}"
        );
        assert!(anonymized.contains("folder=folder#"), "{anonymized}");
        assert!(plain.contains("third-party line kept") && anonymized.contains("third-party line kept"));
    }

    #[test]
    fn digest_is_stable_and_request_keeps_its_path() {
        assert_eq!(LogName::path("/a").anonymized(), LogName::path("/a").anonymized());
        assert_ne!(LogName::path("/a").anonymized(), LogName::path("/b").anonymized());
        assert_eq!(LogName::request("/api/series").anonymized(), "/api/series");
        assert!(
            LogName::request("/api/serie-links?q=x")
                .anonymized()
                .starts_with("/api/serie-links?query#")
        );
        assert_eq!(LogName::user(3, "bob").to_string(), "bob");
    }
}
