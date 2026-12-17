//! Split view, tab dragging and torn-off windows.

use super::motion::{ENTER, SETTLE_REMS, Tween, overlay_enter};
use super::*;
use gpui_kit::MouseUpEvent;

/// The share of the content width on each side that starts a new split.
const SPLIT_DROP_EDGE: f32 = 0.3;

/// The share of the content width a split pane takes when it is open.
pub(super) const SPLIT_SHARE: f32 = 0.5;

/// What a split pane's exit does once its figure settles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SplitExitAction {
    /// The tab moves back into the main strip.
    Unsplit,
    /// The tab closes.
    Close,
}

/// A split pane closing. It keeps its tab on screen while the figure runs.
#[derive(Clone, Copy, Debug)]
pub(super) struct SplitExit {
    pub(super) action: SplitExitAction,
    pub(super) tween: Tween,
    pub(super) seq: u64,
}

/// A tab chip that follows the pointer while a tab is dragged.
struct TabDragPreview {
    label: SharedString,
    dirty: bool,
    seq: u64,
}

impl TabDragPreview {
    fn new(drag: &TabDrag, seq: u64) -> Self {
        Self {
            label: drag.label.clone(),
            dirty: drag.dirty,
            seq,
        }
    }
}

impl Render for TabDragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let accent = crate::theme::accent(theme);
        let content = div()
            .id("tab-drag-preview")
            .test_support()
            .relative()
            .flex()
            .items_center()
            .gap_1()
            .h(rems(scale::BAR))
            .w(rems(scale::TAB_MAX))
            .px_3()
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .text_sm()
            .text_color(theme.popover_foreground)
            .when(self.dirty, |preview| {
                preview.child(
                    div()
                        .size(rems(scale::MARK))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(accent),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(self.label.clone()),
            );
        overlay_enter(
            content,
            ("tab-drag-preview-enter", self.seq),
            rems(0.),
            rems(SETTLE_REMS),
            false,
        )
    }
}

/// Attach the tab drag payload and its preview to a tab item.
pub(super) fn attach_tab_drag<E>(item: E, drag: TabDrag, shell: WeakEntity<Shell>) -> E
where
    E: InteractiveElement + StatefulInteractiveElement,
{
    item.on_drag(drag, move |drag: &TabDrag, _, window, cx| {
        let seq = shell
            .update(cx, |this, cx| {
                this.tab_drag_seq = this.tab_drag_seq.wrapping_add(1);
                this.tab_drag = Some(drag.clone());
                this.tab_drop = None;
                cx.notify();
                this.tab_drag_seq
            })
            .unwrap_or(0);
        cx.set_active_drag_cursor_style(CursorStyle::ClosedHand, window);
        cx.new(|_| TabDragPreview::new(drag, seq))
    })
}

impl Shell {
    /// Which pane owns keyboard focus and active-tab actions.
    pub(super) fn focused_pane(&self) -> PaneId {
        if self.split.is_some() && self.split_focused {
            PaneId::Split
        } else {
            PaneId::Main
        }
    }

    /// The selected tab of the focused pane.
    pub(super) fn focused_tab_index(&self) -> Option<usize> {
        match self.focused_pane() {
            PaneId::Main => self.selected,
            PaneId::Split => self.split.map(|split| split.tab),
        }
    }

    pub(super) fn focused_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.focused_tab_index()?)
    }

    /// The note the focused pane is in; a split view tab has no active note.
    pub(super) fn focused_active_index(&self) -> Option<usize> {
        match self.focused_pane() {
            PaneId::Main => self.active,
            PaneId::Split => self
                .split
                .map(|split| split.tab)
                .filter(|&index| self.note(index).is_some()),
        }
    }

    /// The note you are in: the focused pane's active note.
    pub(super) fn active_tab(&self) -> Option<&NoteView> {
        self.note(self.focused_active_index()?)
    }

    pub(super) fn is_split_tab(&self, index: usize) -> bool {
        self.split.is_some_and(|split| split.tab == index)
    }

    /// Keep a live handle to this shell window for cross-window close and quit.
    pub(super) fn register_window(&self, window: &Window, cx: &mut Context<Self>) {
        let shell = cx.entity().downgrade();
        let handle = window.window_handle();
        let live = cx.default_global::<ShellWindows>();
        let mut entries = live.live.borrow_mut();
        entries.retain(|(entry, _)| entry.window_id() != handle.window_id());
        entries.push((handle, shell));
    }

    /// Every shell window still alive in this app, as (window, shell).
    pub(crate) fn live_windows(cx: &App) -> Vec<(AnyWindowHandle, Entity<Shell>)> {
        let Some(live) = cx.try_global::<ShellWindows>() else {
            return Vec::new();
        };
        let open: Vec<_> = cx
            .windows()
            .into_iter()
            .map(|handle| handle.window_id())
            .collect();
        let mut entries = live.live.borrow_mut();
        entries.retain(|(handle, shell)| {
            open.contains(&handle.window_id()) && shell.upgrade().is_some()
        });
        entries
            .iter()
            .filter_map(|(handle, shell)| shell.upgrade().map(|shell| (*handle, shell)))
            .collect()
    }

    fn next_main_tab(&self, from: usize, skip: usize) -> Option<usize> {
        (from + 1..self.tabs.len())
            .find(|&index| index != skip)
            .or_else(|| (0..from).rev().find(|&index| index != skip))
    }

    fn next_main_note(&self, from: usize, skip: usize) -> Option<usize> {
        (from + 1..self.tabs.len())
            .find(|&index| index != skip && self.note(index).is_some())
            .or_else(|| {
                (0..from)
                    .rev()
                    .find(|&index| index != skip && self.note(index).is_some())
            })
    }

    /// Move the main tab at `index` into a split on `side`, or swap it into an
    /// existing split pane.
    pub(super) fn split_tab(
        &mut self,
        index: usize,
        side: SplitSide,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return false;
        }
        if index >= self.tabs.len() {
            return false;
        }
        // An exit still running belongs to the split this move replaces.
        self.split_exit = None;
        if let Some(split) = self.split.as_mut()
            && split.tab == index
        {
            split.side = side;
            self.focus_split(window, cx);
            self.save_workspace(cx);
            cx.notify();
            return true;
        }
        if self.split.is_some() {
            return self.swap_with_split(index, window, cx);
        }
        self.split = Some(SplitPane { tab: index, side });
        self.split_enter = Some(Tween::start(cx));
        if self.selected == Some(index) {
            self.selected = self.next_main_tab(index, index);
        }
        if self.active == Some(index) {
            self.active = self.next_main_note(index, index);
        }
        if let Some(selected) = self.selected {
            self.tab_scroll.scroll_to_item(selected);
        }
        self.split_focused = true;
        self.sync_selection();
        self.focus_split(window, cx);
        self.save_workspace(cx);
        cx.notify();
        true
    }

    /// Swap a main tab with the tab already in the split pane, keeping both.
    fn swap_with_split(
        &mut self,
        main_index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(split) = self.split else {
            return false;
        };
        let split_index = split.tab;
        if main_index == split_index || split_index >= self.tabs.len() {
            return false;
        }
        self.tabs.swap(main_index, split_index);
        if self.active == Some(main_index) && self.note(main_index).is_none() {
            self.active = self.next_main_note(main_index, split_index);
        }
        if self.selected == Some(split_index) {
            self.selected = None;
        }
        self.split_focused = true;
        self.sync_selection();
        self.focus_split(window, cx);
        self.save_workspace(cx);
        cx.notify();
        true
    }

    /// Move the split pane's tab back into the main strip and focus it. The pane
    /// closes on the figure first, with its tab still on screen.
    pub(super) fn unsplit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.split.is_none() {
            return;
        }
        self.begin_split_exit(SplitExitAction::Unsplit, window, cx);
    }

    /// Merge the split pane's tab back into the main strip and focus it.
    fn unsplit_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(split) = self.split.take() else {
            return;
        };
        self.split_focused = false;
        self.activate_tab(split.tab, window, cx);
        self.save_workspace(cx);
        cx.notify();
    }

    /// Start a split pane's exit. The pane keeps its content while it closes on
    /// the figure, and only then does `action` run. Reduced motion runs it at once.
    pub(super) fn begin_split_exit(
        &mut self,
        action: SplitExitAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.split.is_none() {
            return;
        }
        self.split_enter = None;
        if cx.reduce_motion() {
            self.split_exit = None;
            self.run_split_exit(action, window, cx);
            return;
        }
        self.split_exit_seq = self.split_exit_seq.wrapping_add(1);
        let seq = self.split_exit_seq;
        self.split_exit = Some(SplitExit {
            action,
            tween: Tween::start(cx),
            seq,
        });
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(ENTER).await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.finish_split_exit(seq, window, cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// Run the pending exit whose timer just fired, unless a newer one replaced it.
    fn finish_split_exit(&mut self, seq: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(exit) = self.split_exit else {
            return;
        };
        if exit.seq != seq {
            return;
        }
        self.split_exit = None;
        self.run_split_exit(exit.action, window, cx);
    }

    fn run_split_exit(
        &mut self,
        action: SplitExitAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            SplitExitAction::Unsplit => self.unsplit_now(window, cx),
            SplitExitAction::Close => self.close_split_now(window, cx),
        }
    }

    /// Close the tab the split pane shows, through the close path its kind takes.
    pub(super) fn close_split_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.split.map(|split| split.tab) else {
            return;
        };
        if self.note(index).is_some() {
            self.remove_tab_now(index, window, cx);
        } else {
            self.close_view_tab_now(index, window, cx);
        }
    }

    /// The split pane's share of the content width on the one figure. It opens
    /// from nothing, closes back to nothing, and rests at [`SPLIT_SHARE`].
    pub(super) fn split_share(&self, cx: &App) -> f32 {
        let now = cx.background_executor().now();
        match (self.split_exit, self.split_enter) {
            (Some(exit), _) => SPLIT_SHARE * (1. - exit.tween.eased(now)),
            (None, Some(enter)) => SPLIT_SHARE * enter.eased(now),
            (None, None) => SPLIT_SHARE,
        }
    }

    /// Focus whichever tab is in the split pane.
    pub(super) fn focus_split(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.split_focused = true;
        let Some(index) = self.split.map(|split| split.tab) else {
            return;
        };
        let pdf_path = match self.tabs.get(index) {
            Some(Tab::File(path)) if pdf::is_pdf(path) => Some(path.clone()),
            _ => None,
        };
        if let Some(path) = pdf_path {
            self.open_pdf(&path, window, cx);
            window.focus(&self.focus, cx);
            cx.notify();
            return;
        }
        match self.tabs.get(index) {
            Some(Tab::Note(_)) => {
                self.focus_editor(window, cx);
                cx.notify();
            }
            Some(Tab::Calendar(_)) => {
                if matches!(self.calendar_data, CalendarLoad::Loading) {
                    self.load_calendar(window, cx);
                }
                window.focus(&self.focus, cx);
                cx.notify();
            }
            Some(Tab::Garden(_)) => {
                if matches!(
                    self.garden_view().map(|view| &view.state),
                    Some(garden::GardenLoad::Loading)
                ) {
                    self.load_garden(window, cx);
                }
                window.focus(&self.focus, cx);
                cx.notify();
            }
            Some(Tab::Drawing(_)) => {
                self.enter_drawing(index, window, cx);
            }
            Some(Tab::Home) => {
                window.focus(&self.focus, cx);
                self.load_calendar(window, cx);
                self.load_recent_notes(window, cx);
                cx.notify();
            }
            _ => {
                window.focus(&self.focus, cx);
                cx.notify();
            }
        }
    }

    /// Restored split views read their data even before the pane is focused.
    pub(super) fn prime_split_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.split.map(|split| split.tab) else {
            return;
        };
        match self.tabs.get(index) {
            Some(Tab::Calendar(_)) => {
                if matches!(self.calendar_data, CalendarLoad::Loading) {
                    self.load_calendar(window, cx);
                }
            }
            Some(Tab::Garden(_)) => {
                if matches!(
                    self.garden_view().map(|view| &view.state),
                    Some(garden::GardenLoad::Loading)
                ) {
                    self.load_garden(window, cx);
                }
            }
            Some(Tab::Home) => {
                self.load_calendar(window, cx);
                self.load_recent_notes(window, cx);
            }
            Some(Tab::File(path)) if pdf::is_pdf(path) => {
                let path = path.clone();
                self.open_pdf(&path, window, cx);
            }
            _ => {}
        }
    }

    /// Focus the pane showing `editor`. An editor event (right-click row, formula
    /// click) can come from the pane that did not take the press, e.g. a
    /// right-click, and focused-pane actions would otherwise hit the other note.
    pub(super) fn focus_pane_of(&mut self, editor: &Entity<EditorState>) {
        let Some(split) = self.split else {
            return;
        };
        let in_split = matches!(
            self.note(split.tab).map(|note| &note.body),
            Some(NoteBody::Loaded { editor: e, .. }) if e == editor
        );
        if self.split_focused != in_split {
            self.split_focused = in_split;
            self.sync_selection();
        }
    }

    /// Mark the split focused when a press lands in it, without stealing the click.
    pub(super) fn focus_split_on_press(
        &mut self,
        event: &gpui_kit::MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.button == gpui_kit::MouseButton::Left && !self.split_focused {
            self.split_focused = true;
            self.sync_selection();
            cx.notify();
        }
    }

    /// Mark the main pane focused when a press lands in it.
    pub(super) fn focus_main_on_press(
        &mut self,
        event: &gpui_kit::MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.button == gpui_kit::MouseButton::Left && self.split_focused {
            self.split_focused = false;
            self.sync_selection();
            cx.notify();
        }
    }

    /// Where a dragged tab would land at `position` inside the content area.
    fn tab_drop_target(
        &self,
        drag: &TabDrag,
        position: Point<Pixels>,
        bounds: Bounds<Pixels>,
    ) -> Option<TabDrop> {
        if !bounds.contains(&position) {
            return None;
        }
        let x = f32::from(position.x - bounds.origin.x);
        let width = f32::from(bounds.size.width);
        if width <= 0. {
            return None;
        }
        let in_split = match self.split {
            None => false,
            Some(split) => match split.side {
                SplitSide::Left => x <= width / 2.,
                SplitSide::Right => x >= width / 2.,
            },
        };
        if drag.from_split {
            if self.split.is_some() && !in_split {
                Some(TabDrop::MainPane)
            } else {
                None
            }
        } else if self.split.is_some() {
            in_split.then_some(TabDrop::SplitPane)
        } else if x < width * SPLIT_DROP_EDGE {
            Some(TabDrop::SplitLeft)
        } else if x > width * (1. - SPLIT_DROP_EDGE) {
            Some(TabDrop::SplitRight)
        } else {
            None
        }
    }

    /// Track the drop target once per pointer move, repainting only when it changes.
    pub(super) fn tab_drag_move(
        &mut self,
        event: &DragMoveEvent<TabDrag>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = {
            let drag = event.drag(cx);
            self.tab_drop_target(drag, event.event.position, event.bounds)
        };
        if cx.active_drag_cursor_style() != Some(CursorStyle::ClosedHand) {
            cx.set_active_drag_cursor_style(CursorStyle::ClosedHand, window);
        }
        if self.tab_drop != target {
            self.tab_drop = target;
            cx.notify();
        }
    }

    /// The drop target highlight. It is instant, like the notes tree's folder
    /// targets, and uses the same fill and accent outline.
    pub(super) fn tab_drop_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let zone = self.tab_drop?;
        let theme = cx.theme();
        let accent = crate::theme::accent(theme);
        let on_left = match zone {
            TabDrop::SplitLeft => true,
            TabDrop::SplitRight => false,
            TabDrop::SplitPane => self
                .split
                .is_some_and(|split| split.side == SplitSide::Left),
            TabDrop::MainPane => self
                .split
                .is_some_and(|split| split.side == SplitSide::Right),
        };
        let overlay = div()
            .id("tab-drop-zone")
            .test_support()
            .absolute()
            .top_0()
            .bottom_0()
            .when(on_left, |zone| zone.left_0())
            .when(!on_left, |zone| zone.right_0())
            .w(relative(0.5))
            .bg(theme.list_active)
            .border_1()
            .border_color(accent);
        Some(overlay.into_any_element())
    }

    /// Apply the drop target under a released tab.
    pub(super) fn tab_dropped(
        &mut self,
        drag: &TabDrag,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = self.tab_drop.take();
        self.tab_drag = None;
        match target {
            Some(TabDrop::SplitLeft) if !drag.from_split => {
                self.split_tab(drag.index, SplitSide::Left, window, cx);
            }
            Some(TabDrop::SplitRight) if !drag.from_split => {
                self.split_tab(drag.index, SplitSide::Right, window, cx);
            }
            Some(TabDrop::SplitPane) if !drag.from_split => {
                let side = self.split.map_or(SplitSide::Right, |split| split.side);
                self.split_tab(drag.index, side, window, cx);
            }
            Some(TabDrop::MainPane) if drag.from_split => {
                self.unsplit(window, cx);
            }
            _ => {}
        }
        cx.notify();
    }

    /// A tab released inside the window without a drop target returns to its strip.
    pub(super) fn tab_drag_released_inside(
        &mut self,
        _: &MouseUpEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tab_drag.is_some() || self.tab_drop.is_some() {
            self.clear_tab_drag();
            cx.notify();
        }
    }

    /// A tab released outside the window tears off into a new window.
    pub(super) fn tab_drag_released_outside(
        &mut self,
        event: &MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self.tab_drag.take() else {
            return;
        };
        self.tab_drop = None;
        let origin = window.bounds().origin;
        let screen = point(origin.x + event.position.x, origin.y + event.position.y);
        self.tear_off_tab(drag, screen, window, cx);
        cx.notify();
    }

    /// Drop transient tab-drag visuals; called when the platform ends the drag.
    pub(super) fn clear_tab_drag(&mut self) {
        self.tab_drag = None;
        self.tab_drop = None;
    }
}

/// Bounds for a torn-off window: the source window's size centred on the drop
/// point, clamped to the display under the pointer when it fits.
fn tear_off_bounds(
    source: Bounds<Pixels>,
    drop: Point<Pixels>,
    displays: &[Bounds<Pixels>],
) -> Bounds<Pixels> {
    let width = source.size.width.max(px(scale::WORKSPACE_MIN_W));
    let height = source.size.height.max(px(scale::WORKSPACE_MIN_H));
    let half_w = px(f32::from(width) * 0.5);
    let half_h = px(f32::from(height) * 0.5);
    let mut x = drop.x - half_w;
    let mut y = drop.y - half_h;
    if let Some(display) = displays
        .iter()
        .find(|display| display.contains(&drop))
        .or_else(|| displays.first())
    {
        let min_x = display.origin.x;
        let max_x =
            px(f32::from(display.origin.x + display.size.width - width).max(f32::from(min_x)));
        let min_y = display.origin.y;
        let max_y =
            px(f32::from(display.origin.y + display.size.height - height).max(f32::from(min_y)));
        x = x.clamp(min_x, max_x);
        y = y.clamp(min_y, max_y);
    }
    Bounds::new(point(x, y), size(width, height))
}

impl Shell {
    /// Tear a dragged tab off into a new window, preserving an unsaved note buffer.
    pub(super) fn tear_off_tab(
        &mut self,
        drag: TabDrag,
        screen: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(vault_view) = self.vault.as_ref().map(|view| {
            let mut view = view.clone();
            view.selected = None;
            view
        }) else {
            return;
        };
        let index = if drag.from_split {
            match self.split {
                Some(split) if split.tab == drag.index => split.tab,
                _ => return,
            }
        } else if drag.index < self.tabs.len() && !self.is_split_tab(drag.index) {
            drag.index
        } else {
            return;
        };
        if matches!(self.tabs.get(index), Some(Tab::Drawing(_))) && !self.flush_drawing(index, cx) {
            return;
        }
        let was_split = self.is_split_tab(index);
        let was_selected = self.selected == Some(index);
        let was_active = self.active == Some(index);
        let is_note = matches!(self.tabs.get(index), Some(Tab::Note(_)));
        let entry = if is_note {
            None
        } else {
            self.tabs.get(index).and_then(Tab::entry)
        };
        let pdf_start = match self.tabs.get(index) {
            Some(Tab::File(path)) if pdf::is_pdf(path) => {
                self.pdf.take(path).map(|doc| (path.clone(), doc))
            }
            _ => None,
        };
        let start = if is_note {
            let Some(Tab::Note(mut note)) = self.take_tab(index) else {
                return;
            };
            if let NoteBody::Loaded { editor, .. } = &note.body {
                if self
                    .find
                    .as_ref()
                    .is_some_and(|find| &find.editor == editor)
                    && let Some(find) = self.find.take()
                {
                    find.editor
                        .update(cx, |editor, cx| editor.set_search(Vec::new(), None, cx));
                }
                if self
                    .math_form
                    .as_ref()
                    .is_some_and(|form| &form.editor == editor)
                {
                    self.math_form = None;
                }
            }
            self.link_complete = None;
            note._editor_events.clear();
            InitialTab::Note(note)
        } else if let Some((path, doc)) = pdf_start {
            let _ = self.take_tab(index);
            InitialTab::Pdf { path, doc }
        } else {
            let Some(entry) = entry else {
                return;
            };
            let _ = self.take_tab(index);
            InitialTab::Entry(entry)
        };
        if !was_split {
            if was_active {
                self.active = self.nearest_note(index);
            }
            if was_selected {
                let split = self.split.map(|split| split.tab);
                self.selected = self
                    .active
                    .filter(|&at| Some(at) != split)
                    .or_else(|| {
                        (index..self.tabs.len())
                            .find(|&at| Some(at) != split && !self.is_split_tab(at))
                    })
                    .or_else(|| {
                        (0..index.min(self.tabs.len()))
                            .rev()
                            .find(|&at| !self.is_split_tab(at))
                    });
            }
            if let Some(selected) = self.selected {
                self.tab_scroll.scroll_to_item(selected);
            }
        } else {
            self.split_focused = false;
        }
        if was_split || was_selected || was_active {
            self.sync_selection();
            self.focus_active_note(window, cx);
        }
        self.save_workspace(cx);
        cx.notify();

        let paths = ShellPaths {
            index: self.index_path.clone(),
            zoom: self.zoom_path.clone(),
            sidebar_width: self.sidebar_width_path.clone(),
            app: self.app_paths.clone(),
            welcome: false,
        };
        let source = window.bounds();
        let displays: Vec<_> = cx
            .displays()
            .iter()
            .map(|display| display.bounds())
            .collect();
        let bounds = tear_off_bounds(source, screen, &displays);
        let source_handle = window.window_handle();
        self.open_torn_window(vault_view, paths, start, bounds, source_handle, cx);
    }

    /// Tear a tab off from a menu rather than a drop, centring the new window on
    /// the source window with a small cascade.
    pub(super) fn tear_off_tab_by_index(
        &mut self,
        index: usize,
        from_split: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source = window.bounds();
        let screen = point(
            source.origin.x + px(f32::from(source.size.width) * 0.5) + px(24.),
            source.origin.y + px(f32::from(source.size.height) * 0.5) + px(24.),
        );
        self.tear_off_tab(
            TabDrag {
                index,
                from_split,
                label: SharedString::default(),
                dirty: false,
            },
            screen,
            window,
            cx,
        );
    }

    fn open_torn_window(
        &mut self,
        vault: VaultView,
        paths: ShellPaths,
        start: InitialTab,
        bounds: Bounds<Pixels>,
        source_handle: AnyWindowHandle,
        cx: &mut Context<Self>,
    ) {
        let pending = Rc::new(std::cell::RefCell::new(Some(start)));
        let build_pending = pending.clone();
        let options =
            crate::workspace_options_at(gpui_kit::WindowBounds::Windowed(bounds), &mut *cx);
        let opened = gpui_kit::open_window(options, &mut *cx, move |window, cx| {
            let start = build_pending
                .borrow_mut()
                .take()
                .unwrap_or_else(|| InitialTab::Entry(TabEntry::View(ViewEntry::Home)));
            let shell = cx.new(|cx| Shell::new_with_tab(vault, paths, start, window, cx));
            let weak = shell.downgrade();
            window.on_window_should_close(cx, move |window, cx| {
                weak.update(cx, |shell, cx| shell.can_close_window(window, cx))
                    .unwrap_or(true)
            });
            shell
        });
        let source = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| match opened.await {
            Ok((handle, _)) => {
                let _ = handle.update(cx, |_, window, _| window.activate_window());
            }
            Err(error) => {
                eprintln!("ksic: failed to open a window: {error}");
                let Some(start) = pending.borrow_mut().take() else {
                    return;
                };
                let _ = source_handle.update(cx, |_, _window, cx| {
                    let _ = source.update_in(cx, |shell, window, cx| {
                        shell.restore_torn_start(start, window, cx);
                    });
                });
            }
        })
        .detach();
    }

    /// Put a tab back if a torn-off window failed to open.
    fn restore_torn_start(
        &mut self,
        start: InitialTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = match start {
            InitialTab::Note(mut note) => {
                if let NoteBody::Loaded { editor, .. } = &note.body {
                    note._editor_events = editor_subscriptions(editor, window, cx);
                }
                Tab::Note(note)
            }
            InitialTab::Pdf { path, doc } => {
                self.pdf.insert(path.clone(), doc);
                Tab::File(path)
            }
            InitialTab::Entry(entry) => {
                let Some(view) = self.vault.as_ref() else {
                    return;
                };
                let Some(tab) = tab_from_entry(&entry, view, window, cx) else {
                    return;
                };
                tab
            }
        };
        let is_note = matches!(tab, Tab::Note(_));
        self.tabs.push(tab);
        let index = self.tabs.len() - 1;
        if !self.is_split_tab(index) {
            self.select_tab(index, cx);
            if is_note {
                self.active = Some(index);
            }
        }
        self.sync_selection();
        self.focus_active_note(window, cx);
        self.save_workspace(cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn torn_off_bounds_center_on_the_drop_and_clamp_to_the_display() {
        let source = Bounds::new(point(px(0.), px(0.)), size(px(800.), px(600.)));
        let display = Bounds::new(point(px(0.), px(0.)), size(px(1920.), px(1080.)));
        let inside = tear_off_bounds(source, point(px(900.), px(500.)), &[display]);
        assert_eq!(inside.origin, point(px(500.), px(200.)));
        assert_eq!(inside.size, size(px(800.), px(600.)));

        let corner = tear_off_bounds(source, point(px(1910.), px(1070.)), &[display]);
        assert_eq!(corner.origin, point(px(1120.), px(480.)));
        assert_eq!(corner.right(), px(1920.));
        assert_eq!(corner.bottom(), px(1080.));

        let no_display = tear_off_bounds(source, point(px(100.), px(100.)), &[]);
        assert_eq!(no_display.origin, point(px(-300.), px(-200.)));
    }
}
