//! Frontmatter splitting and typed YAML parsing.
//!
//! The leading `---` block is split out by byte range and only then parsed, so a
//! malformed note is reported as an error and never rewritten.

use std::collections::BTreeMap;
use std::ops::Range;

use serde::{Deserialize, Deserializer};

/// Byte ranges of a leading `---` frontmatter block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// Whole block, from the opening fence through the closing fence line ending.
    pub range: Range<usize>,
    /// The YAML between the fences.
    pub yaml: Range<usize>,
}

/// A note split into optional frontmatter and its body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Split<'a> {
    pub frontmatter: Option<Block>,
    /// Note text after the frontmatter block, or the whole note when there is none.
    pub body: &'a str,
    /// Byte offset of `body` in the original note.
    pub body_offset: usize,
}

/// Typed Obsidian-style frontmatter plus unknown keys.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Frontmatter {
    pub title: Option<String>,
    #[serde(deserialize_with = "string_or_list")]
    pub tags: Vec<String>,
    #[serde(deserialize_with = "string_or_list")]
    pub aliases: Vec<String>,
    pub created: Option<String>,
    pub updated: Option<String>,
    /// Keys this crate does not model, kept as parsed YAML/JSON values.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, thiserror::Error)]
pub enum FrontmatterError {
    #[error("invalid YAML frontmatter: {0}")]
    Yaml(#[from] serde_saphyr::Error),
}

/// Split a leading frontmatter block from a note.
///
/// A UTF-8 BOM is skipped. An opening `---` without a closing fence is not a
/// frontmatter block; the whole note is returned as body.
// shortcut: only a leading `---` fence is recognized (no `...` or `+++` closers),
// upgrade when other frontmatter dialects are actually needed.
pub fn split(text: &str) -> Split<'_> {
    let start = if text.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let Some(yaml_start) = opening_fence_end(text, start) else {
        return Split {
            frontmatter: None,
            body: &text[start..],
            body_offset: start,
        };
    };

    let mut line = yaml_start;
    while line < text.len() {
        if &text[line..line_end(text, line)] == "---" {
            let body_offset = next_line(text, line).unwrap_or(text.len());
            return Split {
                frontmatter: Some(Block {
                    range: start..body_offset,
                    yaml: yaml_start..line,
                }),
                body: &text[body_offset..],
                body_offset,
            };
        }
        match next_line(text, line) {
            Some(next) => line = next,
            None => break,
        }
    }

    Split {
        frontmatter: None,
        body: &text[start..],
        body_offset: start,
    }
}

/// Parse the YAML between frontmatter fences.
pub fn parse(yaml: &str) -> Result<Frontmatter, FrontmatterError> {
    Ok(serde_saphyr::from_str(yaml)?)
}

/// Byte just past the opening `---` line, if the note starts with one.
fn opening_fence_end(text: &str, start: usize) -> Option<usize> {
    if &text[start..line_end(text, start)] != "---" {
        return None;
    }
    next_line(text, start)
}

/// End of a line's content, excluding `\n` and a preceding `\r`.
fn line_end(text: &str, start: usize) -> usize {
    match text[start..].find('\n') {
        Some(newline) => {
            let mut end = start + newline;
            if end > start && text.as_bytes()[end - 1] == b'\r' {
                end -= 1;
            }
            end
        }
        None => text.len(),
    }
}

/// Start of the line after `start`, or `None` at the end of the text.
fn next_line(text: &str, start: usize) -> Option<usize> {
    text[start..].find('\n').map(|newline| start + newline + 1)
}

/// Insert, replace or remove one top-level frontmatter string, preserving the rest.
///
/// Only the named key's own line (and an indented value below it) changes; every
/// other key, comment, blank line and the body stay byte-identical. `value` is
/// written as a quoted YAML string. A note without frontmatter gains a block that
/// uses the note's existing line ending.
pub fn set_string(text: &str, key: &str, value: Option<&str>) -> String {
    let split_text = split(text);
    let Some(block) = split_text.frontmatter else {
        let Some(value) = value else {
            return text.to_owned();
        };
        let newline = line_ending(text);
        let bom = if text.starts_with('\u{feff}') {
            '\u{feff}'.len_utf8()
        } else {
            0
        };
        return format!(
            "{}---{newline}{key}: {}{newline}---{newline}{}",
            &text[..bom],
            quote(value),
            &text[bom..]
        );
    };

    let newline = line_ending(&text[..block.range.end]);
    let yaml = &text[block.yaml.clone()];
    let mut kept = String::with_capacity(yaml.len());
    let mut skipping = false;
    for line in yaml.split_inclusive('\n') {
        let body = line.strip_suffix('\n').unwrap_or(line);
        let body = body.strip_suffix('\r').unwrap_or(body);
        if !body.starts_with([' ', '\t']) {
            skipping = body
                .strip_prefix(key)
                .is_some_and(|rest| rest.starts_with(':'));
            if skipping {
                continue;
            }
        } else if skipping {
            continue;
        }
        kept.push_str(line);
    }
    if let Some(value) = value {
        if !kept.is_empty() && !kept.ends_with('\n') {
            kept.push_str(newline);
        }
        kept.push_str(&format!("{key}: {}", quote(value)));
        kept.push_str(newline);
    }

    let mut updated = String::with_capacity(text.len() + kept.len());
    updated.push_str(&text[..block.yaml.start]);
    updated.push_str(&kept);
    updated.push_str(&text[block.yaml.end..]);
    updated
}

/// A YAML double-quoted string, escaped so a path with quotes or backslashes parses.
fn quote(value: &str) -> String {
    let mut quoted = String::with_capacity(value.len() + 2);
    quoted.push('"');
    for character in value.chars() {
        match character {
            '\\' => quoted.push_str("\\\\"),
            '"' => quoted.push_str("\\\""),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            character if character.is_control() => {
                quoted.push_str(&format!("\\u{:04x}", character as u32));
            }
            character => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

/// The note's first line ending, or `\n` when it has none yet.
fn line_ending(text: &str) -> &'static str {
    match text.find('\n') {
        Some(newline) if newline > 0 && text.as_bytes()[newline - 1] == b'\r' => "\r\n",
        _ => "\n",
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StringOrList {
    One(String),
    Many(Vec<String>),
}

fn string_or_list<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    Ok(match Option::<StringOrList>::deserialize(deserializer)? {
        None => Vec::new(),
        Some(StringOrList::One(value)) => vec![value],
        Some(StringOrList::Many(values)) => values,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn frontmatter_splits_plain_block() {
        let text = "---\ntitle: Hi\n---\nBody\n";
        let split = split(text);
        let block = split.frontmatter.expect("frontmatter");
        assert_eq!(&text[block.yaml.clone()], "title: Hi\n");
        assert_eq!(&text[block.range.clone()], "---\ntitle: Hi\n---\n");
        assert_eq!(split.body, "Body\n");
        assert_eq!(split.body_offset, 18);
    }

    #[test]
    fn frontmatter_splits_crlf_block() {
        let text = "---\r\ntitle: Hi\r\n---\r\nBody\r\n";
        let split = split(text);
        let block = split.frontmatter.expect("frontmatter");
        assert_eq!(&text[block.yaml.clone()], "title: Hi\r\n");
        assert_eq!(split.body, "Body\r\n");
        assert_eq!(
            parse(&text[block.yaml.clone()])
                .expect("yaml")
                .title
                .as_deref(),
            Some("Hi")
        );
    }

    #[test]
    fn frontmatter_skips_utf8_bom() {
        let text = "\u{feff}---\ntitle: Hi\n---\nBody";
        let split = split(text);
        let block = split.frontmatter.expect("frontmatter");
        assert_eq!(block.range.start, 3);
        assert_eq!(&text[block.yaml.clone()], "title: Hi\n");
        assert_eq!(split.body, "Body");
        assert_eq!(split.body_offset, 21);
    }

    #[test]
    fn frontmatter_without_closing_fence_is_body() {
        let text = "---\ntitle: Hi\nBody";
        let split = split(text);
        assert!(split.frontmatter.is_none());
        assert_eq!(split.body, text);
        assert_eq!(split.body_offset, 0);
    }

    #[test]
    fn frontmatter_must_start_on_first_line() {
        let text = "\n---\ntitle: Hi\n---\nBody";
        let split = split(text);
        assert!(split.frontmatter.is_none());
        assert_eq!(split.body, text);
    }

    #[test]
    fn frontmatter_allows_empty_and_eof_closed_blocks() {
        let split_note = split("---\n---\nBody");
        let block = split_note.frontmatter.expect("frontmatter");
        assert_eq!(block.yaml, 4..4);
        assert_eq!(split_note.body, "Body");
        assert_eq!(parse("").expect("empty yaml"), Frontmatter::default());

        let split_note = split("---\ntitle: Hi\n---");
        assert_eq!(split_note.frontmatter.expect("frontmatter").yaml, 4..14);
        assert_eq!(split_note.body, "");
    }

    #[test]
    fn frontmatter_typed_fields_and_unknown_keys() {
        let yaml = "\
title: Hi
tags: [a, b]
aliases: Other
created: 2026-11-25
mood: focused
nested:
  key: 1
";
        let frontmatter = parse(yaml).expect("yaml");
        assert_eq!(frontmatter.title.as_deref(), Some("Hi"));
        assert_eq!(frontmatter.tags, ["a", "b"]);
        assert_eq!(frontmatter.aliases, ["Other"]);
        assert_eq!(frontmatter.created.as_deref(), Some("2026-11-25"));
        assert_eq!(frontmatter.extra["mood"], serde_json::json!("focused"));
        assert_eq!(frontmatter.extra["nested"]["key"], serde_json::json!(1));
    }

    #[test]
    fn frontmatter_accepts_scalar_or_list_collections() {
        let frontmatter = parse("tags: one\naliases:\n  - two\n  - three\n").expect("yaml");
        assert_eq!(frontmatter.tags, ["one"]);
        assert_eq!(frontmatter.aliases, ["two", "three"]);
    }

    #[test]
    fn invalid_frontmatter_yaml_errors() {
        let text = "---\ntitle: [unclosed\n---\nBody";
        let split = split(text);
        let block = split.frontmatter.expect("frontmatter");
        assert!(parse(&text[block.yaml.clone()]).is_err());
    }

    #[test]
    fn set_string_adds_a_block_and_keeps_the_body() {
        let text = "# Project\nBody\n";
        let updated = set_string(text, "repo", Some("/vault/repo"));
        assert_eq!(
            updated,
            "---\nrepo: \"/vault/repo\"\n---\n# Project\nBody\n"
        );
        let split_note = split(&updated);
        let block = split_note.frontmatter.expect("frontmatter");
        assert_eq!(
            parse(&updated[block.yaml.clone()]).expect("yaml").extra["repo"],
            serde_json::json!("/vault/repo")
        );
    }

    #[test]
    fn set_string_replaces_only_its_key_and_keeps_unknown_keys() {
        let text = "---\ntitle: Sic\nrepo: old\nstatus: active\n---\n# Sic\n";
        let updated = set_string(text, "repo", Some("new"));
        assert_eq!(
            updated,
            "---\ntitle: Sic\nstatus: active\nrepo: \"new\"\n---\n# Sic\n"
        );
        assert_eq!(set_string(&updated, "repo", Some("new")), updated);
    }

    #[test]
    fn set_string_removes_only_the_key_and_its_indented_value() {
        let text = "---\ntitle: Sic\nrepo:\n  - old\nstatus: active\n---\nBody\n";
        let updated = set_string(text, "repo", None);
        assert_eq!(updated, "---\ntitle: Sic\nstatus: active\n---\nBody\n");
        assert_eq!(set_string(&updated, "repo", None), updated);
    }

    #[test]
    fn set_string_leaves_nested_keys_alone() {
        let text = "---\nmeta:\n  repo: nested\nrepo: outer\n---\n";
        let updated = set_string(text, "repo", None);
        assert_eq!(updated, "---\nmeta:\n  repo: nested\n---\n");
    }

    #[test]
    fn set_string_quotes_and_preserves_crlf() {
        let text = "---\r\ntitle: Sic\r\n---\r\nBody\r\n";
        let updated = set_string(text, "repo", Some("C:\\Code\\\"sic\""));
        assert_eq!(
            updated,
            "---\r\ntitle: Sic\r\nrepo: \"C:\\\\Code\\\\\\\"sic\\\"\"\r\n---\r\nBody\r\n"
        );
        let split_note = split(&updated);
        let block = split_note.frontmatter.expect("frontmatter");
        assert_eq!(
            parse(&updated[block.yaml.clone()]).expect("yaml").extra["repo"],
            serde_json::json!("C:\\Code\\\"sic\"")
        );
    }

    proptest! {
        #[test]
        fn set_string_round_trips_any_plain_value(value in "[^\\n\\r]{0,40}") {
            let text = "---\ntitle: T\n---\nBody\n";
            let updated = set_string(text, "repo", Some(&value));
            let split_note = split(&updated);
            let block = split_note.frontmatter.expect("frontmatter");
            let frontmatter = parse(&updated[block.yaml.clone()]).expect("yaml");
            prop_assert_eq!(frontmatter.extra["repo"].as_str(), Some(value.as_str()));
            prop_assert_eq!(set_string(&updated, "repo", Some(&value)), updated);
            prop_assert_eq!(set_string(text, "repo", None), text.to_owned());
        }
    }

    proptest! {
        #[test]
        fn frontmatter_ranges_are_char_boundaries(text in any::<String>()) {
            let split_note = split(&text);
            if let Some(block) = &split_note.frontmatter {
                prop_assert!(text.is_char_boundary(block.range.start));
                prop_assert!(text.is_char_boundary(block.range.end));
                prop_assert!(text.is_char_boundary(block.yaml.start));
                prop_assert!(text.is_char_boundary(block.yaml.end));
                prop_assert!(block.range.start <= block.yaml.start);
                prop_assert!(block.yaml.end <= block.range.end);
            }
            prop_assert!(text.is_char_boundary(split_note.body_offset));
            prop_assert_eq!(split_note.body, &text[split_note.body_offset..]);
            prop_assert_eq!(split_note.clone(), split(&text));
        }
    }
}
