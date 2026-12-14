//! The paths of the source plugins into JSON responses ([`crate::dto::source`]): no code, only a walk.
//!
//! A path is relative to the node it is read from, or to the whole document when it starts with `$`. Its steps:
//! `name` or `["name"]` (a key of an object), `[2]` (an element of an array), `*` or `[*]` (every element of an array,
//! every value of an object), `[?a.b=value]` and `[?a.b!=value]` (the elements whose value at `a.b` reads, or does not
//! read, `value`). The empty path is the node itself, and the path `@key` the key the node had in its object, for nodes
//! reached by `*`. A step on a value that does not have it gives nothing.

use std::fmt;

use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonPath {
    from_root: bool,
    kind: Kind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
    Steps(Vec<Step>),
    /// `@key`.
    Key,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Key(String),
    Index(usize),
    All,
    Filter {
        path: Vec<String>,
        value: String,
        equal: bool,
    },
}

/// Why a path could not be read: the text of the path and what is wrong with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathError {
    pub path: String,
    pub reason: &'static str,
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "path \"{}\": {}", self.path, self.reason)
    }
}

impl std::error::Error for PathError {}

/// A value reached by a path, with the key it had in its object.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Node<'a> {
    pub key: Option<&'a str>,
    pub value: &'a Value,
}

impl<'a> Node<'a> {
    pub fn root(value: &'a Value) -> Self {
        Self { key: None, value }
    }
}

impl JsonPath {
    pub fn parse(text: &str) -> Result<Self, PathError> {
        let fail = |reason| PathError {
            path: text.to_owned(),
            reason,
        };
        let (from_root, rest) = match text.strip_prefix('$') {
            Some(rest) => (true, rest.strip_prefix('.').unwrap_or(rest)),
            None => (false, text),
        };
        if rest == "@key" {
            return if from_root {
                Err(fail("@key is read from the node, not from the document"))
            } else {
                Ok(Self {
                    from_root,
                    kind: Kind::Key,
                })
            };
        }
        let steps = parse_steps(rest).map_err(fail)?;
        Ok(Self {
            from_root,
            kind: Kind::Steps(steps),
        })
    }

    /// The nodes the path reaches from `node`, or from `document` when it starts with `$`, in document order; `@key`
    /// gives the node itself.
    pub fn select<'a>(&self, document: &'a Value, node: Node<'a>) -> Vec<Node<'a>> {
        let start = if self.from_root { Node::root(document) } else { node };
        match &self.kind {
            // Its text is only read through `strings`.
            Kind::Key => vec![start],
            Kind::Steps(steps) => {
                let mut nodes = vec![start];
                for step in steps {
                    nodes = nodes.into_iter().flat_map(|node| apply(step, node)).collect();
                }
                nodes
            }
        }
    }

    /// The strings of the values reached: strings, numbers and booleans as they read, the elements of an array that
    /// is reached each on its own; `null`, objects and nested arrays give nothing. `@key` gives the key.
    pub fn strings(&self, document: &Value, node: Node<'_>) -> Vec<String> {
        if self.kind == Kind::Key {
            return node.key.map(|key| vec![key.to_owned()]).unwrap_or_default();
        }
        let mut found = Vec::new();
        for node in self.select(document, node) {
            match node.value {
                Value::Array(items) => found.extend(items.iter().filter_map(scalar)),
                value => found.extend(scalar(value)),
            }
        }
        found
    }
}

/// The text of a scalar.
pub fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

fn apply<'a>(step: &Step, node: Node<'a>) -> Vec<Node<'a>> {
    match step {
        Step::Key(key) => match node.value {
            Value::Object(map) => map
                .get_key_value(key)
                .map(|(key, value)| Node {
                    key: Some(key.as_str()),
                    value,
                })
                .into_iter()
                .collect(),
            _ => Vec::new(),
        },
        Step::Index(index) => match node.value {
            Value::Array(items) => items
                .get(*index)
                .map(|value| Node { key: None, value })
                .into_iter()
                .collect(),
            _ => Vec::new(),
        },
        Step::All => children(node),
        Step::Filter { path, value, equal } => children(node)
            .into_iter()
            .filter(|child| {
                let mut current = Some(child.value);
                for key in path {
                    current = current.and_then(|value| value.get(key));
                }
                current.and_then(scalar).is_some_and(|found| found == *value) == *equal
            })
            .collect(),
    }
}

fn children(node: Node<'_>) -> Vec<Node<'_>> {
    match node.value {
        Value::Array(items) => items.iter().map(|value| Node { key: None, value }).collect(),
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| Node {
                key: Some(key.as_str()),
                value,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn parse_steps(text: &str) -> Result<Vec<Step>, &'static str> {
    let mut steps = Vec::new();
    let mut rest = text;
    let mut first = true;
    while !rest.is_empty() {
        if let Some(inner) = rest.strip_prefix('[') {
            let (step, after) = parse_bracket(inner)?;
            steps.push(step);
            rest = after;
        } else {
            let name_text = if first {
                rest
            } else {
                rest.strip_prefix('.').ok_or("a step follows a dot or is in brackets")?
            };
            let end = name_text.find(['.', '[']).unwrap_or(name_text.len());
            let name = &name_text[..end];
            if name.is_empty() {
                return Err("empty step");
            }
            if name.contains([']', '"', '?', '=']) || name.starts_with('@') {
                return Err("a key with special characters is written [\"key\"]");
            }
            steps.push(if name == "*" {
                Step::All
            } else {
                Step::Key(name.to_owned())
            });
            rest = &name_text[end..];
        }
        first = false;
    }
    Ok(steps)
}

/// The step of brackets whose `[` is read, and what follows its `]`.
fn parse_bracket(inner: &str) -> Result<(Step, &str), &'static str> {
    if let Some(quoted) = inner.strip_prefix('"') {
        let end = quoted.find('"').ok_or("unclosed quote")?;
        let after = quoted[end + 1..].strip_prefix(']').ok_or("unclosed bracket")?;
        return Ok((Step::Key(quoted[..end].to_owned()), after));
    }
    let end = inner.find(']').ok_or("unclosed bracket")?;
    let (content, after) = (&inner[..end], &inner[end + 1..]);
    if content == "*" {
        return Ok((Step::All, after));
    }
    if let Some(filter) = content.strip_prefix('?') {
        let (path, value, equal) = match filter.split_once("!=") {
            Some((path, value)) => (path, value, false),
            None => {
                let (path, value) = filter
                    .split_once('=')
                    .ok_or("a filter is [?key=value] or [?key!=value]")?;
                (path, value, true)
            }
        };
        let path: Vec<String> = path.split('.').map(str::to_owned).collect();
        if path.iter().any(String::is_empty) {
            return Err("empty key in a filter");
        }
        return Ok((
            Step::Filter {
                path,
                value: value.to_owned(),
                equal,
            },
            after,
        ));
    }
    let index = content.parse().map_err(|_| "an index is a number, * or a filter")?;
    Ok((Step::Index(index), after))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn strings(path: &str, document: &Value) -> Vec<String> {
        JsonPath::parse(path).unwrap().strings(document, Node::root(document))
    }

    #[test]
    fn walks_keys_indexes_and_wildcards() {
        let document = json!({
            "data": {"media": [{"id": 1, "title": {"en": "One"}}, {"id": 2, "title": {"en": "Two", "fr": "Deux"}}]},
            "a.b": true
        });
        assert_eq!(strings("data.media[*].id", &document), ["1", "2"]);
        assert_eq!(strings("data.media[1].title.*", &document), ["Two", "Deux"]);
        assert_eq!(strings("data.media.*.title.en", &document), ["One", "Two"]);
        assert_eq!(strings("[\"a.b\"]", &document), ["true"]);
        assert_eq!(strings("data.missing", &document), Vec::<String>::new());
        assert_eq!(strings("data.media[5].id", &document), Vec::<String>::new());
    }

    #[test]
    fn an_array_reached_gives_its_elements() {
        let document = json!({"synonyms": ["A", "B", null, {"x": 1}]});
        assert_eq!(strings("synonyms", &document), ["A", "B"]);
    }

    #[test]
    fn filters_on_a_value() {
        let document = json!({"relationships": [
            {"type": "author", "id": "a"},
            {"type": "cover_art", "id": "c", "attributes": {"fileName": "c.jpg"}},
            {"type": "manga", "node": {"kind": "MANGA"}, "id": "m"},
            {"spoiler": false, "id": "s"}
        ]});
        assert_eq!(
            strings("relationships[?type=cover_art].attributes.fileName", &document),
            ["c.jpg"]
        );
        assert_eq!(strings("relationships[?node.kind=MANGA].id", &document), ["m"]);
        assert_eq!(strings("relationships[?spoiler=false].id", &document), ["s"]);
        assert_eq!(strings("relationships[?type!=author].id", &document), ["c", "m", "s"]);
    }

    #[test]
    fn reads_keys_and_the_root_from_a_node() {
        let document = json!({"lang": "ja", "titles": [{"en": "One"}, {"ja-ro": "Ichi"}]});
        let items = JsonPath::parse("titles[*].*")
            .unwrap()
            .select(&document, Node::root(&document));
        let key = JsonPath::parse("@key").unwrap();
        let root = JsonPath::parse("$.lang").unwrap();
        let read: Vec<(Vec<String>, Vec<String>)> = items
            .iter()
            .map(|item| (key.strings(&document, *item), root.strings(&document, *item)))
            .collect();
        assert_eq!(
            read,
            [
                (vec!["en".to_owned()], vec!["ja".to_owned()]),
                (vec!["ja-ro".to_owned()], vec!["ja".to_owned()])
            ]
        );
        assert_eq!(JsonPath::parse("").unwrap().strings(&document, items[0]), ["One"]);
    }

    #[test]
    fn refuses_malformed_paths() {
        for path in ["a..b", "a[", "a[x]", "a[\"b]", "a.", "$@key", "a[?b]", "a[?.b=1]", "@x"] {
            assert!(JsonPath::parse(path).is_err(), "{path}");
        }
    }
}
