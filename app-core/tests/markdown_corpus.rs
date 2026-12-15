//! Obsidian-style fixture corpus for the Markdown parser.
// Desktop-only: D-0058 web limits do not apply.
#![allow(clippy::disallowed_methods)]

use app_core::markdown::MarkdownFacts;
use app_core::note;

const DAILY: &str = include_str!("fixtures/obsidian/daily-note.md");
const PLAIN: &str = include_str!("fixtures/obsidian/plain.md");
const UNCLOSED: &str = include_str!("fixtures/obsidian/unclosed.md");

fn assert_fact_ranges(text: &str, facts: &MarkdownFacts) {
    for range in facts
        .headings
        .iter()
        .map(|fact| &fact.range)
        .chain(facts.links.iter().map(|fact| &fact.range))
        .chain(facts.images.iter().map(|fact| &fact.range))
        .chain(facts.code_spans.iter().map(|fact| &fact.range))
        .chain(facts.code_blocks.iter().map(|fact| &fact.range))
        .chain(facts.quotes.iter().map(|fact| &fact.range))
        .chain(facts.lists.iter().map(|fact| &fact.range))
        .chain(facts.wikilinks.iter().map(|fact| &fact.range))
        .chain(facts.tags.iter().map(|fact| &fact.range))
    {
        assert!(range.start <= range.end && range.end <= text.len());
        assert!(text.is_char_boundary(range.start) && text.is_char_boundary(range.end));
    }
}

#[test]
fn markdown_obsidian_fixture_parses_frontmatter_and_facts() {
    let note = note::parse(DAILY).expect("fixture parses");
    assert_fact_ranges(DAILY, &note.facts);

    let frontmatter = note.frontmatter.as_ref().expect("frontmatter");
    assert_eq!(frontmatter.title.as_deref(), Some("Daily note"));
    assert_eq!(frontmatter.tags, ["journal", "#daily"]);
    assert_eq!(frontmatter.aliases, ["today"]);
    assert_eq!(frontmatter.extra["mood"], serde_json::json!("focused"));

    assert_eq!(note.facts.headings[0].text, "Daily note");
    let wikilinks: Vec<_> = note
        .facts
        .wikilinks
        .iter()
        .map(|link| (link.target.as_str(), link.alias.as_deref()))
        .collect();
    assert_eq!(wikilinks, [("Home", Some("home")), ("Projects/Sic", None)]);
    let tags: Vec<_> = note.facts.tags.iter().map(|tag| tag.tag.as_str()).collect();
    assert_eq!(tags, ["journal", "work/deep"]);
    assert_eq!(note.facts.quotes[0].callout.as_deref(), Some("tip"));
    assert_eq!(note.facts.code_blocks[0].language.as_deref(), Some("rust"));
    assert_eq!(note.facts.lists.len(), 1);
}

#[test]
fn markdown_fixture_without_frontmatter_parses_the_whole_note() {
    let note = note::parse(PLAIN).expect("fixture parses");
    assert!(note.frontmatter.is_none());
    assert_eq!(note.body_offset, 0);
    assert_fact_ranges(PLAIN, &note.facts);

    assert_eq!(
        note.facts.links[0].destination,
        "https://example.com/page#frag"
    );
    assert_eq!(note.facts.images[0].destination, "pic.png");
    let tags: Vec<_> = note.facts.tags.iter().map(|tag| tag.tag.as_str()).collect();
    assert_eq!(tags, ["real-tag"]);
    assert!(note.facts.wikilinks.is_empty());
}

#[test]
fn markdown_fixture_without_closing_fence_is_all_body() {
    let note = note::parse(UNCLOSED).expect("fixture parses");
    assert!(note.frontmatter.is_none());
    assert_eq!(note.body, UNCLOSED);
    assert_fact_ranges(UNCLOSED, &note.facts);
}
