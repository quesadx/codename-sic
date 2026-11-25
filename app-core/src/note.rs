//! A note parsed into optional frontmatter and Markdown facts.

use std::ops::Range;

use crate::frontmatter::{self, Block, Frontmatter, FrontmatterError};
use crate::markdown::{self, MarkdownFacts};

/// A parsed note. All fact offsets are relative to the original `text`.
#[derive(Clone, Debug, PartialEq)]
pub struct Note<'a> {
    pub frontmatter: Option<Frontmatter>,
    pub frontmatter_block: Option<Block>,
    pub body: &'a str,
    pub body_offset: usize,
    pub facts: MarkdownFacts,
}

impl Note<'_> {
    /// Byte range of the YAML inside the frontmatter fences.
    pub fn yaml_range(&self) -> Option<Range<usize>> {
        self.frontmatter_block
            .as_ref()
            .map(|block| block.yaml.clone())
    }
}

/// Parse a whole note. Invalid YAML is an error; the note text is untouched.
pub fn parse(text: &str) -> Result<Note<'_>, FrontmatterError> {
    let split = frontmatter::split(text);
    let data = match &split.frontmatter {
        Some(block) => Some(frontmatter::parse(&text[block.yaml.clone()])?),
        None => None,
    };
    Ok(Note {
        frontmatter: data,
        frontmatter_block: split.frontmatter,
        body: split.body,
        body_offset: split.body_offset,
        facts: markdown::parse_at(split.body, split.body_offset),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_combines_frontmatter_and_body_facts() {
        let text =
            "\u{feff}---\ntitle: Demo\ntags: [a, b]\nmood: calm\n---\n# Hi\n\n[[Home]] #tag\n";
        let note = parse(text).expect("note");
        let frontmatter = note.frontmatter.as_ref().expect("frontmatter");
        assert_eq!(frontmatter.title.as_deref(), Some("Demo"));
        assert_eq!(frontmatter.tags, ["a", "b"]);
        assert_eq!(frontmatter.extra["mood"], serde_json::json!("calm"));
        assert_eq!(
            &text[note.yaml_range().expect("yaml")],
            "title: Demo\ntags: [a, b]\nmood: calm\n"
        );
        assert_eq!(note.facts.headings[0].text, "Hi");
        assert_eq!(&text[note.facts.wikilinks[0].range.clone()], "[[Home]]");
        assert_eq!(&text[note.facts.tags[0].range.clone()], "#tag");
    }

    #[test]
    fn note_without_frontmatter_parses_from_the_first_byte() {
        let note = parse("# Hi\n").expect("note");
        assert!(note.frontmatter.is_none());
        assert_eq!(note.body_offset, 0);
        assert_eq!(note.facts.headings[0].range.start, 0);
        assert_eq!(note.facts.headings[0].range.end, 5);
    }

    #[test]
    fn note_with_invalid_frontmatter_errors() {
        let text = "---\ntitle: [broken\n---\n# Hi\n";
        assert!(parse(text).is_err());
    }
}
