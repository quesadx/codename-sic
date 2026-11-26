//! Indexable Markdown facts with byte offsets into the source.
//!
//! Parsing is read-only. Wikilinks, tags and callout types are scanned from the
//! source outside code, HTML and link ranges, because they are Obsidian syntax
//! that pulldown-cmark does not model.

use std::ops::Range;

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag as CmarkTag};

/// The explicit pulldown-cmark option allow-list. No YAML metadata option: the
/// frontmatter is split before this runs.
const OPTIONS: Options = Options::ENABLE_GFM.union(Options::ENABLE_TASKLISTS);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarkdownFacts {
    pub headings: Vec<Heading>,
    pub links: Vec<Link>,
    pub images: Vec<Image>,
    pub code_spans: Vec<CodeSpan>,
    pub code_blocks: Vec<CodeBlock>,
    pub quotes: Vec<Quote>,
    pub lists: Vec<List>,
    /// GFM task-list markers (`[ ]`, `[x]`, `[X]`), covering the spaces before `[`.
    pub task_markers: Vec<Range<usize>>,
    pub wikilinks: Vec<Wikilink>,
    pub tags: Vec<Tag>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heading {
    pub level: u8,
    pub text: String,
    pub range: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub destination: String,
    pub text: String,
    pub range: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub destination: String,
    pub range: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeSpan {
    pub text: String,
    pub range: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeBlock {
    /// First word of the fence info string, if any.
    pub language: Option<String>,
    pub fenced: bool,
    pub range: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quote {
    /// Obsidian callout type, lowercased, e.g. `note`; `None` for plain quotes.
    pub callout: Option<String>,
    pub range: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct List {
    pub ordered: bool,
    pub start: Option<u64>,
    pub range: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wikilink {
    pub target: String,
    pub alias: Option<String>,
    pub embed: bool,
    pub range: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub tag: String,
    pub range: Range<usize>,
}

impl MarkdownFacts {
    /// Move every offset by `base`, for facts parsed from a body slice.
    pub fn shift(&mut self, base: usize) {
        if base == 0 {
            return;
        }
        for range in self.ranges_mut() {
            range.start += base;
            range.end += base;
        }
    }

    fn ranges_mut(&mut self) -> impl Iterator<Item = &mut Range<usize>> {
        self.headings
            .iter_mut()
            .map(|fact| &mut fact.range)
            .chain(self.links.iter_mut().map(|fact| &mut fact.range))
            .chain(self.images.iter_mut().map(|fact| &mut fact.range))
            .chain(self.code_spans.iter_mut().map(|fact| &mut fact.range))
            .chain(self.code_blocks.iter_mut().map(|fact| &mut fact.range))
            .chain(self.quotes.iter_mut().map(|fact| &mut fact.range))
            .chain(self.lists.iter_mut().map(|fact| &mut fact.range))
            .chain(self.task_markers.iter_mut())
            .chain(self.wikilinks.iter_mut().map(|fact| &mut fact.range))
            .chain(self.tags.iter_mut().map(|fact| &mut fact.range))
    }
}

/// Parse Markdown facts with offsets relative to `text`.
pub fn parse(text: &str) -> MarkdownFacts {
    let mut facts = MarkdownFacts::default();
    let mut excluded = Vec::new();
    let mut heading: Option<(u8, Range<usize>, String)> = None;
    let mut link: Option<(String, Range<usize>, String)> = None;

    for (event, range) in Parser::new_ext(text, OPTIONS).into_offset_iter() {
        match event {
            Event::Start(tag) => match tag {
                CmarkTag::Heading { level, .. } => {
                    heading = Some((level as u8, range, String::new()));
                }
                CmarkTag::Link { dest_url, .. } => {
                    excluded.push(range.clone());
                    link = Some((dest_url.into_string(), range, String::new()));
                }
                CmarkTag::Image { dest_url, .. } => {
                    excluded.push(range.clone());
                    facts.images.push(Image {
                        destination: dest_url.into_string(),
                        range,
                    });
                }
                CmarkTag::CodeBlock(kind) => {
                    excluded.push(range.clone());
                    let (fenced, language) = match kind {
                        CodeBlockKind::Fenced(info) => {
                            (true, info.split_whitespace().next().map(str::to_owned))
                        }
                        CodeBlockKind::Indented => (false, None),
                    };
                    facts.code_blocks.push(CodeBlock {
                        language,
                        fenced,
                        range,
                    });
                }
                CmarkTag::BlockQuote(_) => {
                    let callout = callout_type(&text[range.clone()]);
                    facts.quotes.push(Quote { callout, range });
                }
                CmarkTag::List(start) => {
                    facts.lists.push(List {
                        ordered: start.is_some(),
                        start,
                        range,
                    });
                }
                _ => {}
            },
            Event::End(end) => match end {
                pulldown_cmark::TagEnd::Heading(_) => {
                    if let Some((level, range, text)) = heading.take() {
                        facts.headings.push(Heading {
                            level,
                            text: text.trim().to_owned(),
                            range,
                        });
                    }
                }
                pulldown_cmark::TagEnd::Link => {
                    if let Some((destination, range, text)) = link.take() {
                        facts.links.push(Link {
                            destination,
                            text: text.trim().to_owned(),
                            range,
                        });
                    }
                }
                _ => {}
            },
            Event::Text(value) => {
                if let Some((_, _, text)) = &mut heading {
                    text.push_str(&value);
                }
                if let Some((_, _, text)) = &mut link {
                    text.push_str(&value);
                }
            }
            Event::TaskListMarker(_) => {
                // The range covers the marker's leading spaces and the checkbox.
                facts.task_markers.push(range);
            }
            Event::Code(value) => {
                if let Some((_, _, text)) = &mut heading {
                    text.push_str(&value);
                }
                if let Some((_, _, text)) = &mut link {
                    text.push_str(&value);
                }
                facts.code_spans.push(CodeSpan {
                    text: value.into_string(),
                    range: range.clone(),
                });
                excluded.push(range);
            }
            Event::SoftBreak | Event::HardBreak => {
                if let Some((_, _, text)) = &mut heading {
                    text.push(' ');
                }
                if let Some((_, _, text)) = &mut link {
                    text.push(' ');
                }
            }
            Event::Html(_) | Event::InlineHtml(_) => excluded.push(range),
            _ => {}
        }
    }

    excluded.sort_by_key(|range| range.start);
    let excluded = merge_ranges(excluded);
    scan_inline(text, 0, &excluded, &mut facts);
    facts
}

/// Parse Markdown facts with every offset shifted by `base`.
pub fn parse_at(text: &str, base: usize) -> MarkdownFacts {
    let mut facts = parse(text);
    facts.shift(base);
    facts
}

/// Merge overlapping or touching ranges so overlap checks are a binary search.
fn merge_ranges(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|range| range.start);
    let mut merged: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    merged
}

fn overlaps(ranges: &[Range<usize>], candidate: &Range<usize>) -> bool {
    let index = ranges.partition_point(|range| range.start < candidate.end);
    index > 0 && ranges[index - 1].end > candidate.start
}

fn scan_inline(text: &str, base: usize, excluded: &[Range<usize>], facts: &mut MarkdownFacts) {
    // shortcut: wikilink targets and tags are scanned, not resolved against the
    // vault; upgrade when links must resolve headings/blocks or report backlinks.
    let mut index = 0;
    while index < text.len() {
        let Some(character) = text[index..].chars().next() else {
            break;
        };
        if character == '#' {
            if let Some(tag) = tag_at(text, index) {
                let range = (base + index)..(base + tag.end);
                if !overlaps(excluded, &(index..tag.end)) {
                    facts.tags.push(Tag {
                        tag: tag.name,
                        range,
                    });
                }
            }
        } else if character == '[' && text[index..].starts_with("[[") {
            let line_end = text[index + 2..]
                .find('\n')
                .map_or(text.len(), |newline| index + 2 + newline);
            if !text[index + 2..line_end].contains("]]") {
                // No closer on this line: skip it once instead of rescanning for every
                // opening bracket.
                index = line_end;
                continue;
            }
            if let Some(link) = wikilink_at(text, index) {
                let range = (base + link.start)..(base + link.end);
                if !overlaps(excluded, &(link.start..link.end)) {
                    facts.wikilinks.push(Wikilink {
                        target: link.target,
                        alias: link.alias,
                        embed: link.embed,
                        range,
                    });
                }
                index = link.end;
                continue;
            }
        }
        index += character.len_utf8();
    }
}

struct ScannedTag {
    name: String,
    end: usize,
}

fn tag_at(text: &str, start: usize) -> Option<ScannedTag> {
    let previous = text[..start].chars().next_back();
    if previous.is_some_and(|character| {
        character.is_alphanumeric() || matches!(character, '_' | '-' | '/' | '#' | '\\')
    }) {
        return None;
    }

    let mut end = start + '#'.len_utf8();
    let first = text[end..].chars().next()?;
    if !(first.is_alphanumeric() || first == '_') {
        return None;
    }

    let mut name = String::new();
    for (offset, character) in text[end..].char_indices() {
        if !(character.is_alphanumeric() || matches!(character, '_' | '-' | '/')) {
            break;
        }
        name.push(character);
        end = start + 1 + offset + character.len_utf8();
    }
    while name.ends_with('/') {
        name.pop();
        end -= 1;
    }
    if !name.chars().any(|character| !character.is_numeric()) {
        return None;
    }
    Some(ScannedTag { name, end })
}

struct ScannedWikilink {
    target: String,
    alias: Option<String>,
    embed: bool,
    start: usize,
    end: usize,
}

fn wikilink_at(text: &str, index: usize) -> Option<ScannedWikilink> {
    let embed = index > 0 && text.as_bytes()[index - 1] == b'!';
    let start = if embed { index - 1 } else { index };
    let content_start = index + 2;
    let line_end = text[content_start..]
        .find('\n')
        .map_or(text.len(), |newline| content_start + newline);
    let close = text[content_start..line_end].find("]]")? + content_start;
    let (target, alias) = match text[content_start..close].split_once('|') {
        Some((target, alias)) => (target.trim(), Some(alias.trim().to_owned())),
        None => (text[content_start..close].trim(), None),
    };
    if target.is_empty() {
        return None;
    }
    Some(ScannedWikilink {
        target: target.to_owned(),
        alias,
        embed,
        start,
        end: close + 2,
    })
}

/// First-line callout type: `> [!note]` (possibly nested) becomes `note`.
fn callout_type(quote: &str) -> Option<String> {
    let mut line = quote.lines().next()?.trim_start();
    while let Some(rest) = line.strip_prefix('>') {
        line = rest.trim_start();
    }
    let kind = line.strip_prefix("[!")?.split_once(']')?.0.trim();
    if kind.is_empty() {
        None
    } else {
        Some(kind.to_ascii_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use proptest::prelude::*;

    use super::*;

    #[test]
    fn markdown_reports_headings_links_images_and_code() {
        let text = "# Head *one*\n\n[link](dest \"title\") and ![alt](pic.png)\n\n`inline`\n\n```rust no_run\nfn main() {}\n```\n";
        let facts = parse(text);
        assert_eq!(facts.headings.len(), 1);
        assert_eq!(facts.headings[0].level, 1);
        assert_eq!(facts.headings[0].text, "Head one");
        assert_eq!(
            text[facts.headings[0].range.clone()].trim_end(),
            "# Head *one*"
        );

        assert_eq!(facts.links.len(), 1);
        assert_eq!(facts.links[0].destination, "dest");
        assert_eq!(facts.links[0].text, "link");
        assert_eq!(
            &text[facts.links[0].range.clone()],
            "[link](dest \"title\")"
        );

        assert_eq!(facts.images.len(), 1);
        assert_eq!(facts.images[0].destination, "pic.png");

        assert_eq!(facts.code_spans.len(), 1);
        assert_eq!(facts.code_spans[0].text, "inline");
        assert_eq!(&text[facts.code_spans[0].range.clone()], "`inline`");

        assert_eq!(facts.code_blocks.len(), 1);
        assert_eq!(facts.code_blocks[0].language.as_deref(), Some("rust"));
        assert!(facts.code_blocks[0].fenced);
    }

    #[test]
    fn markdown_reports_wikilinks_and_tags() {
        let text = "See [[Home|start]] and ![[diagram.png]]. #work/deep and #tag-two.\n";
        let facts = parse(text);
        assert_eq!(facts.wikilinks.len(), 2);
        assert_eq!(facts.wikilinks[0].target, "Home");
        assert_eq!(facts.wikilinks[0].alias.as_deref(), Some("start"));
        assert!(!facts.wikilinks[0].embed);
        assert!(facts.wikilinks[1].embed);
        assert_eq!(facts.wikilinks[1].target, "diagram.png");

        let tags: Vec<_> = facts.tags.iter().map(|tag| tag.tag.as_str()).collect();
        assert_eq!(tags, ["work/deep", "tag-two"]);
        for fact in &facts.tags {
            assert_eq!(&text[fact.range.clone()], format!("#{}", fact.tag));
        }
    }

    #[test]
    fn markdown_code_fences_hide_tags_and_wikilinks() {
        let text =
            "Before #real\n\n```md\n#fake [[fake]]\n```\n\n`#inline [[inline]]` after #also-real\n";
        let facts = parse(text);
        let tags: Vec<_> = facts.tags.iter().map(|tag| tag.tag.as_str()).collect();
        let links: Vec<_> = facts
            .wikilinks
            .iter()
            .map(|link| link.target.as_str())
            .collect();
        assert_eq!(tags, ["real", "also-real"]);
        assert_eq!(links, Vec::<&str>::new());
    }

    #[test]
    fn markdown_does_not_take_headings_or_link_destinations_as_tags() {
        let text = "# Heading\n\n[link](#anchor) and C# not-a-tag and issue &#39;\n";
        let facts = parse(text);
        assert!(facts.tags.is_empty(), "{:?}", facts.tags);
    }

    #[test]
    fn markdown_recognizes_callouts_and_lists() {
        let text = "> [!TIP] Tip title\n> body\n\n> plain\n\n1. one\n2. two\n\n- bullet\n";
        let facts = parse(text);
        assert_eq!(facts.quotes.len(), 2);
        assert_eq!(facts.quotes[0].callout.as_deref(), Some("tip"));
        assert_eq!(facts.quotes[1].callout, None);
        assert_eq!(facts.lists.len(), 2);
        assert!(facts.lists[0].ordered);
        assert_eq!(facts.lists[0].start, Some(1));
        assert!(!facts.lists[1].ordered);
    }

    #[test]
    fn markdown_body_offsets_are_shifted() {
        let facts = parse_at("A #tag\n", 100);
        assert_eq!(facts.tags[0].range, 102..106);
    }

    fn arbitrary_text() -> impl Strategy<Value = String> {
        proptest::collection::vec(
            prop_oneof![
                any::<char>(),
                Just('#'),
                Just('['),
                Just(']'),
                Just('!'),
                Just('`'),
                Just('|'),
                Just('\n'),
                Just('-'),
                Just('>'),
            ],
            0..300,
        )
        .prop_map(|characters| characters.into_iter().collect())
    }

    fn assert_valid(text: &str, facts: &MarkdownFacts) {
        let ranges = facts
            .headings
            .iter()
            .map(|fact| &fact.range)
            .chain(facts.links.iter().map(|fact| &fact.range))
            .chain(facts.images.iter().map(|fact| &fact.range))
            .chain(facts.code_spans.iter().map(|fact| &fact.range))
            .chain(facts.code_blocks.iter().map(|fact| &fact.range))
            .chain(facts.quotes.iter().map(|fact| &fact.range))
            .chain(facts.lists.iter().map(|fact| &fact.range))
            .chain(facts.task_markers.iter())
            .chain(facts.wikilinks.iter().map(|fact| &fact.range))
            .chain(facts.tags.iter().map(|fact| &fact.range));
        for range in ranges {
            assert!(range.start <= range.end, "{range:?}");
            assert!(range.end <= text.len(), "{range:?} > {}", text.len());
            assert!(text.is_char_boundary(range.start), "{range:?}");
            assert!(text.is_char_boundary(range.end), "{range:?}");
            let _ = &text[range.clone()];
        }
    }

    proptest! {
        #[test]
        fn markdown_offsets_stay_inside_the_source(text in arbitrary_text()) {
            let facts = parse(&text);
            assert_valid(&text, &facts);
        }

        #[test]
        fn markdown_parsing_is_deterministic(text in arbitrary_text()) {
            prop_assert_eq!(parse(&text), parse(&text));
        }
    }

    #[test]
    fn unmatched_wikilink_brackets_stay_linear() {
        let note = "[[".repeat(50_000);
        let started = Instant::now();
        let facts = parse(&note);
        let elapsed = started.elapsed();
        assert!(facts.wikilinks.is_empty());
        assert!(
            elapsed < Duration::from_secs(2),
            "unclosed brackets took {elapsed:?}"
        );
    }

    #[test]
    fn markdown_one_megabyte_note_is_not_pathological() {
        let mut note = String::with_capacity(1_100_000);
        while note.len() < 1_000_000 {
            note.push_str(
                "## Heading\n\nSome *text* with [[link]] and #tag and `code`.\n\n\
                 > [!NOTE]\n> quoted\n\n```rust\nfn main() {}\n```\n\n\
                 - item one\n- item two\n\n",
            );
        }
        let started = Instant::now();
        let facts = parse(&note);
        let elapsed = started.elapsed();
        eprintln!("markdown: parsed {} bytes in {elapsed:?}", note.len());
        assert!(!facts.headings.is_empty());
        assert!(elapsed < Duration::from_secs(5), "parse took {elapsed:?}");
    }
}
