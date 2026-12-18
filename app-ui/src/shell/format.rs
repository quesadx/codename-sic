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
    format!(
        "Reading view is limited to {PREVIEW_MAX_LINES} lines (this note has {lines}); edit it in Source."
    )
}

/// Dialog copy as one sentence: capitalised, ending in a full stop unless it already
/// ends in `!`, `?` or an ellipsis. Domain and I/O errors pass through here too.
pub(crate) fn sentence(message: &str) -> String {
    let body = message.trim().trim_end_matches('.');
    let mut chars = body.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let end = if body.ends_with(['!', '?', '…']) {
        ""
    } else {
        "."
    };
    format!("{}{}{end}", first.to_uppercase(), chars.as_str())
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

/// `name` as a drawing file name: `.svg` is added unless it is already there.
pub(super) fn svg_file_name(name: &str) -> String {
    match name.len().checked_sub(4).and_then(|at| name.get(at..)) {
        Some(ext) if ext.eq_ignore_ascii_case(".svg") => name[..name.len() - 4].to_owned() + ".svg",
        _ => format!("{name}.svg"),
    }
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

pub(crate) fn file_url(path: &Path) -> String {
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
        let message = message.into();
        Self {
            message: sentence(&message),
            tone: NoticeTone::Danger,
        }
    }
}

/// The vault's settings and keymap, or defaults when there are no app directories
/// (unit tests) or no vault.
pub(super) fn vault_config(app: Option<&AppPaths>, root: Option<&Path>) -> app_runtime::Config {
    let (Some(paths), Some(root)) = (app, root) else {
        return app_runtime::Config::default();
    };
    let mut config = app_runtime::Config::load_for(paths, Some(root));
    // Only the shell knows which actions can be rebound, so it adds this warning.
    let unknown: Vec<_> = config
        .keymap
        .bindings
        .keys()
        .filter(|action| !CONFIGURABLE_ACTIONS.contains(&action.as_str()))
        .map(String::as_str)
        .collect();
    if !unknown.is_empty() {
        let path = paths.vault_file(Some(root), "keymap.json");
        config.warnings.push(format!(
            "{}: ignoring unknown keymap actions: {}",
            path.display(),
            unknown.join(", ")
        ));
    }
    config
}

/// One toast for files that were unreadable and left alone: the first problem and a
/// count, so a second broken file is not hidden.
pub(super) fn config_notice(warnings: &[String]) -> Option<Notice> {
    let first = warnings.first()?;
    Some(Notice::danger(match warnings.len() {
        1 => first.clone(),
        more => format!("{first} (+{} more)", more - 1),
    }))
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
    cx: &App,
    actions: Vec<AnyElement>,
) -> impl IntoElement {
    let foreground = cx.theme().foreground;
    let muted = cx.theme().muted_foreground;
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
        .child(div().text_sm().text_color(foreground).child(label))
        .child(div().text_xs().text_color(muted).child(hint))
        .when(!actions.is_empty(), |state| {
            state.child(div().flex().items_center().gap_2().pt_3().children(actions))
        })
}

pub(super) fn empty_state(id: &'static str, label: &'static str, color: Hsla) -> impl IntoElement {
    div()
        .id(id)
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

/// A narrow pane's empty state: the state in the primary colour, its hint muted,
/// top-left like the rows it stands in for. The sidebar tree and the side panel share
/// it; a view tab centres its states with `centered_hint_message` instead.
pub(super) fn empty_state_hint(
    id: &'static str,
    label: impl Into<SharedString>,
    hint: impl Into<SharedString>,
    cx: &App,
) -> impl IntoElement {
    let foreground = cx.theme().foreground;
    let muted = cx.theme().muted_foreground;
    let label: SharedString = label.into();
    div()
        .id(id)
        .aria_label(label.clone())
        .test_support()
        .flex()
        .flex_col()
        .gap_1()
        .p_3()
        .child(div().text_sm().text_color(foreground).child(label))
        .child(div().text_xs().text_color(muted).child(hint.into()))
}

/// A sidebar load error with the one recovery action it supports.
pub(super) fn sidebar_error(
    id: &'static str,
    message: String,
    cx: &mut Context<Shell>,
    retry: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> AnyElement {
    let danger = cx.theme().danger_foreground;
    let message = sentence(&message);
    div()
        .id(id)
        .role(Role::Alert)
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

/// A view tab's load error: centred like its loading and empty states, with the one
/// recovery action. Every view tab, the calendar included, uses it.
pub(super) fn view_error(
    id: &'static str,
    message: String,
    cx: &mut Context<Shell>,
    retry: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> AnyElement {
    let danger = cx.theme().danger_foreground;
    let message = sentence(&message);
    div()
        .id(id)
        .role(Role::Alert)
        .test_support()
        .aria_label(message.clone())
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .p_4()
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

/// The app's vertical hairline between full-height control sections: one pixel
/// wide in the border colour, stretching to the full height of its flex row.
/// Never give it a fixed short height: partial dividers are banned across the app.
pub(super) fn divider(cx: &App) -> impl IntoElement {
    div()
        .flex_none()
        .self_stretch()
        .w(px(scale::HAIRLINE_PX))
        .bg(cx.theme().border)
}

/// The logo's raised edge, lit from above: a 1px ring all round in the side tone,
/// a light top edge and a dark bottom edge. Each is a one-sided border on the
/// same rounded box, so it tapers round the corners (the bottom reads as a soft
/// shadow) instead of ending in a stub. It overlays the control's own border,
/// so heights stay on the 4px rhythm.
fn bevel_edge(theme: &gpui_kit::component::Theme) -> impl IntoElement {
    let radius = px(scale::BUTTON_RADIUS_PX);
    let (light, side, dark) = crate::theme::bevel(theme);
    let layer = move || div().absolute().inset_0().rounded(radius);
    div()
        .absolute()
        .inset_0()
        .child(layer().border_1().border_color(side))
        .child(layer().border_t_1().border_color(light))
        .child(layer().border_b_1().border_color(dark))
}

/// A filled (`primary` or `danger`) button with the raised edge and
/// `BUTTON_RADIUS_PX` corners. A disabled button stays flat.
pub(crate) fn raised(button: Button, disabled: bool, cx: &App) -> AnyElement {
    div()
        .relative()
        .flex_none()
        .child(button.rounded(px(scale::BUTTON_RADIUS_PX)))
        .when(!disabled, |wrap| wrap.child(bevel_edge(cx.theme())))
        .into_any_element()
}

pub(super) fn text_button(
    id: &'static str,
    label: &'static str,
    active: bool,
    cx: &mut Context<Shell>,
    on_click: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> AnyElement {
    text_button_sized(id, label, active, cx, on_click, false)
}

/// A text button for narrow headers such as the right panel's tabs.
pub(super) fn compact_text_button(
    id: &'static str,
    label: &'static str,
    active: bool,
    cx: &mut Context<Shell>,
    on_click: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> AnyElement {
    text_button_sized(id, label, active, cx, on_click, true)
}

fn text_button_sized(
    id: &'static str,
    label: &'static str,
    active: bool,
    cx: &mut Context<Shell>,
    on_click: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
    compact: bool,
) -> AnyElement {
    let theme = cx.theme();
    let active_background = theme.list_active;
    let foreground = theme.foreground;
    let hover = theme.list_hover;
    let edge = bevel_edge(theme);
    let radius = px(scale::BUTTON_RADIUS_PX);
    div()
        .id(id)
        .relative()
        .role(Role::Button)
        .test_support()
        .aria_label(label)
        .aria_selected(active)
        .flex()
        .items_center()
        .h(rems(scale::ROW))
        .when(compact, |button| button.px_1())
        .when(!compact, |button| button.px_2())
        .cursor_pointer()
        .text_sm()
        .when(active, move |button| {
            button
                .bg(active_background)
                .text_color(foreground)
                .rounded(radius)
                .child(edge)
        })
        // A selected toggle keeps its fill under the pointer, as the kit's
        // selected buttons and the list rows do.
        .when(!active, move |button| {
            button.hover(move |button| button.bg(hover))
        })
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            on_click(this, window, cx);
        }))
        .child(label)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Notice, NoticeTone, sentence};

    #[test]
    fn sentence_copy_capitalises_and_terminates() {
        assert_eq!(
            sentence("an event needs a title"),
            "An event needs a title."
        );
        assert_eq!(sentence("already done."), "Already done.");
        assert_eq!(sentence("really?"), "Really?");
        assert_eq!(
            sentence("cannot write /tmp/file: denied"),
            "Cannot write /tmp/file: denied."
        );
        assert_eq!(sentence("   "), "");
    }

    #[test]
    fn danger_notices_are_sentences_while_info_stays_a_status() {
        let danger = Notice::danger("could not save");
        assert_eq!(danger.message, "Could not save.");
        assert_eq!(danger.tone, NoticeTone::Danger);
        let info = Notice::info("1 match");
        assert_eq!(info.message, "1 match");
        assert_eq!(info.tone, NoticeTone::Info);
    }
}
