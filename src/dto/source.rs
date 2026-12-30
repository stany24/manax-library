//! Source plugins: where a client fetches the metadata of series, as data rather than code. A plugin names the hosts
//! it may reach, the requests to send (templates filled with the search or the id) and where each field is read in
//! the answer: a [JSON path](crate::json_path) or, for HTML pages, a CSS selector. The client runs them; the server
//! stores them, with the source entry each serie was matched to.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::dto::serie::{SerieRelationType, Status};
use crate::json_path::JsonPath;

/// The longest key of a plugin, in characters.
pub const MAX_KEY_LENGTH: usize = 50;
/// The longest name of a plugin, in characters.
pub const MAX_NAME_LENGTH: usize = 100;
/// The longest id of a source entry, in characters.
pub const MAX_EXTERNAL_ID_LENGTH: usize = 200;
/// The longest wait between two requests a plugin may ask for.
pub const MAX_INTERVAL_MS: u32 = 60_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SourcePluginDto {
    pub id: i64,
    pub definition: SourceDefinition,
}

/// A serie and the id of its entry at the source of a plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct SerieSourceLinkDto {
    pub serie_id: i64,
    /// Not blank, at most 200 characters.
    pub external_id: String,
}

impl SerieSourceLinkDto {
    pub fn is_valid(&self) -> bool {
        !self.external_id.trim().is_empty() && self.external_id.chars().count() <= MAX_EXTERNAL_ID_LENGTH
    }
}

/// A plugin, as its file reads. Unknown fields are refused, so that a misspelt one is not silently ignored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SourceDefinition {
    /// Unique among the plugins of a server: lowercase letters, digits, `-` and `_`.
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub version: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The only hosts the plugin's requests and images may reach, by their exact name; always over HTTPS.
    pub hosts: Vec<String>,
    /// The least time between two requests of the plugin. Clients may wait longer: the Manax client sends at most one
    /// request a second to third-party services.
    #[serde(default = "default_interval")]
    pub min_interval_ms: u32,
    /// Sent with every request of the plugin.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    pub search: SearchSpec,
    pub serie: SerieSpec,
    /// How to read a person credited by the source, by the id its serie gave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<PersonSpec>,
}

fn default_interval() -> u32 {
    1000
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub enum RequestMethod {
    #[default]
    #[serde(rename = "GET")]
    Get,
    #[serde(rename = "POST")]
    Post,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub enum ResponseFormat {
    #[default]
    Json,
    Html,
}

/// A request. `${query}` (the search) and `${id}` (the entry) are filled in the URL (encoded), the headers and the
/// strings of the JSON body; a body string that is exactly `${id:int}` becomes the id as a number.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequestSpec {
    #[serde(default)]
    pub method: RequestMethod,
    /// `https://` and one of the plugin's hosts, written out.
    pub url: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    /// A JSON body, POST only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<Object>))]
    pub body: Option<Value>,
    #[serde(default)]
    pub format: ResponseFormat,
}

/// Where nodes are found: a JSON path for a JSON answer, a CSS selector for an HTML one; neither is the node read
/// from itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Nodes {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css: Option<String>,
}

/// Values read from the nodes found, then changed in this order: `split`, `pattern`, `map`, `template`. Each value is
/// trimmed, and an empty one dropped, between the steps.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Selector {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css: Option<String>,
    /// HTML: the attribute read rather than the text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribute: Option<String>,
    /// A constant, read in place of the nodes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// The value is HTML: its text is kept, line breaks and paragraphs as new lines.
    #[serde(default, skip_serializing_if = "is_false")]
    pub strip_html: bool,
    /// Cuts each value into several.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<String>,
    /// A regular expression: the first group of the first match, else the match, is kept; no match drops the value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    /// Values replaced, compared ignoring case.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub map: BTreeMap<String, String>,
    /// Drops the values `map` does not name.
    #[serde(default, skip_serializing_if = "is_false")]
    pub map_only: bool,
    /// The value put in a text: `${value}`, and `${id}` (the entry read).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
}

fn is_false(value: &bool) -> bool {
    !value
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SearchSpec {
    /// With `${query}`.
    pub request: RequestSpec,
    /// One node per entry found; the other fields are read from it.
    pub results: Nodes,
    pub id: Selector,
    pub title: Selector,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternative_titles: Vec<Selector>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<Selector>,
    /// The URL of an image, small if the source has one: shown when the user picks among the entries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poster: Option<Selector>,
}

/// The fields of a serie, each optional: a plugin imports what it reads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SerieSpec {
    /// With `${id}`.
    pub request: RequestSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Selector>,
    /// Read as a name of `Status` (`Ongoing`, `Completed`, `Hiatus`, `Cancelled`); others are ignored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<Selector>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternative_titles: Vec<TitleSpec>,
    /// Tag names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<Selector>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub persons: Vec<CreditSpec>,
    /// Image URLs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poster: Option<Selector>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banner: Option<Selector>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub relations: Vec<RelationSpec>,
    /// Ids of similar entries of the source.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub similar: Vec<Selector>,
}

/// Alternative titles: one per node of `items`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TitleSpec {
    pub items: Nodes,
    /// The node itself by default.
    #[serde(default)]
    pub name: Selector,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<Selector>,
}

/// Credited persons: one per node of `items` with a name and a role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreditSpec {
    pub items: Nodes,
    /// The person's id at the source, for `person`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Selector>,
    pub name: Selector,
    /// Read as the name of a role of the server.
    pub role: Selector,
}

/// Related entries: one per node of `items` with an id and a relation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RelationSpec {
    pub items: Nodes,
    pub id: Selector,
    /// Read as a name of `SerieRelationType` (`Prequel`, `Sequel`, `SideStory`, `MainStory`, `SpinOff`); others are
    /// ignored.
    pub relation: Selector,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PersonSpec {
    /// With `${id}`.
    pub request: RequestSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Selector>,
    /// An image URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poster: Option<Selector>,
}

/// A status by its name in a plugin.
pub fn status_named(name: &str) -> Option<Status> {
    Some(match name {
        "Ongoing" => Status::Ongoing,
        "Completed" => Status::Completed,
        "Hiatus" => Status::Hiatus,
        "Cancelled" => Status::Cancelled,
        _ => return None,
    })
}

/// A relation by its name in a plugin.
pub fn relation_named(name: &str) -> Option<SerieRelationType> {
    Some(match name {
        "Prequel" => SerieRelationType::Prequel,
        "Sequel" => SerieRelationType::Sequel,
        "SideStory" => SerieRelationType::SideStory,
        "MainStory" => SerieRelationType::MainStory,
        "SpinOff" => SerieRelationType::SpinOff,
        _ => return None,
    })
}

/// The host of an `https://` URL, when it is written out (no template in it).
pub fn https_host(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.contains(['@', '$', '{']) {
        return None;
    }
    let host = match authority.rsplit_once(':') {
        Some((host, port)) if port.parse::<u16>().is_ok() => host,
        Some(_) => return None,
        None => authority,
    };
    (!host.is_empty()).then_some(host)
}

/// Where a request is checked: which placeholders its templates may hold.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Placeholders {
    Search,
    Entry,
}

/// The `${…}` of a text.
fn placeholders(text: &str) -> impl Iterator<Item = &str> {
    text.split("${")
        .skip(1)
        .map(|part| part.split('}').next().unwrap_or(part))
}

impl SourceDefinition {
    /// Reads a plugin file and checks it.
    pub fn parse(text: &str) -> Result<Self, String> {
        let definition: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        definition.check()?;
        Ok(definition)
    }

    /// What the server can check of a plugin: names, hosts, requests and JSON paths. CSS selectors and regular
    /// expressions are checked by the client that reads them.
    pub fn check(&self) -> Result<(), String> {
        let key_chars = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_';
        if self.key.is_empty() || self.key.chars().count() > MAX_KEY_LENGTH || !self.key.chars().all(key_chars) {
            return Err("key: 1 to 50 lowercase letters, digits, '-' or '_'".into());
        }
        if self.name.trim().is_empty() || self.name.chars().count() > MAX_NAME_LENGTH {
            return Err("name: not blank, at most 100 characters".into());
        }
        if self.hosts.is_empty() {
            return Err("hosts: at least one".into());
        }
        let host_chars = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.';
        for host in &self.hosts {
            if host.is_empty() || !host.chars().all(host_chars) || host.starts_with('.') || host.ends_with('.') {
                return Err(format!("hosts: \"{host}\" is not a lowercase host name"));
            }
        }
        if self.min_interval_ms > MAX_INTERVAL_MS {
            return Err("minIntervalMs: at most 60000".into());
        }
        check_headers(&self.headers, "headers")?;
        self.check_request(&self.search.request, Placeholders::Search, "search.request")?;
        let format = self.search.request.format;
        check_nodes(&self.search.results, format, "search.results")?;
        check_selector(&self.search.id, format, "search.id")?;
        check_selector(&self.search.title, format, "search.title")?;
        for (index, title) in self.search.alternative_titles.iter().enumerate() {
            check_selector(title, format, &format!("search.alternativeTitles[{index}]"))?;
        }
        if let Some(year) = &self.search.year {
            check_selector(year, format, "search.year")?;
        }
        if let Some(poster) = &self.search.poster {
            check_selector(poster, format, "search.poster")?;
        }
        self.check_serie()?;
        if let Some(person) = &self.person {
            self.check_request(&person.request, Placeholders::Entry, "person.request")?;
            let format = person.request.format;
            for (name, selector) in [("description", &person.description), ("poster", &person.poster)] {
                if let Some(selector) = selector {
                    check_selector(selector, format, &format!("person.{name}"))?;
                }
            }
        }
        Ok(())
    }

    fn check_serie(&self) -> Result<(), String> {
        let serie = &self.serie;
        self.check_request(&serie.request, Placeholders::Entry, "serie.request")?;
        let format = serie.request.format;
        for (name, selector) in [
            ("description", &serie.description),
            ("status", &serie.status),
            ("poster", &serie.poster),
            ("banner", &serie.banner),
        ] {
            if let Some(selector) = selector {
                check_selector(selector, format, &format!("serie.{name}"))?;
            }
        }
        if let Some(status) = &serie.status
            && let Some(value) = status.map.values().find(|value| status_named(value).is_none())
        {
            return Err(format!("serie.status.map: \"{value}\" is not a status"));
        }
        for (index, title) in serie.alternative_titles.iter().enumerate() {
            let at = format!("serie.alternativeTitles[{index}]");
            check_nodes(&title.items, format, &format!("{at}.items"))?;
            check_selector(&title.name, format, &format!("{at}.name"))?;
            if let Some(language) = &title.language {
                check_selector(language, format, &format!("{at}.language"))?;
            }
        }
        for (index, tag) in serie.tags.iter().enumerate() {
            check_selector(tag, format, &format!("serie.tags[{index}]"))?;
        }
        for (index, credit) in serie.persons.iter().enumerate() {
            let at = format!("serie.persons[{index}]");
            check_nodes(&credit.items, format, &format!("{at}.items"))?;
            if let Some(id) = &credit.id {
                check_selector(id, format, &format!("{at}.id"))?;
            }
            check_selector(&credit.name, format, &format!("{at}.name"))?;
            check_selector(&credit.role, format, &format!("{at}.role"))?;
        }
        for (index, relation) in serie.relations.iter().enumerate() {
            let at = format!("serie.relations[{index}]");
            check_nodes(&relation.items, format, &format!("{at}.items"))?;
            check_selector(&relation.id, format, &format!("{at}.id"))?;
            check_selector(&relation.relation, format, &format!("{at}.relation"))?;
            if let Some(value) = relation
                .relation
                .map
                .values()
                .find(|value| relation_named(value).is_none())
            {
                return Err(format!("{at}.relation.map: \"{value}\" is not a relation"));
            }
        }
        for (index, similar) in serie.similar.iter().enumerate() {
            check_selector(similar, format, &format!("serie.similar[{index}]"))?;
        }
        Ok(())
    }

    fn check_request(&self, request: &RequestSpec, allowed: Placeholders, at: &str) -> Result<(), String> {
        let host = https_host(&request.url).ok_or_else(|| format!("{at}.url: https:// and a host written out"))?;
        if !self.hosts.iter().any(|allowed| allowed == host) {
            return Err(format!("{at}.url: \"{host}\" is not in hosts"));
        }
        check_headers(&request.headers, &format!("{at}.headers"))?;
        let known = |name: &str, whole_body_string: bool| match (allowed, name) {
            (Placeholders::Search, "query") | (Placeholders::Entry, "id") => true,
            (Placeholders::Entry, "id:int") => whole_body_string,
            _ => false,
        };
        let texts = std::iter::once(request.url.as_str()).chain(request.headers.values().map(String::as_str));
        for text in texts {
            if let Some(name) = placeholders(text).find(|name| !known(name, false)) {
                return Err(format!("{at}: unknown placeholder ${{{name}}}"));
            }
        }
        match (&request.body, request.method) {
            (Some(_), RequestMethod::Get) => return Err(format!("{at}.body: only with POST")),
            (Some(body), RequestMethod::Post) => {
                let mut strings = Vec::new();
                body_strings(body, &mut strings);
                for text in strings {
                    let whole = text.starts_with("${") && text.ends_with('}') && placeholders(text).count() == 1;
                    if let Some(name) = placeholders(text).find(|name| !known(name, whole)) {
                        return Err(format!("{at}.body: unknown placeholder ${{{name}}}"));
                    }
                }
            }
            (None, _) => {}
        }
        Ok(())
    }
}

fn body_strings<'a>(value: &'a Value, found: &mut Vec<&'a str>) {
    match value {
        Value::String(text) => found.push(text),
        Value::Array(items) => items.iter().for_each(|item| body_strings(item, found)),
        Value::Object(map) => map.values().for_each(|item| body_strings(item, found)),
        _ => {}
    }
}

fn check_headers(headers: &BTreeMap<String, String>, at: &str) -> Result<(), String> {
    let token = |c: char| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c);
    for (name, value) in headers {
        if name.is_empty() || !name.chars().all(token) {
            return Err(format!("{at}: \"{name}\" is not a header name"));
        }
        if value.chars().any(|c| c.is_control()) {
            return Err(format!("{at}.{name}: control characters"));
        }
    }
    Ok(())
}

fn check_nodes(nodes: &Nodes, format: ResponseFormat, at: &str) -> Result<(), String> {
    check_where(nodes.path.as_deref(), nodes.css.as_deref(), format, at)
}

fn check_where(path: Option<&str>, css: Option<&str>, format: ResponseFormat, at: &str) -> Result<(), String> {
    match format {
        ResponseFormat::Json if css.is_some() => Err(format!("{at}: css on a JSON answer")),
        ResponseFormat::Html if path.is_some() => Err(format!("{at}: path on an HTML answer")),
        _ => match path.map(JsonPath::parse) {
            Some(Err(error)) => Err(format!("{at}: {error}")),
            _ => Ok(()),
        },
    }
}

fn check_selector(selector: &Selector, format: ResponseFormat, at: &str) -> Result<(), String> {
    check_where(selector.path.as_deref(), selector.css.as_deref(), format, at)?;
    if selector.attribute.is_some() && format == ResponseFormat::Json {
        return Err(format!("{at}.attribute: on a JSON answer"));
    }
    if selector.split.as_deref() == Some("") {
        return Err(format!("{at}.split: empty"));
    }
    if let Some(template) = &selector.template
        && let Some(name) = placeholders(template).find(|name| *name != "value" && *name != "id")
    {
        return Err(format!("{at}.template: unknown placeholder ${{{name}}}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_as_json() {
        let definition = check(|_| {}).unwrap();
        let text = serde_json::to_string(&definition).unwrap();
        assert_eq!(SourceDefinition::parse(&text).unwrap(), definition);
    }

    fn minimal() -> Value {
        serde_json::json!({
            "key": "test",
            "name": "Test",
            "hosts": ["api.example.org"],
            "search": {
                "request": {"url": "https://api.example.org/search?q=${query}"},
                "results": {"path": "results"},
                "id": {"path": "id"},
                "title": {"path": "title"}
            },
            "serie": {"request": {"url": "https://api.example.org/series/${id}"}}
        })
    }

    fn check(change: impl FnOnce(&mut Value)) -> Result<SourceDefinition, String> {
        let mut value = minimal();
        change(&mut value);
        SourceDefinition::parse(&value.to_string())
    }

    #[test]
    fn a_minimal_plugin_is_valid() {
        let definition = check(|_| {}).unwrap();
        assert_eq!(definition.min_interval_ms, 1000);
        assert!(definition.person.is_none());
    }

    #[test]
    fn a_search_may_read_a_poster() {
        let poster = |selector: Value| check(|v| v["search"]["poster"] = selector);
        let template = "https://img.example.org/${id}/${value}";
        let definition = poster(serde_json::json!({"path": "cover", "template": template})).unwrap();
        assert_eq!(definition.search.poster.unwrap().template.as_deref(), Some(template));
        assert!(poster(serde_json::json!({"css": "img"})).is_err());
        assert!(poster(serde_json::json!({"path": "cover", "template": "${query}"})).is_err());
    }

    #[test]
    fn requests_only_reach_the_hosts_over_https() {
        assert!(check(|v| v["search"]["request"]["url"] = "http://api.example.org/s".into()).is_err());
        assert!(check(|v| v["search"]["request"]["url"] = "https://evil.org/s".into()).is_err());
        assert!(check(|v| v["search"]["request"]["url"] = "https://${query}/s".into()).is_err());
        assert!(check(|v| v["search"]["request"]["url"] = "https://api.example.org@evil.org/".into()).is_err());
        assert!(check(|v| v["search"]["request"]["url"] = "https://api.example.org:8443/s".into()).is_ok());
        assert!(check(|v| v["hosts"] = serde_json::json!(["API.example.org"])).is_err());
    }

    #[test]
    fn placeholders_are_known() {
        assert!(check(|v| v["search"]["request"]["url"] = "https://api.example.org/${id}".into()).is_err());
        assert!(check(|v| v["serie"]["request"]["url"] = "https://api.example.org/${query}".into()).is_err());
        assert!(
            check(|v| {
                v["serie"]["request"]["method"] = "POST".into();
                v["serie"]["request"]["body"] = serde_json::json!({"variables": {"id": "${id:int}"}});
            })
            .is_ok()
        );
        assert!(
            check(|v| {
                v["serie"]["request"]["method"] = "POST".into();
                v["serie"]["request"]["body"] = serde_json::json!({"q": "x ${id:int}"});
            })
            .is_err()
        );
        assert!(check(|v| v["serie"]["request"]["body"] = serde_json::json!({})).is_err());
        assert!(check(|v| v["search"]["title"]["template"] = "${value} ${other}".into()).is_err());
    }

    #[test]
    fn refuses_unknown_fields_and_bad_names() {
        assert!(check(|v| v["search"]["title"]["paht"] = "x".into()).is_err());
        assert!(check(|v| v["key"] = "Not a key".into()).is_err());
        assert!(check(|v| v["name"] = " ".into()).is_err());
        assert!(check(|v| v["search"]["id"]["path"] = "a..b".into()).is_err());
        assert!(check(|v| v["search"]["id"]["css"] = "a".into()).is_err());
        assert!(check(|v| v["serie"]["status"] = serde_json::json!({"map": {"x": "Done"}})).is_err());
    }

    #[test]
    fn source_links_have_an_id() {
        let link = |id: &str| SerieSourceLinkDto {
            serie_id: 1,
            external_id: id.into(),
        };
        assert!(link("12").is_valid());
        assert!(!link(" ").is_valid());
        assert!(!link(&"1".repeat(201)).is_valid());
    }
}
