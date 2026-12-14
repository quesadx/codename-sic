//! Parsing of Markdown checkbox tasks and Obsidian Tasks metadata.
//!
//! Parsing is read-only. `Task::set_status` rewrites only the checkbox state byte of a
//! note's text; callers own the write.

use std::ops::Range;

use jiff::civil::Date;
use winnow::Parser;
use winnow::ascii::space1;
use winnow::combinator::{alt, cut_err, terminated};
use winnow::error::{ContextError, ErrMode};
use winnow::token::{literal, take_while};

use crate::markdown::MarkdownFacts;

/// Metadata spans are relative to `text`, just like the task's source range.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TaskMetadata {
    pub scheduled: Option<TaskField<Date>>,
    pub due: Option<TaskField<Date>>,
    pub priority: Option<TaskField<Priority>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskField<T> {
    pub value: T,
    pub range: Range<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Lowest,
    Low,
    Normal,
    Medium,
    High,
    Highest,
}

impl Priority {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lowest => "lowest",
            Self::Low => "low",
            Self::Normal => "normal",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Highest => "highest",
        }
    }
}

impl Priority {
    /// The Obsidian Tasks mark for this priority; `Normal` has none.
    pub fn symbol(self) -> Option<&'static str> {
        match self {
            Self::Highest => Some("🔺"),
            Self::High => Some("⏫"),
            Self::Medium => Some("🔼"),
            Self::Low => Some("🔽"),
            Self::Lowest => Some("⏬"),
            Self::Normal => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskStatus {
    Todo,
    Done,
    Cancelled,
}

impl TaskStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::Done => "done",
            Self::Cancelled => "cancelled",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub status: TaskStatus,
    pub title: String,
    pub metadata: TaskMetadata,
    /// The checkbox line, including its list marker and line ending.
    pub range: Range<usize>,
    /// The single state byte inside the checkbox (` `, `x`, `X` or `-`).
    pub state_range: Range<usize>,
    /// The line content after the checkbox, including any trailing metadata.
    pub title_range: Range<usize>,
}

/// Parse every checkbox list item, preserving full-source byte offsets.
pub fn parse(text: &str) -> Vec<Task> {
    // Match frontmatter's BOM rule: the BOM is not part of the first line's Markdown.
    let skip = if text.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let body = &text[skip..];
    let facts = crate::markdown::parse(body);
    let mut tasks = parse_body(body, &facts, 0);
    if skip != 0 {
        for task in &mut tasks {
            task.shift(skip);
        }
    }
    tasks
}

fn parse_body(text: &str, facts: &MarkdownFacts, fact_base: usize) -> Vec<Task> {
    // GFM decides what is a task list item: nested items count, a lazy paragraph
    // continuation or an indented code block does not. `[-]` is not a GFM marker, so it
    // is accepted separately when the line sits inside a list.
    let mut markers = facts.task_markers.iter().peekable();

    let mut tasks = Vec::new();
    let mut offset = 0;
    while offset < text.len() {
        let start = offset;
        let current_end = line_end(text, offset);
        let line = text[offset..current_end].trim_end_matches(['\r', '\n']);
        offset = current_end + usize::from(current_end < text.len());
        let Some(content) = marker(line) else {
            continue;
        };
        let box_start = start + content;
        let fact_box_start = box_start + fact_base;
        while markers
            .peek()
            .is_some_and(|range| range.start < fact_box_start && range.end <= fact_box_start)
        {
            markers.next();
        }
        let Some((status, after_box)) = checkbox(&line[content..]) else {
            continue;
        };
        let gfm_marker = markers
            .peek()
            .is_some_and(|range| range.start <= fact_box_start && fact_box_start < range.end);
        let in_list = facts
            .lists
            .iter()
            .any(|list| list.range.start <= fact_box_start && fact_box_start < list.range.end);
        if !gfm_marker && !(status == TaskStatus::Cancelled && in_list) {
            continue;
        }
        if facts.code_blocks.iter().any(|block| {
            block.range.start < fact_box_start + after_box && block.range.end > fact_box_start
        }) {
            continue;
        }
        let content_start = box_start + after_box;
        let content_end = line_end(text, content_start);
        let (title, metadata) = parse_content(&text[content_start..content_end], content_start);
        if title.is_empty() {
            continue;
        }
        tasks.push(Task {
            status,
            title,
            metadata,
            range: start..offset,
            state_range: box_start + 1..box_start + 2,
            title_range: content_start..content_end,
        });
    }
    tasks
}

/// Parse a whole note's tasks the way the index does: the body only, so a fence or a
/// checkbox inside frontmatter never hides or adds a task. Offsets are the note's.
pub fn parse_note(text: &str) -> Vec<Task> {
    let split = crate::frontmatter::split(text);
    parse_at(split.body, split.body_offset)
}

/// Parse tasks in `text`, shifting every offset by `base`.
pub fn parse_at(text: &str, base: usize) -> Vec<Task> {
    let mut tasks = parse(text);
    if base != 0 {
        for task in &mut tasks {
            task.shift(base);
        }
    }
    tasks
}

/// Parse tasks from a body whose Markdown facts were already parsed and shifted by
/// `base`. The indexer needs those facts for its own rows, so this avoids parsing the
/// same body twice.
pub(crate) fn parse_at_with_facts(text: &str, base: usize, facts: &MarkdownFacts) -> Vec<Task> {
    let mut tasks = parse_body(text, facts, base);
    if base != 0 {
        for task in &mut tasks {
            task.shift(base);
        }
    }
    tasks
}

/// Append one canonical open task line to a capture note's text.
///
/// Existing bytes are preserved. The line uses the note's CRLF line ending when it
/// already ends with one, and `\n` otherwise. Empty titles produce no line.
pub fn append_capture(note: &str, title: &str) -> Option<String> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        return None;
    }
    let newline = if note.ends_with("\r\n") { "\r\n" } else { "\n" };
    let mut captured = note.to_owned();
    if !captured.is_empty() && !captured.ends_with('\n') {
        captured.push_str(newline);
    }
    captured.push_str("- [ ] ");
    captured.push_str(&title);
    captured.push_str(newline);
    Some(captured)
}

impl Task {
    /// Move every offset by `base`, for tasks parsed from a body slice.
    pub fn shift(&mut self, base: usize) {
        fn shift(range: &mut Range<usize>, base: usize) {
            range.start += base;
            range.end += base;
        }
        shift(&mut self.range, base);
        shift(&mut self.state_range, base);
        shift(&mut self.title_range, base);
        if let Some(field) = &mut self.metadata.scheduled {
            shift(&mut field.range, base);
        }
        if let Some(field) = &mut self.metadata.due {
            shift(&mut field.range, base);
        }
        if let Some(field) = &mut self.metadata.priority {
            shift(&mut field.range, base);
        }
    }

    /// Set or clear this task's `📅` due date in `text`, preserving every other byte.
    ///
    /// Returns `None` unless `text` still holds this task's checkbox state, so a stale
    /// offset can never rewrite unrelated text. Setting the same date twice is a no-op.
    pub fn set_due(&self, text: &str, due: Option<Date>) -> Option<String> {
        if !matches!(text.get(self.state_range.clone())?, " " | "x" | "X" | "-") {
            return None;
        }
        text.get(self.title_range.clone())?;
        // The due field's range must still hold a due token: a stale offset can lie off a
        // character boundary or point at other text, and splicing there would panic or
        // eat unrelated bytes.
        if let Some(field) = &self.metadata.due {
            let token = text.get(field.range.clone())?;
            if !["📅", "due:", "[due::", "(due::"]
                .iter()
                .any(|marker| token.starts_with(marker))
            {
                return None;
            }
        }
        match (&self.metadata.due, due) {
            (Some(field), Some(date)) if field.value == date => Some(text.to_owned()),
            (Some(field), Some(date)) => {
                let token = format!("📅 {date}");
                Some(splice(text, field.range.clone(), &token))
            }
            (Some(field), None) => {
                let mut start = field.range.start;
                if text
                    .get(start.saturating_sub(1)..start)
                    .is_some_and(|space| matches!(space, " " | "\t"))
                {
                    start -= 1;
                }
                Some(splice(text, start..field.range.end, ""))
            }
            (None, Some(date)) => {
                let content = text.get(self.title_range.clone())?;
                let mut kept = content.trim_end_matches([' ', '\t', '\r']);
                // An Obsidian block ID (`^abc`) must stay last on the line to keep working.
                if let Some((before, id)) = kept.rsplit_once(' ')
                    && id.len() > 1
                    && id.starts_with('^')
                    && id[1..]
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-')
                {
                    kept = before.trim_end_matches([' ', '\t']);
                }
                let end = self.title_range.start + kept.len();
                Some(splice(text, end..end, &format!(" 📅 {date}")))
            }
            (None, None) => Some(text.to_owned()),
        }
    }

    /// Replace this task's checkbox state in `text`, preserving every other byte.
    ///
    /// Returns `None` unless `text` contains this task's state byte, so a stale offset
    /// can never rewrite unrelated text.
    pub fn set_status(&self, text: &str, status: TaskStatus) -> Option<String> {
        let current = text.get(self.state_range.clone())?;
        if !matches!(current, " " | "x" | "X" | "-") {
            return None;
        }
        let state = match status {
            TaskStatus::Todo => ' ',
            TaskStatus::Done => 'x',
            TaskStatus::Cancelled => '-',
        };
        let mut updated = String::with_capacity(text.len());
        updated.push_str(&text[..self.state_range.start]);
        updated.push(state);
        updated.push_str(&text[self.state_range.end..]);
        Some(updated)
    }
}

/// Replace `range` in `text` with `with`.
fn splice(text: &str, range: Range<usize>, with: &str) -> String {
    let mut updated = String::with_capacity(text.len() + with.len());
    updated.push_str(&text[..range.start]);
    updated.push_str(with);
    updated.push_str(&text[range.end..]);
    updated
}

fn checkbox(input: &str) -> Option<(TaskStatus, usize)> {
    let bytes = input.as_bytes();
    if bytes.first() != Some(&b'[') {
        return None;
    }
    let (status, close) = match bytes.get(1) {
        Some(b' ') => (TaskStatus::Todo, 2),
        Some(b'x' | b'X') => (TaskStatus::Done, 2),
        Some(b'-') => (TaskStatus::Cancelled, 2),
        _ => return None,
    };
    if bytes.get(close) != Some(&b']') {
        return None;
    }
    let after = close + 1;
    if input[after..]
        .chars()
        .next()
        .is_some_and(|character| !character.is_ascii_whitespace())
    {
        return None;
    }
    Some((status, after))
}

fn marker(line: &str) -> Option<usize> {
    let line = line.strip_suffix('\n').unwrap_or(line);
    let line = line.strip_suffix('\r').unwrap_or(line);
    // Blockquote markers may precede the list marker: `> - [ ] x`, `> > - [ ] x`.
    let mut offset = 0;
    let mut rest = line;
    loop {
        let trimmed = rest.trim_start_matches([' ', '\t']);
        offset += rest.len() - trimmed.len();
        rest = trimmed;
        let Some(after) = rest.strip_prefix('>') else {
            break;
        };
        offset += 1;
        rest = after;
    }
    // The loop left `rest` at the first character that is neither quote nor space.
    let box_start = rest.find('[')?;
    let marker_text = rest[..box_start].trim_end_matches([' ', '\t']);
    let valid = if matches!(marker_text, "-" | "*" | "+" | "." | ")") {
        true
    } else if let Some(digits) = marker_text.strip_suffix(['.', ')']) {
        !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
    } else {
        false
    };
    // A list marker is followed by one to four spaces (CommonMark), never zero.
    let gap = box_start - marker_text.len();
    (valid && (1..=4).contains(&gap)).then_some(offset + box_start)
}

fn line_end(text: &str, start: usize) -> usize {
    text[start..]
        .find('\n')
        .map_or(text.len(), |newline| start + newline)
}

#[derive(Debug)]
enum ParsedField {
    Scheduled(Date),
    Due(Date),
    Priority(Priority),
    /// A project/repo/follow-up token still stripped from old task lines; the value
    /// is no longer stored or shown.
    Ignored,
}

const MAX_TRAILING_TOKENS: usize = 8;

fn parse_content(content: &str, base: usize) -> (String, TaskMetadata) {
    // A CRLF line leaves its `\r` in the slice; trailing whitespace would otherwise
    // hide the metadata at the end of the title.
    let content = content.trim_end_matches([' ', '\t', '\r']);
    let mut metadata = TaskMetadata::default();
    // What is removed from the title: the field plus the space before it. Fields may sit
    // anywhere after the description (Obsidian Tasks reads `📅 2026-12-14 #tag` as due),
    // so the line is walked right to left and every field is taken out wherever it is.
    let mut removed: Vec<(usize, usize)> = Vec::new();
    // `scan` walks the words right to left; `limit` is where the last field accepted
    // begins, so a field can swallow the words of its own value but never overlap one
    // already read.
    let mut scan = content.len();
    let mut limit = content.len();
    // Old `project:`/`repo:`/`follow-up:` tokens go only from the trailing run (D-0037):
    // before a title word they are prose, as in "Ask about project: Apollo timeline".
    // `plain` holds the starts of words read so far that no field has taken.
    let mut plain: Vec<usize> = Vec::new();
    // shortcut: only the last 8 metadata fields are read; older ones stay in the title,
    // upgrade when a real line carries more.
    while removed.len() < MAX_TRAILING_TOKENS {
        let Some(start) = word_start(content, scan) else {
            break;
        };
        match field_at(content, start).filter(|(field, field_end)| {
            *field_end <= limit
                && !(matches!(field, ParsedField::Ignored)
                    && plain.iter().any(|word| *word >= *field_end))
        }) {
            Some((field, field_end)) => {
                plain.retain(|word| *word < start || *word >= field_end);
                let range = base + start..base + field_end;
                match field {
                    ParsedField::Scheduled(value) => {
                        metadata.scheduled = Some(TaskField { value, range });
                    }
                    ParsedField::Due(value) => metadata.due = Some(TaskField { value, range }),
                    ParsedField::Priority(value) => {
                        metadata.priority = Some(TaskField { value, range });
                    }
                    ParsedField::Ignored => {}
                }
                let remove_start = content[..start].trim_end_matches([' ', '\t']).len();
                removed.push((remove_start, field_end));
                limit = remove_start;
                scan = remove_start;
            }
            None => {
                plain.push(start);
                scan = start;
            }
        }
    }
    let mut title = String::with_capacity(content.len());
    let mut cursor = 0;
    for (start, field_end) in removed.iter().rev() {
        title.push_str(&content[cursor..*start]);
        cursor = *field_end;
    }
    title.push_str(&content[cursor..]);
    (title.trim().to_owned(), metadata)
}

/// Start of the whitespace-delimited word that ends at `end`.
fn word_start(content: &str, end: usize) -> Option<usize> {
    // Trim the same whitespace the split below uses; trimming only spaces and tabs let
    // a trailing no-break space return `end` itself, and the caller looped forever.
    let before = content.get(..end)?.trim_end_matches(char::is_whitespace);
    if before.is_empty() {
        return None;
    }
    Some(
        before
            .char_indices()
            .rev()
            .find(|(_, character)| character.is_whitespace())
            .map_or(0, |(index, character)| index + character.len_utf8()),
    )
}

/// A metadata field starting at `start`, and its end. The field must end at a word
/// boundary, so `📅 2026-12-14#tag` is not a date.
fn field_at(content: &str, start: usize) -> Option<(ParsedField, usize)> {
    let mut remaining = &content[start..];
    let field = metadata_field.parse_next(&mut remaining).ok()?;
    let field_end = content.len() - remaining.len();
    remaining
        .chars()
        .next()
        .is_none_or(|character| character.is_whitespace())
        .then_some((field, field_end))
}

fn metadata_field(input: &mut &str) -> Result<ParsedField, ErrMode<ContextError>> {
    if input.starts_with('⏳') || input.starts_with('📅') {
        date_field(input)
    } else if ["🔺", "⏫", "🔼", "🔽", "⏬"]
        .iter()
        .any(|symbol| input.starts_with(symbol))
    {
        priority_field(input)
    } else if input.starts_with("due:")
        || input.starts_with("[due::")
        || input.starts_with("(due::")
    {
        due_text_field(input)
    } else {
        text_field(input)
    }
}

/// `due:2026-12-14` and the Dataview inline fields `[due:: 2026-12-14]` and
/// `(due:: 2026-12-14)`. They are read as a due date and never written back: a date
/// edit replaces the whole token with `📅`.
fn due_text_field(input: &mut &str) -> Result<ParsedField, ErrMode<ContextError>> {
    let backtrack = || ErrMode::Backtrack(ContextError::new());
    let original = *input;
    let (rest, close) = if let Some(rest) = original.strip_prefix("[due::") {
        (rest.trim_start_matches([' ', '\t']), Some(']'))
    } else if let Some(rest) = original.strip_prefix("(due::") {
        (rest.trim_start_matches([' ', '\t']), Some(')'))
    } else if let Some(rest) = original.strip_prefix("due:") {
        (rest, None)
    } else {
        return Err(backtrack());
    };
    let mut cursor = rest;
    let date = iso_date(&mut cursor).map_err(|_| backtrack())?;
    if let Some(close) = close {
        cursor = cursor.strip_prefix(close).ok_or_else(backtrack)?;
    }
    *input = cursor;
    Ok(ParsedField::Due(date))
}

fn date_field(input: &mut &str) -> Result<ParsedField, ErrMode<ContextError>> {
    let due = input.starts_with('📅');
    cut_err(alt((
        terminated(literal("📅"), space1),
        terminated(literal("⏳"), space1),
    )))
    .parse_next(input)?;
    let date = cut_err(iso_date).parse_next(input)?;
    Ok(if due {
        ParsedField::Due(date)
    } else {
        ParsedField::Scheduled(date)
    })
}

fn priority_field(input: &mut &str) -> Result<ParsedField, ErrMode<ContextError>> {
    let original = *input;
    let symbol = ["🔺", "⏫", "🔼", "🔽", "⏬"]
        .into_iter()
        .find(|symbol| original.starts_with(symbol))
        .ok_or_else(|| ErrMode::Backtrack(ContextError::new()))?;
    let value = match symbol {
        "🔺" => Priority::Highest,
        "⏫" => Priority::High,
        "🔼" => Priority::Medium,
        "🔽" => Priority::Low,
        _ => Priority::Lowest,
    };
    *input = &original[symbol.len()..];
    Ok(ParsedField::Priority(value))
}

fn text_field(input: &mut &str) -> Result<ParsedField, ErrMode<ContextError>> {
    let kind = ["project:", "repo:", "follow-up:"]
        .into_iter()
        .find(|kind| input.starts_with(kind))
        .ok_or_else(|| ErrMode::Backtrack(ContextError::new()))?;
    *input = &input[kind.len()..];
    *input = input.trim_start_matches([' ', '\t']);
    take_while(1.., |character: char| {
        character.is_alphanumeric()
            || matches!(
                character,
                '_' | '-' | '/' | '.' | '@' | ':' | '?' | '#' | '&' | '='
            )
    })
    .parse_next(input)?;
    Ok(ParsedField::Ignored)
}

fn iso_date(input: &mut &str) -> Result<Date, ErrMode<ContextError>> {
    let date = cut_err(take_while(10..=10, |character: char| {
        character.is_ascii_digit() || character == '-'
    }))
    .parse_next(input)?;
    if date.as_bytes().get(4) != Some(&b'-') || date.as_bytes().get(7) != Some(&b'-') {
        return Err(ErrMode::Cut(ContextError::new()));
    }
    date.parse::<Date>()
        .map_err(|_| ErrMode::Cut(ContextError::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn assert_valid(text: &str, tasks: &[Task]) {
        fn valid<T>(text: &str, field: &Option<TaskField<T>>) {
            if let Some(field) = field {
                assert!(field.range.start <= field.range.end && field.range.end <= text.len());
                assert!(text.is_char_boundary(field.range.start));
                assert!(text.is_char_boundary(field.range.end));
                let _ = &text[field.range.clone()];
            }
        }
        for task in tasks {
            assert!(task.range.start <= task.range.end && task.range.end <= text.len());
            assert!(text.is_char_boundary(task.range.start));
            assert!(text.is_char_boundary(task.range.end));
            let _ = &text[task.range.clone()];
            assert_eq!(task.state_range.end - task.state_range.start, 1);
            assert!(
                matches!(&text[task.state_range.clone()], " " | "x" | "X" | "-"),
                "state range was {:?}",
                &text[task.state_range.clone()]
            );
            assert!(task.title_range.start <= task.title_range.end);
            assert!(task.title_range.end <= text.len());
            let _ = &text[task.title_range.clone()];
            valid(text, &task.metadata.scheduled);
            valid(text, &task.metadata.due);
            valid(text, &task.metadata.priority);
        }
    }

    #[test]
    fn old_project_fields_mid_title_are_words() {
        for (line, title) in [
            (
                "- [ ] Ask about project: Apollo timeline\n",
                "Ask about project: Apollo timeline",
            ),
            ("- [ ] Update repo: rename it\n", "Update repo: rename it"),
            ("- [ ] Reply 📅 2026-12-01 project: m3\n", "Reply"),
        ] {
            assert_eq!(parse(line)[0].title, title, "{line}");
        }
    }

    #[test]
    fn a_fence_in_frontmatter_does_not_hide_the_body_tasks() {
        let text = "---\nsnippet: |\n  ```\n  code\n---\n- [ ] Real task\n";
        let tasks = parse_note(text);
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].title, "Real task");
        assert_eq!(&text[tasks[0].state_range.clone()], " ");
    }

    #[test]
    fn parser_accepts_completed_and_cancelled_states() {
        for (text, expected) in [
            ("- [x] done\n", TaskStatus::Done),
            ("- [X] done\n", TaskStatus::Done),
            ("- [-] done\n", TaskStatus::Cancelled),
        ] {
            let tasks = parse(text);
            assert_eq!(tasks.len(), 1, "{text:?}: {tasks:#?}");
            assert_eq!(tasks[0].status, expected);
            assert_eq!(tasks[0].title, "done");
        }
    }

    #[test]
    fn code_spans_do_not_hide_the_checkbox() {
        let tasks = parse("- [x] `code`\n");
        assert_eq!(tasks.len(), 1, "{tasks:#?}");
        assert_eq!(tasks[0].title, "`code`");
    }

    #[test]
    fn parses_checkbox_states_and_nested_items() {
        let text = "- [ ] parent\n* [ ] star\n+ [ ] plus\n3) [ ] ordered\n. [ ] dot\n";
        let tasks = parse(text);
        assert_eq!(tasks.len(), 4, "{tasks:#?}");
        assert_eq!(tasks[0].title, "parent");
        assert_eq!(tasks[0].status, TaskStatus::Todo);
        assert_eq!(&text[tasks[0].range.clone()], "- [ ] parent\n");
        assert_eq!(tasks[1].title, "star");
        assert_eq!(tasks[2].title, "plus");
        assert_eq!(tasks[3].title, "ordered");
        assert!(parse(". [ ] dot\n").is_empty());
        assert_valid(text, &tasks);
    }

    #[test]
    fn parses_nested_and_spaced_list_markers() {
        let text = "- [ ] parent\n    - [ ] child\n-   [ ] spaced\n";
        let tasks = parse(text);
        let titles: Vec<_> = tasks.iter().map(|task| task.title.as_str()).collect();
        assert_eq!(titles, ["parent", "child", "spaced"], "{tasks:#?}");
        assert_eq!(&text[tasks[1].range.clone()], "    - [ ] child\n");
        assert_valid(text, &tasks);
    }

    #[test]
    fn metadata_only_and_empty_titles_are_not_tasks() {
        assert!(parse("- [ ] 📅 2026-11-25\n").is_empty());
        assert!(parse("- [ ] ⏳ 2026-11-24\n").is_empty());
        assert!(parse("- [ ] 🔺\n").is_empty());
        assert!(parse("- [ ]   \n").is_empty());
        assert_eq!(parse("- [ ] Ship it 📅 2026-11-25\n").len(), 1);
    }

    #[test]
    fn a_due_date_is_read_before_tags_and_other_fields() {
        let text = "- [ ] Essay 📅 2026-12-14 #school ^abc123\n- [ ] Lab ⏳ 2026-12-15 🔽 #db\n";
        let tasks = parse(text);
        assert_eq!(tasks.len(), 2, "{tasks:#?}");
        assert_eq!(
            tasks[0].metadata.due.as_ref().map(|field| field.value),
            Some(Date::constant(2026, 12, 14))
        );
        assert!(tasks[0].title.contains("#school"), "{tasks:#?}");
        assert_eq!(
            tasks[1]
                .metadata
                .scheduled
                .as_ref()
                .map(|field| field.value),
            Some(Date::constant(2026, 12, 15))
        );
        assert_eq!(
            tasks[1].metadata.priority.as_ref().map(|field| field.value),
            Some(Priority::Low)
        );
        assert_eq!(tasks[1].title, "Lab #db");

        // Setting the date rewrites the one field in place instead of adding a second.
        let edited = tasks[0]
            .set_due(text, Some(Date::constant(2026, 12, 17)))
            .expect("set due");
        assert_eq!(edited.matches('📅').count(), 1, "{edited}");
        assert!(edited.contains("📅 2026-12-17 #school"), "{edited}");
    }

    #[test]
    fn tasks_inside_blockquotes_and_callouts_are_tasks() {
        let text =
            "> - [ ] Quote task 📅 2026-12-14\n> > - [x] Nested\n> [!todo]\n> - [ ] Listed\n";
        let tasks = parse(text);
        let titles: Vec<_> = tasks.iter().map(|task| task.title.as_str()).collect();
        assert_eq!(titles, ["Quote task", "Nested", "Listed"], "{tasks:#?}");
        let quoted = &tasks[0];
        assert_eq!(&text[quoted.state_range.clone()], " ");
        let edited = quoted
            .set_status(text, TaskStatus::Done)
            .expect("toggle in a blockquote");
        assert!(edited.starts_with("> - [x] Quote task"), "{edited}");
        assert_valid(text, &tasks);
    }

    #[test]
    fn a_leading_bom_does_not_hide_the_first_task() {
        let text = "\u{feff}- [ ] first\n";
        let tasks = parse(text);
        assert_eq!(tasks.len(), 1, "{tasks:#?}");
        assert_eq!(tasks[0].title, "first");
        assert_eq!(tasks[0].range.start, '\u{feff}'.len_utf8());
        assert_eq!(&text[tasks[0].state_range.clone()], " ", "{tasks:#?}");
        assert_valid(text, &tasks);
    }

    #[test]
    fn parses_tasks_metadata_and_strips_it_from_the_title() {
        let text = "- [ ] Ship parser 📅 2026-11-25 ⏳ 2026-11-24\n";
        let tasks = parse(text);
        assert_eq!(tasks.len(), 1);
        let task = &tasks[0];
        assert_eq!(task.title, "Ship parser");
        assert_eq!(
            task.metadata.scheduled.as_ref().map(|field| field.value),
            Some(Date::constant(2026, 11, 24))
        );
        assert_eq!(
            task.metadata.due.as_ref().map(|field| field.value),
            Some(Date::constant(2026, 11, 25))
        );
        assert_eq!(
            &text[task.metadata.due.as_ref().expect("due").range.clone()],
            "📅 2026-11-25"
        );
        assert_valid(text, &tasks);
    }

    #[test]
    fn precomputed_markdown_facts_yield_the_same_tasks() {
        let text = "# Head\n\n- [ ] one 📅 2026-11-25\n    - [x] two\n```md\n- [ ] fenced\n```\n";
        let base = 13;
        let facts = crate::markdown::parse_at(text, base);

        assert_eq!(
            parse_at_with_facts(text, base, &facts),
            parse_at(text, base)
        );
    }

    #[test]
    fn old_text_metadata_is_stripped_but_not_stored() {
        let text =
            "- [ ] Link follow-up project: M3 repo: sic follow-up: https://example.com/pull/1\n";
        let tasks = parse(text);
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].title, "Link follow-up");
        assert_eq!(tasks[0].metadata, TaskMetadata::default());
        assert_valid(text, &tasks);
    }

    #[test]
    fn parses_priority_metadata() {
        let tasks = parse("- [ ] urgent ⏫\n");
        assert_eq!(tasks[0].title, "urgent");
        assert_eq!(
            tasks[0].metadata.priority.as_ref().map(|field| field.value),
            Some(Priority::High)
        );
    }

    #[test]
    fn invalid_or_unknown_metadata_stays_in_the_title() {
        let text = "- [ ] Fix 📅 2026-02-30 and 🛫 tomorrow and priority: high\n";
        let tasks = parse(text);
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].title, text["- [ ] ".len()..].trim_end());
        assert_eq!(tasks[0].metadata, TaskMetadata::default());
    }

    #[test]
    fn code_and_link_destinations_are_not_tasks() {
        let text = "```md\n- [ ] fenced\n```\n\n    - [ ] indented\n\n`- [ ] inline`\n\n[x](- [ ] destination)\n\n[x](target \"- [ ] title\")\n\n[text](- [ ] wiki)\n";
        assert!(parse(text).is_empty(), "{:#?}", parse(text));
    }

    #[test]
    fn source_ranges_include_crlf() {
        let text = "- [ ] parent\r\n";
        let tasks = parse(text);
        assert_eq!(tasks.len(), 1, "{tasks:#?}");
        assert_eq!(&text[tasks[0].range.clone()], "- [ ] parent\r\n");
        assert_valid(text, &tasks);
    }

    #[test]
    fn trailing_due_metadata_is_parsed() {
        let tasks = parse("- [ ] text 📅 2026-11-25\n");
        assert_eq!(tasks[0].title, "text");
        assert!(tasks[0].metadata.due.is_some());
    }

    #[test]
    fn set_status_rewrites_only_the_state_byte() {
        let original = "- [ ] Ship parser 📅 2026-11-25 ⏫ project: M3\r\n* [x] done\n";
        let task = &parse(original)[0];

        let done = task
            .set_status(original, TaskStatus::Done)
            .expect("valid state range");
        assert_eq!(
            done,
            "- [x] Ship parser 📅 2026-11-25 ⏫ project: M3\r\n* [x] done\n"
        );
        assert_eq!(parse(&done)[0].title, "Ship parser");
        assert_eq!(parse(&done)[0].status, TaskStatus::Done);

        let todo = parse(&done)[0]
            .set_status(&done, TaskStatus::Todo)
            .expect("valid state range");
        assert_eq!(todo, original);
    }

    #[test]
    fn set_status_normalizes_states_and_rejects_stale_ranges() {
        let text = "- [X] upper\n- [-] cancelled\n";
        let tasks = parse(text);
        assert_eq!(
            tasks[1].set_status(text, TaskStatus::Todo),
            Some("- [X] upper\n- [ ] cancelled\n".to_owned())
        );
        assert_eq!(
            tasks[0].set_status(text, TaskStatus::Cancelled),
            Some("- [-] upper\n- [-] cancelled\n".to_owned())
        );

        // Offsets from another note must not rewrite this one.
        assert_eq!(tasks[0].set_status("ab", TaskStatus::Done), None);
        assert_eq!(parse("- [ ] a\n")[0].set_status("", TaskStatus::Done), None);
    }

    #[test]
    fn a_new_due_date_goes_before_a_block_id() {
        let text = "- [ ] Write intro ^intro-1\n";
        let set = parse(text)[0]
            .set_due(text, Some(Date::constant(2026, 12, 1)))
            .expect("set");
        assert_eq!(set, "- [ ] Write intro 📅 2026-12-01 ^intro-1\n");
        assert_eq!(
            parse(&set)[0].metadata.due.as_ref().map(|d| d.value),
            Some(Date::constant(2026, 12, 1))
        );
    }

    #[test]
    fn set_due_inserts_replaces_and_clears_only_the_token() {
        let original = "- [ ] Ship parser ⏫ project: M3\r\n* [x] done\n";
        let task = &parse(original)[0];
        let set = task
            .set_due(original, Some(Date::constant(2026, 12, 1)))
            .expect("set due");
        assert_eq!(
            set,
            "- [ ] Ship parser ⏫ project: M3 📅 2026-12-01\r\n* [x] done\n"
        );
        assert_eq!(
            parse(&set)[0]
                .set_due(&set, Some(Date::constant(2026, 12, 1)))
                .as_deref(),
            Some(set.as_str()),
            "setting the same date twice is a no-op"
        );
        let replaced = parse(&set)[0]
            .set_due(&set, Some(Date::constant(2026, 12, 2)))
            .expect("replace due");
        assert_eq!(
            replaced,
            "- [ ] Ship parser ⏫ project: M3 📅 2026-12-02\r\n* [x] done\n"
        );
        assert_eq!(
            parse(&replaced)[0].set_due(&replaced, None).as_deref(),
            Some("- [ ] Ship parser ⏫ project: M3\r\n* [x] done\n")
        );
    }

    #[test]
    fn set_due_rejects_a_stale_due_range_without_panicking() {
        let original = "- [ ] pay 📅 2026-12-14\n";
        let task = parse(original).remove(0);
        let date = Some(Date::constant(2026, 12, 20));

        // Text without the due token at that offset, or cut inside the emoji.
        assert_eq!(task.set_due("- [ ] pay later than that, ok\n", date), None);
        assert_eq!(task.set_due("- [ ] pay é é é é é é é é\n", date), None);
        assert_eq!(task.set_due("- [ ] pay", date), None);
        assert_eq!(task.set_due("- [ ] pay", None), None);
    }

    #[test]
    fn a_very_long_line_of_metadata_tokens_parses_quickly() {
        let line = format!("- [ ] title{}\n", " 📅 2026-12-14".repeat(200_000 / 14));
        assert!(line.len() > 200_000);

        let started = std::time::Instant::now();
        let tasks = parse(&line);

        assert!(started.elapsed() < std::time::Duration::from_secs(1));
        assert_eq!(tasks.len(), 1);
        assert!(tasks[0].metadata.due.is_some());
    }

    #[test]
    fn set_due_keeps_following_metadata_and_rejects_stale_ranges() {
        let text = "- [ ] task 📅 2026-12-01 ⏫\n";
        let cleared = parse(text)[0].set_due(text, None).expect("clear");
        assert_eq!(cleared, "- [ ] task ⏫\n");
        assert_eq!(parse(&cleared)[0].set_due("", None), None);
    }

    #[test]
    fn plain_and_dataview_due_dates_are_read() {
        let day = Some(Date::constant(2026, 12, 14));
        for line in [
            "- [ ] Pay rent due:2026-12-14\n",
            "- [ ] Pay rent [due:: 2026-12-14]\n",
            "- [ ] Pay rent [due::2026-12-14]\n",
            "- [ ] Pay rent (due:: 2026-12-14)\n",
            "- [ ] Pay rent due:2026-12-14\r\n",
        ] {
            let tasks = parse(line);
            assert_eq!(tasks.len(), 1, "{line:?}");
            assert_eq!(tasks[0].title, "Pay rent", "{line:?}");
            assert_eq!(
                tasks[0].metadata.due.as_ref().map(|field| field.value),
                day,
                "{line:?}"
            );
            assert_valid(line, &tasks);
        }
        // Not dates: the text stays in the title.
        for line in [
            "- [ ] Pay rent due:soon\n",
            "- [ ] Pay rent due: 2026-12-14\n",
            "- [ ] Pay rent [due:: 2026-12-14\n",
            "- [ ] Pay rent due:2026-02-30\n",
            "- [ ] Pay rent [due:: 2026-12-14)\n",
        ] {
            let tasks = parse(line);
            assert_eq!(tasks[0].metadata.due, None, "{line:?}");
            assert_eq!(
                tasks[0].title,
                line["- [ ] ".len()..].trim_end(),
                "{line:?}"
            );
        }
    }

    #[test]
    fn a_due_edit_normalises_the_token_to_the_emoji_form() {
        let original = "- [ ] Pay rent [due:: 2026-12-14] ⏫\n";
        let task = &parse(original)[0];
        assert_eq!(
            task.set_due(original, Some(Date::constant(2026, 12, 20)))
                .as_deref(),
            Some(
                "- [ ] Pay rent [due:: 2026-12-14] ⏫\n"
                    .replace("[due:: 2026-12-14]", "📅 2026-12-20")
                    .as_str()
            ),
        );
        assert_eq!(
            task.set_due(original, None).as_deref(),
            Some("- [ ] Pay rent ⏫\n")
        );
        // Saving without a date edit never touches the token.
        assert_eq!(
            task.set_due(original, Some(Date::constant(2026, 12, 14)))
                .as_deref(),
            Some(original)
        );
        let plain = "- [ ] Pay rent due:2026-12-14\n";
        assert_eq!(
            parse(plain)[0]
                .set_due(plain, Some(Date::constant(2026, 12, 15)))
                .as_deref(),
            Some("- [ ] Pay rent 📅 2026-12-15\n")
        );
    }

    #[test]
    fn priority_symbols_round_trip() {
        for priority in [
            Priority::Highest,
            Priority::High,
            Priority::Medium,
            Priority::Low,
            Priority::Lowest,
        ] {
            let line = format!("- [ ] task {}\n", priority.symbol().expect("symbol"));
            assert_eq!(
                parse(&line)[0]
                    .metadata
                    .priority
                    .as_ref()
                    .map(|field| field.value),
                Some(priority)
            );
        }
        assert_eq!(Priority::Normal.symbol(), None);
    }

    #[test]
    fn append_capture_preserves_bytes_and_line_endings() {
        assert_eq!(
            append_capture("", "buy milk").as_deref(),
            Some("- [ ] buy milk\n")
        );
        assert_eq!(
            append_capture("# Inbox\n", "buy milk").as_deref(),
            Some("# Inbox\n- [ ] buy milk\n")
        );
        assert_eq!(
            append_capture("# Inbox", "buy milk").as_deref(),
            Some("# Inbox\n- [ ] buy milk\n")
        );
        assert_eq!(
            append_capture("# Inbox\r\n", "buy milk").as_deref(),
            Some("# Inbox\r\n- [ ] buy milk\r\n")
        );
        assert_eq!(
            append_capture("# Inbox\n", "buy\nmilk").as_deref(),
            Some("# Inbox\n- [ ] buy milk\n")
        );
        assert_eq!(append_capture("# Inbox\n", " \t\n"), None);
    }

    #[test]
    fn captured_lines_parse_as_open_tasks_with_metadata() {
        let first = append_capture("", "buy milk 📅 2026-12-01").expect("captured line");
        let tasks = parse(&first);
        assert_eq!(tasks.len(), 1, "{tasks:#?}");
        assert_eq!(tasks[0].status, TaskStatus::Todo);
        assert_eq!(tasks[0].title, "buy milk");
        assert_eq!(
            tasks[0].metadata.due.as_ref().map(|field| field.value),
            Some(Date::constant(2026, 12, 1))
        );

        let second = append_capture(&first, "second").expect("second line");
        assert_eq!(second, "- [ ] buy milk 📅 2026-12-01\n- [ ] second\n");
        assert_eq!(parse(&second).len(), 2);
    }

    #[test]
    fn a_title_ending_in_unicode_whitespace_parses() {
        for text in [
            "- [ ] a\u{a0}\n",
            "- [ ] a\u{3000}",
            "- [ ] 📅 2026-12-14\u{2003}x\u{a0}",
        ] {
            let tasks = parse(text);
            assert_eq!(tasks.len(), 1, "{text:?}");
        }
    }

    fn arbitrary_text() -> impl Strategy<Value = String> {
        proptest::collection::vec(
            prop_oneof![
                ::proptest::prelude::any::<char>(),
                Just('\n'),
                Just('\r'),
                Just('\t'),
                Just('-'),
                Just('['),
                Just(']'),
                Just('x'),
                Just(' '),
                Just('📅'),
                Just('⏳'),
                Just('⏫'),
                Just('`'),
                Just(')'),
                Just('.'),
            ],
            0..500,
        )
        .prop_map(|characters| characters.into_iter().collect())
    }

    proptest! {
        #[test]
        fn due_set_then_clear_restores_the_line(title in "[A-Za-z]+( [A-Za-z]+){0,3}") {
            let original = format!("- [ ] {title}\n");
            let task = &parse(&original)[0];
            let set = task
                .set_due(&original, Some(Date::constant(2026, 12, 1)))
                .expect("set due");
            let cleared = parse(&set)[0].set_due(&set, None).expect("clear due");
            prop_assert_eq!(cleared, original);
            let twice = parse(&set)[0]
                .set_due(&set, Some(Date::constant(2026, 12, 1)))
                .expect("set again");
            prop_assert_eq!(twice, set);
        }

        #[test]
        fn task_offsets_stay_inside_the_source(text in arbitrary_text()) {
            let tasks = parse(&text);
            assert_valid(&text, &tasks);
        }

        #[test]
        fn task_parsing_is_deterministic(text in arbitrary_text()) {
            prop_assert_eq!(parse(&text), parse(&text));
        }
    }
}
