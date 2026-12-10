//! Shared formatting, ranking, empty-state and notice helpers.

use super::*;

/// The reading view shows the note body, not the YAML envelope that carries its
/// metadata. Recognise the envelope exactly as the rest of the app does (BOM,
/// closed leading `---`, no `...` closer); the buffer stays as the editor holds it.
pub(super) fn preview_body(text: &str) -> &str {
    let split = app_core::frontmatter::split(text);
    if split.frontmatter.is_some() {
        split.body
    } else {
        text
    }
}

/// Non-empty lines of the body the preview actually renders, the proxy for its
/// block count. The frontmatter never reaches the renderer, so it must not count.
pub(super) fn preview_line_count(text: &str) -> usize {
    preview_body(text)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count()
}

/// The inline notice shown when a note is too large to render as Markdown.
pub(super) fn preview_limit_message(lines: usize) -> String {
    format!("Preview is limited to {PREVIEW_MAX_LINES} lines (this note has {lines}); edit it raw.")
}

/// Count words in a byte range of a rope without materializing it.
pub(super) fn words_in_range(text: &Rope, range: std::ops::Range<usize>) -> usize {
    let mut count = 0;
    let mut in_word = false;
    for chunk in text.slice(range).chunks() {
        for character in chunk.chars() {
            if character.is_whitespace() {
                in_word = false;
            } else if !in_word {
                in_word = true;
                count += 1;
            }
        }
    }
    count
}

/// The character ending at `at`, when `at` is a byte offset boundary.
fn char_before(text: &Rope, at: usize) -> Option<char> {
    if at == 0 {
        return None;
    }
    let mut start = at - 1;
    while start > 0 && !text.is_char_boundary(start) {
        start -= 1;
    }
    Some(text.char(start))
}

/// Count the words that an edit can create or destroy.
///
/// The window includes the words on both sides of the edited range, so deleting
/// the whitespace between two words counts the merge correctly.
pub(super) fn words_around(text: &Rope, start: usize, end: usize) -> usize {
    let mut left = start;
    if left > 0 && !char_before(text, left).is_some_and(char::is_whitespace) {
        while let Some(character) = char_before(text, left)
            && !character.is_whitespace()
        {
            left -= character.len_utf8();
        }
    } else {
        while let Some(character) = char_before(text, left)
            && character.is_whitespace()
        {
            left -= character.len_utf8();
        }
        while let Some(character) = char_before(text, left)
            && !character.is_whitespace()
        {
            left -= character.len_utf8();
        }
    }

    let mut right = end;
    if right < text.len() && !text.char(right).is_whitespace() {
        while right < text.len() {
            let character = text.char(right);
            if character.is_whitespace() {
                break;
            }
            right += character.len_utf8();
        }
    } else {
        while right < text.len() {
            let character = text.char(right);
            if !character.is_whitespace() {
                break;
            }
            right += character.len_utf8();
        }
        while right < text.len() {
            let character = text.char(right);
            if character.is_whitespace() {
                break;
            }
            right += character.len_utf8();
        }
    }

    words_in_range(text, left..right)
}

/// Tabs show the file name, then the last directory/name, then the full path.
pub(super) fn tab_labels(paths: &[&str]) -> Vec<String> {
    let mut basenames = BTreeMap::new();
    for path in paths {
        *basenames
            .entry(path.rsplit('/').next().unwrap_or(path))
            .or_insert(0usize) += 1;
    }
    let mut labels: Vec<String> = paths
        .iter()
        .map(|path| {
            let name = path.rsplit('/').next().unwrap_or(path);
            if basenames.get(name).copied().unwrap_or(0) > 1 {
                tab_label(path)
            } else {
                name.to_owned()
            }
        })
        .collect();
    let mut counts = BTreeMap::new();
    for label in &labels {
        *counts.entry(label.clone()).or_insert(0usize) += 1;
    }
    for (label, path) in labels.iter_mut().zip(paths) {
        if counts.get(label).copied().unwrap_or(0) > 1 {
            label.clear();
            label.push_str(path);
        }
    }
    labels
}

/// Return the vault file name for a note, with a lowercase `.md` suffix.
///
/// The vault lists only lowercase `.md` files, so canonicalise any other case
/// instead of creating a file the list would hide.
pub(super) fn markdown_file_name(name: &str) -> String {
    let stem = match Path::new(name).extension().and_then(|ext| ext.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("md") => name
            .strip_suffix(ext)
            .and_then(|rest| rest.strip_suffix('.'))
            .unwrap_or(name),
        _ => name,
    };
    format!("{stem}.md")
}

/// The last directory and name, used when two tabs share a file name.
pub(super) fn tab_label(path: &str) -> String {
    let Some((parent, name)) = path.rsplit_once('/') else {
        return path.to_owned();
    };
    match parent.rsplit_once('/') {
        Some((_, dir)) => format!("{dir}/{name}"),
        None => path.to_owned(),
    }
}

/// Hex digits for percent-encoding a path byte.
const HEX: &[u8; 16] = b"0123456789ABCDEF";

pub(super) fn file_url(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    let mut url = if path.starts_with('/') {
        "file://".to_owned()
    } else {
        "file:///".to_owned()
    };
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b':' | b'-' | b'_' | b'.' | b'~' => {
                url.push(byte as char);
            }
            _ => {
                url.push('%');
                url.push(HEX[usize::from(byte >> 4)] as char);
                url.push(HEX[usize::from(byte & 0xf)] as char);
            }
        }
    }
    url
}

pub(super) fn rank_paths(notes: &[String], query: &str) -> Vec<String> {
    // Fuzzy ranks vault-relative paths, best first; an empty query keeps vault order.
    let query = query.trim();
    if query.is_empty() {
        return notes.to_vec();
    }

    let pattern = Pattern::parse(query, CaseMatching::Smart, Normalization::Smart);
    let mut matcher = Matcher::new(Config::DEFAULT.match_paths());
    let mut buf = Vec::new();
    let mut scored: Vec<(u32, &String)> = notes
        .iter()
        .filter_map(|path| {
            let haystack = Utf32Str::new(path, &mut buf);
            pattern
                .score(haystack, &mut matcher)
                .map(|score| (score, path))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    scored.into_iter().map(|(_, path)| path.clone()).collect()
}

pub(super) fn count_label(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}

/// Byte offset of the first case-insensitive `query` occurrence in `text`.
///
/// Lowercasing can change byte lengths, so keep the source offset of each folded
/// byte; otherwise a caret would drift after any expanded character.
pub(super) fn match_offset(text: &str, query: &str) -> Option<usize> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Some(0);
    }
    let mut folded = String::new();
    let mut source_offsets = Vec::new();
    for (offset, character) in text.char_indices() {
        let lower: String = character.to_lowercase().collect();
        source_offsets.extend(std::iter::repeat_n(offset, lower.len()));
        folded.push_str(&lower);
    }
    let at = folded.find(&query)?;
    source_offsets.get(at).copied()
}

pub(super) fn note_count(count: usize) -> String {
    count_label(count, "note")
}

/// The meaning of an inline notice, which decides its colour and announcement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NoticeTone {
    /// A confirmation or explanation: supporting information, not a warning.
    Info,
    /// A refusal, conflict or failure.
    Danger,
}

/// One action outcome. The caller places it; [`inline_notice`] owns how it reads.
#[derive(Clone, Debug)]
pub(super) struct Notice {
    pub(super) message: String,
    pub(super) tone: NoticeTone,
}

impl Notice {
    pub(super) fn info(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            tone: NoticeTone::Info,
        }
    }

    pub(super) fn danger(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            tone: NoticeTone::Danger,
        }
    }
}

/// The shared inline notice: 12px text in the tone's colour. Info is muted;
/// Danger is the theme's error colour. The ARIA role follows the tone so the
/// meaning is not carried by colour alone.
pub(super) fn inline_notice(id: &'static str, notice: &Notice, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let (color, role) = match notice.tone {
        NoticeTone::Info => (theme.muted_foreground, Role::Status),
        NoticeTone::Danger => (theme.danger_foreground, Role::Alert),
    };
    div()
        .id(id)
        .role(role)
        .test_support()
        .aria_label(notice.message.clone())
        .text_xs()
        .text_color(color)
        .child(notice.message.clone())
}

pub(super) fn centered_message(id: &'static str, label: String, color: Hsla) -> impl IntoElement {
    div()
        .id(id)
        .aria_label(label.clone())
        .test_support()
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .p_4()
        .text_sm()
        .text_color(color)
        .child(label)
}

pub(super) fn centered_hint_message(
    id: &'static str,
    label: String,
    hint: String,
    color: Hsla,
    actions: Vec<AnyElement>,
) -> impl IntoElement {
    div()
        .id(id)
        .aria_label(label.clone())
        .test_support()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_1()
        .p_4()
        .child(div().text_sm().text_color(color).child(label))
        .child(div().text_xs().text_color(color).child(hint))
        .when(!actions.is_empty(), |state| {
            state.child(div().flex().items_center().gap_2().pt_3().children(actions))
        })
}

pub(super) fn empty_state(label: &'static str, color: Hsla) -> impl IntoElement {
    div()
        .id("sidebar-empty")
        .aria_label(label)
        .test_support()
        .flex()
        .flex_col()
        .gap_1()
        .p_3()
        .text_sm()
        .text_color(color)
        .child(label)
}

pub(super) fn empty_state_hint(
    label: &'static str,
    hint: &'static str,
    color: Hsla,
) -> impl IntoElement {
    div()
        .id("sidebar-empty")
        .aria_label(label)
        .test_support()
        .flex()
        .flex_col()
        .gap_1()
        .p_3()
        .child(div().text_sm().text_color(color).child(label))
        .child(div().text_xs().text_color(color).child(hint))
}

/// A sidebar load error with the one recovery action it supports.
pub(super) fn sidebar_error(
    id: &'static str,
    message: String,
    cx: &mut Context<Shell>,
    retry: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> AnyElement {
    let danger = cx.theme().danger_foreground;
    div()
        .id(id)
        .test_support()
        .aria_label(message.clone())
        .flex()
        .flex_col()
        .items_start()
        .gap_2()
        .p_3()
        .child(div().text_sm().text_color(danger).child(message))
        .child(
            Button::new(format!("{id}-retry"))
                .label("Retry")
                .small()
                .ghost()
                .accessibility_label("Retry")
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    retry(this, window, cx);
                })),
        )
        .into_any_element()
}

/// A pinned 26px action at the bottom of a sidebar pane, cut by a hairline.
pub(super) fn pane_action(
    id: &'static str,
    label: &'static str,
    cx: &mut Context<Shell>,
    on_click: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> AnyElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let foreground = theme.foreground;
    let hover = theme.list_hover;
    let border = theme.sidebar_border;
    div()
        .id(id)
        .role(Role::Button)
        .test_support()
        .aria_label(label)
        .flex()
        .items_center()
        .gap_2()
        .h(rems(1.625))
        .px_3()
        .cursor_pointer()
        .text_sm()
        .text_color(muted)
        .border_t_1()
        .border_color(border)
        .hover(move |row| row.bg(hover).text_color(foreground))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            on_click(this, window, cx);
        }))
        .child(Icon::new(IconName::Plus).size(rems(0.75)))
        .child(label)
        .into_any_element()
}

/// A flat text toggle used in the 34px headers of the calendar and project
/// surfaces: square, 24px high, with the active fill from a selected row.
pub(super) fn text_button(
    id: &'static str,
    label: &'static str,
    active: bool,
    cx: &mut Context<Shell>,
    on_click: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> AnyElement {
    let theme = cx.theme();
    let active_background = theme.list_active;
    let foreground = theme.foreground;
    let hover = theme.list_hover;
    div()
        .id(id)
        .role(Role::Button)
        .test_support()
        .aria_label(label)
        .aria_selected(active)
        .flex()
        .items_center()
        .h(rems(1.5))
        .px_2()
        .cursor_pointer()
        .text_sm()
        .when(active, move |button| {
            button.bg(active_background).text_color(foreground)
        })
        .hover(move |button| button.bg(hover))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            on_click(this, window, cx);
        }))
        .child(label)
        .into_any_element()
}
