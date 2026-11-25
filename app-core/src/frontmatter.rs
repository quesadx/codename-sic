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
